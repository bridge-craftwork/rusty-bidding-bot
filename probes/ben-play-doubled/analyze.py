"""analyze.py OUT.pbn... : pair BEN's undoubled and doubled plays of each deal and report."""
import json, math, os, re, sys
from collections import defaultdict

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
HERE = os.environ.get("BENPLAY_DIR", os.path.join(ROOT, ".rbb-cache", "ben-play-doubled"))
deals = {d["deal"]: d for d in json.load(open(os.path.join(HERE, "deals.json")))}
SE = "NESW"


def games(path):
    cur = []
    for line in open(path, errors="replace"):
        if line.strip() == "":
            if cur:
                yield cur
                cur = []
        else:
            cur.append(line.rstrip("\n"))
    if cur:
        yield cur


def parse(g):
    tags, play = {}, []
    in_play = False
    for l in g:
        m = re.match(r'\[(\w+)\s+"(.*)"\]', l)
        if m:
            tags[m.group(1)] = m.group(2)
            in_play = m.group(1) == "Play"
            continue
        if in_play:
            play.append(l.split())
    return tags, play


res = defaultdict(dict)
for p in sys.argv[1:]:
    if not os.path.exists(p):
        continue
    for g in games(p):
        t, play = parse(g)
        if "Deal" not in t or "Result" not in t:
            continue
        deal = t["Deal"][2:]
        if deal not in deals:
            continue
        dbl = "X" in t.get("Contract", "")
        lead = play[0][0] if play else "?"
        res[deal]["X" if dbl else "U"] = dict(tricks=int(t["Result"]), lead=lead, contract=t["Contract"], play=play)


ROLE = ["lho", "dummy", "rho", "declarer"]  # PBN Play columns, clockwise from the leader
RANK = "23456789TJQKA"


def sequence(play, trump):
    """Cards in play order as (trick, role, card)."""
    out, lead = [], 0
    for ti, row in enumerate(play):
        order = [(lead + k) % 4 for k in range(4)]
        cards = [(j, row[j]) for j in order if j < len(row) and row[j] not in ("-", "*")]
        for j, c in cards:
            out.append((ti, ROLE[j], c))
        if len(cards) < 4:
            break
        led = cards[0][1][0]
        best = max(cards, key=lambda jc: (jc[1][0] == trump, jc[1][0] == led, RANK.index(jc[1][1])))
        lead = best[0]
    return out


def first_divergence(pu, px, trump):
    su, sx = sequence(pu, trump), sequence(px, trump)
    for a, b in zip(su, sx):
        if a[2] != b[2]:
            return a[0], a[1]
    return None, None

rows = []
for deal, r in res.items():
    if "U" in r and "X" in r:
        d = deals[deal]
        strain = d["contract"][1]
        hands = d["deal"].split()
        si = "SHDC".index(strain)
        dbl_len = len(hands[SE.index(d["doubler"])].split(".")[si])
        part_len = len(hands[(SE.index(d["doubler"]) + 2) % 4].split(".")[si])
        need = int(d["contract"][0]) + 6
        dv_trick, dv_role = first_divergence(r["U"]["play"], r["X"]["play"], strain)
        rows.append(dict(dv_trick=dv_trick, dv_role=dv_role,deal=deal, diff=r["X"]["tricks"] - r["U"]["tricks"], u=r["U"]["tricks"], x=r["X"]["tricks"],
                         dd=d["dd"], need=need, lead_same=r["U"]["lead"] == r["X"]["lead"],
                         lead_u=r["U"]["lead"], lead_x=r["X"]["lead"],
                         dbl_trumps=dbl_len, part_trumps=part_len, level=int(d["contract"][0])))


def stats(xs):
    n = len(xs)
    if n == 0:
        return "n=0"
    m = sum(xs) / n
    sd = math.sqrt(sum((x - m) ** 2 for x in xs) / (n - 1)) if n > 1 else 0
    se = sd / math.sqrt(n)
    return f"n={n} mean={m:+.3f} ±{1.96*se:.3f} (95%)  differ={sum(1 for x in xs if x)}/{n} ({100*sum(1 for x in xs if x)/n:.0f}%)"


print("all:", stats([r["diff"] for r in rows]))
print("lead same:", stats([r["diff"] for r in rows if r["lead_same"]]))
print("lead differs:", stats([r["diff"] for r in rows if not r["lead_same"]]),
      f"; leads differ on {sum(1 for r in rows if not r['lead_same'])}/{len(rows)}")
for lab, f in [("doubler trumps 0-1", lambda r: r["dbl_trumps"] <= 1), ("doubler trumps 2", lambda r: r["dbl_trumps"] == 2),
               ("doubler trumps 3", lambda r: r["dbl_trumps"] == 3), ("doubler trumps 4+", lambda r: r["dbl_trumps"] >= 4),
               ("doubler longer trumps than partner", lambda r: r["dbl_trumps"] > r["part_trumps"]),
               ("doubler not longer", lambda r: r["dbl_trumps"] <= r["part_trumps"])]:
    print(f"{lab}:", stats([r["diff"] for r in rows if f(r)]))
for lev in (2, 3, 4):
    print(f"level {lev}:", stats([r["diff"] for r in rows if r["level"] == lev]))
# making / not
mk_u = sum(1 for r in rows if r["u"] >= r["need"])
mk_x = sum(1 for r in rows if r["x"] >= r["need"])
print(f"made undoubled {mk_u}/{len(rows)}, made doubled {mk_x}/{len(rows)}")
print("undoubled minus DD:", stats([r["u"] - r["dd"] for r in rows]))
print("doubled minus DD:", stats([r["x"] - r["dd"] for r in rows]))
from collections import Counter
print("diff distribution:", sorted(Counter(r["diff"] for r in rows).items()))
print("play identical:", sum(1 for r in rows if r["dv_role"] is None), "of", len(rows))
for side, roles in [("defenders (lho/rho)", ("lho", "rho")), ("declarer/dummy", ("declarer", "dummy"))]:
    sub = [r for r in rows if r["dv_role"] in roles]
    print(f"first different card by {side}:", stats([r["diff"] for r in sub]))
    print("   at trick:", sorted(Counter(r["dv_trick"] + 1 for r in sub).items()))
print("first different card was the opening lead:", stats([r["diff"] for r in rows if r["dv_trick"] == 0 and r["dv_role"] == "lho"]))
# the doubled side's gain in tricks, by who diverged, paired test sd
mk = lambda r: (r["u"] >= r["need"], r["x"] >= r["need"])
print("down 2+: undoubled", sum(1 for r in rows if r["u"] <= r["need"] - 2),
      "; doubled", sum(1 for r in rows if r["x"] <= r["need"] - 2))
print("overtricks: undoubled", sum(1 for r in rows if r["u"] > r["need"]),
      "; doubled", sum(1 for r in rows if r["x"] > r["need"]))
print("make/down flips: made U only", sum(1 for r in rows if mk(r) == (True, False)),
      "; made X only", sum(1 for r in rows if mk(r) == (False, True)))
json.dump(rows, open(os.path.join(HERE, "rows.json"), "w"))
