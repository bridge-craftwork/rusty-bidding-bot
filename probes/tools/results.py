#!/usr/bin/env python3
"""The results registry (docs/TOOLS.md 6.3): what produced the results that
steer later work, and whether they have gone stale.

    probes/tools/results.py record NAME --title T --tool T --command C [inputs...] [facts...]
    probes/tools/results.py status [NAME...]
    probes/tools/results.py stale [NAME...] [--fetch] [--json] [--exit-code] [--all] [-v]
    probes/tools/results.py accept NAME --reason TEXT
    (--dir DIR before the command: another records folder, for tests)

One TOML file a result, `probes/results/<NAME>.toml`. A record holds its
inputs as fingerprints, the tool, its version and command line, seeds and
sample sizes, the date, the CPU cost, the outputs (or where they are) and
what consumes it. `record` writes one (again with the same NAME after a
re-run); `status` lists them; `stale` recomputes every fingerprint and
names the inputs that changed, with the re-run cost; `accept` keeps a
stale result as "stale, accepted" with the reason, until an input changes
again.

**Inputs** (repeatable). REPO is an alias: `rbb` (this checkout, the
default), `main` (the main checkout, for gitignored files such as
`.rbb-cache/`), `pack` (../bridge-common-conventions), or any sibling
checkout's directory name (`rusty-seat-service`, `bridge_deals_db`, ...).
TRACK is the git ref the result is checked against later (`origin/main`;
none: the working tree or the file on disk); AT is the ref it was made
from, when that is not TRACK as it stands now (a result recorded after
the fact).

    --commit REPO[@TRACK][=AT]          the commit; checked only with a TRACK (broad:
                                        any commit stales it), else provenance
    --tree [REPO:]PATH[@TRACK][=AT]     git's tree hash of a directory (crates/engine)
    --file [REPO:]PATH[@TRACK][=AT]     sha256 of a file, at a ref (git show) or on disk
    --files-from LIST                   one --file spec a line (# comments)
    --link [REPO:]PATH                  a symlink's target (releases/current -> v2.1)
    --value LABEL=TEXT                  a fact that is not checked (card, scoring, config)

Prefer narrow inputs: the rule modules that fired and the card file, not
the pack commit, so a commit elsewhere leaves the result current. Data
that may not be committed (bridge_deals_db) is named by release and hash
only, never copied.

**Facts:** `--seeds`, `--sample`, `--cpu`, `--wall`, `--date`
(default today), `--tool-version` (default: this checkout's describe),
`--output PATH` and `--summary TEXT`, `--steers TEXT`, `--consumer TEXT`,
`--note TEXT`, `--upstream NAME` (another record this one is built on:
when that one is stale, so is this). Anything not known is written
"unknown", never guessed.

Standard library only; git for the fingerprints.
"""

import argparse
import datetime
import hashlib
import json
import os
import subprocess
import sys
import tomllib

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
RESULTS = os.path.join(ROOT, "probes", "results")
UNKNOWN = "unknown"


# ---- repositories and fingerprints ----

def git(repo, *args, binary=False):
    """git's stdout in `repo`, or None if it fails."""
    try:
        out = subprocess.run(["git", "-C", repo, *args], capture_output=True, timeout=120)
    except (OSError, subprocess.TimeoutExpired):
        return None
    if out.returncode != 0:
        return None
    return out.stdout if binary else out.stdout.decode().strip()


def main_checkout():
    common = git(ROOT, "rev-parse", "--path-format=absolute", "--git-common-dir")
    return os.path.dirname(common) if common else ROOT


def repo_dir(alias):
    """The directory a repo alias names, or None."""
    if alias in ("", "rbb", "."):
        return ROOT
    if alias == "main":
        return main_checkout()
    name = {"pack": "bridge-common-conventions"}.get(alias, alias)
    for parent in (os.path.dirname(ROOT), os.path.dirname(main_checkout())):
        d = os.path.join(parent, name)
        if os.path.isdir(d):
            return d
    return None


def split_spec(spec, path_kind=True):
    """`[REPO:]PATH[@TRACK][=AT]` (or `REPO[@TRACK][=AT]` for a commit) as
    (repo, path, track, at)."""
    at = ""
    if "=" in spec:
        spec, at = spec.split("=", 1)
    track = ""
    if "@" in spec:
        spec, track = spec.rsplit("@", 1)
    if not path_kind:
        return spec or "rbb", "", track, at
    repo, path = ("rbb", spec)
    if ":" in spec:
        head, rest = spec.split(":", 1)
        if "/" not in head:
            repo, path = head, rest
    return repo, path, track, at


def fingerprint(inp, ref=None):
    """The input's fingerprint now (at `ref`, else its track), or None with
    a reason."""
    kind = inp["kind"]
    if kind == "value":
        return None, "not checked"
    d = repo_dir(inp.get("repo", "rbb"))
    if d is None:
        return None, f"no checkout for {inp.get('repo')}"
    ref = ref if ref is not None else inp.get("track", "")
    path = inp.get("path", "")
    if kind == "commit":
        got = git(d, "rev-parse", "--verify", "-q", f"{ref or 'HEAD'}^{{commit}}")
        return (got, None) if got else (None, f"no commit {ref or 'HEAD'} in {d}")
    if kind == "tree":
        got = git(d, "rev-parse", "--verify", "-q", f"{ref or 'HEAD'}:{path}")
        return (got, None) if got else (None, f"no {path} at {ref or 'HEAD'}")
    if kind == "file":
        if ref:
            data = git(d, "show", f"{ref}:{path}", binary=True)
            if data is None:
                return None, f"no {path} at {ref}"
            return hashlib.sha256(data).hexdigest(), None
        full = os.path.join(d, path)
        if not os.path.isfile(full) and inp.get("repo", "rbb") == "rbb":
            full = os.path.join(main_checkout(), path)  # gitignored files live in the main checkout
        if not os.path.isfile(full):
            return None, f"missing {path}"
        h = hashlib.sha256()
        with open(full, "rb") as f:
            for block in iter(lambda: f.read(1 << 20), b""):
                h.update(block)
        return h.hexdigest(), None
    if kind == "link":
        full = os.path.join(d, path)
        if not os.path.islink(full):
            return None, f"not a symlink: {path}"
        return os.readlink(full), None
    return None, f"unknown kind {kind}"


def key_of(inp):
    return {"commit": "commit", "tree": "tree", "file": "sha256", "link": "target"}.get(inp["kind"])


def describe(inp):
    repo = inp.get("repo", "rbb")
    where = f"@{inp['track']}" if inp.get("track") else ""
    if inp["kind"] == "commit":
        return f"commit {repo}{where}"
    if inp["kind"] == "value":
        return f"value {inp['label']}"
    if inp["kind"] == "upstream":
        return f"upstream record {inp['label']}"
    return f"{inp['kind']} {repo}:{inp['path']}{where}"


def short(v):
    return v[:12] if isinstance(v, str) and len(v) >= 40 else v


# ---- TOML out (the subset records use) ----

def tval(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, (int, float)):
        return repr(v)
    if isinstance(v, list):
        if not v:
            return "[]"
        inner = ",\n".join("  " + tval(x) for x in v)
        return "[\n" + inner + ",\n]"
    return json.dumps(str(v), ensure_ascii=False)


def dump(rec):
    lines = [f"# Results registry record (probes/tools/results.py; docs/TOOLS.md 6.3)."]
    scalars = [k for k, v in rec.items() if not isinstance(v, dict) and not (
        isinstance(v, list) and v and isinstance(v[0], dict))]
    for k in scalars:
        lines.append(f"{k} = {tval(rec[k])}")
    for k, v in rec.items():
        if isinstance(v, dict):
            lines += ["", f"[{k}]"] + [f"{kk} = {tval(vv)}" for kk, vv in v.items()]
    for k, v in rec.items():
        if isinstance(v, list) and v and isinstance(v[0], dict):
            for item in v:
                lines += ["", f"[[{k}]]"] + [f"{kk} = {tval(vv)}" for kk, vv in item.items()]
    return "\n".join(lines) + "\n"


def load(name_or_path):
    path = name_or_path if name_or_path.endswith(".toml") else os.path.join(RESULTS, name_or_path + ".toml")
    with open(path, "rb") as f:
        rec = tomllib.load(f)
    rec["_path"] = path
    return rec


def all_records(names):
    if names:
        return [load(n) for n in names]
    if not os.path.isdir(RESULTS):
        return []
    return [load(os.path.join(RESULTS, f)) for f in sorted(os.listdir(RESULTS)) if f.endswith(".toml")]


def save(rec):
    path = rec.pop("_path", None) or os.path.join(RESULTS, rec["name"] + ".toml")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    text = dump(rec)
    tomllib.loads(text)  # what we write must read back
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    return path


# ---- record ----

def make_input(kind, spec):
    if kind == "value":
        label, _, text = spec.partition("=")
        return {"kind": "value", "label": label, "value": text}
    if kind == "commit":
        repo, path, track, at = split_spec(spec, path_kind=False)
        inp = {"kind": "commit", "repo": repo, "track": track}
    elif kind == "link":
        repo, path, _, _ = split_spec(spec)
        inp, at = {"kind": "link", "repo": repo, "path": path}, ""
    else:
        repo, path, track, at = split_spec(spec)
        inp = {"kind": kind, "repo": repo, "path": path, "track": track}
    if at:
        inp["at"] = at
    got, why = fingerprint(inp, ref=at or None)
    if got is None:
        sys.exit(f"results: cannot fingerprint {describe(inp)}{' at ' + at if at else ''}: {why}")
    inp[key_of(inp)] = got
    return inp


def cmd_record(a):
    inputs = []
    for kind, specs in (("commit", a.commit), ("tree", a.tree), ("file", a.file), ("link", a.link),
                        ("value", a.value)):
        for spec in specs or []:
            inputs.append(make_input(kind, spec))
    for listing in a.files_from or []:
        for line in open(listing, encoding="utf-8"):
            line = line.split("#", 1)[0].strip()
            if line:
                inputs.append(make_input("file", line))
    if not inputs:
        sys.exit("results: a record needs at least one input")
    rec = {
        "name": a.name,
        "title": a.title,
        "date": a.date or datetime.date.today().isoformat(),
        "steers": a.steers or [],
        "consumers": a.consumer or [],
        "upstream": a.upstream or [],
        "notes": "\n".join(a.note or []),
        "tool": {
            "name": a.tool,
            "version": a.tool_version or git(ROOT, "describe", "--tags", "--always", "--dirty") or UNKNOWN,
            "command": a.command or UNKNOWN,
        },
        "run": {
            "seeds": a.seeds or UNKNOWN,
            "sample": a.sample or UNKNOWN,
            "cpu": a.cpu or UNKNOWN,
            "wall": a.wall or UNKNOWN,
        },
        "outputs": {"paths": a.output or [], "summary": a.summary or UNKNOWN},
        "input": inputs,
    }
    print(f"results: {os.path.relpath(save(rec))} ({len(inputs)} inputs)")


# ---- status, stale, accept ----

def check(rec, seen=()):
    """(state, rows): state is current, stale, accepted or unverifiable;
    rows are (input, state, recorded, now, why) per checked input, and one
    per upstream record."""
    rows = []
    for up in rec.get("upstream", []):
        if up in seen:
            continue
        try:
            ustate, _ = check(load(up), seen + (rec["name"],))
        except OSError:
            rows.append(({"kind": "upstream", "label": up}, "unknown", None, None, "no such record"))
            continue
        accepted = up in rec.get("accepted", {}).get("upstream", [])
        if ustate == "stale" and accepted:
            ustate = "accepted"
        rows.append(({"kind": "upstream", "label": up}, "changed" if ustate == "stale" else
                     "same" if ustate == "current" else "unknown" if ustate == "unverifiable" else "accepted",
                     "current", ustate, None if ustate != "unverifiable" else "upstream not fully checkable"))
    for inp in rec.get("input", []):
        k = key_of(inp)
        if k is None or (inp["kind"] == "commit" and not inp.get("track")):
            continue
        now, why = fingerprint(inp)
        old = inp.get(k)
        if now is None:
            rows.append((inp, "unknown", old, None, why))
        elif now == old:
            rows.append((inp, "same", old, now, None))
        elif inp.get("accepted") == now:
            rows.append((inp, "accepted", old, now, None))
        else:
            rows.append((inp, "changed", old, now, None))
    states = {r[1] for r in rows}
    if "changed" in states:
        state = "stale"
    elif "accepted" in states:
        state = "accepted"
    elif "unknown" in states:
        state = "unverifiable"
    else:
        state = "current"
    return state, rows


LABEL = {"current": "current", "stale": "STALE", "accepted": "stale, accepted",
         "unverifiable": "cannot check every input"}


def cmd_status(a):
    recs = all_records(a.names)
    if not recs:
        print("results: no records")
        return
    for rec in recs:
        state, rows = check(rec)
        n = {s: sum(1 for r in rows if r[1] == s) for s in ("same", "changed", "accepted", "unknown")}
        print(f"{rec['name']:<28} {rec.get('date', '?'):<10} {LABEL[state]:<26} "
              f"inputs {len(rec.get('input', []))} (same {n['same']}, changed {n['changed']}, "
              f"accepted {n['accepted']}, unchecked {n['unknown']}) cpu {rec.get('run', {}).get('cpu', UNKNOWN)}")
        print(f"    {rec.get('title', '')}")


def cmd_stale(a):
    recs = all_records(a.names)
    if a.fetch:
        repos = {inp.get("repo", "rbb") for rec in recs for inp in rec.get("input", []) if inp.get("track")}
        for r in sorted(repos):
            d = repo_dir(r)
            if d:
                git(d, "fetch", "-q", "origin")
    report, any_stale = [], False
    for rec in recs:
        state, rows = check(rec)
        any_stale |= state == "stale"
        item = {"name": rec["name"], "state": state, "date": rec.get("date"),
                "accepted": rec.get("accepted", {}).get("reason") if state == "accepted" else None,
                "cpu": rec.get("run", {}).get("cpu", UNKNOWN), "consumers": rec.get("consumers", []),
                "changed": [{"input": describe(i), "recorded": o, "now": n} for i, s, o, n, _ in rows if s == "changed"],
                "unchecked": [{"input": describe(i), "why": w} for i, s, o, n, w in rows if s == "unknown"]}
        report.append(item)
    if a.json:
        print(json.dumps(report, indent=1))
    else:
        shown = [r for r in report if r["state"] != "current"] if not a.all else report
        for r in shown:
            print(f"{r['name']}: {LABEL[r['state']]} (recorded {r['date']}; re-run cost {r['cpu']})")
            if r["accepted"]:
                print(f"    accepted: {r['accepted']}")
            limit = None if a.verbose else 8
            for c in r["changed"][:limit]:
                print(f"    changed  {c['input']}: {short(c['recorded'])} -> {short(c['now'])}")
            if limit and len(r["changed"]) > limit:
                print(f"    ... and {len(r['changed']) - limit} more changed inputs (-v lists them)")
            for c in r["unchecked"]:
                print(f"    unchecked {c['input']}: {c['why']}")
            if r["state"] == "stale" and r["consumers"]:
                print(f"    consumers: {'; '.join(r['consumers'])}")
        fresh = sum(1 for r in report if r["state"] == "current")
        print(f"results: {len(report)} records, {fresh} current, "
              f"{sum(1 for r in report if r['state'] == 'stale')} stale, "
              f"{sum(1 for r in report if r['state'] == 'accepted')} stale and accepted, "
              f"{sum(1 for r in report if r['state'] == 'unverifiable')} not fully checkable")
    if a.exit_code and any_stale:
        sys.exit(1)


def cmd_accept(a):
    rec = load(a.name)
    state, rows = check(rec)
    changed = [(i, n) for i, s, o, n, _ in rows if s == "changed"]
    if not changed:
        sys.exit(f"results: {a.name} is {LABEL[state]}; nothing to accept")
    ups = [i["label"] for i, _ in changed if i["kind"] == "upstream"]
    for inp, now in changed:
        if inp["kind"] != "upstream":
            inp["accepted"] = now
    rec["accepted"] = {"date": datetime.date.today().isoformat(), "reason": a.reason}
    if ups:
        rec["accepted"]["upstream"] = ups
    print(f"results: {os.path.relpath(save(rec))}: {len(changed)} changed inputs accepted")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--dir", help="the records' folder (default probes/results)")
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("record", help="write a record (overwrites one of the same name)")
    r.add_argument("name")
    r.add_argument("--title", required=True)
    r.add_argument("--tool", required=True, help="the tool that made it (a path or a name)")
    r.add_argument("--command", help="its command line")
    r.add_argument("--tool-version")
    for opt in ("commit", "tree", "file", "link", "value", "files-from", "output", "steers", "consumer", "note",
                "upstream"):
        r.add_argument(f"--{opt}", action="append")
    for opt in ("seeds", "sample", "cpu", "wall", "date", "summary"):
        r.add_argument(f"--{opt}")
    r.set_defaults(func=cmd_record)
    s = sub.add_parser("status", help="list the records and their state")
    s.add_argument("names", nargs="*")
    s.set_defaults(func=cmd_status)
    st = sub.add_parser("stale", help="the records whose inputs changed, and which inputs")
    st.add_argument("names", nargs="*")
    st.add_argument("--fetch", action="store_true", help="git fetch origin in every tracked repo first")
    st.add_argument("--json", action="store_true")
    st.add_argument("--all", action="store_true", help="list current records too")
    st.add_argument("-v", "--verbose", action="store_true", help="every changed input, not the first 8")
    st.add_argument("--exit-code", action="store_true", help="exit 1 when any record is stale")
    st.set_defaults(func=cmd_stale)
    ac = sub.add_parser("accept", help="keep a stale record as 'stale, accepted'")
    ac.add_argument("name")
    ac.add_argument("--reason", required=True)
    ac.set_defaults(func=cmd_accept)
    a = ap.parse_args()
    if a.dir:
        global RESULTS
        RESULTS = os.path.abspath(a.dir)
    a.func(a)


if __name__ == "__main__":
    main()
