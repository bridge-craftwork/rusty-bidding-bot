#!/usr/bin/env python3
"""Survey of Brill's explanation texts in the daily field PBNs, and how much
of it `rbb_engine::meanings::parse` reads.

Texts are the [Note] lines of `.rbb-cache/brill/<day>/*-field.pbn` (every
robot's explanations are in there; texts led by another robot's name or by
"Rusty:" are left out, "Brill:" is stripped, a doubled text counts once).
Counts are by occurrence in the notes and by distinct text.

    probes/tools/brill_meanings_survey.py --bin target/release/examples/meanings_survey \
        --out .rbb-cache/brill/meanings-survey.md [--save-json after.json]

The report quotes Brill's texts: it is gitignored, never commit it.
"""
import argparse, collections, glob, json, os, re, subprocess, sys

ROOTS = [
    os.path.expanduser("~/Library/Application Support/launchd-jobs/brill-daily/repo/.rbb-cache/brill"),
    ".rbb-cache/brill",
]
OTHERS = re.compile(r"^(Rusty|BEN|BBOBen|BENCB|Lia|RoboBridge|Meadowlark|DownTwo|BRL|MortyAI|MortyAINovel|"
                    r"BBAZBridge|Jethro|WBridge\d*|PowerShark|BrilliaNN|Pidgin|CardBot|OpenBridge|"
                    r"Defending|Redoublet)\d*:")


def collect(roots):
    seen_files, counts = set(), collections.Counter()
    for r in roots:
        for f in sorted(glob.glob(r + "/*/*.pbn")):
            k = (f.split("/")[-2], os.path.basename(f))
            if k in seen_files:
                continue
            seen_files.add(k)
            for line in open(f, errors="replace"):
                m = re.match(r'\[Note "\d+:(.*)"\]\s*$', line)
                if not m:
                    continue
                t = m.group(1).strip()
                if OTHERS.match(t):
                    continue
                t = re.sub(r"^Brill:\s*", "", t)
                t = re.sub(r"^Board: \d+, Hand: \S+ :: ", "", t)
                # doubled "X Brill: X"
                if " Brill: " in t:
                    a, b = t.split(" Brill: ", 1)
                    t = b if b else a
                if t:
                    counts[t] += 1
    return counts


def run(binpath, texts):
    p = subprocess.run([binpath], input="\n".join(texts) + "\n", capture_output=True, text=True)
    out = p.stdout.split("\n")[: len(texts)]
    return out


IDENT = re.compile(r"[A-Za-z_][A-Za-z_0-9]*")
FORMS = [
    ("bracketed expression [..|..]", lambda t: bool(re.search(r"\[[^\]]*(>=|<=|==|\|)[^\]]*\]", t))),
    (" :: expression", lambda t: " :: " in t),
    (" - expression", lambda t: " - " in t),
    (" — natural and/or text", lambda t: " — " in t),
    ("robot standard S=..,HCP=..", lambda t: bool(re.search(r"\bHCP=\d", t))),
]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--save-json")
    a = ap.parse_args()
    counts = collect(ROOTS)
    texts = list(counts)
    res = run(a.bin, texts)
    read = {t: bool(r.strip()) for t, r in zip(texts, res)}
    if a.save_json:
        json.dump({t: r for t, r in zip(texts, res)}, open(a.save_json, "w"))
    tot_occ = sum(counts.values())
    L = ["# Brill explanation texts survey", "",
         f"{len(texts)} distinct texts, {tot_occ} occurrences (notes of the field PBNs, other robots left out).", ""]
    ro = sum(c for t, c in counts.items() if read[t])
    rd = sum(1 for t in texts if read[t])
    L += [f"Read by `meanings::parse`: {rd}/{len(texts)} distinct ({100*rd/len(texts):.1f}%), "
          f"{ro}/{tot_occ} occurrences ({100*ro/tot_occ:.1f}%).", "",
          "## By form", "", "| form | distinct | occ | read distinct | read occ |", "|---|---|---|---|---|"]
    for name, f in FORMS:
        ts = [t for t in texts if f(t)]
        L.append(f"| {name} | {len(ts)} | {sum(counts[t] for t in ts)} | {sum(read[t] for t in ts)} | "
                 f"{sum(counts[t] for t in ts if read[t])} |")
    # predicate vocabulary: identifiers in expression-ish texts
    voc, vocd = collections.Counter(), collections.Counter()
    for t in texts:
        exprish = re.search(r"(>=|<=|==|\||\w\()", t) or " :: " in t or " — " in t or " - " in t
        if not exprish:
            continue
        ids = set(i.lower() for i in IDENT.findall(re.sub(r"'[^']*'", "", t)))
        for i in ids:
            voc[i] += counts[t]
            vocd[i] += 1
    L += ["", "## Vocabulary (identifiers in expression-style texts), by occurrence", "",
          "| word | occ | distinct texts |", "|---|---|---|"]
    for w, c in voc.most_common(120):
        L.append(f"| {w} | {c} | {vocd[w]} |")
    unread = [(counts[t], t) for t in texts if not read[t]]
    unread.sort(reverse=True)
    L += ["", "## Most frequent texts nothing is read from", ""]
    for c, t in unread[:60]:
        L.append(f"- {c}: `{t[:200]}`")
    open(a.out, "w").write("\n".join(L) + "\n")
    print(f"distinct {len(texts)}, occ {tot_occ}; read distinct {rd} ({100*rd/len(texts):.1f}%), occ {ro} ({100*ro/tot_occ:.1f}%)")


main()
