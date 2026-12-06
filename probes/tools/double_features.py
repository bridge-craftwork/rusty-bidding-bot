#!/usr/bin/env python3
"""Double-dummy feature study of a doubling decision (docs/TOOLS.md 4,
"Setting a condition on a double").

    probes/tools/double_features.py run CONFIG.toml --out DIR [--workers N] [--only SRC,..]
    probes/tools/double_features.py extract CONFIG.toml --out DIR [--only SRC,..]
    probes/tools/double_features.py know CONFIG.toml --out DIR [--workers N]
    probes/tools/double_features.py report CONFIG.toml --out DIR [--md FILE] [--json FILE]

Rick (2026-12-05): a condition on a double (defensive tricks, trump
holding, fit length, ...) is set by whether it predicts a set at double
dummy, not by eye. One config names a doubling situation and the study
is a config change:

- **sources**: tables with a DD table. `compare` (an `rbb compare
  --json` run: `auction = "ours"` or `"reference"`, BBA's), `rbbjson`
  (`rbb bid-pbn --json` outputs with their input PBNs, `pairs`), `bddb`
  (bridge_deals_db team games, read-only, internal measurement only:
  nothing of it is committed; `sample = N` keeps one deal in N, halves
  by md5), `brill` (the Brill field PBNs),
  `pbn` (a PBN with an OptimumResultTable). Paths may use `{main}`,
  `{github}` and `{scratch}` (`expand`). `[pools]` report several
  sources together.
- **select**: a Python expression over the position (see `Pos` below)
  picking the decision points: every call made right after the
  opponents' bid or after it and passes (a double is legal), where the
  expression holds.
- **know**: the engine's reading of each position (`rbb call --batch
  --knowledge`, `card`, `ew_card`, `rules`, `rules_at`): every seat's
  shown HCP and lengths, which calls were artificial, and the engine's
  own call there under those rules.
- **groups**: named sub-selections (expressions over the features),
  each reported on its own.
- **derived**: `name = "expr"` features computed from the built-in ones
  (`features()` below), in order; the rule under study is written here.
- **features**: the ones to tabulate, each with its cut points (`[]`
  for a categorical one): positions, P(set) at DD with a 95%
  Wilson interval, mean undertricks, the expected IMPs of doubling
  against passing (mean, 95% interval) and two MP figures: pairwise,
  P(doubling scores better) - P(worse), blind to vulnerability; and
  against a par field (`mp_par`: each score against the deal's DD par
  as the one other table), which sees that +200 beats their part score
  and +100 does not.
- **variants**: candidate rules, each a Python expression over the
  features: doubles, sets, IMPs (sum and a board), MP net, the
  even/odd board halves. `[[sweeps]]` move one threshold (`{t}` in a
  template): the value chosen on one half is scored on the other.

The baseline (2026-12-06, default `actual`; `baseline = "pass"` or
--baseline pass for the old one): the double, their bid doubled at its
DD result, against the call actually made, scored as the auction's real
final contract at DD for the doubling side (`actual_alternative`); our
own failing contract above par undoubled is p-weighted as the contract
errors are (p from errors_p's fitted model, --p-model). Where the call
at the table was a double the alternative is unseen and passing stands
in. The pass figures stay a column; pairings split by the call actually
made (`act_kind`). Scoring against passing alone recommended doubles
that displaced our own games and rebids, and lost in the replay
(docs/reviews/2026-12-06-partscore-double-restudy.md).

The rescore is otherwise static: no redouble, no runout, no trick given
away by the double (TOOLS 4, "The tip-off, measured"). "Bid on" (our strain one
level up, DD, undoubled when it makes, doubled when it fails) is
context only.
"""
import argparse
import collections
import json
import math
import os
import subprocess
import sys
import tempfile
import threading
import zlib

try:
    import tomllib
except ImportError:  # pragma: no cover
    import tomli as tomllib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import brill_report as br  # noqa: E402
import doubling_study as ds  # noqa: E402

SEATS = "NESW"
STRAINS = "CDHSN"
HAND_IX = {"S": 0, "H": 1, "D": 2, "C": 3}  # S.H.D.C
LEN_IX = {"C": 0, "D": 1, "H": 2, "S": 3}  # knowledge order
HCP = {"A": 4, "K": 3, "Q": 2, "J": 1}
GAMES = {"4H", "4S", "5C", "5D", "5H", "5S"}
T = [20, 50, 90, 130, 170, 220, 270, 320, 370, 430, 500, 600, 750, 900, 1100, 1300, 1500,
     1750, 2000, 2250, 2500, 3000, 3500, 4000]


def imps(x):
    n = sum(1 for v in T if abs(x) >= v)
    return n if x >= 0 else -n


def side(seat):
    return "NS" if seat in "NS" else "EW"


def seat_at(first, i):
    return SEATS[(SEATS.index(first) + i) % 4]


def strain_of(c):
    return "N" if c.endswith("NT") else c[1]


def is_game(c):
    lv, s = int(c[0]), strain_of(c)
    return lv >= 6 or lv >= {"N": 3, "H": 4, "S": 4, "C": 5, "D": 5}[s]


# ------------------------------------------------------------- sources

def half_of(key):
    return zlib.crc32(key.encode()) % 2


def deal_key(key):
    """bridge_deals_db keys are bddb|deal|table: by deal (both tables of
    a team match together)."""
    return key.split("|")[1] if key.startswith("bddb|") else key


def sampled(key, n):
    """One deal in n (`sample = n` in a source): crc32 of a salted key.
    CRC is linear, so it correlates with `half_of`; a sampled source
    takes its halves from md5 instead (`half_md5`)."""
    return zlib.crc32(("sub" + deal_key(key)).encode()) % n == 0


def half_md5(key):
    import hashlib
    return hashlib.md5(deal_key(key).encode()).digest()[0] % 2


def load_compare(path, auction):
    d = json.load(open(path))
    for b in d["boards"]:
        dd = (b.get("dd") or {}).get("tricks")
        calls = b.get(auction)
        if not dd or not calls:
            continue
        hands = br.deal_hands(b["deal"])
        if not hands:
            continue
        vul = {"Both": "All", "NorthSouth": "NS", "EastWest": "EW"}.get(b["vul"], b["vul"])
        rules = b.get("our_rules") if auction == "ours" else None
        try:
            half = int(b["board"]) % 2
        except ValueError:
            half = half_of(b["board"])
        yield {"key": f"{b['scenario']}|{b['board']}", "half": half, "hands": hands,
               "dealer": b["dealer"][0], "vul": vul, "scoring": "IMP" if b["scoring"].startswith("I") else "MP",
               "calls": [ds.norm_any(x) for x in calls], "rules": rules,
               "tricks": {s: dd[i] for i, s in enumerate(SEATS)}}


def load_match(run, robot, cards):
    """A `match.py` run (boards.jsonl, dd.jsonl): both tables of each
    board, each kept to the positions where `robot` (A or B) is in the
    deciding seat (`only_side`), and read by the engine with the card
    each robot's seats play (`cards = {A = .., B = ..}`, as `know_cards`:
    North-South's, East-West's)."""
    dd = {}
    for line in open(os.path.join(run, "dd.jsonl")):
        r = json.loads(line)
        dd[br.deal_north(br.deal_hands(r["deal"]))] = r["tricks"]
    tag = os.path.basename(run.rstrip("/"))
    for line in open(os.path.join(run, "boards.jsonl")):
        b = json.loads(line)
        hands = br.deal_hands(b["deal"])
        tricks = dd.get(br.deal_north(hands)) if hands else None
        if not tricks:
            continue
        for k, tb in enumerate(b["tables"], 1):
            if not tb.get("calls"):
                continue
            yield {"key": f"{tag}|{b['board']}|t{k}", "half": int(b["board"]) % 2, "hands": hands,
                   "dealer": b["dealer"], "vul": b["vul"], "scoring": b.get("scoring") or "MP",
                   "calls": [ds.norm_any(x) for x in tb["calls"]],
                   "rules": [m.get("rule") for m in tb.get("meta") or []] or None,
                   "tricks": tricks, "only_side": "NS" if tb["ns"] == robot else "EW",
                   "know_cards": [cards.get(tb["ns"]), cards.get(tb["ew"])] if cards else None}


def from_ds_table(t):
    hands = br.deal_hands(t["deal"])
    if not hands or not t.get("tricks"):
        return None
    # bridge_deals_db: by deal (both tables of a team match in one half)
    hk = t["key"].split("|")[1] if t["key"].startswith("bddb|") else t["key"]
    return {"key": t["key"], "half": half_of(hk),
            "hands": hands, "dealer": t["dealer"], "vul": t["vul"], "scoring": t["scoring"],
            "calls": t["calls"], "rules": t.get("rules"), "tricks": t["tricks"], "par_ns": t.get("par_ns")}


SCRATCH = "."


def expand(path):
    """`{main}`: the main checkout (a worktree's has the data); `{github}`:
    the folder holding the sibling checkouts; `{scratch}`: --scratch
    (default the parent of --out); `~` as usual."""
    import brill_field as bf
    mc = bf.main_checkout()
    return os.path.expanduser(path.format(main=mc, github=os.path.dirname(mc), scratch=SCRATCH))


def iter_source(name, spec, emit):
    spec = {k: (expand(v) if isinstance(v, str) and k in ("path",) else
                [expand(x) for x in v] if k == "paths" else v) for k, v in spec.items()}
    kind = spec["kind"]
    if kind == "compare":
        for t in load_compare(spec["path"], spec.get("auction", "ours")):
            emit(t)
    elif kind == "bddb":
        def cb(t):
            if spec.get("sample") and not sampled(t["key"], spec["sample"]):
                return
            x = from_ds_table(t)
            if x:
                if spec.get("sample"):
                    x["half"] = half_md5(x["key"])
                emit(x)
        ds.load_bddb(spec["path"], src=name, only_down=False, callback=cb)
    elif kind == "brill":
        for t in ds.load_brill():
            x = from_ds_table(t)
            if x:
                emit(x)
    elif kind == "rbbjson":  # `rbb bid-pbn --json` output, DD from the input PBN
        for js, pbn in spec["pairs"]:
            for t in ds.load_rbbjson([expand(js)], name, expand(pbn)):
                x = from_ds_table(t)
                if x:
                    emit(x)
    elif kind == "match":
        for t in load_match(expand(spec["path"]), spec.get("robot", "A"), spec.get("cards") or {}):
            emit(t)
    elif kind == "pbn":
        for t in ds.load_pbn(spec["paths"], name):
            x = from_ds_table(t)
            if x:
                emit(x)
    else:
        raise SystemExit(f"unknown source kind {kind}")


# ------------------------------------------------------------- positions

class Pos(dict):
    """The selector's namespace (attribute access too). For the call at
    index i, made by `me`:
    lv, strain, bid: their last bid; bidder: 'lho' | 'rho'; declarer;
    passed_round (LHO bid, partner and RHO passed), direct (RHO bid);
    my_last, partner_last: the last call of each, or None;
    my_last_game: my last call is 4H 4S 5C 5D 5H 5S (the rule's
    my_game_bid); we_game: our side bid a game; our_strain: the strain
    of our side's last bid; our_last: that bid; we_bid, partner_bid,
    they_bids, we_doubled (a double by our side earlier), level_jump
    (their bid's level minus our last bid's level), calls, i, me;
    we_opened, partner_opened, me_bids, passed_hand (my first call a
    pass before any bid), responder_first (partner opened, my first
    call, not a passed hand: the double is negative), partner_nt
    (partner's one bid an opening notrump), partner_doubled (partner's
    last non-pass call a double), pen_run (they ran from our redouble or
    from a double of ours partner left in), final_here (their bid is the
    final contract), final_doubled (it was doubled at the table)."""
    __getattr__ = dict.get


def positions_of(t):
    calls, first = t["calls"], t["dealer"]
    out = []
    for i in range(1, len(calls)):
        L = i - 1
        while L >= 0 and calls[L] == "Pass":
            L -= 1
        if L < 0 or not calls[L][0].isdigit() or i - L > 3:
            continue
        me = seat_at(first, i)
        bidder = seat_at(first, L)
        if side(bidder) == side(me):
            continue
        part = SEATS[(SEATS.index(me) + 2) % 4]
        bid = calls[L]
        st = strain_of(bid)
        seats = [seat_at(first, k) for k in range(i)]
        my = [calls[k] for k in range(i) if seats[k] == me]
        pt = [calls[k] for k in range(i) if seats[k] == part]
        ours = [(seats[k], calls[k]) for k in range(i) if calls[k][0].isdigit() and side(seats[k]) == side(me)]
        theirs = [(seats[k], calls[k]) for k in range(i) if calls[k][0].isdigit() and side(seats[k]) != side(me)]
        decl = next(s for s, c in theirs if strain_of(c) == st)
        our_last = ours[-1][1] if ours else None
        fb = next((k for k in range(len(calls)) if calls[k][0].isdigit()), None)
        opener = seat_at(first, fb) if fb is not None else None
        my_calls = [(k, calls[k]) for k in range(i) if seats[k] == me]
        passed_hand = bool(my_calls) and my_calls[0][1] == "Pass" and (fb is None or fb > my_calls[0][0])
        me_bids = sum(1 for _, c in my_calls if c[0].isdigit())
        my_nonpass = [c for _, c in my_calls if c != "Pass"]
        pt_nonpass = [c for c in pt if c != "Pass"]
        pt_bids = [c for c in pt if c[0].isdigit()]
        pen_run = any(calls[k] == "XX" and side(seats[k]) == side(me) for k in range(L)) or any(
            calls[k] == "X" and side(seats[k]) == side(me) and k + 3 <= L and calls[k + 1] == "Pass"
            and calls[k + 2] == "Pass" for k in range(L))
        last_all = max(k for k in range(len(calls)) if calls[k][0].isdigit())
        p = Pos(i=i, me=me, partner=part, calls=calls[:i], bid=bid, lv=int(bid[0]), strain=st,
                bidder="lho" if (i - L) == 3 else "rho" if i - L == 1 else "partner?",
                declarer=decl, passed_round=(i - L) == 3, direct=(i - L) == 1,
                my_last=my[-1] if my else None, partner_last=pt[-1] if pt else None,
                my_last_game=bool(my) and my[-1] in GAMES,
                we_game=any(is_game(c) for _, c in ours), we_bid=bool(ours),
                partner_bid=any(s == part for s, _ in ours), they_bids=len(theirs),
                we_doubled=any(calls[k] == "X" and side(seats[k]) == side(me) for k in range(i)),
                our_last=our_last, our_strain=strain_of(our_last) if our_last else None,
                our_declarer=(next(s for s, c in ours if strain_of(c) == strain_of(our_last)) if our_last else None),
                level_jump=int(bid[0]) - int(our_last[0]) if our_last else None,
                call=calls[i],
                we_opened=opener is not None and side(opener) == side(me), partner_opened=opener == part,
                me_bids=me_bids, passed_hand=passed_hand,
                responder_first=opener == part and me_bids == 0 and not passed_hand
                and not (my_nonpass and my_nonpass[-1] in ("X", "XX")),
                partner_nt=opener == part and len(pt_bids) == 1 and pt_bids[0].endswith("NT")
                and calls[fb] == pt_bids[0],
                partner_doubled=bool(pt_nonpass) and pt_nonpass[-1] == "X",
                pen_run=pen_run, final_here=last_all == L,
                final_doubled=last_all == L and "X" in calls[L + 1:])
        out.append(p)
    return out


def outcome(t, p):
    """DD truth of the position: their bid passed out, doubled, and our
    bid-on (context)."""
    lv, st, decl = p["lv"], p["strain"], p["declarer"]
    tr = t["tricks"][decl][STRAINS.index(st)]
    me = p["me"]
    sign = 1 if side(me) == "NS" else -1
    u = sign * br.ns_score((lv, st, 0, decl), tr, t["vul"])
    d = sign * br.ns_score((lv, st, 1, decl), tr, t["vul"])
    o = {"tricks": tr, "down": max(0, lv + 6 - tr), "set": tr < lv + 6, "score_pass": u, "score_dbl": d,
         "imp": imps(d - u), "mp": (d > u) - (d < u)}
    # MP against a par field: each score against the deal's DD par as the
    # one other table (1 above, 1/2 equal, 0 below); the double's value
    # is the difference. Unlike `mp` it sees the vulnerability: +200
    # beats their part score, +100 does not.
    if t.get("par_ns") is not None:
        pm = sign * t["par_ns"]

        def mpv(x):
            return 1.0 if x > pm else 0.5 if x == pm else 0.0
        o["par"] = pm
        o["mp_par"] = mpv(d) - mpv(u)
    o.update(actual_alternative(t, p, d))
    os_ = p.get("our_strain")
    if os_:
        ol = lv + (1 if STRAINS.index(os_) <= STRAINS.index(st) else 0)
        if ol <= 7:
            otr = t["tricks"][p["our_declarer"]][STRAINS.index(os_)]
            made = otr >= ol + 6
            b = sign * br.ns_score((ol, os_, 0 if made else 1, p["our_declarer"]), otr, t["vul"])
            o.update({"bidon_level": ol, "bidon_tricks": otr, "bidon_makes": made, "score_bidon": b,
                      "bidon_vs_best": imps(b - max(u, d))})
    return o


def final_contract(calls, dealer):
    """(level, strain, dbl, declarer) of a whole auction; None if passed out."""
    bids = [k for k, c in enumerate(calls) if c[:1].isdigit()]
    if not bids:
        return None
    L = bids[-1]
    c = calls[L]
    st = strain_of(c)
    sd = side(seat_at(dealer, L))
    decl = next(seat_at(dealer, k) for k in bids
                if side(seat_at(dealer, k)) == sd and strain_of(calls[k]) == st)
    after = calls[L + 1:]
    return int(c[0]), st, 2 if "XX" in after else 1 if "X" in after else 0, decl


def act_kind(t, p, fc):
    """What the call actually made at the position was: pass; double_left
    (their bid doubled became the final contract), double_pulled (a
    double taken out: takeout, negative, responsive...), redouble; game
    (a game or slam bid), raise (a strain partner bid), cue (their
    strain), rebid (any other bid: own suit, new suit, notrump)."""
    c = p["call"]
    if c == "Pass":
        return "pass"
    if c == "X":
        return "double_left" if p.get("final_here_x") else "double_pulled"
    if c == "XX":
        return "redouble"
    if is_game(c):
        return "game"
    st = strain_of(c)
    seats = [seat_at(t["dealer"], k) for k in range(p["i"])]
    if any(seats[k] == p["partner"] and p["calls"][k][:1].isdigit() and strain_of(p["calls"][k]) == st
           for k in range(p["i"])):
        return "raise"
    if st == p["strain"]:
        return "cue"
    return "rebid"


P_MODEL = {"profile": "default", "fn": None}


def p_double(fc, tricks, vul, par_ns, ctx):
    """The chance the opponents double our failing contract (TOOLS 2.2,
    errors_p's fitted model, profile --p-model; 'one': 1, 'none': 0)."""
    import errors_p as ep
    prof = P_MODEL["profile"]
    if prof == "one":
        return 1.0
    if prof == "none":
        return 0.0
    if P_MODEL["fn"] is None:
        P_MODEL["fn"] = ep.load_model(prof)
        ep.MODEL = P_MODEL["fn"]
    return ep.p_for(fc, tricks, vul, par_ns, ctx, ep.P)


def actual_alternative(t, p, d):
    """The double against the call actually made at the position (TOOLS 4,
    "the actual-call baseline"): the double's outcome is their bid doubled
    at DD (static, as `score_dbl`); the alternative is the auction's real
    final contract at DD, scored for the doubling side, its doubling as at
    the table. Where our side declares and goes down undoubled above par
    the alternative is p-weighted as the contract errors are (p * doubled
    + (1 - p) * undoubled, p from the fitted model). Where the actual call
    was itself a double (left in or taken out) the alternative is not
    observed and falls back to passing (`alt_observed` false)."""
    me = p["me"]
    sign = 1 if side(me) == "NS" else -1
    fc = final_contract(t["calls"], t["dealer"])
    lv, st = p["lv"], p["strain"]
    p["final_here_x"] = bool(fc) and fc[0] == lv and fc[1] == st and fc[2] >= 1 and side(fc[3]) != side(me) \
        and p.get("final_here")
    kind = act_kind(t, p, fc)
    u = sign * br.ns_score((lv, st, 0, p["declarer"]), t["tricks"][p["declarer"]][STRAINS.index(st)], t["vul"])
    out = {"act_kind": kind, "final": None, "alt_observed": False, "p_alt": 0.0}
    if kind in ("double_left", "double_pulled") or fc is None:
        a_u = a_d = u
        pw = 0.0
    else:
        flv, fst, fdbl, fdecl = fc
        tr = t["tricks"][fdecl][STRAINS.index(fst)]
        raw = sign * br.ns_score(fc, tr, t["vul"])
        a_u = a_d = raw
        pw = 0.0
        out["final"] = f"{flv}{'NT' if fst == 'N' else fst}{['', 'X', 'XX'][fdbl]} {fdecl}"
        out["alt_observed"] = True
        ours = side(fdecl) == side(me)
        if ours and fdbl == 0 and tr < flv + 6:
            par_ns, par_rank = t.get("par_ns"), t.get("par_rank")
            if par_ns is not None and par_rank is not None and (
                    br.rank(flv, fst) > par_rank or raw > sign * par_ns):
                ctx = {"deal": "N:" + " ".join(t["hands"][s] for s in SEATS), "dealer": t["dealer"],
                       "calls": t["calls"]}
                pw = p_double(fc, tr, t["vul"], par_ns, ctx)
                a_d = sign * br.ns_score((flv, fst, 1, fdecl), tr, t["vul"])
    out["p_alt"] = pw
    out["score_alt"] = pw * a_d + (1 - pw) * a_u
    out["score_alt_raw"] = a_u
    out["imp_act"] = pw * imps(d - a_d) + (1 - pw) * imps(d - a_u)
    out["imp_act_raw"] = imps(d - a_u)
    out["mp_act"] = pw * ((d > a_d) - (d < a_d)) + (1 - pw) * ((d > a_u) - (d < a_u))
    if t.get("par_ns") is not None:
        pm = sign * t["par_ns"]

        def mpv(x):
            return 1.0 if x > pm else 0.5 if x == pm else 0.0
        out["mp_par_act"] = mpv(d) - (pw * mpv(a_d) + (1 - pw) * mpv(a_u))
    return out


def extract(cfg, out, only=None):
    os.makedirs(out, exist_ok=True)
    sel = compile(cfg["select"], "select", "eval")
    n = collections.Counter()
    for name, spec in cfg["sources"].items():
        if only and name not in only:
            continue
        with open(os.path.join(out, f"positions-{name}.jsonl"), "w") as f:
            def emit(t, name=name, f=f):
                n[name + " tables"] += 1
                if t.get("par_ns") is None or t.get("par_rank") is None:
                    import brill_field as bf
                    pn, pr = bf.par(t["tricks"], t["vul"])
                    if t.get("par_ns") is None:
                        t["par_ns"] = pn
                    t["par_rank"] = pr
                for p in positions_of(t):
                    if t.get("only_side") and side(p["me"]) != t["only_side"]:
                        continue
                    if not eval(sel, {"math": math}, p):
                        continue
                    o = outcome(t, p)
                    rec = {"src": name, "key": t["key"], "half": t["half"], "dealer": t["dealer"],
                           "vul": t["vul"], "scoring": t["scoring"],
                           "hands": t["hands"], "rule": (t["rules"] or [None] * len(t["calls"]))[p["i"]]
                           if t.get("rules") else None, **p, **o}
                    rec["calls"] = p["calls"]
                    if t.get("know_cards"):
                        rec["know_cards"] = t["know_cards"]
                    f.write(json.dumps(rec) + "\n")
                    n[name] += 1
            iter_source(name, spec, emit)
    print(f"extract: {dict(n)}", file=sys.stderr)


def position_lines(out):
    for name in sorted(os.listdir(out)):
        if name.startswith("positions-") and name.endswith(".jsonl"):
            yield from open(os.path.join(out, name))


# ------------------------------------------------------------- knowledge

def reduce_know(rec):
    k = rec.get("knowledge") or []
    d = rec.get("decision") or {}
    out = {"id": rec.get("id")}
    out["rusty_call"] = ds.norm_any(d["call"]) if d.get("call") is not None else None
    r = d.get("rule") or {}
    out["rusty_rule"] = f"{os.path.basename(r.get('file', '?'))}:{r.get('line', '?')}" if r else None
    out["rusty_expl"] = d.get("explanation")
    pos = (d.get("auction") or {}).get("position") or {}
    out["artificial"] = pos.get("artificial")
    if k:
        out["seats"] = [{"lo": s["hcp"]["lo"], "hi": s["hcp"]["hi"], "len": [x["lo"] for x in s["len"]],
                         "lenhi": [x["hi"] for x in s["len"]]} for s in k[-1]["seats"]]
    else:
        out["seats"] = None
    return out


def know(cfg, out, workers):
    kc = cfg.get("know") or {}
    rbb = expand(kc.get("rbb") or os.path.join(ds.br.__file__.rsplit("/probes/", 1)[0], "target", "release", "rbb"))
    if not os.path.exists(rbb):
        rbb = expand("{main}/target/release/rbb")
    common = []
    if kc.get("rules"):
        common += ["--rules", expand(kc["rules"])]
    if kc.get("rules_at"):
        common += ["--rules-at", kc["rules_at"]]
    default_cards = (kc.get("card", "21GF-DEFAULT"), kc.get("ew_card"))
    # A position may name its own cards (a match source: each robot's seats read by its card).
    qs = collections.defaultdict(dict)
    for line in position_lines(out):
        p = json.loads(line)
        qid = f"{p['key']}|{' '.join(p['calls'])}|{p['dealer']}|{p['vul']}"
        cards = tuple(p.get("know_cards") or default_cards)
        qs[cards][qid] = {"id": qid, "hand": p["hands"][p["me"]], "auction": " ".join(p["calls"]),
                          "dealer": p["dealer"], "vul": p["vul"], "scoring": p["scoring"]}
    path = os.path.join(out, "know.jsonl")
    done = set()
    if os.path.exists(path):
        done = {json.loads(x)["id"] for x in open(path) if x.strip()}
    for (ns_card, ew_card), group in qs.items():
        args = [rbb, "call", "--batch", "--knowledge", "-c", ns_card] + (["--ew-card", ew_card] if ew_card else []) + common
        todo = [q for k, q in group.items() if k not in done]
        print(f"know: {len(todo)} positions to ask ({len(group) - len(todo)} cached): {' '.join(args[1:])}",
              file=sys.stderr)
        if todo:
            ask_know(args, todo, path, workers)


def ask_know(args, todo, path, workers):
    lock = threading.Lock()
    outf = open(path, "a")

    def work(chunk):
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False) as f:
            for q in chunk:
                f.write(json.dumps(q) + "\n")
            name = f.name
        pr = subprocess.Popen(args, stdin=open(name), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        for line in pr.stdout:
            try:
                rec = json.loads(line)
            except ValueError:
                continue
            red = reduce_know(rec) if "decision" in rec else {"id": rec.get("id"), "seats": None,
                                                               "error": rec.get("error")}
            with lock:
                outf.write(json.dumps(red) + "\n")
        pr.wait()
        os.unlink(name)

    th = [threading.Thread(target=work, args=(todo[i::workers],)) for i in range(workers)]
    for x in th:
        x.start()
    for x in th:
        x.join()
    outf.close()


# ------------------------------------------------------------- features

def suits(h):
    return dict(zip("SHDC", h.split(".")))


def hcp(h):
    return sum(HCP.get(c, 0) for c in h if c != ".")


def qt_halves(x):
    a, k, q = "A" in x, "K" in x, "Q" in x
    if a and k:
        return 4
    if a and q:
        return 3
    if a:
        return 2
    if k and q:
        return 2
    if k and len(x) >= 2:
        return 1
    return 0


def trump_tricks(x):
    """Sure-ish trump tricks over a declarer with a long fit: A, K with
    a guard, Q with two, J with three."""
    n = 0
    for r, need in (("A", 1), ("K", 2), ("Q", 3), ("J", 4)):
        if r in x and len(x) >= need:
            n += 1
    return n


def features(p, kn):
    """Built-in features of a position (the doubler's hand, the deal and
    the engine's reading). Actual-hand features end in `_actual`: not
    visible at the table, for explanation only."""
    me, part = p["me"], p["partner"]
    lho, rho = SEATS[(SEATS.index(me) + 1) % 4], SEATS[(SEATS.index(me) + 3) % 4]
    H = p["hands"]
    h = H[me]
    S = suits(h)
    st, os_ = p["strain"], p.get("our_strain")
    tsuit = S[st] if st != "N" else ""
    lens = sorted((len(x) for x in S.values()), reverse=True)
    aces = sum("A" in x for x in S.values())
    f = {
        "hcp": hcp(h), "tlen": len(tsuit), "t_hon": sum(c in "AKQ" for c in tsuit),
        "t_tricks": trump_tricks(tsuit), "t_top5": sum(c in "AKQJT" for c in tsuit),
        "qt": sum(qt_halves(x) for x in S.values()) // 2,
        "qt_h": sum(qt_halves(x) for x in S.values()) / 2.0,
        "qt_side": sum(qt_halves(x) for s, x in S.items() if s != st) / 2.0,
        "aces": aces, "two_aces": aces >= 2,
        "def_tricks": sum(qt_halves(x) for s, x in S.items() if s != st) / 2.0 + trump_tricks(tsuit),
        "offence_hand": lens[0] + lens[1] >= 11 and sum(qt_halves(x) for x in S.values()) // 2 <= 2,
        "lv": p["lv"], "strain": st, "their_major": st in "HS",
        "our_strain": os_, "our_major": bool(os_) and os_ in "HS",
        "my_len_ours": len(S[os_]) if os_ and os_ != "N" else None,
        "their_vul": br.vulnerable(p["vul"], p["declarer"]), "our_vul": br.vulnerable(p["vul"], me),
        "passed_round": p["passed_round"], "direct": p["direct"], "my_last_game": p["my_last_game"],
        "we_doubled": p["we_doubled"], "my_last": p["my_last"],
        "partner_bid": p["partner_bid"], "level_jump": p["level_jump"],
        "scoring": p["scoring"],
        # actual (hidden) features
        "p_hcp_actual": hcp(H[part]), "we_hcp_actual": hcp(h) + hcp(H[part]),
        "our_fit_actual": (len(S[os_]) + len(suits(H[part])[os_])) if os_ and os_ != "N" else None,
        "their_fit_actual": (len(suits(H[lho])[st]) + len(suits(H[rho])[st])) if st != "N" else None,
        "their_hcp_actual": hcp(H[lho]) + hcp(H[rho]),
        # our side's last bid (the game they bid over) at DD
        "our_makes_actual": (p["bidon_tricks"] >= int(p["our_last"][0]) + 6)
        if p.get("bidon_tricks") is not None and p.get("our_last") else None,
    }
    # whose vulnerability: they_vul = they vulnerable, we not (their
    # sacrifice at unfavourable); we_vul = we vulnerable, they not
    f["vul_rel"] = {(False, True): "they_vul", (True, False): "we_vul"}.get((f["our_vul"], f["their_vul"]), "equal")
    f["short_ours"] = f["my_len_ours"] is not None and f["my_len_ours"] <= 1
    # Rick's penalty-double standard: four or more with two of the top
    # three, or three of the top five
    f["good_trumps"] = f["tlen"] >= 4 and (f["t_hon"] >= 2 or f["t_top5"] >= 3)
    f["lv_vul"] = f"{p['lv']}{'v' if f['their_vul'] else 'nv'}"
    for k in ("we_opened", "partner_opened", "responder_first", "partner_nt", "partner_doubled", "pen_run",
              "final_here", "final_doubled", "passed_hand", "me_bids"):
        f[k] = p.get(k)
    f["seat"] = "direct" if p["direct"] else "balancing" if p["passed_round"] else "other"
    seats = kn.get("seats") if kn else None
    if seats:
        K = {x: seats[SEATS.index(x)] for x in SEATS}
        f["p_lo"] = K[part]["lo"]
        f["known_min"] = f["hcp"] + K[part]["lo"]
        f["they_hi"] = K[lho]["hi"] + K[rho]["hi"]
        f["their_fit_shown"] = (K[lho]["len"][LEN_IX[st]] + K[rho]["len"][LEN_IX[st]]) if st != "N" else None
        f["our_fit_shown"] = (len(S[os_]) + K[part]["len"][LEN_IX[os_]]) if os_ and os_ != "N" else None
        f["ten_major"] = any(len(S[x]) + K[part]["len"][LEN_IX[x]] >= 10 for x in "HS")
        f["ten_any"] = any(len(S[x]) + K[part]["len"][LEN_IX[x]] >= 10 for x in "CDHS")
        f["fit_shown_max"] = max(len(S[x]) + K[part]["len"][LEN_IX[x]] for x in "CDHS")
        f["p_len_theirs"] = K[part]["len"][LEN_IX[st]] if st != "N" else None
        f["my_shown_theirs"] = K[me]["len"][LEN_IX[st]] if st != "N" else None
        f["bidder_len_shown"] = K[p["declarer"]]["len"][LEN_IX[st]] if st != "N" else None
        # partner's suit: the longest partner has shown, four or more
        # (ties: the strain of partner's last bid)
        pl = {x: K[part]["len"][LEN_IX[x]] for x in "CDHS"}
        plast = p.get("partner_last")
        pref = strain_of(plast) if plast and plast[0].isdigit() else None
        best = max(pl.values())
        if best >= 4:
            ps = pref if pref in pl and pl[pref] == best else max("SHDC", key=lambda x: pl[x])
            f["p_suit"], f["p_suit_len"], f["my_len_psuit"] = ps, best, len(S[ps])
        else:
            f["p_suit"], f["p_suit_len"], f["my_len_psuit"] = None, None, None
        f["short_psuit"] = f["my_len_psuit"] is not None and f["my_len_psuit"] <= 1
    else:
        for k in ("p_lo", "known_min", "they_hi", "their_fit_shown", "our_fit_shown", "ten_major", "ten_any",
                  "fit_shown_max", "p_len_theirs", "my_shown_theirs", "bidder_len_shown", "p_suit", "p_suit_len",
                  "my_len_psuit", "short_psuit"):
            f[k] = None
    art = kn.get("artificial") if kn else None
    L = len(p["calls"]) - (3 if p["passed_round"] else 1)
    f["their_artificial"] = bool(art[L]) if art and 0 <= L < len(art) else False
    f["rusty_call"] = kn.get("rusty_call") if kn else None
    f["rusty_dbl"] = f["rusty_call"] == "X"
    f["rusty_rule"] = kn.get("rusty_rule") if kn else None
    f["rusty_expl"] = kn.get("rusty_expl") if kn else None
    # the engine's double by kind: penalty (penalty-doubles.bid), or what
    # else a double means for this hand here
    rr, ex = f["rusty_rule"] or "", (f["rusty_expl"] or "").lower()
    f["rusty_x_kind"] = (None if not f["rusty_dbl"] else "penalty" if rr.startswith("penalty-doubles")
                         or ex.startswith("penalty") else next(
                             (k for k in ("negative", "support", "reopening", "responsive", "takeout")
                              if k in ex), "other"))
    f["rusty_pen"] = f["rusty_x_kind"] == "penalty"
    f["actual_call"] = p["call"]
    f["actual_dbl"] = p["call"] == "X"
    f["actual_bid"] = p["call"][0].isdigit()
    # the call actually made, by kind (act_kind), whether the alternative to
    # the double was observed, and whether the table's call is the engine's
    f["act_kind"] = p.get("act_kind")
    f["alt_observed"] = p.get("alt_observed")
    f["actual_is_rusty"] = f["rusty_call"] is not None and f["rusty_call"] == p["call"]
    return f


# ------------------------------------------------------------- statistics

def wilson(k, n, z=1.96):
    if not n:
        return (0.0, 0.0, 0.0)
    ph = k / n
    den = 1 + z * z / n
    c = (ph + z * z / (2 * n)) / den
    w = z * math.sqrt(ph * (1 - ph) / n + z * z / (4 * n * n)) / den
    return ph, max(0, c - w), min(1, c + w)


def mean_ci(xs):
    n = len(xs)
    if not n:
        return 0.0, 0.0
    m = sum(xs) / n
    if n < 2:
        return m, float("nan")
    sd = math.sqrt(sum((x - m) ** 2 for x in xs) / (n - 1))
    return m, 1.96 * sd / math.sqrt(n)


def bucket(v, spec):
    if v is None:
        return "n/a"
    if isinstance(spec, list):  # cut points: [a, b, c] -> <a, a..b-1, ..., >=c
        if v < spec[0]:
            return f"<{spec[0]}"
        for a, b in zip(spec, spec[1:]):
            if a <= v < b:
                return f"{a}" if b == a + 1 else f"{a}-{b - 1}" if float(a).is_integer() and float(b).is_integer() else f"{a}..<{b}"
        return f"{spec[-1]}+"
    return v


def table_rows(recs, key, spec=None):
    g = collections.defaultdict(list)
    for r in recs:
        g[bucket(r["f"][key], spec)].append(r)

    def order(k):
        if isinstance(k, (int, float)) and not isinstance(k, bool):
            return (0, k, "")
        try:
            return (0, float(str(k).lstrip("<").rstrip("+").split("-")[0].split("..")[0]) - (0.5 if str(k).startswith("<") else 0), "")
        except ValueError:
            return (1, 0, str(k))
    rows = []
    for k in sorted(g, key=order):
        rs = g[k]
        n = len(rs)
        s = sum(r["set"] for r in rs)
        ph, lo, hi = wilson(s, n)
        m, ci = mean_ci([r["imp"] for r in rs])
        rows.append({"value": k, "n": n, "sets": s, "p_set": ph, "lo": lo, "hi": hi,
                     "down": sum(r["down"] for r in rs) / n, "imp": m, "imp_ci": ci,
                     "mp": sum(r["mp"] for r in rs) / n,
                     "mp_par": sum(r.get("mp_par", 0) for r in rs) / n,
                     "dbl_rate": sum(r["f"]["actual_dbl"] for r in rs) / n})
    return rows


def score_variant(recs, expr):
    code = compile(expr, expr, "eval")
    res = {"n": 0, "sets": 0, "imp": 0, "mp": 0, "mp_par": 0.0, "imp_pass": 0, "mp_par_pass": 0.0,
           "halves": [[0, 0, 0, 0.0], [0, 0, 0, 0.0]]}
    xs, ms, mps = [], [], []
    for r in recs:
        try:
            v = eval(code, {"math": math}, dict(r["f"]))
        except TypeError:
            v = False
        if not v:
            continue
        res["n"] += 1
        res["sets"] += r["set"]
        res["imp"] += r["imp"]
        res["mp"] += r["mp"]
        res["mp_par"] += r.get("mp_par", 0)
        res["imp_pass"] += r.get("imp_pass", r["imp"])
        res["mp_par_pass"] += r.get("mp_par_pass", r.get("mp_par", 0))
        hh = res["halves"][r["half"]]
        hh[0] += 1
        hh[1] += r["imp"]
        hh[2] += r["mp"]
        hh[3] += r.get("mp_par", 0)
        xs.append(r["imp"])
        ms.append(r["mp"])
        mps.append(r.get("mp_par", 0))
    m, ci = mean_ci(xs) if xs else (0, 0)
    res["imp_per"] = m
    res["imp_ci_sum"] = ci * len(xs) if xs and not math.isnan(ci) else float("nan")
    res["imp_ci_deal"] = cluster_ci(recs, lambda r, c=code: r["imp"] if doubles(c, r) else 0)
    _, mci = mean_ci(ms) if ms else (0, 0)
    res["mp_ci_sum"] = mci * len(ms) if ms and not math.isnan(mci) else float("nan")
    _, pci = mean_ci(mps) if mps else (0, 0)
    res["mp_par_ci_sum"] = pci * len(mps) if mps and not math.isnan(pci) else float("nan")
    return res


def doubles(code, r):
    try:
        return bool(eval(code, {"math": math}, dict(r["f"])))
    except TypeError:
        return False


def cluster_ci(recs, value):
    """95% half-width of the sum of value(r) over recs, the deals as the
    sampling unit (one deal at many tables, or both tables of a match
    board, counts once): sqrt(C/(C-1) * sum over deals (S_d - mean)^2)."""
    sums = collections.defaultdict(float)
    for r in recs:
        sums[r["cluster"]] += value(r)
    c = len(sums)
    if c < 2:
        return float("nan")
    mean = sum(sums.values()) / c
    return 1.96 * math.sqrt(c / (c - 1) * sum((s - mean) ** 2 for s in sums.values()))


def score_diff(recs, expr, base):
    """The variant against a base rule, paired on the same positions:
    IMPs and MP gained, with the deal-clustered interval, and by half."""
    a, b = compile(expr, expr, "eval"), compile(base, base, "eval")
    res = {"changed": 0, "imp": 0, "mp": 0, "mp_par": 0.0, "imp_pass": 0, "mp_par_pass": 0.0,
           "halves": [0, 0], "halves_pass": [0, 0], "by_kind": {}}
    d = {}
    for r in recs:
        x = doubles(a, r) - doubles(b, r)
        d[id(r)] = x
        if x:
            res["changed"] += 1
            res["imp"] += x * r["imp"]
            res["mp"] += x * r["mp"]
            res["mp_par"] += x * r.get("mp_par", 0)
            res["imp_pass"] += x * r["imp_pass"]
            res["mp_par_pass"] += x * r["mp_par_pass"]
            res["halves"][r["half"]] += x * r["imp"]
            res["halves_pass"][r["half"]] += x * r["imp_pass"]
            k = res["by_kind"].setdefault(r.get("act_kind") or "?", {"n": 0, "imp": 0, "imp_pass": 0,
                                                                      "mp_par": 0.0, "halves": [0, 0]})
            k["n"] += x
            k["imp"] += x * r["imp"]
            k["imp_pass"] += x * r["imp_pass"]
            k["mp_par"] += x * r.get("mp_par", 0)
            k["halves"][r["half"]] += x * r["imp"]
    res["ci"] = cluster_ci(recs, lambda r: d[id(r)] * r["imp"])
    return res


def profile(recs):
    """The sacrifices themselves: the sacrificing side's HCP and trumps
    (actual), their level, the vulnerability, and how often our contract
    (our side's last bid) made at DD."""
    def dist(vals, cuts=None):
        c = collections.Counter(bucket(v, cuts) if cuts else v for v in vals)
        n = sum(c.values())
        return ", ".join(f"{k}: {v / n:.0%}" for k, v in sorted(c.items(), key=lambda kv: str(kv[0])))
    their_hcp = [r["f"]["their_hcp_actual"] for r in recs]
    tf = [r["f"]["their_fit_actual"] for r in recs if r["f"]["their_fit_actual"] is not None]
    mk = [r["f"]["our_makes_actual"] for r in recs if r["f"]["our_makes_actual"] is not None]
    n = len(recs)
    return {"n": n, "deals": len({r["cluster"] for r in recs}),
            "their_hcp_mean": sum(their_hcp) / n, "their_hcp": dist(their_hcp, [14, 17, 20]),
            "their_trumps_mean": sum(tf) / len(tf) if tf else None, "their_trumps": dist(tf, [8, 9, 10, 11]),
            "level": dist([r["lv"] for r in recs]), "vul": dist([r["f"]["vul_rel"] for r in recs]),
            "our_makes": (sum(mk) / len(mk), *wilson(sum(mk), len(mk))[1:]) if mk else None,
            "set": sum(r["set"] for r in recs) / n,
            "down_mean": sum(r["down"] for r in recs) / n}


# ------------------------------------------------------------- report

def load_recs(out, cfg):
    kn = {}
    kp = os.path.join(out, "know.jsonl")
    if os.path.exists(kp):
        for line in open(kp):
            if line.strip():
                r = json.loads(line)
                kn[r["id"]] = r
    derived = [(k, compile(v, k, "eval")) for k, v in (cfg.get("derived") or {}).items()]
    recs = []
    for line in position_lines(out):
        p = json.loads(line)
        qid = f"{p['key']}|{' '.join(p['calls'])}|{p['dealer']}|{p['vul']}"
        f = features(p, kn.get(qid))
        for k, c in derived:
            try:
                f[k] = eval(c, {"math": math}, dict(f))
            except TypeError:
                f[k] = None
        p["f"] = f
        p["cluster"] = " ".join(p["hands"][s] for s in SEATS)
        # The baseline (TOOLS 4): `imp`, `mp`, `mp_par` are the double
        # against the call actually made (default) or against passing;
        # the pass figures stay in `imp_pass` (a column of their own).
        p["imp_pass"], p["mp_pass"], p["mp_par_pass"] = p["imp"], p["mp"], p.get("mp_par", 0)
        if BASELINE == "actual":
            if "imp_act" not in p:
                raise SystemExit("positions extracted before the actual-call baseline: "
                                 "extract again, or --baseline pass")
            p["imp"], p["mp"], p["mp_par"] = p["imp_act"], p["mp_act"], p.get("mp_par_act", 0)
        recs.append(p)
    return recs


BASELINE = "actual"


def fmt_rows(rows):
    out = ["| value | positions | sets | P(set) [95%] | mean down | IMPs if doubled, a position [95%] | MP net | MP vs par field | doubled at the table |",
           "|---|---|---|---|---|---|---|---|---|"]
    for r in rows:
        out.append(f"| {r['value']} | {r['n']} | {r['sets']} | {r['p_set']:.2f} [{r['lo']:.2f}-{r['hi']:.2f}] | "
                   f"{r['down']:.2f} | {r['imp']:+.2f} ± {r['imp_ci']:.2f} | {r['mp']:+.2f} | {r['mp_par']:+.2f} | {r['dbl_rate']:.0%} |")
    return out


def fmt_var(name, expr, v):
    h = v["halves"]
    agree = (h[0][1] > 0) == (h[1][1] > 0)
    agree_mp = (h[0][3] > 0) == (h[1][3] > 0)
    return (f"| {name} | {v['n']} | {v['sets']} | **{v['imp']:+.0f}** ± {v['imp_ci_sum']:.0f} (deals ± {v['imp_ci_deal']:.0f}) | {v['imp_per']:+.2f} | "
            f"{h[0][0]}: {h[0][1]:+.0f} / {h[1][0]}: {h[1][1]:+.0f} ({'agree' if agree else 'differ'}) | "
            f"{v['mp']:+.0f} ± {v['mp_ci_sum']:.0f} | **{v['mp_par']:+.0f}** ± {v['mp_par_ci_sum']:.0f} | "
            f"{h[0][3]:+.0f} / {h[1][3]:+.0f} ({'agree' if agree_mp else 'differ'}) | "
            f"{v['imp_pass']:+.0f}; {v['mp_par_pass']:+.0f} | `{expr}` |")


def report(cfg, out, md_path=None, json_path=None):
    recs_all = load_recs(out, cfg)
    groups = cfg.get("groups") or {"all": "True"}
    lines = [f"# {cfg.get('name', 'double feature study')}", "", f"select: `{cfg['select']}`", ""]
    js = {"name": cfg.get("name"), "groups": {}}
    feats = cfg.get("features") or {}
    pools = {s: [s] for s in sorted({r["src"] for r in recs_all})}
    for pname, members in (cfg.get("pools") or {}).items():
        if any(m in pools for m in members):
            pools[pname] = members
    for src, members in pools.items():
        for gname, gexpr in groups.items():
            gc = compile(gexpr, gname, "eval")
            recs = []
            for r in recs_all:
                if r["src"] not in members:
                    continue
                try:
                    ok = eval(gc, {"math": math}, dict(r["f"]))
                except TypeError:
                    ok = False
                if ok:
                    recs.append(r)
            if not recs:
                continue
            tag = f"{src} / {gname}"
            g = {"n": len(recs)}
            js["groups"][tag] = g
            n = len(recs)
            s = sum(r["set"] for r in recs)
            ph, lo, hi = wilson(s, n)
            g["deals"] = len({r["cluster"] for r in recs})
            lines += [f"## {tag}: {n} positions, {g['deals']} distinct deals", "",
                      f"Set at DD: {s} ({ph:.0%}, {lo:.0%}-{hi:.0%}); doubled at the table "
                      f"{sum(r['f']['actual_dbl'] for r in recs)}, bid on {sum(r['f']['actual_bid'] for r in recs)}; "
                      f"doubling all: {sum(r['imp'] for r in recs):+.0f} IMPs, MP net {sum(r['mp'] for r in recs):+.0f}.", ""]
            bo = [r for r in recs if "bidon_vs_best" in r]
            if bo:
                lines.append(f"Bid on (context): makes {sum(r['bidon_makes'] for r in bo)} of {len(bo)}; "
                             f"beats the better of pass and double on {sum(r['bidon_vs_best'] > 0 for r in bo)}, "
                             f"{sum(r['bidon_vs_best'] for r in bo):+.0f} IMPs against it.")
                lines.append("")
            g["features"] = {}
            for fname, spec in feats.items():
                rows = table_rows(recs, fname, spec if spec else None)
                g["features"][fname] = rows
                lines += [f"### {fname}", ""] + fmt_rows(rows) + [""]
            g["variants"] = {}
            against = "the call actually made" if BASELINE == "actual" else "passing"
            lines += [f"### Variants (double where the expression holds; IMPs and MP against {against})", "",
                      "| variant | doubles | sets | IMPs ± 95% | a double | IMP halves even / odd (n: IMPs) | MP net ± 95% | MP vs par field ± 95% | MP-par halves | against passing: IMPs; MP vs par | expression |",
                      "|---|---|---|---|---|---|---|---|---|---|---|"]
            for vname, expr in (cfg.get("variants") or {}).items():
                v = score_variant(recs, expr)
                g["variants"][vname] = v
                lines.append(fmt_var(vname, expr, v))
            lines.append("")
            variants = cfg.get("variants") or {}
            for base in cfg.get("compare_to") or []:
                lines += [f"### Against `{base}` (paired on the same positions; ± the deal-clustered 95% interval)", "",
                          "| variant | positions changed | IMPs gained | MP gained | MP vs par gained | halves even / odd | against passing: IMPs (halves); MP vs par | by the call actually made: n, IMPs (halves) [IMPs against passing] |",
                          "|---|---|---|---|---|---|---|---|"]
                g.setdefault("diffs", {})[base] = {}
                for vname, expr in variants.items():
                    if vname == base:
                        continue
                    dv = score_diff(recs, expr, variants[base])
                    g["diffs"][base][vname] = dv
                    kinds = "; ".join(f"{k} {x['n']:+d}: {x['imp']:+.0f} ({x['halves'][0]:+.0f} / {x['halves'][1]:+.0f})"
                                      f" [{x['imp_pass']:+.0f}]"
                                      for k, x in sorted(dv["by_kind"].items(), key=lambda kv: -abs(kv[1]["n"])))
                    lines.append(f"| {vname} | {dv['changed']} | **{dv['imp']:+.0f}** ± {dv['ci']:.0f} | {dv['mp']:+.0f} | "
                                 f"{dv['mp_par']:+.0f} | {dv['halves'][0]:+.0f} / {dv['halves'][1]:+.0f} | "
                                 f"{dv['imp_pass']:+.0f} ({dv['halves_pass'][0]:+.0f} / {dv['halves_pass'][1]:+.0f}); "
                                 f"{dv['mp_par_pass']:+.0f} | {kinds} |")
                lines.append("")
            if gname in (cfg.get("profile_groups") or []):
                pr = profile(recs)
                g["profile"] = pr
                mk = pr["our_makes"]
                lines += ["### The sacrifices", "",
                          f"{pr['n']} positions on {pr['deals']} deals. Sacrificing side's HCP: mean "
                          f"{pr['their_hcp_mean']:.1f} ({pr['their_hcp']}); their trumps: mean "
                          f"{pr['their_trumps_mean']:.1f} ({pr['their_trumps']}); level: {pr['level']}; "
                          f"vulnerability: {pr['vul']}; our contract made at DD: "
                          + (f"{mk[0]:.0%} [{mk[1]:.0%}-{mk[2]:.0%}]" if mk else "n/a")
                          + f"; their bid set: {pr['set']:.0%}, mean {pr['down_mean']:.2f} down.", ""]
            for sw in cfg.get("sweeps") or []:
                lines += [f"### Sweep: {sw['name']}", "",
                          "| t | doubles | sets | IMPs | MP net | MP vs par | even IMPs / MP / MP-par | odd IMPs / MP / MP-par |",
                          "|---|---|---|---|---|---|---|---|"]
                res = {}
                for t in sw["values"]:
                    v = score_variant(recs, sw["template"].format(t=t))
                    res[t] = v
                    h = v["halves"]
                    lines.append(f"| {t} | {v['n']} | {v['sets']} | {v['imp']:+.0f} | {v['mp']:+.0f} | {v['mp_par']:+.0f} | "
                                 f"{h[0][1]:+.0f} / {h[0][2]:+.0f} / {h[0][3]:+.0f} | {h[1][1]:+.0f} / {h[1][2]:+.0f} / {h[1][3]:+.0f} |")
                pick = []
                for hi_, name in ((0, "even"), (1, "odd")):
                    for m, mn in ((1, "IMPs"), (2, "MP"), (3, "MP-par")):
                        best = max(sw["values"], key=lambda t: res[t]["halves"][hi_][m])
                        other = res[best]["halves"][1 - hi_][m]
                        pick.append(f"{mn}: chosen on {name} t={best}, scores {other:+.0f} on the other half")
                lines += ["", "Held out: " + "; ".join(pick) + ".", ""]
                g.setdefault("sweeps", {})[sw["name"]] = {str(k): v for k, v in res.items()}
    text = "\n".join(lines) + "\n"
    if md_path:
        open(md_path, "w").write(text)
    else:
        print(text)
    if json_path:
        json.dump(js, open(json_path, "w"), indent=1)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=["run", "extract", "know", "report"])
    ap.add_argument("config")
    ap.add_argument("--out", required=True, help="run directory (positions.jsonl, know.jsonl)")
    ap.add_argument("--only", help="sources to extract, comma-separated")
    ap.add_argument("--workers", type=int, default=int(os.environ.get("RBB_CPUS", "4")))
    ap.add_argument("--scratch", help="what {scratch} in the config's paths means (default: the parent of --out)")
    ap.add_argument("--baseline", choices=["actual", "pass"],
                    help="score the double against the call actually made (default; config `baseline`) or against passing")
    ap.add_argument("--p-model", default="default",
                    help="the doubling model weighting our failing contracts in the actual-call baseline "
                         "(errors_p profiles; 'one': p = 1, 'none': the table result)")
    ap.add_argument("--md")
    ap.add_argument("--json")
    a = ap.parse_args()
    global SCRATCH
    SCRATCH = a.scratch or os.path.dirname(os.path.abspath(a.out))
    cfg = tomllib.load(open(a.config, "rb"))
    global BASELINE
    BASELINE = a.baseline or cfg.get("baseline", "actual")
    P_MODEL["profile"] = a.p_model
    only = set(a.only.split(",")) if a.only else None
    if a.cmd in ("run", "extract"):
        extract(cfg, a.out, only)
    if a.cmd in ("run", "know"):
        know(cfg, a.out, a.workers)
    if a.cmd in ("run", "report"):
        report(cfg, a.out, a.md, a.json)


if __name__ == "__main__":
    main()
