#!/usr/bin/env python3
"""A fitted model of `p`, the chance the defenders double a contract that goes
down (docs/reviews/2026-11-28-doubling.md, "A fitted p").

    probes/tools/doubling_model.py fit NAME=TABLES.jsonl[:filter]... [--out probes/doubling-p-model.json]
    probes/tools/doubling_model.py cases MODEL.json NAME=TABLES.jsonl[:filter]...

TABLES are doubling_study.py's `.tables.jsonl` (filter `NS` / `EW`: only
contracts declared by that side, e.g. the Brill field's N-S contracts,
which Brill defends). The sample: every final contract that goes down at
DD above par (where the errors yardstick takes it as doubled); the
outcome: the defenders doubled it (their decision, at the table). A
contract that was doubled is scored on its result there; p is only ever
looked up for undoubled ones.

Features are what the defenders could know: the auction up to the final
bid (never the calls after it), the would-be doubler's own hand, and the
DD undertricks as the scale of the outcome. Logistic regression with an L2
penalty, fitted by Newton's method on standardised features, standard
library only; p is clamped to [0.01, 0.97]. Boards are split by a hash of
the deal: 80% to fit, 20% held out for the Brier score, log loss and the
calibration table, against the band table (band x declarer vul x
undertricks, from the same training rows) and a constant.
"""
import argparse
import collections
import hashlib
import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import brill_report as br  # noqa: E402

SEATS = "NESW"
STRAINS = "CDHSN"
LO, HI = 0.01, 0.97
HCPV = {"A": 4, "K": 3, "Q": 2, "J": 1}


def seat_at(first, i):
    return SEATS[(SEATS.index(first) + i) % 4]


def side(s):
    return "NS" if s in "NS" else "EW"


def is_bid(c):
    return c[:1].isdigit()


def band(level, strain):
    if level >= 6:
        return "slam"
    if level >= {"N": 3, "H": 4, "S": 4, "C": 5, "D": 5}[strain]:
        return "game"
    return "part 1-2" if level <= 2 else "part 3+"


def strain_of(c):
    return "N" if c.endswith("NT") else c[1]


def shown_hcp(call, first_action_of_side, prev_bid):
    """A crude reading of the HCP a call shows (for the balance of power)."""
    if call == "X":
        return 15 if prev_bid and prev_bid.endswith("NT") else 12
    if call == "XX":
        return 10
    if not is_bid(call):
        return 0
    lv, s = int(call[0]), strain_of(call)
    if first_action_of_side == "open":
        if s == "N":
            return {1: 15, 2: 20, 3: 25}.get(lv, 10)
        if lv == 1:
            return 12
        if lv == 2 and s == "C":
            return 22
        return 6
    if first_action_of_side == "overcall":
        if s == "N" and lv == 1:
            return 15
        return 8 if lv <= 2 else 6
    return 0


AUCTION_TYPES = ("uncontested", "competitive", "pushed", "balancing", "sacrifice", "penalty", "doubled only")


def features(deal, dealer, calls, contract, tricks, vul, par_ns):
    """The feature dict of a final contract (level, strain, dbl, declarer)
    with declarer's DD tricks; calls the whole auction (only those up to
    the final bid are read)."""
    lv, s, _, decl = contract
    L = max(i for i, c in enumerate(calls) if is_bid(c))
    pre = calls[:L + 1]
    D = side(decl)
    seats = [seat_at(dealer, i) for i in range(len(pre))]
    defs = [(i, c) for i, c in enumerate(pre) if side(seats[i]) != D and c != "Pass"]
    decs = [(i, c) for i, c in enumerate(pre) if side(seats[i]) == D and c != "Pass"]
    def_bids = [(i, c) for i, c in defs if is_bid(c)]
    first_bid = next((i for i, c in enumerate(pre) if is_bid(c)), None)
    def_opened = first_bid is not None and side(seats[first_bid]) != D
    # the defenders' shown strength
    shown = 0
    acted = {}
    prev_bid = None
    for i, c in enumerate(pre):
        sd = side(seats[i])
        if c != "Pass" and sd != D:
            kind = "open" if (is_bid(c) and i == first_bid) else ("overcall" if seats[i] not in acted else "later")
            shown += shown_hcp(c, kind, prev_bid)
            acted[seats[i]] = True
        elif c != "Pass":
            acted[seats[i]] = True
        if is_bid(c):
            prev_bid = c
    shown = min(shown, 30)
    # penalty-oriented: a double of their notrump, a redouble, a penalty pass
    pen = False
    pen1nt = False   # a double of their 1NT opening, directly: Rick's "equivalent hand"
    for i, c in enumerate(pre):
        if side(seats[i]) == D:
            continue
        j = i - 1
        while j >= 0 and pre[j] == "Pass":
            j -= 1
        if c == "X" and j >= 0 and is_bid(pre[j]) and pre[j].endswith("NT") and side(seats[j]) == D:
            pen = True
            if pre[j] == "1NT" and j == i - 1 and j == first_bid_index(pre):
                pen1nt = True
        if c == "XX":
            pen = True
        # a double of theirs left in by partner (two passes later the other defender passed)
        if c == "X" and i + 2 < len(pre) and pre[i + 1] == "Pass" and pre[i + 2] == "Pass" \
                and side(seats[i + 2]) != D and i + 3 <= L:
            pen = True
    def_x = any(c == "X" for _, c in defs)
    def_game = any(band(int(c[0]), strain_of(c)) in ("game", "slam") for _, c in def_bids)
    vd, vf = br.vulnerable(vul, decl), br.vulnerable(vul, "E" if D == "NS" else "N")
    def_par = -par_ns if D == "NS" else par_ns
    # auction type
    if pen:
        at = "penalty"
    elif def_game or def_par >= 300:
        at = "sacrifice"
    elif not defs:
        at = "uncontested"
    elif not def_bids:
        at = "doubled only"
    elif L >= 3 and pre[L - 1] == "Pass" and pre[L - 2] == "Pass" and \
            side(seats[max(i for i, c in enumerate(pre[:L]) if is_bid(c))]) != D:
        at = "balancing"
    else:
        last_def = max(i for i, _ in defs)
        at = "pushed" if any(i > last_def and is_bid(c) for i, c in decs[:-1]) else "competitive"
    # the defenders' hands
    hands = br.deal_hands(deal)
    behind = SEATS[(SEATS.index(decl) + 1) % 4]
    front = SEATS[(SEATS.index(decl) + 3) % 4]

    def tr(h):
        if s == "N":
            return 0, 0
        x = dict(zip("SHDC", h.split(".")))[s]
        return len(x), sum(ch in "AKQ" for ch in x)
    tb, hb = tr(hands[behind])
    tf, hf = tr(hands[front])
    hcpb = sum(HCPV.get(ch, 0) for ch in hands[behind])
    hcpf = sum(HCPV.get(ch, 0) for ch in hands[front])
    ut = lv + 6 - tricks
    bd = band(lv, s)
    f = {
        "ut": min(ut, 4), "ut1": float(ut == 1), "level": lv, "nt": float(s == "N"),
        "game": float(bd in ("game", "slam")), "slam": float(bd == "slam"),
        "decl_vul": float(vd), "def_vul": float(vf),
        "def_opened": float(def_opened), "def_x": float(def_x), "def_bids": min(len(def_bids), 3),
        "def_shown": shown,
        "t_behind": tb, "h_behind": hb, "t_front": tf, "h_front": hf,
        "t_max": max(tb, tf), "hcp_max": max(hcpb, hcpf), "hcp_behind": hcpb,
    }
    for a in AUCTION_TYPES[1:]:
        f["at_" + a] = float(at == a)
    f["ut_x_sac"] = f["ut"] * f["at_sacrifice"]
    f["ut_x_unc"] = f["ut"] * float(at == "uncontested")
    f["ut_x_vul"] = f["ut"] * f["decl_vul"]
    f["sac_x_vul"] = f["at_sacrifice"] * f["decl_vul"]
    f["lvl1"] = float(lv == 1)
    f["pen1nt"] = float(pen1nt)
    return f, at, bd


# ---------------------------------------------------------------- data

def doubler_side(calls, dealer):
    who = None
    for i, c in enumerate(calls):
        if c == "X":
            who = seat_at(dealer, i)
        elif c not in ("Pass", "XX"):
            who = None
    return side(who) if who else None


def above_par(contract, tricks, vul, par_ns, par_rank):
    lv, s, _, decl = contract
    u = br.ns_score((lv, s, 0, decl), tricks, vul)
    mine = (lambda x: x) if decl in "NS" else (lambda x: -x)
    return br.rank(lv, s) > par_rank or mine(u) > mine(par_ns)


def rows_of(path, filt):
    out = []
    for line in open(path):
        t = json.loads(line)
        c = t["contract"]
        if not c:
            continue
        c = tuple(c)
        sides = "".join(x for x in filt.split(",") if x in ("NS", "EW"))
        forms = [x[5:] for x in filt.split(",") if x.startswith("form=")]
        if forms and t.get("scoring") not in forms:
            continue
        if sides and c[3] not in sides:
            continue
        if t["ddtricks"] >= c[0] + 6 or not above_par(c, t["ddtricks"], t["vul"], t["par_ns"], t["par_rank"]):
            continue
        y = 1 if c[2] >= 1 and doubler_side(t["calls"], t["dealer"]) not in (None, side(c[3])) else 0
        f, at, bd = features(t["deal"], t["dealer"], t["calls"], c, t["ddtricks"], t["vul"], t["par_ns"])
        held = int(hashlib.md5(t["deal"].encode()).hexdigest(), 16) % 5 == 0
        out.append({"f": f, "y": y, "at": at, "band": bd, "vul": br.vulnerable(t["vul"], c[3]), "form": t.get("scoring"),
                    "ut": min(c[0] + 6 - t["ddtricks"], 3), "held": held, "lv": c[0], "strain": c[1]})
    return out


# ---------------------------------------------------------------- fit

def solve(A, b):
    n = len(b)
    M = [row[:] + [b[i]] for i, row in enumerate(A)]
    for c in range(n):
        p = max(range(c, n), key=lambda r: abs(M[r][c]))
        M[c], M[p] = M[p], M[c]
        piv = M[c][c]
        if abs(piv) < 1e-12:
            continue
        for r in range(n):
            if r != c and M[r][c]:
                k = M[r][c] / piv
                row_c = M[c]
                M[r] = [x - k * y for x, y in zip(M[r], row_c)]
    return [M[i][n] / M[i][i] if abs(M[i][i]) > 1e-12 else 0.0 for i in range(n)]


def fit(rows, names, lam=2.0, iters=12):
    mu = {k: sum(r["f"][k] for r in rows) / len(rows) for k in names}
    sd = {k: (sum((r["f"][k] - mu[k]) ** 2 for r in rows) / len(rows)) ** 0.5 or 1.0 for k in names}
    X = [[1.0] + [(r["f"][k] - mu[k]) / sd[k] for k in names] for r in rows]
    y = [r["y"] for r in rows]
    d = len(names) + 1
    w = [0.0] * d
    base = sum(y) / len(y)
    w[0] = math.log(base / (1 - base))
    for _ in range(iters):
        g = [0.0] * d
        H = [[0.0] * d for _ in range(d)]
        for x, yy in zip(X, y):
            z = sum(a * b for a, b in zip(w, x))
            p = 1 / (1 + math.exp(-max(-30, min(30, z))))
            e = p - yy
            v = p * (1 - p)
            for i in range(d):
                xi = x[i]
                if xi == 0:
                    continue
                g[i] += e * xi
                vi = v * xi
                Hi = H[i]
                for j in range(i, d):
                    Hi[j] += vi * x[j]
        for i in range(d):
            for j in range(i):
                H[i][j] = H[j][i]
        for i in range(1, d):
            g[i] += lam * w[i]
            H[i][i] += lam
        step = solve(H, g)

        def loss(w):
            tot = 0.0
            for x, yy in zip(X, y):
                z = max(-30, min(30, sum(a * b for a, b in zip(w, x))))
                tot += math.log1p(math.exp(z)) - yy * z
            return tot + 0.5 * lam * sum(v * v for v in w[1:])
        old = loss(w)
        t = 1.0
        for _ in range(30):
            nw = [a - t * b for a, b in zip(w, step)]
            if loss(nw) <= old + 1e-9:
                break
            t /= 2
        w = nw
        if max(abs(t * s) for s in step) < 1e-6:
            break
    return {"names": names, "mu": mu, "sd": sd, "w": w, "lam": lam, "n": len(rows), "rate": base}


def predict(model, f):
    z = model["w"][0] + sum(model["w"][i + 1] * (f[k] - model["mu"][k]) / model["sd"][k]
                            for i, k in enumerate(model["names"]))
    p = 1 / (1 + math.exp(-max(-30, min(30, z))))
    return min(HI, max(LO, p))


def band_table(rows, k=20):
    cell = collections.Counter()
    cn = collections.Counter()
    for r in rows:
        cell[(r["band"], r["vul"], r["ut"], "x")] += r["y"]
        cell[(r["band"], r["vul"], r["ut"], "n")] += 1
        cn[(r["band"], r["ut"], "x")] += r["y"]
        cn[(r["band"], r["ut"], "n")] += 1

    def p(r):
        prior = cn[(r["band"], r["ut"], "x")] / cn[(r["band"], r["ut"], "n")] if cn[(r["band"], r["ut"], "n")] else 0.05
        n = cell[(r["band"], r["vul"], r["ut"], "n")]
        x = cell[(r["band"], r["vul"], r["ut"], "x")]
        return min(HI, max(LO, (x + k * prior) / (n + k)))
    return p


def scores(ps, ys):
    brier = sum((p - y) ** 2 for p, y in zip(ps, ys)) / len(ys)
    ll = -sum(y * math.log(p) + (1 - y) * math.log(1 - p) for p, y in zip(ps, ys)) / len(ys)
    return brier, ll


NAMES = None  # every feature but the redundant ones


def first_bid_index(calls):
    return next((i for i, c in enumerate(calls) if is_bid(c)), None)


def feature_names(rows):
    return [k for k in rows[0]["f"] if k not in ("t_max",)]


def p_of(model, f, ruled=False):
    """p for features f from the model; with `ruled`, Rick's 2026-11-28
    ruling for the runout from a double of their 1NT opening instead."""
    if ruled and f.get("pen1nt"):
        return PENALTY_PRIOR
    return predict(model, f)


# Rick (2026-11-28): "1NT (X) showing an equivalent hand. this is nearly
# 100% p." Fitted since 2026-11-30 (feature `pen1nt`): the experts of
# bridge_deals_db double that runout 36% of the time above par (1,829
# contracts; 51% at IMPs and 62% at matchpoints when the doubler holds 15+
# and no five-card major), so the ruling is not confirmed and the model's
# value stands; `ruled=True` (errors_p.py --ruled-1nt) restores it.
PENALTY_PRIOR = 0.95


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=["fit"])
    ap.add_argument("specs", nargs="+")
    ap.add_argument("--out", default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "doubling-p-model.json"))
    ap.add_argument("--lam", type=float, default=2.0)
    ap.add_argument("--merge", action="store_true", help="keep the models already in --out that are not refitted")
    a = ap.parse_args()
    models = json.load(open(a.out))["models"] if a.merge and os.path.exists(a.out) else {}
    for spec in a.specs:
        name, _, rest = spec.partition("=")
        path, _, filt = rest.partition(":")
        rows = rows_of(path, filt)
        train = [r for r in rows if not r["held"]]
        test = [r for r in rows if r["held"]]
        names = feature_names(rows)
        m = fit(train, names, a.lam)
        pen = [r for r in rows if r["at"] == "penalty"]
        p1 = [r for r in rows if r["f"]["pen1nt"]]
        m["penalty"] = {"n": len(pen), "doubled": sum(r["y"] for r in pen),
                        "1nt_opening_n": len(p1), "1nt_opening_doubled": sum(r["y"] for r in p1),
                        "1nt_opening_fitted_p": (sum(predict(m, r["f"]) for r in p1) / len(p1)) if p1 else None}
        bt = band_table(train)
        ys = [r["y"] for r in test]

        def mp(r, m=m):
            return p_of(m, r["f"])
        pm = [mp(r) for r in test]
        pb = [bt(r) for r in test]
        pc = [min(HI, max(LO, m["rate"]))] * len(test)
        res = {"model": scores(pm, ys), "band table": scores(pb, ys), "constant": scores(pc, ys)}
        print(f"## {name}: {len(rows)} contracts down above par ({sum(r['y'] for r in rows)} doubled), "
              f"fit on {len(train)}, held out {len(test)}")
        print("| on the held-out boards | Brier | log loss |\n|---|---|---|")
        for k, (b, l) in res.items():
            print(f"| {k} | {b:.4f} | {l:.4f} |")
        # calibration by decile of the model's p
        order = sorted(range(len(test)), key=lambda i: pm[i])
        print("\n| decile | contracts | mean p (model) | doubled | mean p (band table) |\n|---|---|---|---|---|")
        for d in range(10):
            ix = order[d * len(order) // 10:(d + 1) * len(order) // 10]
            if not ix:
                continue
            print(f"| {d + 1} | {len(ix)} | {sum(pm[i] for i in ix) / len(ix):.3f} | "
                  f"{sum(ys[i] for i in ix) / len(ix):.3f} | {sum(pb[i] for i in ix) / len(ix):.3f} |")
        print("\n| auction type | contracts | doubled | mean p (model) | mean p (band table) |\n|---|---|---|---|---|")
        by = collections.defaultdict(list)
        for i, r in enumerate(test):
            by[r["at"]].append(i)
        for at in AUCTION_TYPES:
            ix = by.get(at, [])
            if ix:
                print(f"| {at} | {len(ix)} | {sum(ys[i] for i in ix) / len(ix):.3f} | "
                      f"{sum(pm[i] for i in ix) / len(ix):.3f} | {sum(pb[i] for i in ix) / len(ix):.3f} |")
        pz = m["penalty"]
        print(f"\npenalty-oriented contracts: {pz['n']} ({pz['doubled']} doubled); of them the runout from a "
              f"direct double of their 1NT opening: {pz['1nt_opening_n']} ({pz['1nt_opening_doubled']} doubled, "
              f"the model {pz['1nt_opening_fitted_p'] or 0:.2f}; Rick's ruled p {PENALTY_PRIOR} only with --ruled-1nt)")
        # typical cases (all rows, model p averaged over the matching contracts)
        cases = {
            "1-level part score, 1 down, uncontested": lambda r: r["lv"] == 1 and r["ut"] == 1 and r["at"] == "uncontested",
            "competitive 3-level, 1 down": lambda r: r["lv"] == 3 and r["strain"] != "N" and r["band"] == "part 3+" and r["ut"] == 1 and r["at"] in ("competitive", "pushed", "balancing"),
            "non-vul save over their vul game, 2 down": lambda r: r["at"] == "sacrifice" and not r["vul"] and r["f"]["def_vul"] and r["ut"] == 2,
            "non-vul save over their vul game, 3+ down": lambda r: r["at"] == "sacrifice" and not r["vul"] and r["f"]["def_vul"] and r["ut"] == 3,
            "game try failed by one (uncontested game, 1 down)": lambda r: r["band"] == "game" and r["at"] == "uncontested" and r["ut"] == 1,
            "5-level save over their 4M": lambda r: r["at"] == "sacrifice" and r["lv"] == 5,
            "runout after a penalty-oriented double": lambda r: r["at"] == "penalty",
            "runout from a direct double of their 1NT opening": lambda r: r["f"]["pen1nt"] == 1,
            "the defenders showed 20+ HCP (balance of power theirs)": lambda r: r["f"]["def_shown"] >= 20,
        }
        print("\n| case | contracts | doubled | model p | band table p |\n|---|---|---|---|---|")
        for cname, fn in cases.items():
            ix = [r for r in rows if fn(r)]
            if not ix:
                print(f"| {cname} | 0 | - | - | - |")
                continue
            print(f"| {cname} | {len(ix)} | {sum(r['y'] for r in ix) / len(ix):.3f} | "
                  f"{sum(mp(r) for r in ix) / len(ix):.3f} | {sum(bt(r) for r in ix) / len(ix):.3f} |")
        top = sorted(zip(names, m["w"][1:]), key=lambda z: -abs(z[1]))[:10]
        print("\nlargest standardised weights: " + ", ".join(f"{k} {v:+.2f}" for k, v in top) + "\n")
        m["validation"] = {k: {"brier": v[0], "logloss": v[1]} for k, v in res.items()}
        models[name] = m
    with open(a.out, "w") as f:
        json.dump({"about": "doubling_model.py fit: logistic p of a double, by environment; "
                   "pen1nt fitted; penalty_prior_p is Rick's ruled value, used only on request (errors_p.py --ruled-1nt)",
                   "clamp": [LO, HI], "penalty_prior_p": PENALTY_PRIOR, "models": models}, f, indent=1)
    print(f"wrote {a.out}", file=sys.stderr)


if __name__ == "__main__":
    main()
