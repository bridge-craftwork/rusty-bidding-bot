#!/usr/bin/env python3
"""Where a generic rule outranks a convention's own follow-ups (Rick,
2026-12-14: "where a convention defines specific follow-up meanings, its
rules must outrank the generic standard/system rules in that auction").

Soloway broke this: responder-rebids' generic 4M/3M/3NT/Pass sat at
priority 2 after 1H-2S-2NT, above soloway.bid's priority 1, so the
generic rules made responder's second call. This sweep finds every such
place the engine can show, by asking it (`rbb bid rules --json`), not by
reading `.bid` files.

    probes/tools/conv_priority_sweep.py --rules ../bridge-common-conventions \\
        --compare all50.json --out .rbb-cache/conv-priority [--card 21GF-DEFAULT \\
        --card 21GF-GIB] [--workers 4] [--only soloway,jacoby-2nt] [--top 3000]

Run it through ./cpu-gate.sh (it starts `--workers` rbb processes). With
an rbb that has `bid rules --batch`, each worker is one process that
loads the rules once (seconds for the whole sweep); otherwise one
process a position (~0.4 s each).

**Modules.** `rbb bid skills --json` gives every module's `kind` (the
module's own header): `convention` and `defence` are conventions,
`system` and `judgement` generic. Nothing is hard-coded.

**Positions.** Two sources, deduplicated:

1. Every `after` alternative of every convention module (`rbb bid
   compile`), written out as concrete auctions: suit variables `x y z`
   (any suit), `M` (a major), `m` (a minor), all assignments the
   context's top-level `is` / `is not` conditions allow; `(*)` as pass
   and double; named patterns (`define auction`) from the source text;
   a context whose `when` reads the seat also from third seat (two
   leading passes). Illegal auctions are dropped.
2. The most frequent prefixes of our auctions in a compare JSON
   (`--compare`, `--top`), with the card of the side to call. This
   reaches the `when`-only contexts (asked keycards, answered transfer)
   no `after` names.

Every position is weighted by how often our auctions in the compare JSON
reach it (leading passes ignored for enumerated positions).

**Ownership.** A convention owns a position when one of our side's last
two non-pass calls was read by one of its rules (the review `bid rules`
prints first): its follow-ups. The `after` lines supply positions, not
owners: at its entry (1NT P, before the transfer) a convention's call
competes with natural ones by design. `--entry` counts them too.

**Offenders.** At an owned position where the owning convention has
candidates, a generic candidate ranked above the convention's best
candidate. `prio`: its priority is higher than that rule's (the Soloway
case); `descr`: same or lower priority, ahead on descriptiveness.

**Leaks.** Generic candidates ranked below all of the convention's,
grouped by rule: fallbacks that still apply in the convention's
auctions (base.bid's "runout, our best known fit" after an artificial
2NT the convention answers).

**Read as a higher rule.** With `--compare`, our calls there that one
rule made and partner reads by another, higher one (`read_as`), grouped
by the pair of rules, those across modules first: a call whose
announced meaning the hand may break (Thorvald's round robin 2026-12:
a three-card raise read as four, a LOTT jump read as game values).

Output in `--out`: `positions.jsonl` (cache of the engine's answers,
reused on rerun with the same rules unless `--fresh`), `offenders.json`,
`report.md`. `--check` exits nonzero when there are `prio` offenders
(`--fail-on descr` to include the other tier). For CI, `--baseline FILE`
(written by `--write-baseline`) holds the accepted offenders, keyed by
module and explanation rather than line; with it `--check` fails only on
new priority-tier offenders that give the convention's own call another
meaning or may hold the same hands (`overlap`: the simple atoms of both
`shows`, hcp, points and suit lengths, intersect). Everything else, the
descriptiveness tier and the leaks, goes to `$GITHUB_STEP_SUMMARY`.
"""
import argparse
import collections
import concurrent.futures as cf
import hashlib
import itertools
import json
import os
import re
import subprocess
import sys

SUITS = "CDHS"
STRAINS = ["C", "D", "H", "S", "NT"]
CONV_KINDS = {"convention", "defence"}
GENERIC_KINDS = {"system", "judgement"}


# ── auctions ─────────────────────────────────────────────────────────────

def call_rank(c):
    """(level, strain index) of a bid, None otherwise."""
    m = re.fullmatch(r"([1-7])(C|D|H|S|NT)", c)
    if not m:
        return None
    return int(m.group(1)), STRAINS.index(m.group(2))


def legal(calls):
    """Is the auction legal and not over?"""
    last_bid = None  # (rank, index)
    last_bid_idx = None
    doubled = redoubled = False
    passes = 0
    for i, c in enumerate(calls):
        if passes >= 3 and last_bid is not None:
            return False
        if passes >= 4:
            return False
        if c == "P":
            passes += 1
            continue
        if c == "X":
            if last_bid is None or doubled or (i - last_bid_idx) % 2 == 0:
                return False
            doubled = True
        elif c == "XX":
            if not doubled or redoubled or (i - last_bid_idx) % 2 == 1:
                return False
            redoubled = True
        else:
            r = call_rank(c)
            if r is None or (last_bid is not None and r <= last_bid):
                return False
            last_bid, last_bid_idx = r, i
            doubled = redoubled = False
        passes = 0
    if last_bid is not None and passes >= 3:
        return False
    if passes >= 4:
        return False
    return True


def pbn_call(c):
    """Engine JSON call to PBN."""
    if c == "Pass":
        return "P"
    if c == "Double":
        return "X"
    if c == "Redouble":
        return "XX"
    if isinstance(c, dict) and "Bid" in c:
        b = c["Bid"]
        s = {"Clubs": "C", "Diamonds": "D", "Hearts": "H", "Spades": "S", "NoTrump": "NT"}[b["strain"]]
        return f"{b['level']}{s}"
    return str(c)


# ── modules and their `after` positions ─────────────────────────────────

def run(cmd, cwd):
    return subprocess.run(cmd, cwd=cwd, capture_output=True, text=True)


def inventory(rbb, cwd, rules):
    out = run([rbb, "bid", "skills", "--json", "--rules", rules], cwd)
    if out.returncode:
        sys.exit(f"bid skills failed: {out.stderr}")
    return {m["name"]: m for m in json.loads(out.stdout)["modules"]}


TOKEN = re.compile(r"\(?\s*[^\s()]+\s*\)?")


def parse_define_auctions(files):
    """`define auction name = A | B   when ...` from the source text, as
    lists of (theirs, call) segments; `systems` dropped."""
    defs = {}
    for f in files:
        try:
            text = open(f).read()
        except OSError:
            continue
        for line in text.splitlines():
            m = re.match(r"\s*define\s+auction\s+(\w+)\s*=\s*(.*)", line)
            if not m:
                continue
            body = m.group(2).split("#")[0]
            body = re.split(r"\s+when\s+", body)[0]
            alts = []
            for alt in body.split("|"):
                segs = []
                for tok in re.findall(r"\([^)]*\)|\S+", alt):
                    if tok == "systems":
                        continue
                    theirs = tok.startswith("(")
                    tok = tok.strip("()").split(":")[0]
                    segs.append(("named", tok) if re.fullmatch(r"[a-z][a-z_0-9]*", tok) and not theirs
                                else (theirs, tok))
                alts.append(segs)
            defs[m.group(1)] = alts
    return defs


def seg_from_ir(s):
    """One IR segment to (theirs, token) with a token as written."""
    c = s["call"]
    k = c["kind"]
    if k == "pass":
        tok = "P"
    elif k == "double":
        tok = "X"
    elif k == "redouble":
        tok = "XX"
    elif k == "any":
        tok = "*"
    elif k == "named":
        return ("named", c["name"])
    elif k == "bid":
        st = c["strain"]
        st = st.get("lit") or st.get("var")
        tok = f"{c['level']}{st}"
    else:
        tok = "?"
    return (s["theirs"], tok)


def expand_named(segs, defs, depth=0):
    """Named patterns written out (they stand at the start of an
    alternative, but may appear anywhere)."""
    out = [[]]
    for s in segs:
        if s[0] == "named":
            alts = defs.get(s[1])
            if not alts or depth > 4:
                return []
            subs = []
            for a in alts:
                subs.extend(expand_named(a, defs, depth + 1))
            out = [o + sub for o in out for sub in subs]
        else:
            out = [o + [s] for o in out]
    return out


def var_constraints(when):
    """Top-level `v is S` / `v is not w` conditions of a context's when."""
    eqs, neqs = [], []
    if not when:
        return eqs, neqs
    parts = when["all"] if when.get("op") == "and" else [when]
    for p in parts:
        if p.get("op") != "is":
            continue
        e = p.get("expr", {})
        if e.get("op") != "path" or len(e["path"]) != 1 or e["path"][0].get("args"):
            continue
        v = e["path"][0]["name"]
        what = p.get("what")
        if not isinstance(what, str):
            continue
        (neqs if p.get("not") else eqs).append((v, what))
    return eqs, neqs


def reads_seat(when):
    s = json.dumps(when or {})
    return '"seat"' in s or '"passed_hand"' in s


def domain(v):
    if v == "M":
        return "HS"
    if v == "m":
        return "CD"
    return SUITS


FULL_STARS = 3


def concrete_auctions(segs, eqs, neqs):
    """Every legal auction a segment list stands for. An opponent's `(*)` stands for a pass or a
    double. Up to FULL_STARS of them every combination is written out; with more (a relay, where
    every call of theirs is `(*)`: the positions would double at every step) only all passes and
    each auction with exactly one double. A double changes nothing in the rules asked about
    there, so one stands for the others."""
    vars_ = []
    for _, tok in segs:
        m = re.fullmatch(r"[1-7]([xyzMm])", tok)
        if m and m.group(1) not in vars_:
            vars_.append(m.group(1))
    out = set()
    for vals in itertools.product(*[domain(v) for v in vars_]):
        a = dict(zip(vars_, vals))
        ok = True
        for v, w in eqs:
            if v in a and w in "CDHS" and a[v] != w:
                ok = False
            if v in a and w in a and a[v] != a[w]:
                ok = False
            if v in a and w in ("major", "minor"):
                if (a[v] in "HS") != (w == "major"):
                    ok = False
        for v, w in neqs:
            if v in a and w in a and a[v] == a[w]:
                ok = False
            if v in a and w in "CDHS" and a[v] == w:
                ok = False
        # distinct letters naming suits we bid in a context are usually
        # different suits; the when says so, and the engine checks it.
        if not ok:
            continue
        options = []
        stars = []
        full = sum(1 for _, t in segs if t == "*") <= FULL_STARS
        for theirs, tok in segs:
            if tok == "*":
                options.append(["P", "X"] if full else ["P"])
                stars.append(len(options) - 1)
                continue
            m = re.fullmatch(r"([1-7])([xyzMm])", tok)
            if m:
                options.append([m.group(1) + a[m.group(2)]])
            elif re.fullmatch(r"[1-7]N", tok):
                options.append([tok[0] + "NT"])
            else:
                options.append([tok])
        for pick in itertools.product(*options):
            for one in ([None] if full else [None] + stars):
                calls = list(pick)
                if one is not None:
                    calls[one] = "X"
                if legal(calls):
                    out.add(" ".join(calls))
    return out


def module_positions(rbb, cwd, rules, mods, only):
    """{auction: set(owner modules)} from convention modules' `after`."""
    files = [m["file"] for m in mods.values()]
    files = [f if os.path.isabs(f) else os.path.join(cwd, f) for f in files]
    defs = parse_define_auctions(files)
    pos = collections.defaultdict(set)
    for name, m in mods.items():
        if m["kind"] not in CONV_KINDS or (only and name not in only):
            continue
        out = run([rbb, "bid", "compile", m["file"], "--rules", rules], cwd)
        if out.returncode:
            print(f"compile {name}: {out.stderr.strip()[:200]}", file=sys.stderr)
            continue
        ir = json.loads(out.stdout)

        def walk(ctxs, outer_when=None):
            for c in ctxs:
                when = c.get("when")
                eqs, neqs = var_constraints(when)
                e2, n2 = var_constraints(outer_when)
                eqs, neqs = eqs + e2, neqs + n2
                for alt in c.get("after") or []:
                    segs = [seg_from_ir(s) for s in alt]
                    for full in expand_named(segs, defs):
                        for auc in concrete_auctions(full, eqs, neqs):
                            pos[auc].add(name)
                            if reads_seat(when) or reads_seat(outer_when):
                                pos[("P P " + auc).strip()].add(name)
                walk(c.get("contexts", []), when)

        walk(ir["contexts"])
    return pos


# ── corpus weights ──────────────────────────────────────────────────────

def corpus_prefixes(path):
    """Counter of (card, auction prefix) over our auctions, and of the
    same with leading passes stripped (for enumerated positions)."""
    d = json.load(open(path))
    exact = collections.Counter()
    stripped = collections.Counter()
    for b in d["boards"]:
        calls = [pbn_call(c) for c in b.get("ours") or []]
        for i in range(len(calls)):
            pre = calls[:i]
            # the side to call: dealer's side when i is even
            card = b.get("ns_card") if i % 2 == 0 else b.get("ew_card")
            if b.get("dealer") in ("East", "West"):
                card = b.get("ew_card") if i % 2 == 0 else b.get("ns_card")
            key = " ".join(pre)
            exact[(card, key)] += 1
            j = 0
            while j < len(pre) and pre[j] == "P":
                j += 1
            stripped[(card, " ".join(pre[j:]))] += 1
    return exact, stripped


# ── asking the engine ───────────────────────────────────────────────────

def summarise(d, rules):
    """The parts of a `bid rules --json` listing the sweep reads."""
    if "error" in d:
        return {"error": str(d["error"])[:300]}
    cands = []
    for c in d.get("candidates", []):
        r = c["rule"]
        cands.append({
            "rank": c["rank"], "call": c["call"], "module": r["module"],
            "where": f"{os.path.relpath(r['file'], rules) if not r['file'].startswith('/') else r['file']}:{r['line']}",
            "priority": c["priority"], "descr": c.get("descriptiveness"),
            "expl": c.get("explanation"), "artificial": c.get("artificial"),
            "shows": c.get("shows_resolved"),
        })
    steps = []
    for k in d.get("knowledge") or []:
        st = k.get("step") or {}
        r = st.get("rule") or {}
        steps.append({"call": pbn_call(st.get("call")), "module": r.get("module")})
    return {"candidates": cands, "steps": steps}


def ask(rbb, cwd, rules, card, auction):
    """One position, one rbb process (an rbb without `bid rules --batch`)."""
    cmd = [rbb, "bid", "rules", "--json", "--rules", rules, "-c", card]
    if auction:
        cmd += ["-a", auction]
    out = run(cmd, cwd)
    if out.returncode:
        return {"error": out.stderr.strip()[:300]}
    return summarise(json.loads(out.stdout), rules)


def has_batch(rbb, cwd):
    out = run([rbb, "bid", "rules", "--help"], cwd)
    return "--batch" in out.stdout


def ask_batch(rbb, cwd, rules, todo):
    """Many positions through one `rbb bid rules --batch` process: yields
    ((card, auction), result) in input order."""
    lines = "".join(json.dumps({"auction": auc, "card": card, "id": i}) + "\n"
                    for i, (card, auc) in enumerate(todo))
    out = subprocess.run([rbb, "bid", "rules", "--batch", "--rules", rules],
                         cwd=cwd, input=lines, capture_output=True, text=True)
    if out.returncode:
        raise SystemExit(f"bid rules --batch failed: {out.stderr.strip()[:300]}")
    for line in out.stdout.splitlines():
        d = json.loads(line)
        yield todo[d["id"]], summarise(d, rules)


def rules_signature(rules):
    h = hashlib.sha1()
    for root, _, files in sorted(os.walk(rules)):
        if "/.git" in root:
            continue
        for f in sorted(files):
            if f.endswith(".bid") or f.endswith(".toml"):
                p = os.path.join(root, f)
                h.update(p.encode())
                h.update(open(p, "rb").read())
    return h.hexdigest()[:12]


# ── analysis ────────────────────────────────────────────────────────────

def owners_from_steps(steps, kinds):
    """Convention modules that made one of our side's last two non-pass
    calls."""
    n = len(steps)
    owners = set()
    seen = 0
    for i in range(n - 2, -1, -2):  # partner, me, partner, ...
        if steps[i]["call"] == "P":
            continue
        m = steps[i]["module"]
        if m and kinds.get(m) in CONV_KINDS:
            owners.add(m)
        seen += 1
        if seen == 2:
            break
    return owners


ATOM = re.compile(r"^(hcp|points|[SHDC])\s*(>=|<=|=)\s*(\d+)(?:\.\.(\d+))?$")


def box(shows):
    """A rule's `shows` as ranges of hcp, points and the suit lengths, from
    its simple atoms (`hcp>=12`, `S=4`, `H=3..5`); None when it has a
    disjunction. Atoms of any other kind are left out, so the box may be
    larger than the rule: an overlap found here is possible, not proved."""
    if shows is None or not str(shows).strip() or str(shows).strip() == "true":
        return {}
    if "|" in shows:
        return None
    b = {}
    for atom in shows.split(","):
        m = ATOM.match(atom.strip())
        if not m:
            continue
        k, op, x, y = m.group(1), m.group(2), int(m.group(3)), m.group(4)
        lo, hi = b.get(k, (0, 99))
        if op == ">=":
            lo = max(lo, x)
        elif op == "<=":
            hi = min(hi, x)
        else:
            lo, hi = max(lo, x), min(hi, int(y) if y else x)
        b[k] = (lo, hi)
    return b


def overlap(a, b):
    """Could one hand satisfy both shows? True, False, or None (unknown)."""
    if str(a).strip() == "false" or str(b).strip() == "false":
        return False
    ba, bb = box(a), box(b)
    if ba is None or bb is None:
        return None
    for k in set(ba) | set(bb):
        lo = max(ba.get(k, (0, 99))[0], bb.get(k, (0, 99))[0])
        hi = min(ba.get(k, (0, 99))[1], bb.get(k, (0, 99))[1])
        if lo > hi:
            return False
    return True


def baseline_key(o):
    """An offender independent of line numbers: owner, and each rule's
    module and explanation."""
    g, b = o["generic"], o["best"]
    return "|".join([o["owner"], g["module"], g["call"], g["expl"] or "", b["module"], b["expl"] or ""])


def analyse(results, kinds, enum_pos, weight_of, entry=False):
    offenders = []  # one per (position, owner, generic rule)
    leaks = []
    for (card, auction), res in results.items():
        if "error" in res:
            continue
        cands = res["candidates"]
        owners = owners_from_steps(res["steps"], kinds)
        if entry:
            owners |= set(enum_pos.get(auction, ()))
        w = weight_of(card, auction)
        for c in sorted(owners):
            mine = [x for x in cands if x["module"] == c]
            if not mine:
                continue
            best = min(mine, key=lambda x: x["rank"])
            for g in cands:
                if kinds.get(g["module"]) not in GENERIC_KINDS:
                    continue
                if g["rank"] < best["rank"]:
                    tier = "prio" if g["priority"] > best["priority"] else "descr"
                    same = [x for x in mine if x["call"] == g["call"]]
                    # a convention rule below it that the same hand may hold
                    ov = [overlap(g.get("shows"), x.get("shows")) for x in mine if x["rank"] > g["rank"]]
                    offenders.append({
                        "card": card, "auction": auction, "owner": c, "weight": w,
                        "tier": tier, "generic": g, "best": best,
                        # the convention gives this very call a meaning of
                        # its own, and the generic one is how partner reads it
                        "same_call": same[0]["where"] if same else None,
                        "overlap": True if True in ov else (None if None in ov else False),
                    })
                elif g["rank"] > max(x["rank"] for x in mine):
                    leaks.append({"card": card, "auction": auction, "owner": c,
                                  "weight": w, "generic": g})
    return offenders, leaks


def read_as_pairs(compare, mods, rules):
    """Our calls in a compare JSON made by one rule and read by partner by
    another, higher one (`read_as`): grouped by (chosen, read) rule."""
    root = os.path.basename(os.path.normpath(rules))
    kind_of = {}
    for m in mods.values():
        f = m["file"]
        kind_of[f.split(root + "/", 1)[-1]] = (m["name"], m["kind"])

    def rel(path):
        f, _, line = path.rpartition(":")
        f = f.split(root + "/", 1)[-1]
        return f, line

    d = json.load(open(compare))
    by = collections.defaultdict(list)
    for b in d["boards"]:
        calls = [pbn_call(c) for c in b.get("ours") or []]
        for r in b.get("read_as") or []:
            cf_, cl = rel(r["chosen"])
            rf, rl = rel(r["read"])
            key = (f"{cf_}:{cl}", f"{rf}:{rl}")
            by[key].append({"auction": " ".join(calls[:r["index"]]), "call": r["call"],
                            "chosen_priority": r["chosen_priority"], "read_priority": r["read_priority"],
                            "board": f"{b['scenario']}:{b['board']}", "card": b.get("ns_card")})
    rows = []
    for (chosen, read), xs in by.items():
        cm = kind_of.get(chosen.rsplit(":", 1)[0], ("?", "?"))
        rm = kind_of.get(read.rsplit(":", 1)[0], ("?", "?"))
        ex = collections.Counter(x["auction"] for x in xs).most_common(1)[0][0]
        rows.append({"chosen": chosen, "read": read, "n": len(xs),
                     "chosen_module": cm[0], "chosen_kind": cm[1],
                     "read_module": rm[0], "read_kind": rm[1],
                     "call": xs[0]["call"], "prio": f"{xs[0]['chosen_priority']} -> {xs[0]['read_priority']}",
                     "example": ex})
    rows.sort(key=lambda r: -r["n"])
    return rows


def report(offenders, leaks, out, top, read_as=None):
    lines = ["# Generic rules ranked above a convention's follow-ups", ""]
    for tier, title in (("prio", "By priority (the Soloway case)"),
                        ("descr", "By descriptiveness (same or lower priority)")):
        rows = [o for o in offenders if o["tier"] == tier]
        lines += [f"## {title}: {len(rows)} (position, rule) pairs", ""]
        by = collections.defaultdict(list)
        for o in rows:
            by[(o["owner"], o["generic"]["where"])].append(o)
        groups = sorted(by.items(), key=lambda kv: (not any(o["same_call"] for o in kv[1]),
                                                   -sum(o["weight"] for o in kv[1]), kv[0]))
        lines.append("| convention | generic rule | call | prio vs conv | same call | positions | weight | example (card: auction → generic over convention) |")
        lines.append("|---|---|---|---|---|---|---|---|")
        for (owner, where), os_ in groups[:top]:
            ex = max(os_, key=lambda o: o["weight"])
            g, b = ex["generic"], ex["best"]
            sc = next((o["same_call"] for o in os_ if o["same_call"]), "")
            lines.append(
                f"| {owner} | {where} | {g['call']} \"{g['expl']}\" | {g['priority']} vs {b['priority']} | {sc} "
                f"| {len(os_)} | {sum(o['weight'] for o in os_)} | {ex['card']}: `{ex['auction'] or '(opening)'}` "
                f"→ {g['call']} over {b['call']} ({b['where']}) |")
        lines.append("")
    lines += ["## Leaks: generic rules below all of the convention's", ""]
    by = collections.defaultdict(list)
    for l in leaks:
        by[(l["owner"], l["generic"]["where"])].append(l)
    groups = sorted(by.items(), key=lambda kv: (-sum(o["weight"] for o in kv[1]), kv[0]))
    lines.append("| convention | generic rule | call | prio | positions | weight | example |")
    lines.append("|---|---|---|---|---|---|---|")
    for (owner, where), ls in groups[:top]:
        ex = max(ls, key=lambda o: o["weight"])
        g = ex["generic"]
        lines.append(f"| {owner} | {where} | {g['call']} \"{g['expl']}\" | {g['priority']} | {len(ls)} "
                     f"| {sum(o['weight'] for o in ls)} | {ex['card']}: `{ex['auction']}` |")
    if read_as:
        lines += ["", "## Read as a higher rule (compare JSON `read_as`)", "",
                  "Our calls made by one rule and read by partner by another, higher one: the hand "
                  "may break what partner hears. Across modules first.", "",
                  "| calls | call | chosen | read as | priority | example |", "|---|---|---|---|---|---|"]
        ordered = sorted(read_as, key=lambda r: (r["chosen_module"] == r["read_module"], -r["n"]))
        for r in ordered[:top]:
            lines.append(f"| {r['n']} | {r['call']} | {r['chosen']} ({r['chosen_kind']}) | {r['read']} ({r['read_kind']}) "
                         f"| {r['prio']} | `{r['example']}` |")
    open(os.path.join(out, "report.md"), "w").write("\n".join(lines) + "\n")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--rbb", default="target/release/rbb")
    ap.add_argument("--cwd", default=".", help="directory rbb runs in")
    ap.add_argument("--rules", required=True, help="pack checkout (relative to --cwd or absolute)")
    ap.add_argument("--card", action="append", help="cards (default 21GF-DEFAULT, 21GF-GIB)")
    ap.add_argument("--compare", help="compare JSON for weights and corpus positions")
    ap.add_argument("--top", type=int, default=3000, help="corpus prefixes to ask about")
    ap.add_argument("--only", help="convention modules, comma-separated")
    ap.add_argument("--workers", type=int, default=int(os.environ.get("RBB_CPUS", "4")))
    ap.add_argument("--out", required=True)
    ap.add_argument("--fresh", action="store_true")
    ap.add_argument("--entry", action="store_true",
                    help="also count a position as the convention's when its `after` names it "
                         "(its entry positions: mostly the convention's own first call against "
                         "natural alternatives, not follow-ups)")
    ap.add_argument("--dry-run", action="store_true", help="count the positions, ask nothing")
    ap.add_argument("--report-top", type=int, default=80)
    ap.add_argument("--check", action="store_true",
                    help="exit 1 on priority-tier offenders (with --baseline: new ones that share "
                         "the convention's call or may overlap its hands)")
    ap.add_argument("--fail-on", default="prio", choices=["prio", "descr"])
    ap.add_argument("--baseline", help="JSON of accepted offenders (written by --write-baseline)")
    ap.add_argument("--write-baseline", help="write the offenders found as the accepted baseline")
    a = ap.parse_args()
    cards = a.card or ["21GF-DEFAULT", "21GF-GIB"]
    only = set(a.only.split(",")) if a.only else None
    os.makedirs(a.out, exist_ok=True)
    cwd = os.path.abspath(a.cwd)
    rbb = a.rbb if os.path.isabs(a.rbb) else os.path.join(cwd, a.rbb)
    rules_abs = a.rules if os.path.isabs(a.rules) else os.path.join(cwd, a.rules)

    mods = inventory(rbb, cwd, a.rules)
    kinds = {n: m["kind"] for n, m in mods.items()}
    enum_pos = module_positions(rbb, cwd, a.rules, mods, only)
    print(f"{len(enum_pos)} positions from convention `after` lines", file=sys.stderr)

    exact = stripped = collections.Counter()
    if a.compare:
        exact, stripped = corpus_prefixes(a.compare)

    def weight_of(card, auction):
        if (card, auction) in exact:
            return exact[(card, auction)]
        return stripped.get((card, auction), 0)

    queries = set()
    for auc in enum_pos:
        for card in cards:
            queries.add((card, auc))
    if a.compare:
        common = [k for k, _ in exact.most_common() if k[0] in cards]
        for k in common[:a.top]:
            queries.add(k)

    if a.dry_run:
        per = collections.Counter(m for ms in enum_pos.values() for m in ms)
        for m, k in per.most_common():
            print(f"{k:6} {m}")
        print(f"{len(queries)} queries")
        return
    sig = rules_signature(rules_abs)
    cache_path = os.path.join(a.out, "positions.jsonl")
    results = {}
    if os.path.exists(cache_path) and not a.fresh:
        for line in open(cache_path):
            r = json.loads(line)
            if r.get("sig") == sig:
                results[(r["card"], r["auction"])] = r["result"]
    todo = sorted(q for q in queries if q not in results)
    print(f"{len(queries)} positions to ask, {len(todo)} not cached", file=sys.stderr)
    with open(cache_path, "a") as cache:
        def keep(i, key, res):
            results[key] = res
            cache.write(json.dumps({"sig": sig, "card": key[0], "auction": key[1], "result": res}) + "\n")
            if i % 500 == 0:
                print(f"  {i}/{len(todo)}", file=sys.stderr)

        if todo and has_batch(rbb, cwd):
            # One engine per worker, the positions split between them.
            chunks = [todo[k::a.workers] for k in range(a.workers)]
            with cf.ThreadPoolExecutor(a.workers) as ex:
                futs = [ex.submit(lambda c: list(ask_batch(rbb, cwd, a.rules, c)), c) for c in chunks if c]
                i = 0
                for f in cf.as_completed(futs):
                    for key, res in f.result():
                        i += 1
                        keep(i, key, res)
        else:
            with cf.ThreadPoolExecutor(a.workers) as ex:
                futs = {ex.submit(ask, rbb, cwd, a.rules, card, auc): (card, auc) for card, auc in todo}
                for i, f in enumerate(cf.as_completed(futs), 1):
                    keep(i, futs[f], f.result())
    results = {k: v for k, v in results.items() if k in queries}
    offenders, leaks = analyse(results, kinds, enum_pos, weight_of, a.entry)
    if only:
        offenders = [o for o in offenders if o["owner"] in only]
        leaks = [l for l in leaks if l["owner"] in only]
    read_as = read_as_pairs(a.compare, mods, rules_abs) if a.compare else None
    json.dump({"offenders": offenders, "leaks": leaks, "read_as": read_as},
              open(os.path.join(a.out, "offenders.json"), "w"), indent=1)
    report(offenders, leaks, a.out, a.report_top, read_as)
    n = collections.Counter(o["tier"] for o in offenders)
    print(f"offenders: {dict(n)}; leaks: {len(leaks)}; report {os.path.join(a.out, 'report.md')}")
    if a.write_baseline:
        accepted = {}
        for o in offenders:
            k = baseline_key(o)
            e = accepted.setdefault(k, {"tier": o["tier"], "example": f"{o['card']}: {o['auction']}",
                                        "generic": o["generic"]["where"], "convention": o["best"]["where"],
                                        "positions": 0, "why": ""})
            e["positions"] += 1
        json.dump({"note": "Accepted offenders of probes/tools/conv_priority_sweep.py (rusty-bidding-bot): "
                           "keyed by owner|generic module|call|explanation|convention module|explanation. "
                           "Fill `why` when you accept a new one.",
                   "accepted": dict(sorted(accepted.items()))},
                  open(a.write_baseline, "w"), indent=1)
        print(f"baseline: {len(accepted)} entries -> {a.write_baseline}")
    known = set()
    if a.baseline:
        known = set(json.load(open(a.baseline))["accepted"])
    fresh = [o for o in offenders if baseline_key(o) not in known]
    tiers = ["prio", "descr"] if a.fail_on == "descr" else ["prio"]
    failing = [o for o in fresh if o["tier"] in tiers
               and (not a.baseline or o["same_call"] or o["overlap"])]
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a") as f:
            f.write("## Convention follow-ups over generic rules\n\n")
            f.write(f"{len(offenders)} offenders ({dict(n)}), {len(fresh)} not in the baseline, "
                    f"{len(failing)} failing; {len(leaks)} leaks (report only).\n\n")
            if fresh:
                f.write("| tier | fails | convention | position | generic rule | over | same call | overlap |\n|---|---|---|---|---|---|---|---|\n")
                for o in sorted(fresh, key=lambda o: (o not in failing, o["tier"], o["owner"]))[:200]:
                    g, b = o["generic"], o["best"]
                    f.write(f"| {o['tier']} | {'yes' if o in failing else ''} | {o['owner']} | {o['card']}: `{o['auction']}` "
                            f"| {g['where']} {g['call']} (p{g['priority']}) | {b['where']} {b['call']} (p{b['priority']}) "
                            f"| {o['same_call'] or ''} | {o['overlap']} |\n")
    if a.check:
        for o in failing[:50]:
            g, b = o["generic"], o["best"]
            print(f"::error::{o['owner']}: {o['card']} `{o['auction']}`: {g['where']} {g['call']} (p{g['priority']}) "
                  f"outranks {b['where']} {b['call']} (p{b['priority']})")
        sys.exit(1 if failing else 0)


if __name__ == "__main__":
    main()
