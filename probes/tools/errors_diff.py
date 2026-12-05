#!/usr/bin/env python3
"""Compare two `rbb compare --json` runs by the errors yardstick (Rick,
2026-10-01): each side charged with its own errors, a contract that
goes down undoubled and beats par that way taken as doubled
(`par.ours_errors` / `par.reference_errors`, IMPs, `[NS, EW]`).

    probes/tools/errors_diff.py BASE.json VARIANT.json [--top N]

On every board where our auction changed: the change in our errors
(positive: the variant makes fewer), split by error type (contract,
doubling) and by side, the side that made the first differing call
("actor") against the other one.

The verdict (Rick, 2026-10-31) is the actor's alone: "when looking at a
specific change, we should just look at the side that is bidding that
change", its result taken as doubled where it went down undoubled above
par; the opponents' failure to double it says nothing about the call.
A bidding change is judged on the actor's contract errors, a doubling
change (`--judge doubling`) on the actor's doubling errors. Everything
else is printed as context.

The contract errors of the verdict are p-weighted (Rick, 2026-12-05):
a failing contract above par is charged p * doubled + (1 - p) *
undoubled, p the chance the opponents double it, from the fitted model
(probes/doubling-p-model.json, docs/TOOLS.md 2.2) of `--p-model PROFILE`
(default `default`, the mean of the BBA and Brill models; also brill,
bba, natural, expert-imp, expert-mp, expert-bam). The computation is
errors_p.py's. The old p = 1 verdict ("taken as doubled") is printed
beside it; `--p-model one` makes it the verdict, exactly as before. The
doubling errors keep the full gap, so `--judge doubling` is unchanged.
The context lines (p = 1) beside it: the change in distance from
par and the double-dummy IMPs to the actor (sideimps.py), each with the
even / odd board halves; then the first differing calls (base ->
variant) that gained and lost most, and the whole-set doubling errors
against BBA's before and after.

The compare JSON has par only where our contract differs from BBA's;
where one run matched BBA, its errors are BBA's from the other run.
"""
import argparse
import collections
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import errors_p  # noqa: E402

P_DEFAULT = 'default'
P_PROFILES = ['default', 'brill', 'bba', 'natural', 'expert-imp', 'expert-mp', 'expert-bam', 'one']
_MODEL = {'profile': None}


def set_p_model(profile):
    """Load the doubling model of `profile` into errors_p ('one': none,
    the p = 1 yardstick)."""
    if _MODEL['profile'] == profile:
        return
    errors_p.MODEL = None if profile == 'one' else errors_p.load_model(profile)
    _MODEL['profile'] = profile


def p_contract_errors(x, which, y=None):
    """The p-weighted contract errors [NS, EW] of table `which` ('ours' or
    'reference') on board x (y: the other run's board, for one without
    par), with the model set_p_model loaded; None where the table cannot
    be rebuilt."""
    r = errors_p.table_of(x, which, y)
    if r is None:
        return None
    return errors_p.errors(*r, pmode=True)['contract']

IMP_STEPS = [20, 50, 90, 130, 170, 220, 270, 320, 370, 430, 500, 600, 750, 900,
             1100, 1300, 1500, 1750, 2000, 2250, 2500, 3000, 3500, 4000]


def imp(d):
    n = sum(1 for v in IMP_STEPS if abs(d) >= v)
    return n if d >= 0 else -n


def call(c):
    if isinstance(c, str):
        return {'Pass': 'P', 'Double': 'X', 'Redouble': 'XX'}.get(c, c)
    b = c['Bid']
    return f"{b['level']}{b['strain'][0]}"


def errors(x, y):
    """(errors {contract, doubling}, our NS score, par NS) for board x;
    BBA's from y where x matched BBA."""
    p = x.get('par') or {}
    if p.get('ours_errors') is not None:
        return p['ours_errors'], p.get('ours_ns'), p.get('par_ns')
    q = y.get('par') or {}
    if x['our_contract'] == x['reference_contract'] and q.get('reference_errors') is not None:
        return q['reference_errors'], q.get('reference_ns'), q.get('par_ns')
    return None, None, None


def whole(boards):
    """Whole-set totals against BBA: (contract, doubling), BBA's minus ours."""
    c = d = 0
    for x in boards:
        p = x.get('par') or {}
        if p.get('ours_errors') is None:
            continue
        r, o = p['reference_errors'], p['ours_errors']
        c += sum(r['contract']) - sum(o['contract'])
        d += sum(r['doubling']) - sum(o['doubling'])
    return c, d


def verdict_cell(judge):
    """The cell of diff() that holds the verdict for `judge`."""
    return 'contract actor p' if judge == 'contract' else 'doubling actor'


def diff(base, var, judge='contract', p_model=P_DEFAULT):
    """The board-by-board comparison of two runs' boards: (cells, n,
    skipped, by, cnt, changed). cells[name] = [even, odd] IMPs; n =
    [even, odd] boards changed; by/cnt: IMPs and boards per first
    differing call; changed: (scenario, board, errors gain, actor side)
    per changed board, the gain the actor's `judge` errors (contract or
    doubling) only, the contract errors p-weighted by `p_model` ('one':
    taken as doubled). byj: that gain per first differing call. The
    cells 'contract actor p' / 'contract other p' are the p-weighted
    contract errors (equal to the p = 1 ones with 'one'); diff.p_fallback
    counts boards where they could not be rebuilt and p = 1 stood."""
    set_p_model(p_model)
    p_fallback = 0
    key = lambda x: (x['scenario'], x['board'])
    B = {key(x): x for x in base}

    # cells[name][half] = IMPs; half 0 even boards, 1 odd
    cells = collections.defaultdict(lambda: [0, 0])
    n = [0, 0]
    skipped = 0
    by = collections.Counter()
    cnt = collections.Counter()
    changed = []
    byj = collections.Counter()
    for v in var:
        b = B.get(key(v))
        if not b:
            continue
        ov = [call(c) for c in v['ours']]
        ob = [call(c) for c in b['ours']]
        if ov == ob:
            continue
        eb, sb, pb = errors(b, v)
        ev, sv, pv = errors(v, b)
        if eb is None or ev is None:
            skipped += 1
            continue
        try:
            h = int(v['board']) % 2
        except ValueError:
            h = 0
        n[h] += 1
        i = 0
        while i < min(len(ov), len(ob)) and ov[i] == ob[i]:
            i += 1
        seat = 'NESW'[('NESW'.index(v['dealer'][0]) + i) % 4]
        actor = 0 if seat in 'NS' else 1
        tot = 0
        for kind in ('contract', 'doubling'):
            for side in (0, 1):
                g = eb[kind][side] - ev[kind][side]
                who = 'actor' if side == actor else 'other'
                cells[f'{kind} {who}'][h] += g
                tot += g
        cells['errors'][h] += tot
        qb = qv = None
        if p_model != 'one':
            qb = p_contract_errors(b, 'ours', v)
            qv = p_contract_errors(v, 'ours', b)
            if qb is None or qv is None:
                p_fallback += 1
                qb = qv = None
        if qb is None:
            qb, qv = eb['contract'], ev['contract']
        for side in (0, 1):
            who = 'actor' if side == actor else 'other'
            cells[f'contract {who} p'][h] += qb[side] - qv[side]
        par = pv if pv is not None else pb
        if None not in (sb, sv, par):
            cells['distance from par'][h] += imp(abs(sb - par)) - imp(abs(sv - par))
            sg = 1 if actor == 0 else -1
            cells['side IMPs (actor)'][h] += imp(sg * (sv - sb))
        pre = ob[:i]
        while pre and pre[0] == 'P':
            pre.pop(0)
        k = f"{' '.join(pre[-3:])} : {ob[i] if i < len(ob) else '-'} -> {ov[i] if i < len(ov) else '-'}"
        by[k] += tot
        cnt[k] += 1
        ga = (qb[actor] - qv[actor]) if judge == 'contract' else eb[judge][actor] - ev[judge][actor]
        byj[k] += ga
        changed.append((v['scenario'], v['board'], ga, 'NS' if actor == 0 else 'EW', k))
    diff.byj = byj
    diff.p_fallback = p_fallback
    return cells, n, skipped, by, cnt, changed


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('base')
    ap.add_argument('variant')
    ap.add_argument('--top', type=int, default=6)
    ap.add_argument('--judge', choices=['contract', 'doubling'], default='contract',
                    help='the actor errors that judge the change: contract (a bidding change, default) or doubling')
    ap.add_argument('--p-model', default=P_DEFAULT, choices=P_PROFILES,
                    help='the doubling chance p of a failing contract above par, from the fitted model of this '
                         'profile (default: the mean of the BBA and Brill models); "one" takes it as doubled, '
                         'the verdict before 2026-12-05')
    a = ap.parse_args()
    base = json.load(open(a.base))['boards']
    var = json.load(open(a.variant))['boards']
    cells, n, skipped, by, cnt, _ = diff(base, var, a.judge, a.p_model)

    N = n[0] + n[1]
    print(f'boards changed {N} (even {n[0]}, odd {n[1]}; skipped {skipped})')

    def line(e, o, fmt):
        agree = 'agree' if (e > 0 and o > 0) or (e < 0 and o < 0) else 'differ'
        return (f'{e + o:{fmt}} IMPs ({(e + o) / N if N else 0:+.2f}/bd; '
                f'halves {e:{fmt}} / {o:{fmt}}, {agree}; positive = fewer)')
    if a.judge == 'contract' and a.p_model != 'one':
        e, o = cells['contract actor p']
        print(f'VERDICT: the actor\'s contract errors, p {a.p_model}, {line(e, o, "+.1f")}')
        e, o = cells['contract actor']
        print(f'  taken as doubled (p = 1, the verdict before 2026-12-05): {line(e, o, "+")}')
        if diff.p_fallback:
            print(f'  ({diff.p_fallback} boards could not be rebuilt for p and count at p = 1)')
    else:
        e, o = cells[f'{a.judge} actor']
        print(f'VERDICT: the actor\'s {a.judge} errors {line(e, o, "+")}')
    print('context:' if a.p_model == 'one' else 'context (p = 1):')
    order = ['errors', 'contract actor', 'contract other', 'doubling actor',
             'doubling other', 'distance from par', 'side IMPs (actor)']
    for name in order:
        e, o = cells[name]
        per = (e + o) / N if N else 0
        print(f'  {name:20} {e + o:+7}  ({e:+} / {o:+})  {per:+.2f}/bd')
    c = cells['contract actor'][0] + cells['contract actor'][1] + cells['contract other'][0] + cells['contract other'][1]
    d = cells['doubling actor'][0] + cells['doubling actor'][1] + cells['doubling other'][0] + cells['doubling other'][1]
    print(f'  by type: contract {c:+}, doubling {d:+}')
    cb, db = whole(base)
    cv, dv = whole(var)
    print(f'whole set vs BBA: contract {cb:+} -> {cv:+}, doubling {db:+} -> {dv:+} '
          f'(net {cb + db:+} -> {cv + dv:+})')
    byj = diff.byj
    print(f'first differing calls (context : base -> variant), the actor\'s {a.judge} errors '
          + ("(all errors):" if a.p_model == "one" else f"(p {a.p_model}; all errors, p = 1):"))
    for k, g in sorted(byj.items(), key=lambda z: z[1])[:a.top]:
        print(f'  {g:+6.0f} ({by[k]:+6}) {cnt[k]:5}  {k}')
    for k, g in sorted(byj.items(), key=lambda z: -z[1])[:a.top]:
        print(f'  {g:+6.0f} ({by[k]:+6}) {cnt[k]:5}  {k}')


if __name__ == '__main__':
    main()
