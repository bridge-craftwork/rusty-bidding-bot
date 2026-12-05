"""mkben.py START COUNT OUT.ben [--undoubled-only]
Writes BEN game.py .ben boards (deal line, auction line) for deals[START:START+COUNT]:
each deal undoubled, then doubled by the next opponent after the final bid."""
import json, sys, os
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
HERE = os.environ.get("BENPLAY_DIR", os.path.join(ROOT, ".rbb-cache", "ben-play-doubled"))
deals = json.load(open(os.path.join(HERE, "deals.json")))
start, count, outp = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
undbl_only = "--undoubled-only" in sys.argv
with open(outp, "w") as f:
    for d in deals[start:start + count]:
        calls = d["calls"]
        last = d["last"]
        variants = [calls]
        if not undbl_only:
            variants.append(calls[:last + 1] + ["X", "P", "P", "P"])
        for v in variants:
            f.write(d["deal"] + "\n")
            f.write(f'{d["dealer"]} {d["vul"]} ' + " ".join(v) + "\n")
