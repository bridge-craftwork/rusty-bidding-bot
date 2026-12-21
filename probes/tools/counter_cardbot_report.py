#!/usr/bin/env python3
"""Stage 2: counter vs CardBot vs double dummy tables, from counter_cardbot_sample.py's
sample.jsonl and cardbot_play.py's results. Prints markdown.
  counter_cardbot_report.py DIR [--cardbot cardbot.jsonl]
"""
import argparse, json, os, statistics as st, collections

ap = argparse.ArgumentParser()
ap.add_argument("dir"); ap.add_argument("--cardbot", default="cardbot.jsonl")
a = ap.parse_args()
S = {}
for i, l in enumerate(open(os.path.join(a.dir, "sample.jsonl"))):
    r = json.loads(l); r["idx"] = i; S[r["id"] + "|" + r["strain"]] = r
rows = []
for l in open(os.path.join(a.dir, a.cardbot)):
    c = json.loads(l)
    if c["id"] in S:
        r = dict(S[c["id"]]); r["cb"] = c["tricks"]; r["secs"] = c["secs"]; rows.append(r)
cls = lambda r: r["cell"].split("|")[0]
def stats(xs):
    return (st.mean(xs), st.pstdev(xs)) if xs else (float("nan"),) * 2
def line(name, rs):
    cd = [r["counter"] - r["dd"] for r in rs]; bd = [r["cb"] - r["dd"] for r in rs]; cb = [r["cb"] - r["counter"] for r in rs]
    n = len(rs)
    f = lambda p: f"{100*sum(p(r) for r in rs)/n:.0f}%"
    return (f"| {name} | {n} | {stats(cd)[0]:+.2f} | {stats(cd)[1]:.2f} | {stats(bd)[0]:+.2f} | {stats(bd)[1]:.2f} | "
            f"{stats(cb)[0]:+.2f} | {stats(cb)[1]:.2f} | {f(lambda r: r['dd']>=12)} | {f(lambda r: r['counter']>=12)} | {f(lambda r: r['cb']>=12)} | "
            f"{f(lambda r: (r['counter']>=12)==(r['cb']>=12))} |")
H = ("| stratum | n | ctr-DD | SD | CB-DD | SD | CB-ctr | SD | DD 12+ | ctr 12+ | CB 12+ | ctr/CB agree on 12+ |\n"
     "|---|---|---|---|---|---|---|---|---|---|---|---|")
def table(title, key):
    g = collections.defaultdict(list)
    for r in rows: g[key(r)].append(r)
    print(f"\n### {title}\n\n{H}")
    for k in sorted(g): print(line(str(k), g[k]))
print(f"# counter vs CardBot vs DD: {len(rows)} deals, contract 6 of the strain, unweighted (stratified sample)\n")
print(H); print(line("all", rows))
table("by strain class", cls)
table("by fit", lambda r: r["cell"].split("|")[1])
table("by points band (S)", lambda r: r["cell"].split("|")[2])
table("class x fit", lambda r: cls(r) + " " + r["cell"].split("|")[1])
table("by counter band", lambda r: "lo<11.5" if r["counter"] < 11.5 else "mid(12)" if r["counter"] < 12.5 else "hi(13)")
table("by DD margin (DD-12)", lambda r: f"{max(-3, min(1, r['dd']-12)):+d}")
table("halves", lambda r: "even" if r["idx"] % 2 == 0 else "odd")
# correction: P(CB makes 12) by DD margin, by class, halves
print("\n### DD to played: P(CardBot 12+ | DD tricks margin), by class, halves\n")
print("| class | margin | n | P(CB 12+) | even | odd | mean CB-DD |\n|---|---|---|---|---|---|---|")
for c in ["maj", "min", "NT", "ALL"]:
    for m in [-2, -1, 0, 1]:
        rs = [r for r in rows if (c == "ALL" or cls(r) == c) and max(-2, min(1, r["dd"] - 12)) == m]
        if not rs: continue
        p = lambda xs: (sum(r["cb"] >= 12 for r in xs) / len(xs)) if xs else float("nan")
        ev = [r for r in rs if r["idx"] % 2 == 0]; od = [r for r in rs if r["idx"] % 2]
        print(f"| {c} | {'<=-2' if m==-2 else m:>} | {len(rs)} | {p(rs):.2f} | {p(ev):.2f} | {p(od):.2f} | {st.mean(r['cb']-r['dd'] for r in rs):+.2f} |")
print("\n### CardBot tricks minus DD tricks, all slams (for the expert comparison)\n")
o = [r["cb"] - r["dd"] for r in rows]
n = len(o)
print(f"mean {st.mean(o):+.3f}; exactly DD {100*sum(x==0 for x in o)/n:.0f}%; DD makes 12 but CB down {100*sum(1 for r in rows if r['dd']>=12 and r['cb']<12)/n:.1f}% of all; DD down but CB makes {100*sum(1 for r in rows if r['dd']<12 and r['cb']>=12)/n:.1f}% of all")
print("distribution CB-DD:", dict(sorted(collections.Counter(max(-3, min(3, x)) for x in o).items())))
mk = [r for r in rows if r["dd"] >= 12]
print(f"among DD-making (n={len(mk)}): CB down {100*sum(r['cb']<12 for r in mk)/len(mk):.1f}%; among DD-failing (n={len(rows)-len(mk)}): CB makes {100*sum(r['cb']>=12 for r in rows if r['dd']<12)/(len(rows)-len(mk)):.1f}%")
print("\n### Worst 20 counter vs CardBot (|CB - counter|, then by DD)\n")
print("| id | strain | decl | deal N E S W | ctr | DD | CB |\n|---|---|---|---|---|---|---|")
for r in sorted(rows, key=lambda r: (-abs(r["cb"] - r["counter"]), r["id"]))[:20]:
    h = r["hands"]
    print(f"| {r['id']} | {r['strain']} | {r['declarer']} | {h['N']} {h['E']} {h['S']} {h['W']} | {r['counter']} | {r['dd']} | {r['cb']} |")
print(f"\nCardBot seconds per deal: mean {st.mean(r['secs'] for r in rows):.1f}")
