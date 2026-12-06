"""Shared helpers for the declarer-vs-defence DD study (2026-12-06).

Standard library only. Aggregates: mean with a 95% interval, the share of
boards at +1 or more and at -1 or less, and contract scoring.
"""

import math
import re

Z = 1.96
IMP_STEPS = [20, 50, 90, 130, 170, 220, 270, 320, 370, 430, 500, 600, 750, 900,
             1100, 1300, 1500, 1750, 2000, 2250, 2500, 3000, 3500, 4000]


def imps(diff):
    n = sum(1 for s in IMP_STEPS if abs(diff) >= s)
    return n if diff >= 0 else -n


def score(level, strain, dbl, tricks, vul):
    """Declarer's score. strain in CDHSN, dbl 0/1/2, vul bool."""
    need = level + 6
    if tricks < need:
        down = need - tricks
        if dbl == 0:
            return -down * (100 if vul else 50)
        if vul:
            s = 200 + 300 * (down - 1)
        else:
            s = 100 + 200 * min(down - 1, 2) + 300 * max(down - 3, 0)
        return -s * (2 if dbl == 2 else 1)
    per = 20 if strain in "CD" else 30
    base = per * level + (10 if strain == "N" else 0)
    mult = (1, 2, 4)[dbl]
    trick_pts = base * mult
    s = trick_pts
    s += (500 if vul else 300) if trick_pts >= 100 else 50
    if level == 6:
        s += 750 if vul else 500
    if level == 7:
        s += 1500 if vul else 1000
    s += (0, 50, 100)[dbl]
    over = tricks - need
    if dbl == 0:
        s += over * per
    else:
        s += over * (200 if vul else 100) * (1 if dbl == 1 else 2)
    return s


def ctype(level, strain):
    if level == 7:
        return "grand"
    if level == 6:
        return "small slam"
    game = {"N": 3, "S": 4, "H": 4, "D": 5, "C": 5}[strain]
    return "game" if level >= game else "partscore"


def sclass(strain):
    return {"N": "NT", "S": "major", "H": "major", "D": "minor", "C": "minor"}[strain]


def stats(xs):
    n = len(xs)
    if n == 0:
        return {"n": 0}
    m = sum(xs) / n
    if n > 1:
        var = sum((x - m) ** 2 for x in xs) / (n - 1)
        h = Z * math.sqrt(var / n)
    else:
        h = float("nan")
    return {"n": n, "mean": m, "ci": h,
            "p_plus": sum(1 for x in xs if x >= 1) / n,
            "p_minus": sum(1 for x in xs if x <= -1) / n}


def fmt(s, prec=3):
    if not s.get("n"):
        return "n=0"
    return f"{s['mean']:+.{prec}f} ± {s['ci']:.{prec}f} (n={s['n']:,})"


def parse_contract(text):
    m = re.fullmatch(r"([1-7])(NT|N|S|H|D|C)(XX|X)?", (text or "").strip().upper())
    if not m:
        return None
    return int(m[1]), m[2][0], {None: 0, "X": 1, "XX": 2}[m[3]]
