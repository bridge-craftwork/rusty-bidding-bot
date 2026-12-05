"""select.py [BOARDS.jsonl]: close 2-4 level suit contracts (DD tricks within one of the
contract, undoubled) from a match.py run, one table a deal, shuffled; writes deals.json.
docs/reviews/2026-12-05-ben-play-doubled.md."""
import json, random, sys, os
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
src = sys.argv[1] if len(sys.argv) > 1 else os.path.join(
    ROOT, ".rbb-cache", "match", "bba-21gf-gib-vs-ben-pavlicek-5000000-10k", "boards.jsonl")
# Work files (deals.json, rows.json, the .ben and PBN files) live in BENPLAY_DIR.
HERE = os.environ.get("BENPLAY_DIR", os.path.join(ROOT, ".rbb-cache", "ben-play-doubled"))
os.makedirs(HERE, exist_ok=True)
VUL = {"None": "None", "Love": "None", "NS": "N-S", "EW": "E-W", "All": "Both", "Both": "Both"}
SE = "NESW"
out = []
for line in open(src):
    b = json.loads(line)
    for t in b["tables"]:
        c = t.get("c")
        if not c or c[1] not in "SHDC" or c[2] != 0 or not (2 <= c[0] <= 4):
            continue
        if t.get("tricks") is None or abs(t["tricks"] - (c[0] + 6)) > 1:
            continue
        calls = [x.replace("Pass", "P").replace("NT", "N") for x in t["calls"]]
        if calls[-3:] != ["P", "P", "P"]:
            continue
        last = len(calls) - 4
        if last < 0 or calls[last] in ("X", "XX", "P"):
            continue
        dealer = SE.index(b["dealer"])
        doubler = SE[(dealer + last + 1) % 4]
        decl = c[3]
        if doubler in (decl, SE[(SE.index(decl) + 2) % 4]):
            continue
        out.append(dict(board=b["board"], deal=" ".join(b["deal"][2:].split()), dealer=b["dealer"],
                        vul=VUL[b["vul"]], calls=calls, last=last, contract=f"{c[0]}{c[1]}",
                        decl=decl, doubler=doubler, dd=t["tricks"]))
        break
random.seed(20261205)
random.shuffle(out)
print(len(out), file=sys.stderr)
json.dump(out[:400], open(os.path.join(HERE, "deals.json"), "w"))
