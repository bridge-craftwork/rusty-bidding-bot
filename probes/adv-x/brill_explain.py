#!/usr/bin/env python3
"""brill_explain.py OUT.tsv: Brill's meaning of each advance to a takeout
double, (1x) X (P) call, unpassed (1x X P) and passed (P P 1x X P), from
the LOCAL container only (localhost:5200, scripts/brill-local.sh; never the
public service). One request at a time, cached under .rbb-cache/brill-local/adv-x/."""
import json, os, sys, time, urllib.parse, urllib.request, hashlib
BASE = "http://localhost:5200"
CACHE = os.path.join(os.path.dirname(__file__), "../../.rbb-cache/brill-local/adv-x")
os.makedirs(CACHE, exist_ok=True)
STR = "CDHS"
def calls(x):
    out = []
    xr = STR.index(x)
    for y in STR:
        if y == x: continue
        cheap = 1 if STR.index(y) > xr else 2
        for k, kind in ((0, "simple"), (1, "jump"), (2, "double jump")):
            if cheap + k <= 4: out.append((f"{cheap+k}{y}", kind))
    out.append((f"2{x}", "cue"))
    out += [("1N", "NT"), ("2N", "NT"), ("3N", "NT")]
    return out
def get(auction):
    f = os.path.join(CACHE, hashlib.sha1(auction.encode()).hexdigest() + ".json")
    if os.path.exists(f): return json.load(open(f))
    with urllib.request.urlopen(f"{BASE}/explain?auction={urllib.parse.quote(auction)}", timeout=30) as r:
        d = json.load(r)
    json.dump(d, open(f, "w")); time.sleep(0.2); return d
KEYS = [("hcp","hcp"),("totalPoints","tp"),("spadeLength","S"),("heartLength","H"),("diamondLength","D"),("clubLength","C"),
        ("spadePoints","Spts"),("heartPoints","Hpts"),("diamondPoints","Dpts"),("clubPoints","Cpts")]
rows = []
for x in "CDHS":
    for st, pre in (("unpassed", f"1{x} X P"), ("passed", f"P P 1{x} X P")):
        for c, kind in calls(x):
            try: d = get(f"{pre} {c}")
            except Exception as e: rows.append([f"1{x}", st, c, kind, "ERR", str(e)]); continue
            e = d[-1]["explanation"][0] if d[-1].get("explanation") else {}
            ri = e.get("explainingRuleInstance") or {}
            cons = e.get("extractedConstraints") or {}
            rng = []
            for k, lab in KEYS:
                v = cons.get(k)
                if isinstance(v, dict) and v.get("isConstrained"):
                    rng.append(f"{lab} {v.get('min') if v.get('min') is not None else ''}-{v.get('max') if v.get('max') is not None else ''}")
            rows.append([f"1{x}", st, c, kind, e.get("explainingRuleSetName",""), (e.get("displayMeans") or ri.get("resolvedMeans") or ""),
                         ri.get("resolvedRequiresString",""), "; ".join(rng), "art" if e.get("isArtificial") else ""])
with open(sys.argv[1], "w") as f:
    f.write("open\tadvancer\tcall\tkind\truleset\tmeans\trequires\tranges\tflags\n")
    for r in rows: f.write("\t".join(str(v).replace("\t"," ") for v in r) + "\n")
print(len(rows), "rows")
