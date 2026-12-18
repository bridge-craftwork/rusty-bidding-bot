#!/usr/bin/env python3
"""Replay a board saved from the web site ("Save board (JSON)", rusty-board/1).

    probes/tools/board_json.py FILE.json           # print the summary and the command
    probes/tools/board_json.py FILE.json --run     # run it (cpu-gate'd by the caller if heavy)
    probes/tools/board_json.py FILE.json --json    # pass --json through to explain-auction
    probes/tools/board_json.py FILE.json --rbb target/release/rbb

The command is `rbb explain-auction -a ... -d ... -v ... -s ... -c NS
[--ew-card EW] [--set ...] [--deal PBN]`. A stock card goes by name. An
uploaded card (kept in the file as its .bbsa text or card JSON) is written to
a temporary directory first and named by path; with --run the files are
removed afterwards, without it they stay and are listed. A card the file
holds only by name (an upload the saver no longer had) falls back to its
card_json, the engine's export of it. Standard library only.
"""
import argparse
import json
import os
import shlex
import subprocess
import sys
import tempfile

FORMAT = "rusty-board/1"


def card_arg(side, card, tmp):
    """The `-c` / `--ew-card` value for a saved card: its stock name, or a temp file's path."""
    if card.get("kind") == "stock":
        return card["name"]
    up = card.get("upload")
    name = "".join(ch if ch.isalnum() or ch in "._-" else "_" for ch in card["name"]) or side
    if isinstance(up, dict) and isinstance(up.get("bbsa"), str):
        path, body = os.path.join(tmp, f"{side}-{name}.bbsa"), up["bbsa"]
    else:
        j = up.get("json") if isinstance(up, dict) and up.get("json") is not None else card.get("card_json")
        if j is None:
            sys.exit(f"board_json: the {side} card {card['name']!r} has neither upload nor card_json")
        path, body = os.path.join(tmp, f"{side}-{name}.json"), json.dumps(json.loads(j) if isinstance(j, str) else j)
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write(body)
    return path


def command(board, rbb, tmp, as_json=False):
    if board.get("format") != FORMAT:
        sys.exit(f"board_json: format is {board.get('format')!r}, expected {FORMAT!r}")
    b, a = board["board"], board["auction"]
    cmd = [rbb, "explain-auction", "-a", a["text"], "-d", b["dealer"], "-v", b["vul"], "-s", b["scoring"]]
    ns, ew = board["cards"]["ns"], board["cards"]["ew"]
    cmd += ["-c", card_arg("ns", ns, tmp)]
    if ew != ns:
        cmd += ["--ew-card", card_arg("ew", ew, tmp)]
    for s in board.get("set") or []:
        cmd += ["--set", s]
    if b.get("deal"):
        cmd += ["--deal", b["deal"]]
    if as_json:
        cmd.append("--json")
    return cmd


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("file")
    ap.add_argument("--run", action="store_true", help="run the command")
    ap.add_argument("--json", action="store_true", help="add --json to explain-auction")
    ap.add_argument("--rbb", default=os.environ.get("RBB", "rbb"), help="the rbb binary (default: $RBB or rbb)")
    args = ap.parse_args()
    with open(args.file, encoding="utf-8") as f:
        board = json.load(f)
    r, b, a = board.get("rbb", {}), board.get("board", {}), board.get("auction", {})
    print(f"# {board.get('format')} saved {board.get('saved_at')} from {board.get('page_url')}", file=sys.stderr)
    print(f"# rbb {r.get('version')}, rules {r.get('rules_number')} ({r.get('rules_id')}), pack {r.get('pack_source_commit')}", file=sys.stderr)
    print(f"# scenario {b.get('scenario')} board {b.get('board')}; contract {a.get('contract')} by {a.get('declarer')}", file=sys.stderr)
    tmp = tempfile.mkdtemp(prefix="rusty-board-")
    cmd = command(board, args.rbb, tmp, args.json)
    print(" ".join(shlex.quote(c) for c in cmd))
    if not args.run:
        if os.listdir(tmp):
            print(f"# uploaded cards written to {tmp}", file=sys.stderr)
        else:
            os.rmdir(tmp)
        return 0
    try:
        return subprocess.call(cmd)
    finally:
        for n in os.listdir(tmp):
            os.remove(os.path.join(tmp, n))
        os.rmdir(tmp)


if __name__ == "__main__":
    sys.exit(main())
