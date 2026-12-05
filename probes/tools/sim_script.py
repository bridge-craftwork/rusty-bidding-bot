#!/usr/bin/env python3
"""Simulation for one decision, offline: the dealer3 script generator
(ROADMAP 5.6 Phase B step 1, docs/TOOLS.md section 4). No engine change.

Given a position (our hand, the auction, dealer, vulnerability, card, our
seat) and the candidate final contracts, it

1. asks `rbb explain-auction --json` what every seat has shown after the
   auction (and again with `--meanings`, when given, to see which
   opponents' explanations changed our reading);
2. writes a dealer3 script: `predeal` our hand; one condition per other
   seat from what it has shown (`--conditions`, below: its `shown`
   constraints translated, after its HCP and suit-length ranges, balanced when
   known), ANDed with any `--fragment-cond` for that seat; an `average`
   per candidate of its score undoubled, doubled (`x4Sx`) and doubled
   only when it fails; the IMP difference of each candidate against the
   first, and its square (for the standard error);
3. runs it with dealer3 (`../dealer3/target/release/dealer -q
   --stats-json`: `rbb deal run` only writes PBN, so it cannot report
   `average`), and prints JSON: per candidate the mean scores, the IMP
   difference against the first with its standard error, the deals
   generated and accepted, the acceptance rate, and ms.

Scores are to our side (a contract the opponents declare counts negative).
`--p P` adds the doubling chance: a failing contract scores
`P * doubled + (1 - P) * undoubled` (TOOLS 2.2).

Example (the help-suit game try, TOOLS 4):

    probes/tools/sim_script.py --hand AKJ32.5.AQ4.K932 --seat N \\
        --auction "1S P 2S P 3H P" --dealer N --card 21GF-GIB \\
        --contracts 4S,3S -n 50

A candidate is `4S`, `4Sx` (doubled), or `4S:N` with its declarer;
without one, the declarer is the first seat of the candidate's side that
named the strain in the auction, else our seat (for an opponents'
contract name the declarer: `4H:E`).

**Conditions** (`--conditions shown|ranges`, default `shown`). The
knowledge view's ranges keep each suit on its own and lose the relations
and exclusions between them: a 1D opener reads 3-8 diamonds with clubs
0-6, which admits longer clubs, a five-card major and a balanced 15-17.
`shown` adds each seat's `shown` list from `explain-auction --json` (the
`shows` of its calls and `!(...)` for each alternative it passed over),
parsed and written as dealer3: suit lengths and their comparisons
(`D>C`), `hcp`, `length_points`, `points`, `suit_points`, `tens`,
`controls`, `losers`, `keycards(x)`, `top5(x)`, `quality(x)` (`top3`),
`tp(x)`, `has(R,x)`, `stop(x)`, `balanced`, `semibalanced`, `shape 5-5-x-x`,
`longest`/`second_longest`/`shortest` against a number, `x in 2|5`, and
`|`, `,`, `!`. A term with no dealer3 equivalent (`wasted_hcp`,
`quick_tricks`, `bare(x)`, `maybe`, `is`, a partner's term) is relaxed by
its polarity, true where required and false where excluded, so the dealt
condition is always implied by the real one and that clause falls back to
the ranges, which stay in as a pre-filter. The JSON's `translation`
records per seat how many clauses were translated, partly translated or
fell back, and which terms. A 1D opener on 21GF-GIB deals 3/4/5/6/7
diamonds 4/34/38/20/4% this way (PBS `oneDiamond` 4/40/32/18/4%; ranges
39% three-card), no longer clubs and no balanced 15-17.

`ranges` is the old behaviour. Where a call's real conditions still
matter, add the PBS dealer fragment that defines it (Rick, 2026-12-05):

    --fragment Predict-Opening-1-Bid-North --fragment-cond N=oneDiamond

A fragment is a file, or a name in ../Practice-Bidding-Scenarios/script/;
its text goes in ahead of the conditions, and the condition is ANDed with
the seat's knowledge (fragments are written for a fixed seat: pick the
file for the seat you condition). Every seat's source is recorded in the
JSON (`sources`): `knowledge`, `meanings` (their announced explanation
changed our reading of that seat), and `fragment:<name>`.

**Cards.** `-c` is the card for every seat; `--ew-card` gives East-West
their own (the Brill robots: `--ew-card Brill`). Each side is read by its
own card. Opponents' `--meanings` (Brill's notes on its calls, say) are
heard by our seat: partner's are never read, and an opponent's text only
narrows a call a rule reads or describes one none does (`meanings::parse`).
"""

from __future__ import annotations

import argparse
import json
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SEATS = "NESW"
SEAT_WORD = {"N": "north", "E": "east", "S": "south", "W": "west"}
SUITS = "SHDC"  # our order; the knowledge view's `len` is C, D, H, S
LEN_INDEX = {"C": 0, "D": 1, "H": 2, "S": 3}
SUIT_WORD = {"S": "spades", "H": "hearts", "D": "diamonds", "C": "clubs"}
STRAIN_WORD = {**SUIT_WORD, "N": "notrumps"}
CALL_STRAIN = re.compile(r"^([1-7])(NT|N|S|H|D|C)$", re.I)
CONTRACT_RE = re.compile(r"^([1-7])(NT|N|S|H|D|C)(x{0,2})(?::([NESW]))?$", re.I)


def main_checkout() -> Path:
    try:
        common = subprocess.run(
            ["git", "-C", str(REPO), "rev-parse", "--path-format=absolute", "--git-common-dir"],
            check=True, capture_output=True, text=True,
        ).stdout.strip()
        return Path(common).parent
    except (subprocess.CalledProcessError, FileNotFoundError):
        return REPO


def find_rbb(arg: str | None) -> str:
    for c in [arg, REPO / "target/release/rbb", main_checkout() / "target/release/rbb"]:
        if c and Path(c).exists():
            return str(c)
    sys.exit("sim_script: no rbb binary; ./dev-build.sh build --release -p rbb-cli")


def find_dealer(arg: str | None) -> str:
    cands = [arg, os.environ.get("DEALER3"), main_checkout().parent / "dealer3/target/release/dealer"]
    for c in cands:
        if c and Path(c).exists():
            return str(c)
    sys.exit("sim_script: no dealer3 binary (../dealer3/target/release/dealer, or --dealer3 / $DEALER3)")


def seat_of(dealer: str, i: int) -> str:
    return SEATS[(SEATS.index(dealer) + i) % 4]


def side(seat: str) -> str:
    return "NS" if seat in "NS" else "EW"


def norm_call(c: str) -> str:
    c = c.strip()
    u = c.upper()
    if u in ("P", "PASS"):
        return "Pass"
    if u in ("X", "DBL"):
        return "X"
    if u in ("XX", "RDBL"):
        return "XX"
    m = CALL_STRAIN.match(c)
    if m:
        return m.group(1) + ("N" if m.group(2).upper() in ("N", "NT") else m.group(2).upper())
    return c


def parse_hand(h: str) -> dict[str, str]:
    parts = h.split(".")
    if len(parts) != 4:
        sys.exit(f"sim_script: hand {h!r} is not S.H.D.C")
    out = {}
    for s, p in zip(SUITS, parts):
        p = p.upper().replace("10", "T")
        out[s] = "" if p in ("-", "") else p
    if sum(len(v) for v in out.values()) != 13:
        sys.exit(f"sim_script: hand {h!r} does not hold 13 cards")
    return out


def parse_contract(spec: str, auction: list[str], dealer: str, our: str) -> dict:
    m = CONTRACT_RE.match(spec.strip())
    if not m:
        sys.exit(f"sim_script: contract {spec!r} is not like 4S, 3NTx or 4H:E")
    level, strain = int(m.group(1)), m.group(2).upper()
    strain = "N" if strain in ("N", "NT") else strain
    dbl = m.group(3).lower()
    decl = m.group(4).upper() if m.group(4) else None
    if decl is None:
        for i, c in enumerate(auction):
            s = seat_of(dealer, i)
            mm = CALL_STRAIN.match(c)
            if side(s) == side(our) and mm and ("N" if mm.group(2).upper() in ("N", "NT") else mm.group(2).upper()) == strain:
                decl = s
                break
        decl = decl or our
    return {"name": spec.strip(), "level": level, "strain": strain, "doubled": dbl, "declarer": decl}


def explain(rbb: str, a, meanings: str | None) -> list[dict]:
    cmd = [rbb, "explain-auction", "--json", "-a", a.auction, "-d", a.dealer, "-v", a.vul,
           "-c", a.card, "-s", a.scoring]
    if getattr(a, "ew_card", None):
        cmd += ["--ew-card", a.ew_card]
    for s in a.set or []:
        cmd += ["--set", s]
    if a.rules:
        cmd += ["--rules", a.rules]
    if meanings:
        cmd += ["--meanings", meanings, "--heard-by", a.seat]
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode:
        sys.exit(f"sim_script: explain-auction failed:\n{p.stderr}")
    rows = json.loads(p.stdout)
    if not rows:
        sys.exit("sim_script: explain-auction returned no rows (empty auction?)")
    return rows


def seat_ranges(k: dict) -> dict:
    return {
        "hcp": (k["hcp"]["lo"], k["hcp"]["hi"]),
        "len": {s: (k["len"][LEN_INDEX[s]]["lo"], k["len"][LEN_INDEX[s]]["hi"]) for s in SUITS},
        "balanced": k.get("balanced", "Unknown"),
    }


def seat_condition(seat: str, r: dict) -> list[str]:
    w = SEAT_WORD[seat]
    out = []
    lo, hi = r["hcp"]
    if lo > 0:
        out.append(f"hcp({w}) >= {lo}")
    if hi < 37:
        out.append(f"hcp({w}) <= {hi}")
    for s in SUITS:
        lo, hi = r["len"][s]
        if lo > 0:
            out.append(f"{SUIT_WORD[s]}({w}) >= {lo}")
        if hi < 13:
            out.append(f"{SUIT_WORD[s]}({w}) <= {hi}")
    bal = f"shape({w}, any 4333 + any 4432 + any 5332)"
    if r["balanced"] == "True":
        out.append(bal)
    elif r["balanced"] == "False":
        out.append(f"not {bal}")
    return out


# ---- the knowledge view's `shown` conditions, as dealer3 expressions ----
#
# `explain-auction --json` gives each seat's `shown`: every constraint its
# calls showed or denied (a call's `shows`, and `!(...)` for each
# alternative it did not choose), printed in `.bid` syntax by bidspec's
# Display: `,` is and, `|` is or and binds tighter, `!` not, `( )` group,
# `x=lo..hi`, `x in 2|5`, `shape 5-5-x-x` (the sorted distribution).
# Each is parsed here and written as a dealer3 expression. A term dealer3
# cannot say is relaxed by its polarity (true where it is required, false
# where it is excluded), so the condition dealt is always implied by the
# real one: those clauses fall back to the per-suit ranges, which stay in
# the condition anyway as a cheap pre-filter.

_TOK = re.compile(r"\s*(shape\s+[0-9x-]+|\.\.|<=|>=|!=|[(),|!<>=+\-]|\d+|[A-Za-z_][A-Za-z_0-9]*(?:\.[A-Za-z_][A-Za-z_0-9]*)*)")
_SUIT_LETTER = {"S": "spades", "H": "hearts", "D": "diamonds", "C": "clubs"}
_CMP = {"=": "==", "!=": "!=", "<": "<", "<=": "<=", ">": ">", ">=": ">="}
BAL_SHAPES = "any 4333 + any 4432 + any 5332"


def _tokens(s: str) -> list[str]:
    out, i = [], 0
    while i < len(s):
        m = _TOK.match(s, i)
        if not m or m.end() == i:
            if s[i:].strip() == "":
                break
            raise ValueError(f"cannot read {s[i:]!r}")
        out.append(m.group(1))
        i = m.end()
    return out


class _Parser:
    """bidspec's printed expressions back to a tree of tuples."""

    def __init__(self, s: str):
        self.t, self.i = _tokens(s), 0

    def peek(self, k: int = 0):
        return self.t[self.i + k] if self.i + k < len(self.t) else None

    def take(self, want: str | None = None) -> str:
        tok = self.peek()
        if tok is None or (want is not None and tok != want):
            raise ValueError(f"expected {want!r}, found {tok!r}")
        self.i += 1
        return tok

    def parse(self):
        e = self.conj()
        if self.peek() is not None:
            raise ValueError(f"trailing {self.t[self.i:]}")
        return e

    def conj(self):
        items = [self.disj()]
        while self.peek() == ",":
            self.take()
            items.append(self.disj())
        return items[0] if len(items) == 1 else ("and", items)

    def disj(self):
        items = [self.unary()]
        while self.peek() == "|":
            self.take()
            items.append(self.unary())
        return items[0] if len(items) == 1 else ("or", items)

    def unary(self):
        tok = self.peek()
        if tok == "!":
            self.take()
            return ("not", self.unary())
        if tok == "maybe":
            self.take()
            return ("maybe", self.unary())
        if tok == "(":
            self.take()
            e = self.conj()
            self.take(")")
            return e
        if tok is not None and tok.startswith("shape"):
            self.take()
            return ("shape", tok.split(None, 1)[1])
        return self.comparison()

    def comparison(self):
        lhs = self.arith()
        tok = self.peek()
        if tok in _CMP:
            self.take()
            rhs = self.arith()
            if tok == "=" and self.peek() == "..":
                self.take()
                return ("range", lhs, rhs, self.arith())
            return ("cmp", tok, lhs, rhs)
        if tok == "in":
            self.take()
            vals = [int(self.take())]
            while self.peek() == "|" and str(self.peek(1) or "").isdigit():
                self.take()
                vals.append(int(self.take()))
            return ("in", lhs, vals)
        if tok == "is":
            self.take()
            neg = self.peek() == "not" and self.take()
            return ("opaque", f"is {'not ' if neg else ''}{self.take()}")
        return ("bool", lhs)

    def arith(self):
        e = self.atom()
        while self.peek() in ("+", "-"):
            op = self.take()
            e = ("add" if op == "+" else "sub", e, self.atom())
        return e

    def atom(self):
        tok = self.take()
        if tok == "-":
            return ("neg", self.atom())
        if tok.isdigit():
            return ("int", int(tok))
        args = None
        if self.peek() == "(":
            self.take()
            args = []
            while self.peek() != ")":
                args.append(self.take())
                if self.peek() == ",":
                    self.take()
            self.take(")")
        return ("term", tok, tuple(args) if args is not None else None)


class _Fallback(Exception):
    pass


class ShownTranslator:
    """One seat's `shown` strings as one dealer3 condition."""

    def __init__(self, seat: str):
        self.w = SEAT_WORD[seat]
        self.missing: list[str] = []  # terms with no dealer3 equivalent, this clause

    def _len(self, s: str) -> str:
        return f"{_SUIT_LETTER[s]}({self.w})"

    def _lp(self) -> str:
        return "(" + " + ".join(f"({self._len(s)} > 4 ? {self._len(s)} - 4 : 0)" for s in SUITS) + ")"

    def _count_ge(self, k: int) -> str:
        return "(" + " + ".join(f"({self._len(s)} >= {k})" for s in SUITS) + ")"

    def value(self, e) -> str:
        """An integer term."""
        kind = e[0]
        if kind == "int":
            return str(e[1])
        if kind == "neg":
            return f"(0 - {self.value(e[1])})"
        if kind in ("add", "sub"):
            return f"({self.value(e[1])} {'+' if kind == 'add' else '-'} {self.value(e[2])})"
        if kind != "term":
            raise _Fallback(str(e))
        name, args = e[1], e[2]
        w = self.w
        if name.startswith("me."):
            name = name[3:]
        if args is None:
            if name in _SUIT_LETTER:
                return self._len(name)
            simple = {"hcp": f"hcp({w})", "controls": f"controls({w})", "losers": f"losers({w})",
                      "tens": f"tens({w})", "length_points": self._lp()}
            if name in simple:
                return simple[name]
            if name == "points":  # HCP + 1/2 a ten + a card beyond four, whole part
                return f"(hcp({w}) + {self._lp()} + tens({w}) / 2)"
            if name == "suit_points":  # HCP + 1/2 a card beyond four, whole part
                return f"(hcp({w}) + {self._lp()} / 2)"
        elif len(args) == 1:
            x = args[0]
            if name == "keycards" and x == "N":
                return f"aces({w})"
            if x in _SUIT_LETTER:
                sw = _SUIT_LETTER[x]
                if name == "keycards":
                    return f"(aces({w}) + kings({w}, {sw}))"
                if name == "top5":
                    return f"top5({w}, {sw})"
                if name == "quality":  # A, K, Q held
                    return f"top3({w}, {sw})"
                if name == "tp":  # HCP + shortness (5/3/1) capped by the trumps held
                    sh = " + ".join(f"({self._len(s)} == 0 ? 5 : ({self._len(s)} == 1 ? 3 : ({self._len(s)} == 2 ? 1 : 0)))"
                                    for s in SUITS if s != x)
                    return f"(hcp({w}) + (({sh}) < {self._len(x)} ? ({sh}) : {self._len(x)}))"
        raise _Fallback(name + (f"({','.join(args)})" if args else ""))

    def _rank_cmp(self, rank: int, op: str, k: int) -> str:
        """The rank-th longest suit (1 longest, 2 second, 4 shortest) against k."""
        ge = lambda n: f"({self._count_ge(n)} >= {rank})"  # noqa: E731
        if op == ">=":
            return ge(k)
        if op == ">":
            return ge(k + 1)
        if op == "<=":
            return f"!{ge(k + 1)}"
        if op == "<":
            return f"!{ge(k)}"
        if op == "=":
            return f"({ge(k)} && !{ge(k + 1)})"
        return f"!({ge(k)} && !{ge(k + 1)})"

    def boolean(self, e) -> str:
        kind = e[0]
        w = self.w
        if kind in ("cmp", "range"):
            lhs = e[2] if kind == "cmp" else e[1]
            ranks = {"longest": 1, "second_longest": 2, "shortest": 4}
            if lhs[0] == "term" and lhs[2] is None and lhs[1] in ranks:
                r = ranks[lhs[1]]
                if kind == "range" and e[2][0] == "int" and e[3][0] == "int":
                    return f"({self._rank_cmp(r, '>=', e[2][1])} && {self._rank_cmp(r, '<=', e[3][1])})"
                if kind == "cmp" and e[3][0] == "int":
                    return self._rank_cmp(r, e[1], e[3][1])
                raise _Fallback(lhs[1])
            if kind == "range":
                v = self.value(e[1])
                return f"({v} >= {self.value(e[2])} && {v} <= {self.value(e[3])})"
            return f"({self.value(e[2])} {_CMP[e[1]]} {self.value(e[3])})"
        if kind == "in":
            v = self.value(e[1])
            return "(" + " || ".join(f"{v} == {x}" for x in e[2]) + ")"
        if kind == "shape":
            pats = shape_patterns(e[1])
            if pats is None:
                raise _Fallback(f"shape {e[1]}")
            if not pats:
                return "0"
            return f"shape({w}, " + " + ".join(f"any {p}" for p in pats) + ")"
        if kind == "bool" and e[1][0] == "term":
            name, args = e[1][1], e[1][2]
            if name.startswith("me."):
                name = name[3:]
            if name == "balanced" and args is None:
                return f"shape({w}, {BAL_SHAPES})"
            if name == "semibalanced" and args is None:
                return "(" + " && ".join(f"{self._len(s)} >= 2 && {self._len(s)} <= 6" for s in SUITS) + ")"
            if name == "has" and args and len(args) == 2 and args[1] in _SUIT_LETTER and args[0] in "AKQJT":
                return f"hascard({w}, {args[0]}{args[1]})"
            if name == "stop" and args and len(args) == 1 and args[0] in _SUIT_LETTER:
                sw, n = _SUIT_LETTER[args[0]], self._len(args[0])
                return (f"(aces({w}, {sw}) >= 1 || (kings({w}, {sw}) >= 1 && {n} >= 2) || "
                        f"(queens({w}, {sw}) >= 1 && {n} >= 3) || (jacks({w}, {sw}) >= 1 && {n} >= 4))")
            raise _Fallback(name + (f"({','.join(args)})" if args else ""))
        if kind == "opaque":
            raise _Fallback(e[1])
        raise _Fallback(kind)

    def expr(self, e, positive: bool = True) -> str:
        """`e` in dealer3, an untranslatable atom relaxed by its polarity
        ("1" where required, "0" where excluded): implied by the real one."""
        kind = e[0]
        if kind == "not":
            inner = self.expr(e[1], not positive)
            return {"1": "0", "0": "1"}.get(inner, f"!({inner})")
        if kind == "maybe":
            self.missing.append("maybe")
            return "1" if positive else "0"
        if kind in ("and", "or"):
            parts = [self.expr(x, positive) for x in e[1]]
            absorb, unit = ("0", "1") if kind == "and" else ("1", "0")
            if absorb in parts:
                return absorb
            parts = [p for p in parts if p != unit]
            if not parts:
                return unit
            return parts[0] if len(parts) == 1 else "(" + (" && " if kind == "and" else " || ").join(parts) + ")"
        try:
            return self.boolean(e)
        except _Fallback as f:
            self.missing.append(str(f))
            return "1" if positive else "0"

    def clause(self, text: str) -> tuple[str, list[str]]:
        """One `shown` string: its dealer3 expression ("1" when nothing is
        left) and the terms that fell back."""
        self.missing = []
        try:
            tree = _Parser(text).parse()
        except ValueError as err:
            return "1", [f"unparsed: {err}"]
        return self.expr(tree), list(self.missing)


def shape_patterns(pattern: str) -> list[str] | None:
    """bidspec's `shape 5-5-x-x` / `shape 4333` (the distribution sorted
    longest first) as the dealer3 `any` patterns it admits."""
    parts = pattern.split("-") if "-" in pattern else list(pattern)
    if len(parts) != 4 or any(p != "x" and not p.isdigit() for p in parts):
        return None
    out = []
    for a in range(13, -1, -1):
        for b in range(min(a, 13 - a), -1, -1):
            for c in range(min(b, 13 - a - b), -1, -1):
                d = 13 - a - b - c
                if d > c or d < 0:
                    continue
                dist = (a, b, c, d)
                if all(p == "x" or int(p) == v for p, v in zip(parts, dist)):
                    if max(dist) > 9:
                        return None  # dealer3 patterns are one digit a suit
                    out.append("".join(map(str, dist)))
    return out


def seat_shown_condition(seat: str, shown: list[str]) -> tuple[list[str], dict]:
    """The seat's `shown` constraints as dealer3 condition parts, and the
    record of what was translated and what fell back to the ranges."""
    tr = ShownTranslator(seat)
    parts, rec = [], {"clauses": len(shown), "translated": 0, "partial": 0, "fell_back": 0, "terms": {}}
    for text in shown:
        expr, missing = tr.clause(text)
        if expr == "0":
            # a contradiction would deal nothing: keep the ranges alone
            missing = missing + ["contradiction"]
            expr = "1"
        if expr != "1":
            parts.append(expr)
        if not missing:
            rec["translated"] += 1
        elif expr == "1":
            rec["fell_back"] += 1
        else:
            rec["partial"] += 1
        for m in missing:
            rec["terms"][m] = rec["terms"].get(m, 0) + 1
    return parts, rec


def seat_conditions(seat: str, k: dict, mode: str) -> tuple[list[str], dict | None]:
    """A seat's condition parts from its knowledge row: the ranges (always,
    as the pre-filter), then with mode `shown` its translated `shown`."""
    conds = seat_condition(seat, seat_ranges(k))
    if mode != "shown":
        return conds, None
    parts, rec = seat_shown_condition(seat, k.get("shown") or [])
    return conds + parts, rec


def fragment_text(spec: str) -> tuple[str, str]:
    p = Path(spec)
    if not p.exists():
        p = main_checkout().parent / "Practice-Bidding-Scenarios/script" / spec
    if not p.exists():
        sys.exit(f"sim_script: fragment {spec!r} not found (a file or a name in PBS script/)")
    return p.name, p.read_text()


def score_expr(c: dict, vul_sides: set[str], dbl: str | None = None) -> str:
    """dealer3 score of the contract to its declarer."""
    v = "vul" if side(c["declarer"]) in vul_sides else "nv"
    d = c["doubled"] if dbl is None else dbl
    word = f"x{c['level']}{c['strain']}{d}"
    return f"score({v}, {word}, tricks({SEAT_WORD[c['declarer']]}, {STRAIN_WORD[c['strain']]}))"


def our_score(c: dict, our: str, vul_sides: set[str], dbl: str | None = None) -> str:
    e = score_expr(c, vul_sides, dbl)
    return e if side(c["declarer"]) == side(our) else f"(0 - {e})"


def down_doubled(c: dict, our: str, vul_sides: set[str]) -> str:
    """Doubled only when it fails (undoubled when it makes)."""
    t = f"tricks({SEAT_WORD[c['declarer']]}, {STRAIN_WORD[c['strain']]})"
    plain = score_expr(c, vul_sides, c["doubled"])
    dbl = score_expr(c, vul_sides, c["doubled"] or "x")
    e = f"({t} < {c['level'] + 6} ? {dbl} : {plain})"
    return e if side(c["declarer"]) == side(our) else f"(0 - {e})"


def build_script(a, hand, cands, conds, fragments, vul_sides) -> str:
    us = SEAT_WORD[a.seat]
    cards = a.card if not getattr(a, "ew_card", None) else f"NS {a.card}, EW {a.ew_card}"
    lines = [
        "# Generated by probes/tools/sim_script.py (ROADMAP 5.6, TOOLS 4)",
        f"# auction: {a.auction} (dealer {a.dealer}, vul {a.vul}, card {cards}); we are {a.seat}",
        f"# candidates: {', '.join(c['name'] + ' by ' + c['declarer'] for c in cands)}",
        "",
    ]
    for name, text in fragments:
        lines += [f"# ---- fragment {name} ----", text.rstrip(), f"# ---- end {name} ----", ""]
    held = ", ".join(f"{s}{hand[s]}" for s in SUITS if hand[s])
    lines.append(f"predeal {us} {held}")
    parts = []
    for s in SUITS:  # a void: predeal leaves it open, so pin our lengths
        if not hand[s]:
            parts.append(f"{SUIT_WORD[s]}({us}) == 0")
    for seat in SEATS:
        if seat != a.seat and conds[seat]:
            parts.append("(" + " and ".join(conds[seat]) + ")")
    lines.append("condition " + ("\n    and ".join(parts) if parts else "1"))
    lines.append("action")
    acts = []
    for c in cands:
        acts.append(f'  average "{c["name"]}" {our_score(c, a.seat, vul_sides)}')
        acts.append(f'  average "{c["name"]} dbl" {our_score(c, a.seat, vul_sides, c["doubled"] or "x")}')
        acts.append(f'  average "{c["name"]} dbl-if-down" {down_doubled(c, a.seat, vul_sides)}')
    base = cands[0]
    for c in cands[1:]:
        for tag, f in (("", our_score), (" dbl-if-down", down_doubled)):
            diff = f"imps({f(base, a.seat, vul_sides)} - {f(c, a.seat, vul_sides)})"
            acts.append(f'  average "imps {base["name"]}-{c["name"]}{tag}" {diff}')
            acts.append(f'  average "imps2 {base["name"]}-{c["name"]}{tag}" {diff} * {diff}')
    lines.append(",\n".join(acts))
    return "\n".join(lines) + "\n"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--hand", required=True, help="our hand, S.H.D.C")
    ap.add_argument("--seat", required=True, choices=list(SEATS), help="our seat")
    ap.add_argument("-a", "--auction", required=True, help='the calls so far, "1S P 2S P 3H P"')
    ap.add_argument("-d", "--dealer", default="N", choices=list(SEATS))
    ap.add_argument("-v", "--vul", default="None", choices=["None", "NS", "EW", "All"])
    ap.add_argument("-s", "--scoring", default="IMP", choices=["IMP", "MP"])
    ap.add_argument("-c", "--card", default="21GF-DEFAULT",
                    help="card for both sides (North-South's when --ew-card is given)")
    ap.add_argument("--ew-card", help="a different card for East-West (e.g. Brill for the Brill robots)")
    ap.add_argument("--set", action="append", help="card change, path=value (repeatable)")
    ap.add_argument("--rules", help="rules for explain-auction (default: compiled in)")
    ap.add_argument("--contracts", required=True, help="candidates, comma-separated: 4S,3S or 4H:E,4Sx")
    ap.add_argument("--meanings", help="the opponents' announced meanings, a JSON array aligned with the auction")
    ap.add_argument("--conditions", choices=["shown", "ranges"], default="shown",
                    help="deal each seat from its shown conditions (translated, with the ranges as a "
                         "pre-filter; default) or from the per-suit ranges alone")
    ap.add_argument("--fragment", action="append", default=[], help="a dealer fragment file or PBS script name")
    ap.add_argument("--fragment-cond", action="append", default=[], metavar="SEAT=EXPR",
                    help="a condition for a seat, ANDed with its knowledge (uses the fragments' names)")
    ap.add_argument("--p", type=float, help="the opponents' doubling chance of a failing contract")
    ap.add_argument("-n", "--samples", type=int, default=50)
    ap.add_argument("--generate", type=int, default=2_000_000, help="deals dealer3 may look at")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--threads", type=int, default=int(os.environ.get("RBB_CPUS", "4")))
    ap.add_argument("--rbb"), ap.add_argument("--dealer3")
    ap.add_argument("--script-out", help="keep the script here")
    ap.add_argument("--print-script", action="store_true", help="print the script and stop")
    a = ap.parse_args()

    t0 = time.perf_counter()
    rbb, dealer3 = find_rbb(a.rbb), find_dealer(a.dealer3)
    a.dealer, a.seat = a.dealer.upper(), a.seat.upper()
    auction = [norm_call(c) for c in a.auction.split()]
    hand = parse_hand(a.hand)
    cands = [parse_contract(c, auction, a.dealer, a.seat) for c in a.contracts.split(",") if c.strip()]
    if len(cands) < 2:
        sys.exit("sim_script: give at least two candidates")
    vul_sides = {"None": set(), "NS": {"NS"}, "EW": {"EW"}, "All": {"NS", "EW"}}[a.vul]

    rows = explain(rbb, a, None)
    know = {SEATS[i]: k for i, k in enumerate(rows[-1]["seats"])}
    sources = {s: ["knowledge"] for s in SEATS if s != a.seat}
    if a.meanings:
        heard = explain(rbb, a, a.meanings)
        hk = {SEATS[i]: k for i, k in enumerate(heard[-1]["seats"])}
        for s in SEATS:
            if s != a.seat and side(s) != side(a.seat):
                if seat_ranges(hk[s]) != seat_ranges(know[s]) or hk[s].get("shown") != know[s].get("shown"):
                    sources[s] = ["meanings"]
                know[s] = hk[s]
    t_explain = time.perf_counter() - t0

    conds, translation = {}, {}
    for s in SEATS:
        conds[s], rec = seat_conditions(s, know[s], a.conditions)
        if rec is not None and s != a.seat:
            translation[s] = rec
    fragments = [fragment_text(f) for f in a.fragment]
    for fc in a.fragment_cond:
        seat, _, expr = fc.partition("=")
        seat = seat.strip().upper()[:1]
        if seat not in SEATS or not expr.strip() or seat == a.seat:
            sys.exit(f"sim_script: --fragment-cond {fc!r} is not SEAT=EXPR for another seat")
        conds[seat].append(f"({expr.strip()})")
        sources[seat].append("fragment:" + ",".join(n for n, _ in fragments) + f" ({expr.strip()})")

    script = build_script(a, hand, cands, conds, fragments, vul_sides)
    if a.print_script:
        print(script)
        return 0
    tmpdir = None
    if a.script_out:
        path = Path(a.script_out)
        path.write_text(script)
    else:
        tmpdir = tempfile.mkdtemp(prefix="sim_script-")
        path = Path(tmpdir) / "decision.dlr"
        path.write_text(script)

    t1 = time.perf_counter()
    p = subprocess.run(
        [dealer3, "-q", "--stats-json", "-s", str(a.seed), "-p", str(a.samples),
         "-g", str(a.generate), "-R", str(a.threads), str(path)],
        capture_output=True, text=True,
    )
    t_deal = time.perf_counter() - t1
    if tmpdir:
        shutil.rmtree(tmpdir, ignore_errors=True)
    if p.returncode:
        sys.exit(f"sim_script: dealer3 failed:\n{p.stderr}\n--- script ---\n{script}")
    stats = json.loads(p.stdout)
    avg = {x["label"]: x["value"] for x in stats["averages"]}
    n = stats["produced"]

    out_c = []
    for c in cands:
        u, d, dd = avg.get(c["name"]), avg.get(c["name"] + " dbl"), avg.get(c["name"] + " dbl-if-down")
        row = {"contract": c["name"], "declarer": c["declarer"], "mean": u, "mean_doubled": d,
               "mean_doubled_if_down": dd}
        if a.p is not None and u is not None and dd is not None:
            row["mean_with_p"] = u + a.p * (dd - u)
        out_c.append(row)
    diffs = []
    for c in cands[1:]:
        for tag in ("", " dbl-if-down"):
            key = f"{cands[0]['name']}-{c['name']}{tag}"
            m, m2 = avg.get("imps " + key), avg.get("imps2 " + key)
            if m is None:
                continue
            var = max(m2 - m * m, 0.0) * n / (n - 1) if n > 1 else 0.0
            diffs.append({"pair": key, "imps": round(m, 3), "se": round(math.sqrt(var / n), 3) if n else None,
                          "sd": round(math.sqrt(var), 3)})

    result = {
        "position": {"hand": a.hand, "seat": a.seat, "auction": a.auction, "dealer": a.dealer,
                     "vul": a.vul, "card": a.card, "ew_card": a.ew_card or a.card, "scoring": a.scoring},
        "candidates": out_c,
        "imp_diffs": diffs,
        "sources": sources,
        "condition_mode": a.conditions,
        "translation": translation,
        "conditions": {s: conds[s] for s in SEATS if s != a.seat},
        "samples": {"requested": a.samples, "accepted": n, "generated": stats["generated"],
                    "acceptance": round(n / stats["generated"], 4) if stats["generated"] else None,
                    "timed_out": stats.get("timed_out", False), "seed": a.seed, "threads": a.threads},
        "ms": {"explain": round(t_explain * 1000), "deal_and_solve": round(t_deal * 1000),
               "dealer3_reported": round(stats.get("seconds", 0) * 1000),
               "total": round((time.perf_counter() - t0) * 1000)},
    }
    if a.script_out:
        result["script"] = str(path)
    json.dump(result, sys.stdout, indent=1)
    print()
    return 0


if __name__ == "__main__":
    sys.exit(main())
