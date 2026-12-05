#!/usr/bin/env python3
"""Phase A inventory: every literal strength threshold and every style branch
in a rules pack (docs/ROADMAP.md 5.5 step 1; docs/phase-a/fields.md).

Reads the pack through the engine's own compiler (`rbb bid compile`, the JSON
IR), so every comparison is found exactly, not by regex. Writes

  OUT/inventory.tsv   one row per strength-comparison bound (a range a..b is
                      two rows, `form` = range) and per style branch
  OUT/summary.json    the counts, for tracking progress as Phase A PRs land

and prints the counts. Rerun after each Phase A pack PR: the literal count
and the style-branch count are what must fall.

    probes/tools/phase_a_inventory.py --rules ../bridge-common-conventions \
        [--rbb target/release/rbb] [--out docs/phase-a] [--summary-only]

The classification (agreement / judgment / structure / unsure) and the card
field each literal maps to are decided by the CLASSIFY table below: ordered
rules matched on module, call, section, seat, term and value. A site no rule
claims comes out `unsure` with the reason "unclassified"; extend the table,
not the output.
"""

import argparse
import collections
import csv
import json
import os
import re
import subprocess
import sys
import tempfile

# ── What counts as a strength term ────────────────────────────────────
STRENGTH = {
    "hcp", "points", "suit_points", "working_hcp", "wasted_hcp",
    "length_points", "tp", "losers", "controls", "quick_tricks",
}
SEAT_PREFIX = {"me": "us", "shown": "us", "partner": "partner", "lho": "opponent",
               "rho": "opponent", "they": "opponent", "we": "partnership"}
SUITS = {"S", "H", "D", "C"}
STYLE_PATHS = {"general.style": "style", "general.system": "system"}


def is_strength_name(n):
    return n in STRENGTH or (n.startswith("bba_") and n.endswith("_points"))


def path_names(node):
    return [p["name"] for p in node["path"]]


def expr_text(x):
    """The IR expression back as (roughly) the source text."""
    if not isinstance(x, dict):
        return str(x)
    o = x.get("op")
    if o == "int":
        return str(x["value"])
    if o == "path":
        parts = []
        for p in x["path"]:
            s = p["name"]
            if "args" in p:
                s += "(" + ",".join(expr_text(a) for a in p["args"]) + ")"
            parts.append(s)
        return ".".join(parts)
    if o == "arith":
        sym = {"add": "+", "sub": "-", "mul": "*", "div": "/"}.get(x["arith"], x["arith"])
        return f"{expr_text(x['lhs'])}{sym}{expr_text(x['rhs'])}"
    if o == "cmp":
        sym = {"eq": "=", "ne": "!=", "lt": "<", "le": "<=", "gt": ">", "ge": ">="}[x["cmp"]]
        return f"{expr_text(x['lhs'])}{sym}{expr_text(x['rhs'])}"
    if o == "in_range":
        return f"{expr_text(x['expr'])}={expr_text(x['lo'])}..{expr_text(x['hi'])}"
    if o == "and":
        return ", ".join(expr_text(a) for a in x["all"])
    if o == "or":
        return " | ".join("(" + expr_text(a) + ")" for a in x["any"])
    if o == "not":
        return "!" + expr_text(x["expr"])
    if o == "is":
        return f"{expr_text(x['expr'])} is {'not ' if x.get('not') else ''}{x['what']}"
    if o == "call":
        return call_text(x["call"])
    return o


def call_text(c):
    if c is None:
        return ""
    k = c.get("kind")
    if k == "bid":
        st = c["strain"]
        s = st.get("lit") or st.get("var") or st.get("interp") or json.dumps(st)
        return f"{c['level']}{s}"
    if k == "relative":
        return f"{c.get('func')}({c.get('arg')})"
    return {"pass": "P", "double": "X", "redouble": "XX"}.get(k, k if isinstance(k, str) else json.dumps(c))


def walk_nodes(x):
    if isinstance(x, dict):
        yield x
        for v in x.values():
            yield from walk_nodes(v)
    elif isinstance(x, list):
        for v in x:
            yield from walk_nodes(v)


def strength_terms(x):
    """Strength names an expression reads, and the seats it reads them for."""
    terms, seats = [], set()
    for n in walk_nodes(x):
        if n.get("op") == "path":
            names = [p for p in path_names(n) if p not in ("min", "max")]
            if not names:
                continue
            base = names[-1]
            if is_strength_name(base):
                terms.append(base)
                seats.add(SEAT_PREFIX.get(names[0], "us") if len(names) > 1 else "us")
    return terms, seats


def embedded_literal(x):
    """The int operand of a top-level + or - (`25-partner.points.min`)."""
    if isinstance(x, dict) and x.get("op") == "arith" and x.get("arith") in ("add", "sub"):
        for side in ("lhs", "rhs"):
            if x[side].get("op") == "int":
                return x[side]["value"]
        for side in ("lhs", "rhs"):
            v = embedded_literal(x[side])
            if v is not None:
                return v
    return None


def literal_of(x):
    """An int literal, or -x: None when the side is not a plain number."""
    if isinstance(x, dict) and x.get("op") == "int":
        return x["value"]
    return None


def refs(x, names):
    return any(n.get("op") == "path" and path_names(n)[0] in names for n in walk_nodes(x))


# ── Compile ───────────────────────────────────────────────────────────
def bid_files(pack):
    out = []
    for top in ("rules", "conventions"):
        for d, _, fs in os.walk(os.path.join(pack, top)):
            out += [os.path.relpath(os.path.join(d, f), pack) for f in fs if f.endswith(".bid")]
    return sorted(out)


def compile_all(pack, rbb, cache):
    mods = []
    for f in bid_files(pack):
        dst = os.path.join(cache, f.replace("/", "_") + ".json")
        r = subprocess.run([rbb, "bid", "compile", f, "--rules", "."], cwd=pack,
                           capture_output=True, text=True)
        if r.returncode:
            sys.exit(f"bid compile {f}: {r.stderr}")
        open(dst, "w").write(r.stdout)
        mods.append(json.loads(r.stdout))
    return mods


def module_group(file):
    p = file.split("/")
    if p[0] == "rules":
        return p[1]
    return "conv:" + p[1]  # conventions/<category>/<id>/x.bid


# ── Extraction ────────────────────────────────────────────────────────
class Module:
    def __init__(self, ir, pack):
        self.ir = ir
        self.file = ir["file"]
        self.name = ir["name"]
        self.group = module_group(self.file)
        self.lines = open(os.path.join(pack, self.file)).read().split("\n")
        self.params = {p["name"]: p for p in ir.get("params", [])}
        self.style_params = {n: STYLE_PATHS[p["path"]] for n, p in self.params.items()
                             if p.get("path") in STYLE_PATHS}
        self.defines = {d["name"]: d for d in ir.get("defines", [])}
        # the rule line spans: each rule runs to the next rule or context line
        starts = sorted({r["line"] for _, r in self.rules()} |
                        {c["line"] for c in self.contexts()})
        self.span_end = {s: e for s, e in zip(starts, starts[1:] + [len(self.lines) + 1])}

    def contexts(self, cs=None):
        for c in (self.ir.get("contexts", []) if cs is None else cs):
            yield c
            yield from self.contexts(c.get("contexts", []))

    def rules(self):
        for c in self.contexts():
            for r in c.get("rules", []):
                yield c, r

    def define_line(self, name):
        pat = re.compile(r"^\s*define\s+" + re.escape(name) + r"\b")
        for i, l in enumerate(self.lines, 1):
            if pat.match(l):
                return i
        return 0

    def find_line(self, start, needles):
        """The source line in a rule's span holding the comparison."""
        if not start:
            return start
        end = self.span_end.get(start, start + 1)
        for i in range(start, min(end, len(self.lines) + 1)):
            text = self.lines[i - 1].split("#")[0].replace(" ", "")
            if all(n in text for n in needles):
                return i
        return start


def after_text(ctx):
    a = ctx.get("after")
    if not a:
        return ""
    if isinstance(a, list):
        return " / ".join(after_one(x) for x in a)
    return after_one(a)


def after_one(a):
    if isinstance(a, list):
        out = []
        for el in a:
            if isinstance(el, dict) and "call" in el:
                t = call_text(el["call"])
                out.append(f"({t})" if el.get("theirs") else t)
            elif isinstance(el, dict) and len(el) == 1:
                k = next(iter(el))
                out.append(k if el[k] in (True, None) else f"{k}:{json.dumps(el[k])}")
            else:
                out.append(json.dumps(el)[:30])
        return " ".join(out)
    return json.dumps(a)[:60]


def extract(mods, pack):
    sites, styles = [], []
    for ir in mods:
        m = Module(ir, pack)
        param_names = set(m.params)
        # Defines whose body is a number built from params (`nt_max+1`) read
        # the card too.
        num_defines = {n for n, d in m.defines.items()
                       if d["body"].get("op") in ("arith", "path") and refs(d["body"], param_names)}

        def scan(expr, where):
            for n in walk_nodes(expr):
                o = n.get("op")
                if o == "is" and n["expr"].get("op") == "path":
                    pn = path_names(n["expr"])[0]
                    if pn in m.style_params:
                        val = ("not " if n.get("not") else "") + n["what"]
                        src = (m.find_line(where.get("line"), [pn + "is" + val.replace(" ", "")])
                               if where["section"] != "define" else where["line"])
                        styles.append(dict(where, axis=m.style_params[pn], value=val, src_line=src))
                if o == "cmp":
                    sides = [(n["lhs"], n["rhs"], n["cmp"]), (n["rhs"], n["lhs"], FLIP[n["cmp"]])]
                    for term_side, val_side, op in sides:
                        terms, seats = strength_terms(term_side)
                        if not terms or strength_terms(val_side)[0]:
                            continue
                        add_site(where, n, term_side, val_side, op, "cmp", terms, seats)
                        break
                    else:
                        t1, _ = strength_terms(n["lhs"])
                        t2, _ = strength_terms(n["rhs"])
                        if t1 and t2:
                            # `points>=25-partner.points.min`: a combined
                            # threshold with its number on the other side
                            lit = embedded_literal(n["lhs"]) if embedded_literal(n["lhs"]) is not None \
                                else embedded_literal(n["rhs"])
                            if lit is not None:
                                add_site(where, n, n["lhs"], {"op": "int", "value": lit}, n["cmp"],
                                         "combined", t1 + t2, {"partnership"}, term_text=expr_text(n))
                            else:
                                add_site(where, n, n["lhs"], n["rhs"], n["cmp"], "relative", t1 + t2, set())
                        else:
                            length_site(where, n)
                if o == "in_range":
                    terms, seats = strength_terms(n["expr"])
                    if terms:
                        add_site(where, n, n["expr"], n["lo"], "ge", "range", terms, seats)
                        add_site(where, n, n["expr"], n["hi"], "le", "range", terms, seats)
                    elif n["expr"].get("op") == "path" and path_names(n["expr"])[-1] in SUITS:
                        length_site(where, n)

        def add_site(where, node, term_side, val_side, op, form, terms, seats, term_text=None):
            lit = literal_of(val_side)
            if form == "relative":
                vkind = "relative"
            elif lit is not None:
                vkind = "literal"
            elif refs(val_side, param_names | num_defines):
                vkind = "param"
            else:
                vkind = "other"
            term = term_text or expr_text(term_side)
            needles = [re.sub(r"\.(min|max)$", "", path_names(term_side)[0])
                       if term_side.get("op") == "path" else terms[0]]
            if lit is not None:
                needles.append(str(lit))
            line = m.find_line(where.get("line"), needles) if where["section"] != "define" else where["line"]
            seat = ("partnership" if len(seats) > 1 else next(iter(seats), "us"))
            sites.append(dict(where, line=line, rule_line=where.get("line"), term=term, base=terms[0], op=OPS[op],
                              value=lit if lit is not None else expr_text(val_side),
                              vkind=vkind, form=form, seat=seat,
                              cond=expr_text(node)))

        def length_site(where, n):
            # suit lengths: recorded only as candidates; the classifier keeps
            # the agreement ones (6+ in the bid suit of a preempt or weak two)
            if n.get("op") == "in_range":
                lhs, ops = n["expr"], [("ge", n["lo"]), ("le", n["hi"])]
            else:
                lhs, ops = n["lhs"], [(n["cmp"], n["rhs"])]
            if lhs.get("op") != "path":
                return
            names = path_names(lhs)
            names = [x for x in names if x not in ("min", "max")]
            if not names or names[-1] not in SUITS or len(names) > 1:
                return
            for op, v in ops:
                lit = literal_of(v)
                if lit is None or lit < 6:
                    continue
                line = m.find_line(where.get("line"), [names[-1], str(lit)])
                sites.append(dict(where, line=line, rule_line=where.get("line"), term=names[-1], base="length", op=OPS[op],
                                  value=lit, vkind="literal", form="length", seat="us",
                                  cond=expr_text(n)))

        base = dict(module=m.name, group=m.group, file=m.file)
        for name, d in m.defines.items():
            scan(d["body"], dict(base, section="define", line=m.define_line(name),
                                 call="", meaning=f"define {name}", after="", rule_when=""))
        for c in m.contexts():
            if c.get("when"):
                scan(c["when"], dict(base, section="context", line=c["line"], call="",
                                     meaning="context", after=after_text(c), rule_when=""))
        for c, r in m.rules():
            w = dict(base, line=r["line"], call=call_text(r.get("call")),
                     meaning=r.get("explanation", ""), after=after_text(c),
                     rule_when=expr_text(r["when"]) if r.get("when") else "",
                     ctx_when=expr_text(c["when"]) if c.get("when") else "")
            for sec in ("shows", "when", "sets", "prefer", "priority", "converts"):
                if isinstance(r.get(sec), (dict, list)):
                    scan(r[sec], dict(w, section=sec))
    return sites, styles


FLIP = {"eq": "eq", "ne": "ne", "lt": "gt", "le": "ge", "gt": "lt", "ge": "le"}
OPS = {"eq": "=", "ne": "!=", "lt": "<", "le": "<=", "gt": ">", "ge": ">="}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--rules", required=True, help="a checkout of the pack")
    ap.add_argument("--rbb", default=None)
    ap.add_argument("--out", default="docs/phase-a")
    ap.add_argument("--summary-only", action="store_true")
    ap.add_argument("--dump", help="write the raw extraction as JSON here")
    ap.add_argument("--label", help="what the pack is (default: its git branch and commit)")
    a = ap.parse_args()
    here = os.path.dirname(os.path.abspath(__file__))
    root = os.path.abspath(os.path.join(here, "..", ".."))
    rbb = a.rbb or os.path.join(root, "target", "release", "rbb")
    pack = os.path.abspath(a.rules)
    with tempfile.TemporaryDirectory() as cache:
        mods = compile_all(pack, rbb, cache)
    sites, styles = extract(mods, pack)
    if a.dump:
        json.dump({"sites": sites, "styles": styles}, open(a.dump, "w"), indent=0)
    import phase_a_classify as cl  # noqa: E402  (next to this script)
    label = a.label
    if not label:
        r = subprocess.run(["git", "-C", pack, "log", "-1", "--format=%h %D"], capture_output=True, text=True)
        label = r.stdout.strip() or os.path.basename(pack)
    cl.report(mods, sites, styles, label, a.out, a.summary_only)


if __name__ == "__main__":
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    main()
