#!/usr/bin/env python3
"""Bid every deal of a PBN file with WBridge5 at all four seats, written in
bba-cli's layout so `rbb compare --pbs DIR` reads it as a reference corpus.

    probes/tools/wbridge5_bid.py -i in.pbn -o DIR/bba/NAME.pbn \
        [--cc1 WBridge5-21GF] [--cc2 WBridge5-21GF] [--limit N] [--tables N]

WBridge5 (wbridge5.com, free, Windows) runs in the Windows VM, reached over
SSH (WINDOWS_USER, WINDOWS_HOST, as Practice-Bidding-Scenarios'
build-scripts-mac use). Four copies of Wbridge5.exe connect to this script,
a Blue Chip Bridge Table Manager written from the protocol's public
description, through an SSH reverse tunnel (the VM reaches the Mac's
127.0.0.1:PORT). The auction is played; the card play is not: once the
auction ends every seat is sent "Start of board" for the next deal.
A table bids one call at a time, so `--tables N` runs N tables at once
(about one VM core each). Run one wbridge5_bid.py at a time: at the end it
closes every Wbridge5.exe in the VM.

The input's own tags (deal, dealer, vulnerability, the double-dummy table
and par) are carried over; the auction, contract and declarer are
WBridge5's. `% CC1` / `% CC2` name the cards Rusty plays in `rbb compare`
(looked up in DIR/bbsa/), as bba-cli's header does. WBridge5 itself plays
its own system as set in its WBRIDGE5.INI (default: none, its defaults).

Install, once: download http://www.wbridge5.com/Wbridge5_setup.exe in the
VM and run it with /VERYSILENT /DIR=C:\\Wbridge5.
"""

import argparse
import os
import re
import socket
import subprocess
import sys
import threading
import time

SEATS = ["North", "East", "South", "West"]
VUL_TM = {"None": "Neither", "Love": "Neither", "-": "Neither", "NS": "N/S", "EW": "E/W",
          "All": "Both", "Both": "Both"}
T0 = time.time()
VERBS = {"passes": "Pass", "doubles": "X", "redoubles": "XX"}


def parse_games(text):
    """PBN games as lists of raw lines, each game starting at its first tag
    after a blank line; the file's leading % lines kept apart."""
    head, games, cur = [], [], []
    for line in text.splitlines():
        if not games and not cur and line.startswith("%"):
            head.append(line)
            continue
        if line.strip() == "":
            if cur:
                games.append(cur)
                cur = []
            continue
        cur.append(line)
    if cur:
        games.append(cur)
    return head, [g for g in games if any(l.startswith("[Deal ") for l in g)]


def tag(game, name):
    for l in game:
        m = re.match(r'\[(\w+)\s+"(.*)"\]', l)
        if m and m.group(1) == name:
            return m.group(2)
    return None


def hands_of(deal):
    """'N:a.b.c.d ...' -> {seat: [S, H, D, C]} with the PBN's first seat."""
    first, rest = deal.split(":", 1)
    start = "NESW".index(first.strip().upper())
    out = {}
    for i, h in enumerate(rest.split()):
        out[SEATS[(start + i) % 4]] = h.split(".")
    return out


def tm_cards(suits):
    return " ".join(f"{s} {' '.join(c for c in x) or '-'}." for s, x in zip("SHDC", suits))


def tm_call(seat, call):
    if call == "Pass":
        return f"{seat} passes"
    if call == "X":
        return f"{seat} doubles"
    if call == "XX":
        return f"{seat} redoubles"
    return f"{seat} bids {call}"


def parse_call(line):
    """'NORTH bids 1NT Alert. ...' -> '1NT'; passes/doubles/redoubles."""
    words = line.split()
    verb = words[1].lower()
    if verb == "bids":
        c = words[2].rstrip(".").upper()
        return c[0] + "NT" if c[1:] in ("N", "NT") else c
    return VERBS[verb]


class Seat:
    def __init__(self, conn, name, verbose, timeout=60):
        conn.settimeout(timeout)
        self.f = conn.makefile("rw", newline="\r\n")
        self.conn = conn
        self.name = name
        self.verbose = verbose

    def recv(self):
        line = self.f.readline()
        if not line:
            raise ConnectionError(f"{self.name}: WBridge5 hung up")
        line = line.strip()
        if self.verbose:
            print(f"{time.time() - T0:7.2f} {self.name[0]}< {line}", file=sys.stderr)
        return line

    def send(self, line):
        if self.verbose:
            print(f"{time.time() - T0:7.2f} {self.name[0]}> {line}", file=sys.stderr)
        self.f.write(line + "\n")
        self.f.flush()

    def until(self, pred):
        while True:
            line = self.recv()
            if pred(line):
                return line


def auction_over(calls):
    return (len(calls) >= 4 and all(c == "Pass" for c in calls[-3:])
            and (any(c != "Pass" for c in calls) or len(calls) == 4))


def contract_of(calls, dealer):
    last, dbl, who = None, 0, None
    for i, c in enumerate(calls):
        seat = (dealer + i) % 4
        if c == "X":
            dbl = 1
        elif c == "XX":
            dbl = 2
        elif c != "Pass":
            last, dbl, who = c, 0, seat
    if last is None:
        return "Pass", None
    strain = last[1:]
    side = who % 2
    decl = next((dealer + i) % 4 for i, c in enumerate(calls)
                if c not in ("Pass", "X", "XX") and (dealer + i) % 2 == side and c[1:] == strain)
    pbn = last.replace("NT", "N") + ["", "X", "XX"][dbl]
    return pbn, "NESW"[decl]


def play_board(seats, game, board_no):
    deal = tag(game, "Deal")
    dealer = "NESW".index((tag(game, "Dealer") or "N")[0].upper())
    vul = VUL_TM.get(tag(game, "Vulnerable") or "None", "Neither")
    hands = hands_of(deal)
    for s in seats:
        s.send("Start of board")
    for s in seats:
        s.until(lambda l: "ready for deal" in l)
    for s in seats:
        s.send(f"Board number {board_no}. Dealer {SEATS[dealer]}. {vul} vulnerable.")
    for s in seats:
        s.until(lambda l: "ready for cards" in l)
    for i, s in enumerate(seats):
        s.send(f"{SEATS[i]}'s cards : {tm_cards(hands[SEATS[i]])}")
    calls = []
    while not auction_over(calls):
        turn = (dealer + len(calls)) % 4
        who = SEATS[turn]
        line = seats[turn].until(lambda l: l.upper().startswith(who.upper() + " ")
                                 and l.split()[1].lower() in ("bids", "passes", "doubles", "redoubles"))
        call = parse_call(line)
        calls.append(call)
        for i, s in enumerate(seats):
            if i == turn:
                continue
            s.until(lambda l: re.search(rf"ready for\s+{who}'s bid", l, re.I))
            s.send(tm_call(who, call))
    return calls, dealer


def render(game, calls, dealer, event):
    keep = ("Board", "Dealer", "Vulnerable", "Deal", "RpddIndex", "Scoring", "DoubleDummyTricks",
            "OptimumScore", "ParContract")
    contract, decl = contract_of(calls, dealer)
    out = [f'[Event "{event}"]', '[Site "-"]']
    for name in keep:
        v = tag(game, name)
        if v is not None:
            out.append(f'[{name} "{v}"]')
        if name == "Deal":
            out += [f'[{s} "WBridge5"]' for s in ("West", "North", "East", "South")]
    out.append(f'[Declarer "{decl or ""}"]')
    out.append(f'[Contract "{contract}"]')
    out.append(f'[Auction "{"NESW"[dealer]}"]')
    for i in range(0, len(calls), 4):
        out.append("  ".join(f"{c.replace('NT', 'N'):<4}" for c in calls[i:i + 4]).rstrip())
    # The double-dummy table, if the input has one, after the auction as bba-cli writes it.
    in_table = False
    for l in game:
        if l.startswith("[OptimumResultTable"):
            in_table = True
            out.append(l)
            continue
        if in_table:
            if l.startswith("["):
                in_table = False
            else:
                out.append(l)
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0],
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("-i", "--input", required=True)
    ap.add_argument("-o", "--output", required=True)
    ap.add_argument("--cc1", default="WBridge5-21GF", help="card Rusty plays NS in compare")
    ap.add_argument("--cc2", default="WBridge5-21GF", help="card Rusty plays EW in compare")
    ap.add_argument("--event", help="[Event] (default: the output's file name)")
    ap.add_argument("--limit", type=int)
    ap.add_argument("--port", type=int, default=20500, help="first port; table t uses PORT+t")
    ap.add_argument("--tables", type=int, default=1,
                    help="tables of four WBridge5s at once (the VM runs one call at a time per table)")
    ap.add_argument("--host", default=os.environ.get("WINDOWS_HOST"))
    ap.add_argument("--user", default=os.environ.get("WINDOWS_USER"))
    ap.add_argument("--exe-dir", default=r"C:\Wbridge5")
    ap.add_argument("--resume", action="store_true", help="keep the boards the output already has")
    ap.add_argument("--timeout", type=float, default=60, help="seconds to wait for a seat before restarting")
    ap.add_argument("-v", "--verbose", action="store_true")
    a = ap.parse_args()
    if not a.host or not a.user:
        sys.exit("wbridge5_bid: set WINDOWS_HOST and WINDOWS_USER (or --host/--user)")
    # WBridge5 is an optional check, run by hand, never beside Colima (Rick,
    # 2026-12-05): the Windows VM and Colima's VM must not run together.
    try:
        colima_up = subprocess.run(["colima", "status"], capture_output=True).returncode == 0
    except FileNotFoundError:
        colima_up = False
    if colima_up:
        sys.exit("wbridge5_bid: Colima is running; stop it first (`colima stop`, or "
                 "`scripts/brill-local.sh stop`). WBridge5 never runs beside Colima.")
    reach = subprocess.run(["ssh", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR",
                            "-o", "ConnectTimeout=8", f"{a.user}@{a.host}", "echo ok"],
                           capture_output=True, text=True)
    if reach.returncode != 0 or "ok" not in reach.stdout:
        sys.exit(f"wbridge5_bid: can't reach {a.user}@{a.host} over SSH. Start the Windows "
                 "VM (Parallels) and try again; it normally stays off.")
    with open(a.input, encoding="utf-8", errors="replace") as f:
        head, games = parse_games(f.read())
    if a.limit:
        games = games[:a.limit]
    event = a.event or os.path.splitext(os.path.basename(a.output))[0]
    target = f"{a.user}@{a.host}"
    ssh = ["ssh", "-o", "BatchMode=yes", "-o", "LogLevel=ERROR"]
    head_lines = ["% PBN 2.1", "% Generated by wbridge5_bid.py (WBridge5 at all four seats)"]
    # The input's own header (credits, how it was made), kept.
    head_lines += [f"% input: {l.lstrip('% ')}" for l in head if not l.startswith("% PBN")]
    head_lines += [f"% CC1 - {a.cc1}.bbsa", f"% CC2 - {a.cc2}.bbsa", f'%HRTitleEvent "{event}"']

    done = {}  # game index -> rendered lines
    lock = threading.Lock()
    errors = []
    start = time.time()

    def write():
        lines = list(head_lines)
        for i in sorted(done):
            lines.append("")
            lines += done[i]
        with open(a.output, "w") as f:
            f.write("\n".join(lines) + "\n")

    def kill(port):
        """The Wbridge5s of one table (by the port on their command line)."""
        ps = (f"Get-CimInstance Win32_Process -Filter \\\"Name='Wbridge5.exe'\\\" | "
              f"Where-Object {{ $_.CommandLine -like '*Autoconnect {port}*' }} | "
              f"ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force }}")
        subprocess.run(ssh + [target, f'powershell -NoProfile -c "{ps}"'], capture_output=True)

    def table(t, mine):
        """One table of four WBridge5s on its own port, bidding games `mine`
        (indices into games). A board that hangs or breaks the connection
        restarts the table and is tried again once, then skipped."""
        port = a.port + t
        srv = socket.create_server(("127.0.0.1", port))
        srv.settimeout(90)
        state = {"seats": [], "procs": []}

        def stop():
            for s in state["seats"]:
                try:
                    s.conn.close()
                except OSError:
                    pass
            kill(port)
            for p in state["procs"]:
                p.terminate()
            state["seats"], state["procs"] = [], []

        def connect():
            state["procs"] = [subprocess.Popen(
                ssh + ["-o", "ExitOnForwardFailure=yes", "-R", f"{port}:127.0.0.1:{port}",
                       target, "ping -n 2000000 127.0.0.1 >nul"],
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)]
            time.sleep(3)
            for _ in SEATS:
                state["procs"].append(subprocess.Popen(
                    ssh + [target, f"cd /d {a.exe_dir} && Wbridge5.exe Autoconnect {port}"],
                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
                time.sleep(1)
            for i in range(4):
                conn, _ = srv.accept()
                s = Seat(conn, f"{SEATS[i]}{t}" if a.tables > 1 else SEATS[i], a.verbose, a.timeout)
                s.recv()  # Connecting "WBridge5" as ANYPL using protocol version 18
                s.send(f'{SEATS[i]} ("WBridge5") seated')
                state["seats"].append(s)
            for s in state["seats"]:
                s.until(lambda l: "ready for teams" in l)
                s.send('Teams : N/S : "WBridge5" E/W : "WBridge5"')
            for s in state["seats"]:
                s.until(lambda l: "ready to start" in l)

        try:
            for gi in mine:
                game = games[gi]
                board = int(tag(game, "Board") or gi + 1)
                for attempt in (1, 2):
                    try:
                        if not state["seats"]:
                            connect()
                        calls, dealer = play_board(state["seats"], game, board)
                        break
                    except (OSError, ConnectionError, ValueError, KeyError, IndexError) as e:
                        print(f"table {t}: board {board}, attempt {attempt}: {type(e).__name__} {e}; "
                              "restarting the table", file=sys.stderr)
                        stop()
                else:
                    errors.append(f"board {board} skipped (failed twice)")
                    continue
                with lock:
                    done[gi] = render(game, calls, dealer, event)
                    n = len(done)
                    if n % 25 == 0 or n == len(games):
                        print(f"{n}/{len(games)} boards, {(time.time() - start) / max(1, n - resumed):.1f} s a board"
                              f" ({a.tables} table{'s' if a.tables > 1 else ''})", file=sys.stderr)
                        write()
        except Exception as e:  # noqa: BLE001 - reported, the other tables go on
            errors.append(f"table {t}: {type(e).__name__} {e}")
        finally:
            stop()
            srv.close()

    # --resume: boards already in the output are kept and not bid again.
    resumed = 0
    if a.resume and os.path.exists(a.output):
        with open(a.output, encoding="utf-8") as f:
            _, old = parse_games(f.read())
        by_deal = {tag(g, "Deal"): g for g in old}
        for gi, g in enumerate(games):
            if tag(g, "Deal") in by_deal:
                done[gi] = by_deal[tag(g, "Deal")]
        resumed = len(done)
        print(f"resuming: {resumed} boards already bid", file=sys.stderr)
    todo = [gi for gi in range(len(games)) if gi not in done]

    threads = [threading.Thread(target=table, args=(t, todo[t::a.tables]))
               for t in range(a.tables)]
    try:
        for th in threads:
            th.start()
            time.sleep(2)
        for th in threads:
            th.join()
    finally:
        with lock:
            write()
        # Every Wbridge5 in the VM: run one wbridge5_bid.py at a time.
        subprocess.run(ssh + [target, "taskkill /im Wbridge5.exe /f"], capture_output=True)
    for e in errors:
        print(f"wbridge5_bid: {e}", file=sys.stderr)
    print(f"{len(done)}/{len(games)} boards bid", file=sys.stderr)
    print(f"wrote {a.output}", file=sys.stderr)


if __name__ == "__main__":
    main()
