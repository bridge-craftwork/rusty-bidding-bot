"""Phase A classification: the kind of each strength literal (agreement /
judgment / structure / unsure), the card field it maps to, and the style
branches' analysis. Called by phase_a_inventory.py, which holds the
extraction; this file holds the decisions, so the tables here are what to
edit when a classification is wrong.

How a literal becomes a field
-----------------------------
A threshold is a cut between two bands: `hcp>=16` and `hcp<=15` are the same
cut, 16. Within one role (the module and the round of our side's bidding:
the opening, an overcall, a first response or advance, a rebid, later) and
one measure (HCP, total points, support points, suit points), every literal
becomes its cut, and each distinct (role, measure, cut) of the agreement kind
becomes ONE proposed field. Its value is the floor of the upper band when any
site uses the cut as a floor, else the top of the lower band; each site then
reads it as `>=F`, `<=F-1`, `=F`. That is how the same agreement seen from
several rules (the style copies, the context copies, every opening's reverse
at 17) lands on one field.
"""

import collections
import csv
import json
import os
import re

# ── Module groups: the PR groups of Phase A step 2 ────────────────────
PR_GROUP = {}
for _g, _mods in {
    "openings": "base strong-openings reverse-flannery benjamin flannery four-nt-opening french-2d "
                "gambling-3nt mini-roman multi namyats polish-two-suiters precision-2d wilkosz kokish",
    "preempts": "preempts weak-two-responses mccabe",
    "notrump": "notrump-base minor-transfers nt-interference nt-splinter puppet-1nt super-accept "
               "superaccept-doubleton two-nt-minors two-nt-responses choice-of-games stayman "
               "jacoby-transfers texas-transfers smolen minor-suit-stayman",
    "responses": "responses inverted-minors transfer-walsh soloway weak-jump-shifts",
    "rebids": "rebids responder-rebids fit game-force nmf-after-2nt two-way-nmf xyz fourth-suit-forcing "
              "checkback new-minor-forcing gazzilli wolff ingberman",
    "majors": "bergen drury game-tries jacoby-2nt jump-raises splinters modified-jacoby-2nt roudi "
              "impossible-2s",
    "competitive": "overcalls two-suited-overcalls vs-1nt cappelletti multi-landy dont meckwell suction "
                   "ghestem vs-preempts advances balancing their-1nt-overcall after-interference "
                   "vs-takeout-double transfers-after-double rubensohl lebensohl fit-showing-jumps "
                   "raptor sandwich-nt western-cue total-tricks vs-multi",
    "doubles": "takeout-double penalty-doubles maximal-doubles responsive-doubles support-doubles "
               "snapdragon lead-directing-doubles sos-redouble scrambling-2nt",
    "slam": "dopi-ropi kickback minorwood over-3nt rkcb-1430 serious-3nt slam-catch slam-entry spiral "
            "blackwood gerber pick-a-slam exclusion control-bids",
}.items():
    for _m in _mods.split():
        PR_GROUP[_m] = _g

# Existing int fields of the vocabulary (settings/*.toml) and their defaults
# (None: no default; today's literal becomes it).
EXISTING = {
    "general.min_hcp_open": 12, "general.min_hcp_respond": 6,
    "notrump.one_nt.range_min": 15, "notrump.one_nt.range_max": 17,
    "notrump.two_nt.range_min": 20, "notrump.two_nt.range_max": 21,
    "notrump.three_nt.range_min": 26, "notrump.three_nt.range_max": 27,
    "overcalls.one_level_min": 8, "overcalls.one_level_max": 16,
    "overcalls.two_level_min": 12, "overcalls.two_level_max": 17,
    "nt_overcalls.direct.range_min": 15, "nt_overcalls.direct.range_max": 18,
    "nt_overcalls.balance.range_min": 12, "nt_overcalls.balance.range_max": 15,
    "two_level.two_clubs.min_hcp": None,
    "two_level.two_diamonds.min_hcp": None, "two_level.two_diamonds.max_hcp": None,
    "two_level.two_hearts.min_hcp": None, "two_level.two_hearts.max_hcp": None,
    "two_level.two_spades.min_hcp": None, "two_level.two_spades.max_hcp": None,
    "two_level.two_diamonds.min_length": None, "two_level.two_hearts.min_length": None,
    "two_level.two_spades.min_length": None,
    "major_openings.two_nt_response_range_min": None, "major_openings.two_nt_response_range_max": None,
    "minor_openings.one_club.one_nt_range_min": None, "minor_openings.one_club.one_nt_range_max": None,
    "minor_openings.one_club.two_nt_range_min": None, "minor_openings.one_club.two_nt_range_max": None,
    "minor_openings.one_diamond.one_nt_range_min": None, "minor_openings.one_diamond.one_nt_range_max": None,
    "minor_openings.one_diamond.two_nt_range_min": None, "minor_openings.one_diamond.two_nt_range_max": None,
    "vs_to_double.two_nt_raise_majors.range_min": None, "vs_to_double.two_nt_raise_majors.range_max": None,
}

GAME_CALLS = {"3N", "4H", "4S", "5C", "5D", "4M", "5m", "4y", "4x", "4z", "5x", "5y", "5z"}
SLAM_RE = re.compile(r"^[67]")


def measure(s):
    """The measure a literal is on: hcp, points (hcp+length), tp, suit_points..."""
    if s["form"] == "length":
        return "length"
    if s["form"] == "combined":
        return "combined"
    t = s["term"]
    t = re.sub(r"\b(me|shown)\.", "", t)
    t = re.sub(r"\.(min|max)\b", "", t)
    t = re.sub(r"tp\([^)]*\)", "tp", t)
    if t in ("hcp+length_points", "length_points+hcp"):
        return "points"
    if t == "points":
        return "total_points"
    return t


def cut_of(op, v):
    """(cut, side): the floor of the upper band and which side of it the site is."""
    return {">=": (v, "min"), ">": (v + 1, "min"), "<=": (v + 1, "max"), "<": (v, "max"),
            "=": (v, "eq")}.get(op, (v, "ne"))


def stage(s):
    """The round of our side's bidding: open (no one has bid), direct (they
    opened, we have not bid), r1 (one bid of ours before: a response, an
    advance, an overcaller's answer), r2 (two: a rebid), later; any when the
    rule's auction is given another way."""
    a = s.get("after") or ""
    toks = a.split(" / ")[0].split()
    if not toks:
        return "open" if "opening" in (s.get("ctx_when") or "") else "any"
    ours = [t for t in toks if not t.startswith("(") and t not in ("P", "any")]
    return {0: "direct", 1: "r1", 2: "r2"}.get(len(ours), "later")


# Proposed field prefixes (the vocabulary's sections), by module.
SECTION = {
    "base": "openings.one_level", "strong-openings": "openings.strong",
    "preempts": "preempts", "weak-two-responses": "preempts.weak_two_responses",
    "weak-jump-shifts": "responses.weak_jump_shift", "responses": "responses",
    "rebids": "rebids.opener", "responder-rebids": "rebids.responder",
    "overcalls": "overcalls", "two-suited-overcalls": "overcalls.two_suited",
    "vs-preempts": "vs_preempts", "advances": "advances", "balancing": "balancing",
    "after-interference": "after_interference", "takeout-double": "doubles.takeout",
    "penalty-doubles": "doubles.penalty", "vs-takeout-double": "vs_to_double",
    "their-1nt-overcall": "after_interference.their_1nt", "notrump-base": "notrump.responses",
    "nt-interference": "notrump.interference", "minor-transfers": "notrump.minor_transfers",
    "transfer-walsh": "responses.transfer_walsh", "vs-1nt": "competitive.vs_1nt",
    "transfers-after-double": "vs_to_double.transfers", "rubensohl": "competitive.rubensohl",
    "vs-multi": "competitive.vs_multi", "reverse-flannery": "openings.reverse_flannery",
    "slam-entry": "slam.entry", "over-3nt": "slam.over_3nt", "cappelletti": "competitive.cappelletti",
    "multi-landy": "competitive.multi_landy", "two-nt-minors": "notrump.two_nt_minors",
    "super-accept": "notrump.super_accept", "superaccept-doubleton": "notrump.super_accept_doubleton",
    "two-nt-responses": "notrump.two_nt_responses",
}


def field_prefix(s):
    if s["group"].startswith("conv:"):
        # a convention's own numbers are its treatments (`<id>:<name>`)
        parts = s["file"].split("/")
        return f"{parts[1]}/{parts[2]}:"
    return SECTION.get(s["module"], s["module"].replace("-", "_"))


# ── Kind ──────────────────────────────────────────────────────────────
JUDGMENT_WORDS = re.compile(r"\bcompet\w*|\bsacrific\w*|\baccepts?\b|\bdeclines?\b|\bto play\b|\bsign[- ]?off\b|\bsigns off\b")
JUDGMENT_MODULES = {"total-tricks", "penalty-doubles", "slam-entry", "over-3nt", "slam-catch",
                    "serious-3nt", "kickback", "rkcb-1430", "spiral", "pick-a-slam"}
OPENING_MODULES = {"base", "strong-openings", "preempts", "reverse-flannery"}


def classify(s):
    """(kind, reason) of one literal bound."""
    mod, call, sec, seat, meas = s["module"], s["call"], s["section"], s["seat"], measure(s)
    st = stage(s)
    text = (s.get("meaning") or "").lower()
    if s["form"] == "length":
        return "agreement", "suit length of a preempt or weak jump"
    if sec in ("prefer", "priority"):
        return "judgment", "ranking between candidates"
    if meas.startswith("bba_"):
        return "judgment", "BBA's valuation count opposite 1NT (invite/game)"
    if seat == "partnership" or meas.startswith("we."):
        return "judgment", "combined values: a game or slam threshold"
    if seat == "opponent":
        return "judgment", "what the opponents hold"
    if seat == "partner":
        return "structure", "reads partner's shown range: follows the field of partner's call"
    if sec == "context":
        return "structure", "a context gate on our own values"
    if sec == "define":
        if mod in JUDGMENT_MODULES or "slam" in s["meaning"] or "values" in s["meaning"]:
            return "judgment", "a named judgment test (define)"
        return "unsure", "a define used by several rules: agreement or judgment depends on its users"
    if meas in ("losers", "quick_tricks", "controls"):
        if mod in OPENING_MODULES or st == "open":
            return "unsure", f"{meas} in an opening: part of the opening's definition, or valuation judgment"
        return "judgment", f"{meas}: a valuation test, not an announced range"
    if mod in JUDGMENT_MODULES:
        return "judgment", "slam or competitive judgment module"
    if sec == "when":
        if call == "P":
            return "judgment", "a pass gated on our values"
        return "unsure", "a private `when` gate on our values: an unannounced split (judgment) or part of the call's range"
    # shows, our own hand
    if call == "P":
        if st == "open":
            return "structure", "no opening: the complement of the opening floor"
        return "judgment", "pass: declines or stops"
    if call in ("X", "XX"):
        if "penalty" in text or "business" in text or "to play" in text:
            return "judgment", "penalty double"
        if st in ("direct", "open", "r1"):
            return "agreement", "the strength a double announces"
        return "unsure", "a later double: an announced range or competitive judgment"
    if SLAM_RE.match(call or ""):
        return "judgment", "bids a slam"
    if JUDGMENT_WORDS.search(text):
        return "judgment", "competes, accepts, declines or signs off: " + JUDGMENT_WORDS.search(text).group(0)
    if s["group"].startswith("conv:") and mod != "splinters":
        return "agreement", "range of a convention's call"
    if st in ("open", "direct"):
        return "agreement", "opening or overcall range"
    if call in GAME_CALLS:
        if s.get("closed"):
            if st == "r1":
                return "agreement", "a described game response with a closed range"
            if re.match(r"^(game|to play|signs?)\b", text):
                return "judgment", "places the contract at game (a range, but the meaning is the placement)"
            if re.search(r"\d+\s*[-+]", text) and "game" not in text:
                return "agreement", "a described rebid at game level with a stated range"
            return "unsure", "a game rebid with a closed range: a described rebid (agreement) or game judgment"
        if st == "r1" and s["side"] == "max":
            return "agreement", "the top of a preemptive game response"
        return "judgment", "a game bid on a floor: places the contract"
    if st == "r1":
        return "agreement", "response or advance range"
    if st == "any":
        return "agreement", "range of a call in a named auction"
    return "agreement", "rebid band"


# ── Partner reads: which field a partner-seat literal follows ─────────
NT_MODULES = {"notrump-base", "stayman", "jacoby-transfers", "texas-transfers", "smolen",
              "minor-suit-stayman", "minor-transfers", "super-accept", "superaccept-doubleton",
              "nt-splinter", "puppet-1nt", "nt-interference", "choice-of-games"}


def partner_follow(s):
    v, t = s["value"], s["term"]
    if not isinstance(v, int):
        return ""
    first = (s.get("after") or "").split(" / ")[0].split()
    opened = first[0] if first else ""
    if opened == "1N" or (not opened and s["module"] in NT_MODULES):
        if ".min" in t and v in (14, 15, 16):
            return "notrump.one_nt.range_min" + {14: "-1", 15: "", 16: "+1"}[v]
        if ".max" in t and v in (16, 17, 18):
            return "notrump.one_nt.range_max" + {16: "-1", 17: "", 18: "+1"}[v]
    if opened == "2N":
        if ".min" in t and v in (19, 20, 21):
            return "notrump.two_nt.range_min" + {19: "-1", 20: "", 21: "+1"}[v]
        if ".max" in t and v in (20, 21, 22):
            return "notrump.two_nt.range_max" + {20: "-1", 21: "", 22: "+1"}[v]
    if ".min" in t and v in (11, 12, 13) and re.match(r"^1[CDHSxyzMm]$", opened or ""):
        return "general.min_hcp_open" + {11: "-1", 12: "", 13: "+1"}[v]
    return ""


# ── Fields ────────────────────────────────────────────────────────────
STAGE_WORD = {"open": "opening", "direct": "direct", "r1": "second_call", "r2": "rebid",
              "later": "later", "any": ""}
MEASURE_SLUG = {"hcp": "hcp", "points": "points", "total_points": "total_points", "tp": "support_points",
                "suit_points": "suit_points", "length": "length", "working_hcp": "working_hcp",
                "losers": "losers", "controls": "controls", "quick_tricks": "quick_tricks"}
STOP = set("""a an the or and of with in to no four five six seven eight three two one card cards
plus hcp points total balanced spades hearts diamonds clubs his her their our for not is at on x y z
m it by after up from more than less any game forcing""".split())


def slug(text):
    t = re.sub(r"\{[^}]*\}", "", text.lower())
    t = re.sub(r"[^a-z0-9 ]+", " ", t)
    words = [w for w in t.split() if w not in STOP and not re.match(r"^\d", w)]
    return "_".join(words[:3]) or "band"


def call_key(s):
    """Openings are one agreement per opening bid, overcalls one per level:
    their fields are keyed by the call; every other role by the cut alone."""
    st, call = stage(s), s["call"] or ""
    if st == "open" and call:
        return "open_" + call.lower().replace("(", "_").replace(")", "")
    if s["module"] == "overcalls" and st == "direct" and call[:1].isdigit():
        return f"level_{call[0]}"
    return ""


def existing_field(prefix, st, meas, cut, ss):
    """The existing card field this cut is, when there is one."""
    mod = ss[0]["module"]
    calls = {s["call"] for s in ss}
    if meas not in ("hcp", "points", "total_points", "length"):
        return ""
    if mod == "base" and st == "open" and cut == 12 and meas == "points":
        return "general.min_hcp_open"
    if mod == "strong-openings":
        if calls & {"2N"} and cut in (20, 22):
            return "notrump.two_nt.range_min" if cut == 20 else "notrump.two_nt.range_max"
        if calls & {"3N"} and cut in (25, 26, 28):
            return "notrump.three_nt.range_min" if cut != 28 else "notrump.three_nt.range_max"
        if calls & {"2C"} and cut >= 19 and all(s["side"] == "min" for s in ss):
            return "two_level.two_clubs.min_hcp"
    if mod == "preempts" and meas == "hcp" and calls & {"2D", "2H", "2S"} and st == "open":
        suit = {"2D": "two_diamonds", "2H": "two_hearts", "2S": "two_spades"}
        if len(calls) > 1:
            return ""
        c = next(iter(calls))
        if cut <= 6 and all(s["side"] == "min" for s in ss):
            return f"two_level.{suit[c]}.min_hcp"
        if cut in (10, 11) and all(s["side"] == "max" for s in ss):
            return f"two_level.{suit[c]}.max_hcp"
    if mod == "preempts" and meas == "length" and st == "open" and len(calls) == 1 and \
            next(iter(calls)) in ("2D", "2H", "2S") and all(s["side"] in ("min", "eq") for s in ss):
        return "two_level." + {"2D": "two_diamonds", "2H": "two_hearts", "2S": "two_spades"}[next(iter(calls))] + ".min_length"
    if mod == "responses" and st == "r1" and cut == 6 and all(s["side"] == "min" for s in ss):
        return "general.min_hcp_respond"
    if mod == "overcalls" and st == "direct" and meas == "hcp":
        lv = {s["call"][:1] for s in ss}
        if lv == {"1"} and cut == 8 and all(s["side"] == "min" for s in ss):
            return "overcalls.one_level_min"
    return ""


def assign_fields(lit):
    """One field per (role, measure, cut) of the agreement and unsure sites."""
    groups = collections.defaultdict(list)
    for s in lit:
        if s["kind"] in ("agreement", "unsure"):
            groups[(field_prefix(s), stage(s), call_key(s), measure(s), s["cut"])].append(s)
        elif s["kind"] == "structure" and s["seat"] == "partner":
            f = partner_follow(s)
            if f:
                s["field"], s["field_status"] = re.split(r"[+-]", f)[0], "follows"
                s["expr"] = f"{s['op']}{f}"
    used = collections.Counter()
    seen = set()
    for (prefix, st, ck, meas, cut), ss in sorted(groups.items(), key=lambda kv: str(kv[0])):
        robot_only = not any("default" in x.get("robots", ROBOTS) for x in ss)
        floors = [s for s in ss if s["side"] in ("min", "eq")]
        mean = ck or collections.Counter(slug(s["meaning"]) for s in (floors or ss)).most_common(1)[0][0]
        existing = existing_field(prefix, st, meas, cut, ss)
        top = not floors
        if existing:
            name, status = existing, "existing"
            top = existing.endswith(("_max", "max_hcp"))
        else:
            joiner = "" if prefix.endswith(":") else "."
            stw = "" if ck.startswith("open_") else STAGE_WORD.get(st, st)
            base = f"{prefix}{joiner}{stw + '.' if stw else ''}{mean}"
            tail = f"{MEASURE_SLUG.get(meas, meas)}_{'max' if top else 'min'}"
            name = f"{base}.{tail}"
            if name in seen:
                name = f"{base}_{cut - 1 if top else cut}.{tail}"
            seen.add(name)
            status = "robot-only" if robot_only else "new"
        default = cut - 1 if top else cut
        for s in ss:
            s["field"], s["field_status"], s["default"] = name, status, default
            d = s["value"] - default
            s["expr"] = f"{s['op']}{name}" + ("" if d == 0 else f"{d:+d}")


# ── Style branches ────────────────────────────────────────────────────
STYLES = ["default", "standard", "bba", "gib"]
ROBOTS = ["default", "standard", "bba", "gib", "brill"]
ROBOT_STYLE = {"default": "default", "standard": "standard", "bba": "bba", "gib": "gib", "brill": "default"}


def robots_of(tests):
    """The robot cards a rule fires for, from its top-level style tests:
    default (unset style: 21GF-DEFAULT, the BEN card), standard, bba (BBA's
    card), gib (21GF-GIB), brill (the Brill card: default style, system brill)."""
    on = set(ROBOTS)
    for t in tests:
        w = t.split()
        axis, neg, v = w[0], len(w) == 4, w[-1]
        if axis == "system":
            on &= {r for r in ROBOTS if (r == "brill") == (v == "brill")} if not neg else \
                {r for r in ROBOTS if not (r == "brill" and v == "brill")}
        elif axis in ("style", "gstyle"):
            on &= {r for r in ROBOTS if (ROBOT_STYLE[r] == v) != neg}
    return frozenset(on)


def rule_robots(mods):
    from phase_a_inventory import expr_text
    out = {}
    for ir in mods:
        def walk(cs, inherited):
            for c in cs:
                tests = inherited + [t for t in conj_list(c.get("when"), expr_text) if STYLE_ONLY.match(t)]
                for r in c.get("rules", []):
                    own = [t for t in conj_list(r.get("when"), expr_text) + conj_list(r.get("shows"), expr_text)
                           if STYLE_ONLY.match(t)]
                    out[(ir["file"], r["line"])] = robots_of(tests + own)
                walk(c.get("contexts", []), tests)
        walk(ir.get("contexts", []), [])
    return out


def robots_label(rs):
    if set(rs) == set(ROBOTS):
        return "all"
    return ",".join(r for r in ROBOTS if r in rs) or "none"


def fires_for(axis, value):
    neg = value.startswith("not ")
    v = value[4:] if neg else value
    if axis == "system":
        return "all but Brill" if neg else "Brill"
    return ",".join(s for s in STYLES if (s == v) != neg)


STYLE_TEST = re.compile(r"\b(style|gstyle|rstyle|system|nmfsys) is (not )?\w+")


def conjuncts(expr):
    t = STYLE_TEST.sub("", expr or "")
    return sorted(p.strip() for p in t.split(", ") if p.strip())


# A branch whose difference is how the hand is valued against partner's
# range (BBA's counts, `hcp>=25-partner.hcp.min` against `strength>=game`)
# is judgment: Phase C's primitives, with the robot's valuation a parameter.
VALUATION = re.compile(r"\bstrength\b|-partner\.|bba_\w+_points|\bwe\.(hcp|points)")
STYLE_ONLY = re.compile(r"^(style|gstyle|rstyle|system|nmfsys) is (not )?\w+$")


def conj_list(expr, expr_text, drop_style=False):
    """The top-level conjuncts of an expression, as text."""
    if not expr:
        return []
    if expr.get("op") == "and":
        out = []
        for x in expr["all"]:
            out += conj_list(x, expr_text, drop_style)
        return out
    t = expr_text(expr)
    return [] if drop_style and STYLE_ONLY.match(t) else [t]


def numberless(parts):
    return sorted(re.sub(r"\b\d+\b", "#", p) for p in parts)


def style_set(text):
    """The robot cards a rule fires for, from the style tests in its text
    (its own `when` and its context's): a subset of default, standard,
    bba, gib; and Brill (general.system=brill, which rides on default)."""
    on = set(STYLES)
    brill = {True, False}
    for m in STYLE_TEST.finditer(text or ""):
        word = m.group(0).split()
        axis, neg, v = word[0], len(word) == 4, word[-1]
        if axis == "system":
            brill &= {v == "brill"} if not neg else {v != "brill"}
        elif axis in ("style", "gstyle"):
            on &= {x for x in STYLES if (x == v) != neg}
    cards = sorted(on, key=STYLES.index)
    if brill == {True}:
        return "Brill" if "default" in on else "none"
    if brill == {False}:
        return ",".join(cards) + " (not Brill)"
    return ",".join(cards) + (",Brill" if "default" in on else "")


def analyse_styles(mods, styles):
    """Each style branch against its sibling rules (same module, auction and
    call, another style):
      duplicate   identical once the style test goes;
      values      only numbers differ: reduces to int card fields;
      extra-test  one side adds conditions the other lacks: reduces to a
                  card field that switches the extra test (a bool or int);
      rewritten   both sides have conditions of their own: a different
                  treatment (an enum treatment or a convention field);
      only-here   the call exists only under this style: a convention field;
      block       a context or a define: every rule under it."""
    from phase_a_inventory import expr_text, call_text, after_text
    by_rule = collections.defaultdict(list)
    rule_key = {}
    rule_tops = {}
    ctx_rules = {}
    for ir in mods:
        for c, r in iter_rules(ir):
            cw = " ".join(conj_list(c.get("when"), expr_text, drop_style=True))
            key = (ir["file"], after_text(c), cw, call_text(r.get("call")))
            parts = conj_list(r.get("shows"), expr_text) + conj_list(r.get("when"), expr_text) + \
                conj_list(c.get("when"), expr_text)
            tops = [p for p in parts if STYLE_ONLY.match(p)]
            kept = sorted(p for p in parts if not STYLE_ONLY.match(p))
            by_rule[key].append((r["line"], kept, style_set(", ".join(tops)), r.get("explanation", "")))
            rule_tops[(ir["file"], r["line"])] = (tops, parts)
            rule_key[(ir["file"], r["line"])] = key
        for c in iter_contexts(ir):
            ctx_rules[(ir["file"], c["line"])] = count_rules(c)
    rows = []
    for st in styles:
        row = dict(module=st["module"], file=st["file"], line=st.get("src_line", st["line"]),
                   rule_line=st["line"], section=st["section"], after=st.get("after", ""),
                   call=st.get("call", ""), meaning=st.get("meaning", ""), axis=st["axis"],
                   value=st["value"], fires_for=fires_for(st["axis"], st["value"]), pairs=[])
        key = rule_key.get((st["file"], st["line"]))
        if st["section"] in ("define", "context") or key is None:
            row["verdict"] = "block"
            row["differs"] = ("a define: every rule that uses it" if st["section"] == "define"
                              else f"a context: the {ctx_rules.get((st['file'], st['line']), '?')} rules under it")
            rows.append(row)
            continue
        tops, parts = rule_tops[(st["file"], st["line"])]
        test = re.compile(r"\b\w*(style|system|nmfsys) is " + re.escape(st["value"]) + r"$")
        if not any(test.search(t) for t in tops):
            row["verdict"] = "inline"
            inside = [p for p in parts if re.search(r"(style|system|nmfsys) is " + re.escape(st["value"]) + r"\b", p)]
            row["differs"] = "a disjunct switched inside the rule: " + "; ".join(x[:160] for x in inside[:2])
            rows.append(row)
            continue
        mine_rec = [x for x in by_rule[key] if x[0] == st["line"]][0]
        mine = mine_rec[1]
        row["rule_fires_for"] = mine_rec[2]
        sibs = [x for x in by_rule[key] if x[0] != st["line"] and x[2] != mine_rec[2]]
        if not sibs:
            row["verdict"] = "only-here"
            row["differs"] = "no sibling for this call: it exists only under this style"
            rows.append(row)
            continue
        best = None
        for l, other, oset, expl in sibs:
            a, b = set(mine) - set(other), set(other) - set(mine)
            if not a and not b:
                kind = 0
            elif numberless(sorted(a)) == numberless(sorted(b)):
                kind = 1
            elif not a or not b:
                kind = 2
            else:
                kind = 3
            rank = (kind, expl != mine_rec[3], len(a) + len(b))
            if best is None or rank < best[0]:
                best = (rank, l, sorted(a), sorted(b), oset)
        (kind, _, _), l, a, b, oset = best
        row["verdict"] = ["duplicate", "values", "extra-test", "rewritten"][kind]
        if kind >= 2 and any(VALUATION.search(x) for x in a + b):
            row["verdict"] = "valuation"
        row["sibling"], row["sibling_fires_for"] = l, oset
        for x in a:
            for y in b:
                if re.sub(r"\b\d+\b", "#", x) == re.sub(r"\b\d+\b", "#", y):
                    row["pairs"].append((x, y))
                    break
        txt = ""
        if a:
            txt += f"[{mine_rec[2]}] " + "; ".join(x[:70] for x in a[:3]) + (" ..." if len(a) > 3 else "")
        if b:
            txt += (" | " if txt else "") + f"[{oset}, line {l}] " + "; ".join(x[:70] for x in b[:3]) + (
                " ..." if len(b) > 3 else "")
        row["differs"] = f"vs line {l}: " + (txt or "identical apart from the style test")
        rows.append(row)
    return rows


def robot_overrides(lit, style_rows, rrob):
    """Where a style branch differs from its sibling in numbers only (a whole
    rule, or some conjuncts of it), the robot's value for the field of the
    default rule's literal: field -> {robots: value}. A robot-only field
    whose every site is matched this way is `absorbed`: it disappears into
    the default field's override."""
    by_rule = collections.defaultdict(list)
    for s in lit:
        by_rule[(s["file"], s["rule_line"])].append(s)
    matched = set()
    for row in style_rows:
        if not row.get("pairs") or "sibling" not in row:
            continue
        r1, r2 = (row["file"], row["rule_line"]), (row["file"], row["sibling"])
        rob1, rob2 = rrob.get(r1, frozenset()), rrob.get(r2, frozenset())
        if "default" in rob1 and "default" not in rob2:
            d, o, x_is_d = r1, r2, True
        elif "default" in rob2 and "default" not in rob1:
            d, o, x_is_d = r2, r1, False
        else:
            continue
        orob = rrob.get(o, frozenset()) - rrob.get(d, frozenset())
        for x, y in row["pairs"]:
            dx, ox = (x, y) if x_is_d else (y, x)
            ds = [t for t in by_rule[d] if t["cond"] in dx]
            os_ = [t for t in by_rule[o] if t["cond"] in ox]
            for a, b in zip(sorted(ds, key=lambda t: (dx.find(t["cond"]), t["op"])),
                            sorted(os_, key=lambda t: (ox.find(t["cond"]), t["op"]))):
                if not orob:
                    continue
                if a.get("field") and measure(a) == measure(b) and a["op"] == b["op"] and a["value"] != b["value"]:
                    ov = a.setdefault("overrides", {})
                    ov[robots_label(orob)] = a["default"] + (b["value"] - a["value"])
                    b["absorbed_into"] = a["field"]
                    matched.add(id(b))
    # a robot-only field all of whose sites were matched is absorbed
    fields = collections.defaultdict(list)
    for s in lit:
        if s.get("field_status") == "robot-only":
            fields[s["field"]].append(s)
    for f, ss in fields.items():
        if all(id(s) in matched for s in ss):
            for s in ss:
                s["field_status"] = "absorbed"
    out = collections.defaultdict(dict)
    for s in lit:
        for k, v in s.get("overrides", {}).items():
            if k == "none":
                continue
            out[s["field"]][k] = v
    return out


def iter_contexts(ir):
    def ctxs(cs):
        for c in cs:
            yield c
            yield from ctxs(c.get("contexts", []))
    yield from ctxs(ir.get("contexts", []))


def count_rules(c):
    return len(c.get("rules", [])) + sum(count_rules(x) for x in c.get("contexts", []))


def iter_rules(ir):
    def ctxs(cs):
        for c in cs:
            yield c
            yield from ctxs(c.get("contexts", []))
    for c in ctxs(ir.get("contexts", [])):
        for r in c.get("rules", []):
            yield c, r


# ── Report ────────────────────────────────────────────────────────────
COLUMNS = ["row", "module", "pr_group", "file", "line", "section", "after", "call", "meaning",
           "term", "op", "value", "seat", "form", "kind", "reason", "field", "field_status",
           "default", "expr", "robots", "robot_values"]


def keep_length(s):
    """Suit lengths count only as agreement ranges: 6+ in the bid suit of a
    weak two, a preempt, a weak jump overcall or a weak jump shift."""
    if s["section"] != "shows" or s["seat"] != "us":
        return False
    call = s["call"] or ""
    if not re.match(r"^[2-5][SHDCxyzMmtuvw]$", call):
        return False
    text = (s.get("meaning") or "").lower()
    if not any(k in text for k in ("weak", "preempt", "pre-empt")):
        return False
    return call[1] == s["term"] or call[1] not in "SHDC"


def report(mods, sites, styles, pack, out, summary_only):
    bounds = collections.defaultdict(set)
    for s in sites:
        if s["vkind"] == "literal" and s["section"] == "shows":
            bounds[(s["file"], s["rule_line"], measure(s))].add(cut_of(s["op"], s["value"])[1])
    lit, prm, rel = [], [], []
    for s in sites:
        if s["vkind"] == "literal":
            if s["form"] == "length" and not keep_length(s):
                continue
            lit.append(s)
        elif s["vkind"] in ("param", "other"):
            prm.append(s)
        else:
            rel.append(s)
    rrob = rule_robots(mods)
    for s in lit:
        s["robots"] = rrob.get((s["file"], s["rule_line"]), frozenset(ROBOTS)) \
            if s["section"] not in ("define", "context") else frozenset(ROBOTS)
        s["cut"], s["side"] = cut_of(s["op"], s["value"])
        sides = bounds.get((s["file"], s["rule_line"], measure(s)), set())
        s["closed"] = ("min" in sides and "max" in sides) or "eq" in sides
        s["kind"], s["reason"] = classify(s)
        s["pr_group"] = PR_GROUP.get(s["module"], "other")
    assign_fields(lit)
    style_rows = analyse_styles(mods, styles)
    overrides = robot_overrides(lit, style_rows, rrob)
    summary = summarise(lit, prm, rel, styles, style_rows)
    summary["headline"]["pack"] = pack
    print(json.dumps(summary["headline"], indent=1))
    if summary_only:
        return
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, "inventory.tsv"), "w", newline="") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(COLUMNS)
        for i, s in enumerate(sorted(lit, key=lambda s: (s["pr_group"], s["file"], s["line"], s["term"], s["op"])), 1):
            w.writerow([f"L{i}", s["module"], s["pr_group"], s["file"], s["line"], s["section"],
                        s["after"], s["call"], s["meaning"], s["term"], s["op"], s["value"],
                        s["seat"], s["form"], s["kind"], s["reason"], s.get("field", ""),
                        s.get("field_status", ""), s.get("default", ""), s.get("expr", ""),
                        robots_label(s["robots"]),
                        "; ".join(f"{k}={v}" for k, v in sorted(s.get("overrides", {}).items()) if k != "none")])
        for i, r in enumerate(sorted(style_rows, key=lambda r: (r["file"], r["line"])), 1):
            w.writerow([f"S{i}", r["module"], PR_GROUP.get(r["module"], "other"), r["file"], r["line"],
                        r["section"], r["after"], r["call"], r["meaning"], r["axis"], "is", r["value"],
                        "", "style", "style-" + r["verdict"], r["differs"], "", "", "", "",
                        r.get("rule_fires_for", r["fires_for"]), ""])
        for i, s in enumerate(sorted(prm, key=lambda s: (s["file"], s["line"])), 1):
            w.writerow([f"P{i}", s["module"], PR_GROUP.get(s["module"], "other"), s["file"], s["line"],
                        s["section"], s["after"], s["call"], s["meaning"], s["term"], s["op"],
                        s["value"], s["seat"], s["form"], "reads-card", "already reads a param or a define of one",
                        "", "", "", "", "", ""])
    json.dump(summary, open(os.path.join(out, "summary.json"), "w"), indent=1)
    write_fields_md(lit, style_rows, summary, field_table(lit), os.path.join(out, "fields.md"))


def field_table(lit):
    fields = collections.OrderedDict()
    for s in sorted(lit, key=lambda s: (s["pr_group"], s.get("field") or "")):
        if s.get("field_status") not in ("new", "existing", "robot-only", "absorbed"):
            continue
        f = fields.setdefault(s["field"], dict(field=s["field"], status=s["field_status"],
                                               default=s["default"], pr_group=s["pr_group"],
                                               measure=measure(s), kinds=collections.Counter(),
                                               sites=[], calls=collections.Counter(), overrides={},
                                               robots=set()))
        f["overrides"].update(s.get("overrides", {}))
        f["robots"] |= set(s["robots"])
        if s.get("absorbed_into"):
            f["absorbed_into"] = s["absorbed_into"]
        f["kinds"][s["kind"]] += 1
        f["sites"].append(f"{s['file']}:{s['line']}")
        f["calls"][s["call"]] += 1
    for f in fields.values():
        f["kinds"] = dict(f["kinds"])
        f["robots"] = robots_label(f["robots"])
        f["calls"] = dict(f["calls"].most_common(6))
        f["n_sites"] = len(f["sites"])
        f["sites"] = sorted(set(f["sites"]))
    return list(fields.values())


def style_table(rows):
    return [{k: r[k] for k in ("module", "file", "line", "section", "call", "axis", "value",
                               "fires_for", "verdict", "differs")} for r in rows]


PC_TERM = re.compile(r"^((me|shown|partner|we|they|lho|rho)\.)?(hcp|points|suit_points|tp\([^)]*\))(\.(min|max))?$")


def summarise(lit, prm, rel, styles, style_rows):
    C = collections.Counter
    strength = [s for s in lit if s["form"] != "length"]
    rules_only = [s for s in strength if s["file"].startswith("rules/")]
    st_rules = [r for r in styles if r["file"].startswith("rules/") and r["axis"] == "style"]
    fields = {}
    for s in lit:
        if s.get("field_status") in ("new", "existing", "robot-only", "absorbed"):
            fields.setdefault(s["field"], s)
    head = {
        "literal_strength_bounds": len(strength),
        "literal_strength_comparisons": len({(s["file"], s["line"], s["cond"]) for s in strength}),
        "modules_with_literals": len({s["module"] for s in strength}),
        "distinct_term_op_value": len({(measure(s), s["op"], s["value"]) for s in strength}),
        "rules_dir_only": {
            "bounds": len(rules_only),
            "comparisons": len({(s["file"], s["line"], s["cond"]) for s in rules_only}),
            "modules": len({s["module"] for s in rules_only}),
            "distinct_term_op_value": len({(measure(s), s["op"], s["value"]) for s in rules_only}),
        },
        "suit_length_agreement_bounds": len(lit) - len(strength),
        # pack_complexity.py's `thr_literal` (rules/, hcp/points/tp/suit_points
        # in any seat, a range once) and `styles` (every `style is` in rules/)
        "pack_complexity_comparable": {
            "thr_literal": len({(s["file"], s["line"], s["cond"]) for s in rules_only
                                if PC_TERM.match(s["term"])}),
            "styles_general_style": len(st_rules),
        },
        "param_reading_comparisons": len(prm),
        "relative_comparisons": len(rel),
        "by_kind": dict(C(s["kind"] for s in lit)),
        "by_pr_group_kind": {g: dict(C(s["kind"] for s in lit if s["pr_group"] == g))
                             for g in sorted({s["pr_group"] for s in lit})},
        "style_branches": len(styles),
        "style_branches_by_axis_value": dict(C(f"{r['axis']} is {r['value']}" for r in styles)),
        "style_branches_rules_dir_style_axis": len(st_rules),
        "style_branches_rules_dir_by_dir": dict(C(r["file"].split("/")[1] for r in st_rules)),
        "style_verdicts": dict(C(r["verdict"] for r in style_rows)),
        "fields_by_status": dict(C(s["field_status"] for s in fields.values())),
        "fields_by_pr_group": {g: dict(C(s["field_status"] for s in fields.values() if s["pr_group"] == g))
                               for g in sorted({s["pr_group"] for s in fields.values()})},
        "fields_with_robot_overrides": len({s["field"] for s in lit if s.get("overrides")}),
    }
    return {"headline": head}


# ── fields.md ─────────────────────────────────────────────────────────
GROUP_ORDER = ["openings", "notrump", "responses", "rebids", "majors", "competitive", "doubles",
               "preempts", "slam", "other"]
GROUP_TITLE = {"openings": "Openings (one-level, strong, conventional two-bids)",
               "notrump": "1NT / 2NT and their systems (Stayman, transfers, Texas, Smolen...)",
               "responses": "Responses (first answer to a one-level opening, inverted minors, Walsh, Soloway, WJS)",
               "rebids": "Rebids (opener's and responder's; NMF, XYZ, FSF, checkback, Gazzilli...)",
               "majors": "Major raises (Bergen, Drury, Jacoby 2NT, splinters, game tries)",
               "competitive": "Competitive: overcalls, defences to 1NT, advances, balancing, after interference",
               "doubles": "Doubles (takeout, penalty, responsive, support, Snapdragon...)",
               "preempts": "Preempts (weak twos, three-level and higher, their responses)",
               "slam": "Slam (keycard, Gerber, slam entry, over 3NT)", "other": "Other"}


def compress_sites(sites):
    by = collections.OrderedDict()
    for x in sites:
        f, l = x.rsplit(":", 1)
        by.setdefault(f.split("/")[-1], []).append(int(l))
    return "; ".join(f"{f}:" + ",".join(str(l) for l in sorted(set(ls))) for f, ls in by.items())


def md_escape(t):
    return str(t).replace("|", "\\|").replace("\n", " ")


def write_fields_md(lit, style_rows, summary, fields, path):
    h = summary["headline"]
    C = collections.Counter
    L = []
    w = L.append
    w("# Phase A inventory: literal strength thresholds and style branches")
    w("")
    w("Generated by `probes/tools/phase_a_inventory.py` (classification in "
      "`probes/tools/phase_a_classify.py`) from the pack at `" + h.get("pack", "?") + "`; "
      "one row per site in `inventory.tsv` next to this file. Rerun after each Phase A pack PR: "
      "the literal and style-branch counts are what must fall (docs/ROADMAP.md 5.5 on `plan-doc`).")
    w("")
    w(PREAMBLE)
    w("")
    w("## Counts")
    w("")
    w("| | count |")
    w("|---|---|")
    for k, label in [("literal_strength_comparisons", "literal strength comparisons (source comparisons; a range `a..b` is one)"),
                     ("literal_strength_bounds", "literal strength bounds (a range is two; the TSV's rows)"),
                     ("modules_with_literals", "modules with literals"),
                     ("distinct_term_op_value", "distinct (measure, op, value)"),
                     ("suit_length_agreement_bounds", "suit-length bounds kept as agreements (6+ in a preempt's suit)"),
                     ("param_reading_comparisons", "strength comparisons that already read a param"),
                     ("relative_comparisons", "strength compared with strength (no literal)"),
                     ("style_branches", "style/system tests (`style is`, `system is`) in rules, contexts, defines")]:
        w(f"| {label} | {h[k]} |")
    r = h["rules_dir_only"]
    w(f"| the same, `rules/` only: comparisons / bounds / modules / distinct | {r['comparisons']} / {r['bounds']} / {r['modules']} / {r['distinct_term_op_value']} |")
    w("")
    w(RECONCILE.format(**h, rd=h["rules_dir_only"], pc=h["pack_complexity_comparable"]))
    w("")
    w("### By kind and PR group (bounds)")
    w("")
    kinds = ["agreement", "judgment", "structure", "unsure"]
    w("| group | " + " | ".join(kinds) + " | total |")
    w("|---|" + "---|" * (len(kinds) + 1))
    tot = C()
    for g in GROUP_ORDER:
        d = h["by_pr_group_kind"].get(g)
        if not d:
            continue
        tot.update(d)
        w(f"| {g} | " + " | ".join(str(d.get(k, 0)) for k in kinds) + f" | {sum(d.values())} |")
    w("| **all** | " + " | ".join(f"**{tot.get(k, 0)}**" for k in kinds) + f" | **{sum(tot.values())}** |")
    w("")
    w("### Fields by PR group")
    w("")
    sts = ["new", "existing", "robot-only", "absorbed"]
    w("| group | " + " | ".join(sts) + " | agreement bounds they replace |")
    w("|---|" + "---|" * (len(sts) + 1))
    for g in GROUP_ORDER:
        fs = [f for f in fields if f["pr_group"] == g]
        if not fs:
            continue
        c = C(f["status"] for f in fs)
        w(f"| {g} | " + " | ".join(str(c.get(x, 0)) for x in sts) + f" | {sum(f['n_sites'] for f in fs)} |")
    w("")
    w(FIELD_KEY)
    w("")
    for g in GROUP_ORDER:
        fs = sorted([f for f in fields if f["pr_group"] == g], key=lambda f: f["field"])
        if not fs:
            continue
        w(f"## PR group: {GROUP_TITLE[g]}")
        w("")
        w(f"{len(fs)} fields, {sum(f['n_sites'] for f in fs)} bounds.")
        w("")
        w("| field | status | default | robot cards | bounds | calls | sites |")
        w("|---|---|---|---|---|---|---|")
        for f in fs:
            rob = "; ".join(f"{k}={v}" for k, v in sorted(f["overrides"].items()) if k != "none")
            if f["status"] == "robot-only":
                rob = (rob + "; " if rob else "") + f"only {f['robots']}"
            if f["status"] == "absorbed":
                rob = (rob + "; " if rob else "") + f"{f['robots']}: into `{f.get('absorbed_into', '?')}`"
            kinds_txt = ", ".join(f"{k} {v}" for k, v in f["kinds"].items() if k != "agreement")
            w(f"| `{md_escape(f['field'])}` | {f['status']} | {f['default']} | {md_escape(rob)} | {f['n_sites']}"
              f"{' (' + kinds_txt + ')' if kinds_txt else ''} | {md_escape(' '.join(f['calls']))} | {compress_sites(f['sites'])} |")
        w("")
    # style branches
    w("## Style branches")
    w("")
    w(STYLE_KEY)
    w("")
    mods = sorted({r["module"] for r in style_rows}, key=lambda m: (GROUP_ORDER.index(PR_GROUP.get(m, "other")), m))
    verd = ["values", "extra-test", "inline", "duplicate", "valuation", "rewritten", "only-here", "block"]
    w("| module | group | " + " | ".join(verd) + " | total |")
    w("|---|---|" + "---|" * (len(verd) + 1))
    for m in mods:
        c = C(r["verdict"] for r in style_rows if r["module"] == m)
        w(f"| {m} | {PR_GROUP.get(m, 'other')} | " + " | ".join(str(c.get(v, 0) or "") for v in verd) + f" | {sum(c.values())} |")
    c = C(r["verdict"] for r in style_rows)
    w("| **all** | | " + " | ".join(f"**{c.get(v, 0)}**" for v in verd) + f" | **{len(style_rows)}** |")
    w("")
    w("By test: " + ", ".join(f"`{k}` {v}" for k, v in sorted(h["style_branches_by_axis_value"].items(), key=lambda kv: -kv[1])) + ".")
    w("")
    w("### Branches that reduce to card values (values, extra-test, inline, duplicate)")
    w("")
    w("| module | line | call | test | robot cards | what differs |")
    w("|---|---|---|---|---|---|")
    for r in sorted(style_rows, key=lambda r: (r["file"], r["line"])):
        if r["verdict"] in ("values", "extra-test", "inline", "duplicate"):
            w(f"| {r['module']} | {r['line']} | {md_escape(r['call'])} | {r['axis']} is {r['value']} ({r['verdict']}) | "
              f"{md_escape(r.get('rule_fires_for', r['fires_for']))} | {md_escape(r['differs'][:220])} |")
    w("")
    w("### Branches that do not reduce to values (valuation, rewritten, only-here, block)")
    w("")
    w(STRUCT_KEY)
    w("")
    w("| module | line | call | test | verdict | robot cards | what differs |")
    w("|---|---|---|---|---|---|---|")
    for r in sorted(style_rows, key=lambda r: (r["file"], r["line"])):
        if r["verdict"] in ("valuation", "rewritten", "only-here", "block"):
            w(f"| {r['module']} | {r['line']} | {md_escape(r['call'])} | {r['axis']} is {r['value']} | {r['verdict']} | "
              f"{md_escape(r.get('rule_fires_for', r['fires_for']))} | {md_escape(r['differs'][:200])} |")
    w("")
    # judgment
    w("## Judgment literals (left for Phase C primitives)")
    w("")
    j = [s for s in lit if s["kind"] == "judgment"]
    w(f"{len(j)} bounds. By reason:")
    w("")
    w("| reason | bounds |")
    w("|---|---|")
    for k, v in C(s["reason"] for s in j).most_common():
        w(f"| {md_escape(k)} | {v} |")
    w("")
    w("By module (file: lines):")
    w("")
    w("| module | bounds | measures | lines |")
    w("|---|---|---|---|")
    for m in sorted({s["module"] for s in j}, key=lambda m: (GROUP_ORDER.index(PR_GROUP.get(m, "other")), m)):
        ss = [s for s in j if s["module"] == m]
        w(f"| {m} | {len(ss)} | {', '.join(f'{k} {v}' for k, v in C(measure(s) for s in ss).most_common())} | "
          f"{compress_sites(sorted({s['file'] + ':' + str(s['line']) for s in ss}))} |")
    w("")
    # structure
    w("## Structure")
    w("")
    st = [s for s in lit if s["kind"] == "structure"]
    fol = [s for s in st if s.get("field_status") == "follows"]
    w(f"{len(st)} bounds; {len(fol)} read partner's range at a value an existing field gives and become an "
      "expression on it (`partner.hcp.max<=notrump.one_nt.range_max`); the rest:")
    w("")
    w("| module | line | call | comparison | reason |")
    w("|---|---|---|---|---|")
    for s in sorted([s for s in st if s.get("field_status") != "follows"], key=lambda s: (s["file"], s["line"])):
        w(f"| {s['module']} | {s['line']} | {md_escape(s['call'])} | `{md_escape(s['term'])}{s['op']}{s['value']}` | {md_escape(s['reason'])} |")
    w("")
    # unsure
    w("## Unsure: questions for Rick")
    w("")
    u = [s for s in lit if s["kind"] == "unsure"]
    w(f"{len(u)} bounds the classifier cannot settle (agreement or judgment). They have a proposed field "
      "(in the tables above, marked by the bounds column) so the refactor can proceed either way; the "
      "question is whether each stays on the card or moves to a Phase C primitive. Grouped by reason and module:")
    w("")
    w("| reason | module | bounds | example | lines |")
    w("|---|---|---|---|---|")
    grp = collections.defaultdict(list)
    for s in u:
        grp[(s["reason"], s["module"])].append(s)
    for (reason, m), ss in sorted(grp.items(), key=lambda kv: (kv[0][0], -len(kv[1]))):
        ex = ss[0]
        w(f"| {md_escape(reason)} | {m} | {len(ss)} | {md_escape(ex['call'])} \"{md_escape(ex['meaning'][:50])}\" `{md_escape(ex['term'])}{ex['op']}{ex['value']}` | "
          f"{compress_sites(sorted({s['file'] + ':' + str(s['line']) for s in ss}))} |")
    w("")
    open(path, "w").write("\n".join(L) + "\n")


PREAMBLE = """**Kinds** (WORKFLOW 1 on `plan-doc`): *agreement* is an announced range or floor of
a call and moves to the card; *judgment* (accept/decline, compete, double, game
and slam thresholds on combined values, sacrifice) is left for Phase C's
primitives; *structure* stays, written as an expression on the field it follows;
*unsure* is where the classifier cannot settle agreement against judgment (the
reason says why; listed for Rick at the end). The classifier is a table of
ordered rules in `phase_a_classify.py` (`classify`), on the module, the section
(`shows`, `when`, `prefer`...), the seat the term is read for, the measure, the
call and the round of our side's bidding; it is a first pass meant to be
corrected by editing that table and rerunning, not by editing the output.

**Scope.** Strength measures: `hcp`, `points`, `hcp+length_points`, `suit_points`,
`tp(x)`, `working_hcp`, `length_points`, `losers`, `controls`, `quick_tricks`, BBA's
`bba_*_points`, for every seat (`partner.`, `we.`, `they.`, `shown.`). Suit lengths
only where they are an agreement range: 6+ in the bid suit of a weak two, preempt,
weak jump overcall or weak jump shift (the rest are structure and are not listed).
Comparisons against a param, or against another strength term, are counted but
not inventoried as literals (the TSV's `P` rows list the param ones).

**From literal to field.** A threshold is a cut between two bands: `hcp>=16` and
`hcp<=15` are one cut, 16. Within one role (module, plus the round of our
side's bidding: opening, direct, second call, rebid, later) and one measure,
each distinct cut used by agreement or unsure sites is ONE field, so the style
copies, the context copies and the floor of one call that is the top of the
next all land on it; openings are keyed by the opening call and overcalls by
level as well. A field's default is the floor of the upper band when any site
uses the cut as a floor (sites read `>=F`, `<=F-1`), else the top of the lower
band (`<=F`). The `expr` column of the TSV is the comparison as it will read.
Names are proposals, `<section>.<round>.<band>.<measure>_<min|max>`, with the
band named from the calls that use it; a convention's own numbers are its
treatments (`bidding_conventions/drury:...`). Where a cut-shared field couples
two calls Rick may want separate (a weak call's top and a constructive call's
floor), splitting it is a one-line change in `assign_fields`.

**Robot cards.** default = unset `general.style` (21GF-DEFAULT, the BEN card),
standard, bba (BBA's card, `general.style=bba`), gib (21GF-GIB,
`general.style=gib`), brill (the Brill card: default style plus
`general.system=brill`). A field's robot values come from style branches that
differ from their sibling rule in numbers only (`values`, or numeric conjunct
pairs inside other branches): the robot's value for the default rule's field.
*robot-only* fields exist only in rules no default card plays (most disappear
when their branch collapses onto the default rule, becoming that field's robot
value); *absorbed* ones were matched to such a value already."""

RECONCILE = """**Reconciling with `probes/tools/pack_complexity.py`** (rusty-bidding-bot main
8699103; docs/TOOLS.md section 5: bottom-review 2,400 literal thresholds, 170
named, 242 style branches, `rules/` only). That tool counts by regex every
`hcp`, `points`, `suit_points` or `tp(..)` (any seat prefix, `.min`/`.max`)
compared to a number, a range once. The same count from the IR is
`pack_complexity_comparable.thr_literal` in summary.json:
{pc[thr_literal]}; adding the 83 `points>=25-partner.points.min` forms (counted
here as *combined* thresholds, a number on the other side of a sum) gives
2,378, within 1% of 2,400. This inventory reaches further
({literal_strength_comparisons} comparisons, {literal_strength_bounds} bounds,
{modules_with_literals} modules; `rules/` alone {rd[comparisons]} in
{rd[modules]} modules): sums such as `hcp+length_points`, `losers`,
`controls`, `quick_tricks`, `working_hcp`, BBA's `bba_*_points`, combined
thresholds, and the modules under `conventions/` (`--scope all` there).
Param reads: {param_reading_comparisons} (170 named there also counts names that
are not card params, such as defines and `partner.hcp.min` arithmetic). Style:
the 242 are every `style is` in `rules/`; {pc[styles_general_style]} of them
test `general.style` (`styles_general_style`), 35 are minor-transfers' own
`style` param (the minor-transfer convention's variant) and 2 read other
params; `system is brill` tests and convention modules come on top
({style_branches} tests in all). Progress metrics for Phase A: `thr_literal`
and `styles_general_style` (comparable with that tool), and
`literal_strength_comparisons` / `style_branches` for the full scope."""

FIELD_KEY = """Each PR group below lists its fields: status (*new* field to add to the
vocabulary, *existing* field the rules should read instead of the literal,
*robot-only*, *absorbed*), the default (today's value), the robot cards that set
it differently, how many bounds it replaces (with how many of them are `unsure`),
the calls that use it, and the sites (`file:lines`). The long tail (fields with
one or two sites) is where Rick may prefer to keep a literal as structure."""

STYLE_KEY = """Every `style is` / `system is` test, against its sibling rule (same module,
auction, context and call, another style): *values* differ in numbers only (int
card fields); *extra-test* one side adds a condition (a bool or int card field
switching it); *inline* a style test inside a disjunction of one rule (the
disjunct becomes a field-switched condition); *duplicate* identical apart from
the test (delete); *valuation* the difference is how the hand is valued
against partner's range (BBA's counts, `hcp>=25-partner.hcp.min` against
`strength>=game`): judgment, for Phase C, with the robot's valuation as a
parameter; *rewritten* both sides have conditions of their own (a different
treatment: an enum treatment or a convention field); *only-here* the call exists
only under this style (a convention field, or a treatment that adds a call);
*block* a context or define test that switches every rule under it."""

STRUCT_KEY = """These are the genuine structural differences: each needs a treatment or
convention field (named after what it changes, e.g. the pack's proposed
`preempts.weak_two.side_four` in `settings/styles.md`), or is a valuation
difference for Phase C. The robot cards column is where the rule fires."""
