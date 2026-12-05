#!/usr/bin/env python3
"""Complexity report of a rule pack (docs/TOOLS.md section 5).

Counts, per module (`.bid` file) and in total:

- rules: call lines with a quoted explanation (`2N  "Asks ..."`,
  `cheapest(x)  "..."`, `P  "..."`);
- clauses: the top-level comma-separated parts of every `shows`, `when`
  and `denies` (on a rule's own line or a continuation line; a context's
  `after ... when ...` is not counted: it selects rules, it is not one);
- alts: `|` alternatives in those same conditions;
- priorities: `priority` lines;
- thresholds: strength terms (`hcp`, `points`, `tp(..)`, `suit_points`,
  with or without a `partner.`/`we.`/`they.`/`lho.`/`rho.`/`me.` prefix
  and a `.min`/`.max` suffix) compared to a number (`literal`) or to a
  name, a param or an expression (`named`), counted anywhere in a rule
  file outside comments and strings;
- styles: `style is` branches (`style is not` too), anywhere.

Scope: the pack's `rules/` by default, as the TOOLS.md baselines were
counted; `--scope all` adds `conventions/` (about 1,400 more rules).

`--hand` reproduces the method behind the TOOLS.md 5 baselines, which
looked only at lines that start with `shows` or `when`: clauses are the
commas on those lines plus one (comments included, commas inside
parentheses split too), `|` and thresholds only on those lines, and
rules are distinct (call, explanation) pairs per module. It misses the
conditions written on a rule's own line (`3x "..." shows x>=4, hcp<=14`),
about a third of them. Validation (rules/, --hand):

    d4c1a02:       2,420 rules, 6,347 clauses, 1,515 |, 1,320 priority     (hand 2,417 / 6,347 / 1,515 / 1,320)
    bottom-review: 2,855 rules, 8,228 clauses, 1,978 |, 1,665 priority,
                   1,036 literal, 112 named, 242 style                     (hand 2,840 / 8,228 / 1,978 / 1,665, ~1,040, ~110, 227)

and by default (every rule line, as `rbb bid skills` counts them;
conditions on rule lines too, comments out, top-level commas):

    d4c1a02:       3,118 rules, 9,067 clauses, 1,863 |, 1,320 priority, 2,026 literal, 142 named, 200 style
    bottom-review: 3,760 rules, 11,549 clauses, 2,453 |, 1,665 priority, 2,400 literal, 170 named, 242 style

The pack is read from git, so any commit works without a checkout:

    pack_complexity.py                       # ../bridge-common-conventions at origin/bottom-review
    pack_complexity.py --ref d4c1a02
    pack_complexity.py --dir ../bridge-common-conventions/rules   # a working tree
    pack_complexity.py --diff d4c1a02 origin/bottom-review [--all]
    pack_complexity.py --json

`--diff BASE HEAD` prints the modules that changed and the total, and a
last line short enough to sit beside a verdict:

    complexity: rules +642, clauses +2482, | +590, priority +345, lit thr +374, named thr +28, style +42
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]


def main_checkout() -> Path:
    """The main checkout, also from a worktree under .claude/worktrees/."""
    try:
        common = subprocess.run(
            ["git", "-C", str(REPO), "rev-parse", "--path-format=absolute", "--git-common-dir"],
            check=True, capture_output=True, text=True,
        ).stdout.strip()
        return Path(common).parent
    except (subprocess.CalledProcessError, FileNotFoundError):
        return REPO


DEFAULT_PACK = main_checkout().parent / "bridge-common-conventions"
DEFAULT_REF = "origin/bottom-review"

FIELDS = ["rules", "clauses", "alts", "priorities", "thr_literal", "thr_named", "styles"]
SHORT = {
    "rules": "rules",
    "clauses": "clauses",
    "alts": "|",
    "priorities": "priority",
    "thr_literal": "lit thr",
    "thr_named": "named thr",
    "styles": "style",
}

# Words that may start an indented line and are not calls.
KEYWORDS = {
    "module", "kind", "needs", "skill", "param", "card", "define", "after",
    "when", "shows", "sets", "denies", "prefer", "priority", "replaces",
    "artificial", "as", "alert", "announce", "systems", "force", "pattern",
}
CALL_RE = re.compile(
    r"""^(?:P|X|XX|[1-7](?:[A-Za-z]|\{\w+\})|(?:cheapest|jump|step)\([^)]*\)|raise|new_suit)$"""
)
RULE_RE = re.compile(r'^\s+(\S+)\s+"')
CLAUSE_KW = re.compile(r"(?<![\w.])(shows|when|denies)\s+")
STOP_KW = re.compile(
    r"(?<![\w.])(shows|when|denies|sets|prefer|priority|replaces|artificial|alert|announce|as)(?![\w.(])"
)
STRENGTH = (
    r"(?<![\w.])(?:(?:partner|we|they|lho|rho|me|opener|responder)\.)?"
    r"(?:hcp|points|tp\([^()]*\)|suit_points(?:\([^()]*\))?)"
    r"(?:\.(?:min|max))?"
)
THR_RE = re.compile(STRENGTH + r"\s*(>=|<=|!=|==|=|<|>)\s*([^\s,|)]+)")
NUM_RE = re.compile(r"^-?\d+(?:\.\.\d+)?$")
STYLE_RE = re.compile(r"(?<![\w.])style\s+is\b")


def strip_line(line: str) -> str:
    """The line without its comment and with strings blanked."""
    out, in_str = [], False
    for ch in line:
        if ch == '"':
            in_str = not in_str
            out.append('"')
            continue
        if in_str:
            continue
        if ch == "#":
            break
        out.append(ch)
    return "".join(out)


def split_top(cond: str, sep: str) -> list[str]:
    parts, depth, cur = [], 0, []
    for ch in cond:
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        if ch == sep and depth == 0:
            parts.append("".join(cur))
            cur = []
        else:
            cur.append(ch)
    parts.append("".join(cur))
    return [p for p in (s.strip() for s in parts) if p]


def conditions(code: str) -> list[str]:
    """The shows/when/denies conditions written on one (stripped) line."""
    out = []
    for m in CLAUSE_KW.finditer(code):
        rest = code[m.end():]
        stop = STOP_KW.search(rest)
        out.append(rest[: stop.start()] if stop else rest)
    return out


def count_file(text: str, hand: bool = False) -> dict:
    """Counts for one module. `hand` reproduces the method behind the
    TOOLS.md baselines (module docstring); the default counts every rule
    and every condition."""
    c = dict.fromkeys(FIELDS, 0)
    seen = set()
    for raw in text.splitlines():
        m = RULE_RE.match(raw)
        is_rule = bool(m) and m.group(1) not in KEYWORDS and bool(CALL_RE.match(m.group(1)))
        code = strip_line(raw)
        stripped = code.strip()
        if is_rule:
            if hand:
                key = (m.group(1), raw.split('"')[1])
                if key not in seen:
                    seen.add(key)
                    c["rules"] += 1
            else:
                c["rules"] += 1
        if not stripped:
            continue
        first = stripped.split()[0]
        if first == "priority":
            c["priorities"] += 1
        c["styles"] += len(STYLE_RE.findall(code))
        if hand:
            if first not in ("shows", "when"):
                continue
            c["clauses"] += raw.count(",") + 1
            c["alts"] += code.count("|")
        elif is_rule or first in ("shows", "when", "denies"):
            for cond in conditions(code):
                c["clauses"] += len(split_top(cond, ","))
                c["alts"] += cond.count("|")
        for t in THR_RE.finditer(code):
            if NUM_RE.match(t.group(2)):
                c["thr_literal"] += 1
            else:
                c["thr_named"] += 1
    return c


def git(pack: Path, *args: str, input: bytes | None = None) -> bytes:
    return subprocess.run(
        ["git", "-C", str(pack), *args], check=True, capture_output=True, input=input
    ).stdout


def read_ref(pack: Path, ref: str) -> dict[str, str]:
    names = [
        n for n in git(pack, "ls-tree", "-r", "--name-only", ref).decode().splitlines()
        if n.endswith(".bid")
    ]
    batch = "".join(f"{ref}:{n}\n" for n in names).encode()
    out = git(pack, "cat-file", "--batch", input=batch)
    files, pos = {}, 0
    for n in names:
        nl = out.index(b"\n", pos)
        size = int(out[pos:nl].split()[2])
        files[n] = out[nl + 1 : nl + 1 + size].decode()
        pos = nl + 1 + size + 1
    return files


def read_dir(d: Path) -> dict[str, str]:
    """The .bid files under a pack checkout (paths as in git), or under a
    rules directory given directly (then all of them count as `rules/`)."""
    prefix = "" if (d / "rules").is_dir() else "rules/"
    return {prefix + str(p.relative_to(d)): p.read_text() for p in sorted(d.rglob("*.bid"))}


def module_name(path: str) -> str:
    p = path[len("rules/"):] if path.startswith("rules/") else path
    return p[: -len(".bid")]


def report(files: dict[str, str], scope: str = "rules", hand: bool = False) -> dict:
    mods = {
        module_name(p): count_file(t, hand)
        for p, t in sorted(files.items())
        if scope == "all" or p.startswith("rules/")
    }
    total = dict.fromkeys(FIELDS, 0)
    for c in mods.values():
        for k in FIELDS:
            total[k] += c[k]
    return {"modules": mods, "total": total}


def load(args, ref: str | None) -> dict:
    meta = {"scope": args.scope, "method": "hand" if args.hand else "full"}
    if args.dir:
        r = report(read_dir(Path(args.dir)), args.scope, args.hand)
        r.update(ref=args.dir, commit="working tree", **meta)
        return r
    pack = Path(args.pack)
    rev = git(pack, "rev-parse", "--short", ref).decode().strip()
    r = report(read_ref(pack, ref), args.scope, args.hand)
    r.update(ref=ref, commit=rev, **meta)
    return r


def fmt_row(name: str, c: dict, width: int) -> str:
    return f"{name:<{width}} " + " ".join(f"{c[k]:>9}" for k in FIELDS)


def header(width: int) -> str:
    return f"{'module':<{width}} " + " ".join(f"{SHORT[k]:>9}" for k in FIELDS)


def verdict_line(d: dict) -> str:
    return "complexity: " + ", ".join(f"{SHORT[k]} {d[k]:+d}" for k in FIELDS)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--pack", default=str(DEFAULT_PACK), help="pack git checkout")
    ap.add_argument("--ref", default=DEFAULT_REF, help="commit or branch to count")
    ap.add_argument("--dir", help="count the .bid files under a directory instead of a git ref")
    ap.add_argument("--diff", nargs=2, metavar=("BASE", "HEAD"), help="change from BASE to HEAD")
    ap.add_argument("--all", action="store_true", help="--diff: list unchanged modules too")
    ap.add_argument("--scope", choices=["rules", "all"], default="rules",
                    help="rules: the pack's rules/ (the baselines' scope); all: conventions/ too")
    ap.add_argument("--hand", action="store_true",
                    help="the TOOLS.md 5 baselines' method (see the docstring), for comparison")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args()

    if args.diff:
        base, head = (load(argparse.Namespace(**{**vars(args), "dir": None}), r) for r in args.diff)
        names = sorted(set(base["modules"]) | set(head["modules"]))
        zero = dict.fromkeys(FIELDS, 0)
        rows = {}
        for n in names:
            b, h = base["modules"].get(n, zero), head["modules"].get(n, zero)
            d = {k: h[k] - b[k] for k in FIELDS}
            if args.all or any(d.values()):
                rows[n] = {"base": b, "head": h, "diff": d}
        tdiff = {k: head["total"][k] - base["total"][k] for k in FIELDS}
        if args.json:
            json.dump({"base": {"ref": base["ref"], "commit": base["commit"], "total": base["total"]},
                       "head": {"ref": head["ref"], "commit": head["commit"], "total": head["total"]},
                       "diff": tdiff, "modules": rows, "verdict": verdict_line(tdiff)},
                      sys.stdout, indent=1)
            print()
            return 0
        w = max([len(n) for n in rows] + [len("total")]) + 1
        print(f"{base['ref']} ({base['commit']}) -> {head['ref']} ({head['commit']})")
        print(header(w))
        for n, r in rows.items():
            print(f"{n:<{w}} " + " ".join(f"{r['diff'][k]:>+9d}" for k in FIELDS))
        print(fmt_row("base", base["total"], w))
        print(fmt_row("head", head["total"], w))
        print(f"{'total':<{w}} " + " ".join(f"{tdiff[k]:>+9d}" for k in FIELDS))
        print(verdict_line(tdiff))
        return 0

    r = load(args, args.ref)
    if args.json:
        json.dump(r, sys.stdout, indent=1)
        print()
        return 0
    w = max(len(n) for n in r["modules"]) + 1
    print(f"{r['ref']} ({r['commit']}), scope {r['scope']}, method {r['method']}")
    print(header(w))
    for n, c in r["modules"].items():
        print(fmt_row(n, c, w))
    print(fmt_row("total", r["total"], w))
    return 0


if __name__ == "__main__":
    sys.exit(main())
