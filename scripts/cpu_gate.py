#!/usr/bin/env python3
"""cpu_gate.py - the CPU gate behind cpu-gate.sh: core tokens, first come first served.

    cpu-gate.sh [-c N] [-m GB] <command> [args...]

The machine's budget is RBB_CPU_TOKENS tokens when set; otherwise it goes by
the clock (Rick, 2026-12-30: all 8 performance cores were busy on a 10-token
budget): RBB_CPU_DAY_TOKENS (default 6) by day, every core but two at night
(RBB_CPU_NIGHT, default "23-7", local hours). macOS fills the performance
cores first, so a day budget under their count leaves some for interactive
work. A job asks for N tokens; a grant above the budget is cut to it,
looked at again while the job waits (a build queued at night and still
waiting at 07:00 runs on the day budget). A job asks for N of them and runs when that
many are free, with RBB_CPUS=N (and the cargo, Rust test and Rayon thread
counts set from it) at nice RBB_NICE (default 5). Grants (Rick, 2026-12-05):

    builds (dev-build.sh, cargo)        all 10   (the default for those)
    checks (BEN check, 100k, bid test)  4        (the default for everything else)
    studies and simulations             6        (pass -c 6)

So two checks run side by side and a build still has the machine. Waiting
jobs queue in arrival order: the first in line holds the admission lock while
it waits, so a big job is not starved by small ones slipping past.

Mechanics: one lock file per token (~/.cache/rbb/tokens/tN) and an admission
lock (~/.cache/rbb/cpu.admit), all flock(2). The tokens are open file descriptors
of the gate process, which runs the command as a child and waits for it,
so they are held exactly as long as the command runs and freed by the
kernel when the gate exits, however it exits. Each holder writes ~/.cache/rbb/holders/<pid>
(grant, start time, directory, command) for those waiting, the roadmap chart
and the watchdog. The old single lock (~/.cache/rbb/cpu.gate, taken by
lockf(1) in older copies of cpu-gate.sh in agent worktrees) still counts:
while it is held this gate treats every token as busy.

Memory (2026-12-25, after a 6-worker match ran a 48 GB Mac out of memory):
a job may declare the memory it needs with -m GB (or RBB_MEM_GB). A declared
job is admitted only when, besides its tokens, (1) the memory declared by the
jobs running plus its own fits the budget, RBB_MEM_BUDGET_GB (default: physical
memory less RBB_MEM_RESERVE, 25%), and (2) the machine has that much available
now (vm_stat: free, inactive, speculative and purgeable pages) and is not under
memory pressure (kern.memorystatus_vm_pressure_level above 1, warn). A
declaration larger than the budget is cut to it. Jobs that declare nothing
are admitted on tokens alone, as before. probes/tools/match.py declares its
own: when the command runs match.py and no -m is given, the gate asks it
(`match.py ... --mem-estimate`, its engines times the per-engine cap). Each
declaring holder writes ~/.cache/rbb/mem/<pid> (GB).

Accounting (2026-12-30, after a 6-token test run used about 12 threads: its
tests started rbb programs that sized their own pools from RBB_CPUS): every
10 s the gate sums the CPU of the command's whole process tree (ps %cpu).
Over the grant by more than one core twice running, it warns once on
stderr. The end ledger line gets an eighth field, `cpu=<mean>/<peak>`: mean
cores from the children's rusage over the wall time, peak from the samples,
with ` over` appended when the warning fired.

RBB_CPU_GATE_HELD (set for the command) makes nested calls run straight away;
RBB_CPU_GATE=off skips the gate. Each job writes two ledger lines
to ~/.cache/rbb/ledger.tsv: a start (time, grant, pid, directory, command)
and an end (time, grant, pid, rc=exit status, seconds, command); a
negative rc is a kill. TOOLS.md 6.1; ~/bin/rusty-watchdog reads it.
"""
import fcntl
import os
import subprocess
import sys
import time

GATE_DIR = os.environ.get("RBB_CPU_GATE_DIR") or os.path.expanduser("~/.cache/rbb")
TOK_DIR = os.path.join(GATE_DIR, "tokens")
HOLD_DIR = os.path.join(GATE_DIR, "holders")
MEM_DIR = os.path.join(GATE_DIR, "mem")
LEGACY = os.path.join(GATE_DIR, "cpu.gate")
BIG = {"dev-build.sh", "cargo"}


def ncpu():
    try:
        return int(subprocess.run(["sysctl", "-n", "hw.ncpu"], capture_output=True, text=True).stdout)
    except Exception:
        return os.cpu_count() or 4


def full_budget():
    n = ncpu()
    return max(1, n - 2 if n > 3 else 1)


def budget(now=None):
    """Core tokens available now: RBB_CPU_TOKENS, else the day or night budget."""
    if os.environ.get("RBB_CPU_TOKENS"):
        return max(1, int(os.environ["RBB_CPU_TOKENS"]))
    full = full_budget()
    try:
        start, end = (int(x) for x in (os.environ.get("RBB_CPU_NIGHT") or "23-7").split("-"))
    except ValueError:
        start, end = 23, 7
    h = (now or time.localtime()).tm_hour
    night = (h >= start or h < end) if start > end else (start <= h < end)
    if night:
        return full
    return max(1, min(int(os.environ.get("RBB_CPU_DAY_TOKENS") or 6), full))


def tree_cpu(root):
    """Cores used now by `root` and its descendants (sum of ps %cpu / 100)."""
    try:
        out = subprocess.run(["ps", "-Ao", "pid=,ppid=,pcpu="], capture_output=True, text=True).stdout
    except OSError:
        return 0.0
    kids, cpu = {}, {}
    for line in out.splitlines():
        try:
            pid, ppid, pc = line.split()
            kids.setdefault(int(ppid), []).append(int(pid))
            cpu[int(pid)] = float(pc)
        except ValueError:
            pass
    total, todo = 0.0, [root]
    while todo:
        p = todo.pop()
        total += cpu.get(p, 0.0)
        todo.extend(kids.get(p, []))
    return total / 100


def legacy_held():
    if not os.path.exists(LEGACY):
        return False
    r = subprocess.run(["lockf", "-s", "-t", "0", LEGACY, "true"], capture_output=True)
    return r.returncode != 0


def holders():
    out = []
    if os.path.isdir(HOLD_DIR):
        for name in os.listdir(HOLD_DIR):
            path = os.path.join(HOLD_DIR, name)
            try:
                os.kill(int(name), 0)
                out.append(open(path).read().strip())
            except (ValueError, OSError):
                try:
                    os.unlink(path)
                except OSError:
                    pass
    if legacy_held():
        try:
            out.append("10 " + open(LEGACY + ".who").read().strip() + " (old single gate)")
        except OSError:
            out.append("10 (old single gate)")
    return out


def physical_gb():
    try:
        return int(subprocess.run(["sysctl", "-n", "hw.memsize"], capture_output=True, text=True).stdout) / 2**30
    except Exception:
        try:
            return os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES") / 2**30
        except (ValueError, OSError):
            return 0.0


def mem_budget_gb():
    if os.environ.get("RBB_MEM_BUDGET_GB"):
        return float(os.environ["RBB_MEM_BUDGET_GB"])
    reserve = float(os.environ.get("RBB_MEM_RESERVE") or 0.25)
    return physical_gb() * (1 - reserve)


def available_gb():
    """Memory the machine can give now: free, inactive, speculative and
    purgeable pages (vm_stat); None where vm_stat is missing."""
    try:
        out = subprocess.run(["vm_stat"], capture_output=True, text=True).stdout
    except OSError:
        return None
    page = 4096
    pages = {}
    for line in out.splitlines():
        if "page size of" in line:
            page = int(line.split("page size of")[1].split()[0])
        elif ":" in line:
            k, v = line.split(":", 1)
            try:
                pages[k.strip()] = int(v.strip().rstrip("."))
            except ValueError:
                pass
    n = sum(pages.get(k, 0) for k in ("Pages free", "Pages inactive", "Pages speculative", "Pages purgeable"))
    return n * page / 2**30 if pages else None


def under_pressure():
    """The kernel's memory pressure level is warn or worse."""
    try:
        r = subprocess.run(["sysctl", "-n", "kern.memorystatus_vm_pressure_level"],
                           capture_output=True, text=True)
        return int(r.stdout.strip() or 1) > 1
    except (OSError, ValueError):
        return False


def declared_gb():
    """Memory declared by the running holders."""
    total = 0.0
    if os.path.isdir(MEM_DIR):
        for name in os.listdir(MEM_DIR):
            path = os.path.join(MEM_DIR, name)
            try:
                os.kill(int(name), 0)
                total += float(open(path).read().strip() or 0)
            except (ValueError, OSError):
                try:
                    os.unlink(path)
                except OSError:
                    pass
    return total


def memory_fits(need):
    """Whether a job needing `need` GB may start now, and why not."""
    if need <= 0:
        return True, ""
    budget, held = mem_budget_gb(), declared_gb()
    if held + need > budget:
        return False, f"{held:.1f} GB declared by running jobs + {need:.1f} > budget {budget:.1f} GB"
    avail = available_gb()
    if avail is not None and avail < need:
        return False, f"{avail:.1f} GB available now < {need:.1f} GB"
    if under_pressure():
        return False, "the system is under memory pressure"
    return True, ""


def match_estimate(args):
    """What probes/tools/match.py says its run needs (GB), or 0."""
    script = next((a for a in args if os.path.basename(a) == "match.py"), None)
    if not script:
        return 0.0
    try:
        r = subprocess.run(args + ["--mem-estimate"], capture_output=True, text=True, timeout=60)
        return float(r.stdout.strip().splitlines()[-1]) if r.returncode == 0 else 0.0
    except (OSError, ValueError, IndexError, subprocess.TimeoutExpired):
        return 0.0


def run_direct(cmd):
    os.execvp(cmd[0], cmd)


def main():
    args = sys.argv[1:]
    grant = None
    mem = None
    while args:
        if args[:1] == ["-c"] and len(args) >= 2:
            grant, args = int(args[1]), args[2:]
        elif args[0].startswith("-c") and args[0][2:].isdigit():
            grant, args = int(args[0][2:]), args[1:]
        elif args[:1] in (["-m"], ["--mem"]) and len(args) >= 2:
            mem, args = float(args[1]), args[2:]
        else:
            break
    if not args:
        sys.exit("usage: cpu-gate.sh [-c N] [-m GB] <command> [args...]")
    if os.environ.get("RBB_CPU_GATE_HELD") or os.environ.get("RBB_CPU_GATE", "on") == "off":
        run_direct(args)

    total = budget()
    if grant is None:
        grant = int(os.environ.get("RBB_CPU_GRANT") or 0) or (
            full_budget() if os.path.basename(args[0]) in BIG else 4)
    asked = max(1, grant)
    grant = min(asked, total)
    if mem is None:
        mem = float(os.environ.get("RBB_MEM_GB") or 0) or match_estimate(args)
    if mem > 0 and mem > mem_budget_gb():
        print(f"cpu-gate: {mem:.1f} GB declared is more than the budget; asking for {mem_budget_gb():.1f}",
              file=sys.stderr)
        mem = mem_budget_gb()

    os.makedirs(TOK_DIR, exist_ok=True)
    os.makedirs(HOLD_DIR, exist_ok=True)
    admit = os.open(os.path.join(GATE_DIR, "cpu.admit"), os.O_RDWR | os.O_CREAT, 0o644)
    told = False
    try:
        fcntl.flock(admit, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        print(f"cpu-gate: waiting in line for {grant} cores; running: {'; '.join(holders()) or '?'}",
              file=sys.stderr)
        told = True
        fcntl.flock(admit, fcntl.LOCK_EX)
    taken = []
    mem_told = False
    while True:
        fits, why = memory_fits(mem)
        if not fits:
            if not mem_told:
                print(f"cpu-gate: waiting for memory ({why})", file=sys.stderr)
                mem_told = True
            time.sleep(2)
            continue
        # Tokens are counted over every slot the night budget has, so jobs
        # holding high-numbered tokens still count against a smaller day
        # budget; admit when the busy ones plus ours fit the budget now.
        total = budget()
        grant = min(asked, total)
        if not legacy_held():
            busy = 0
            for i in range(max(total, full_budget())):
                fd = os.open(os.path.join(TOK_DIR, f"t{i}"), os.O_RDWR | os.O_CREAT, 0o644)
                try:
                    fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
                except BlockingIOError:
                    os.close(fd)
                    busy += 1
                    continue
                if len(taken) < grant:
                    taken.append(fd)
                else:
                    os.close(fd)
            if len(taken) == grant and busy + grant <= total:
                break
        for fd in taken:  # not enough: give back and wait, keeping our place in line
            os.close(fd)
        taken = []
        if not told:
            print(f"cpu-gate: waiting for {grant} cores; running: {'; '.join(holders()) or '?'}",
                  file=sys.stderr)
            told = True
        time.sleep(1)
    os.close(admit)  # next in line may now look

    # Run the command as a child and wait, so the end is known: the ledger
    # gets an end line with the exit status (a crash or a kill is visible to
    # the watchdog) and the holder file goes away. The tokens stay with this
    # process and are freed when it exits, however it exits.
    import signal
    stamp = time.strftime("%Y-%m-%d %H:%M:%S")
    start = time.time()
    me = os.getpid()
    line = f"{grant} {stamp} {os.getcwd()}: {' '.join(args)}"
    hold = os.path.join(HOLD_DIR, str(me))
    with open(hold, "w") as f:
        f.write(line + "\n")
    mem_file = None
    if mem > 0:
        os.makedirs(MEM_DIR, exist_ok=True)
        mem_file = os.path.join(MEM_DIR, str(me))
        with open(mem_file, "w") as f:
            f.write(f"{mem:.2f}\n")
    ledger = os.path.join(GATE_DIR, "ledger.tsv")

    def log(fields):
        try:
            with open(ledger, "a") as f:
                f.write("\t".join(str(x) for x in fields) + "\n")
        except OSError:
            pass

    log([stamp, "start", grant, me, os.getcwd(), " ".join(args)])
    import resource
    import threading
    ru0 = resource.getrusage(resource.RUSAGE_CHILDREN)
    env = dict(os.environ)
    env["RBB_CPU_GATE_HELD"] = "1"
    env["RBB_CPUS"] = str(grant)
    if mem > 0:
        env["RBB_MEM_GB"] = f"{mem:.2f}"
    for k in ("CARGO_BUILD_JOBS", "RUST_TEST_THREADS", "RAYON_NUM_THREADS"):
        env[k] = str(grant)
    nice = int(os.environ.get("RBB_NICE", "5"))
    child = subprocess.Popen(args, env=env, preexec_fn=lambda: os.nice(nice))
    for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, lambda s, _f: child.send_signal(s))
    usage = {"peak": 0.0, "over": False}
    done = threading.Event()

    def watch():
        high = 0
        while not done.wait(10):
            used = tree_cpu(child.pid)
            usage["peak"] = max(usage["peak"], used)
            high = high + 1 if used > grant + 1 else 0
            if high >= 2 and not usage["over"]:
                usage["over"] = True
                print(f"cpu-gate: pid {child.pid} is using {used:.1f} cores on a grant of {grant} "
                      f"({' '.join(args)[:120]})", file=sys.stderr)

    threading.Thread(target=watch, daemon=True).start()
    rc = child.wait()
    done.set()
    wall = time.time() - start
    ru = resource.getrusage(resource.RUSAGE_CHILDREN)
    cpu_s = (ru.ru_utime - ru0.ru_utime) + (ru.ru_stime - ru0.ru_stime)
    cpu_field = f"cpu={cpu_s / max(wall, 1):.1f}/{usage['peak']:.1f}" + (" over" if usage["over"] else "")
    log([time.strftime("%Y-%m-%d %H:%M:%S"), "end", grant, me, f"rc={rc}", f"{wall:.0f}s",
         " ".join(args), cpu_field])
    for path in (hold, mem_file):
        try:
            if path:
                os.unlink(path)
        except OSError:
            pass
    sys.exit(rc if rc >= 0 else 128 - rc)


if __name__ == "__main__":
    main()
