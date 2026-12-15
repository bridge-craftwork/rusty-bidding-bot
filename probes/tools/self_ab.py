#!/usr/bin/env python3
"""Self A/B of a convention BBA does not play (Rick, 2026-10-05: "for
conventions BBA doesn't have, we should compare against ourself, to see
if the convention aids or not"): the same deals bid twice by our engine,
once with the base card changes and once with the variant's, judged by
the errors yardstick (errors_diff.py: each side charged with its own
errors, IMPs).

One convention:

    probes/tools/self_ab.py --name kickback \\
        --scenarios Minor_Game_Or_Slam Slam_After_Major_Fit \\
        --base slam.kickback.play=false --variant slam.kickback.play=true

A sweep (one line per convention at the end):

    probes/tools/self_ab.py --batch probes/self-ab.toml [--only a,b] [--reuse]

where the TOML has one table per convention:

    [[ab]]
    name      = "kickback"
    scenarios = ["Minor_Game_Or_Slam", "Slam_After_Major_Fit"]
    base      = ["slam.kickback.play=false"]
    variant   = ["slam.kickback.play=true"]
    judge     = "contract"  # optional: "doubling" for a doubling
                          # convention; the verdict is the actor's errors
                          # of that kind (Rick, 2026-10-31)
    side      = "ns"      # optional: "ns" or "ew" plays the variant alone
                          # (compare --ns-set / --ew-set); default both

`side` matters for competitive conventions: with `--set` both pairs
play the convention, so a board can change because the opponents used
it. The actor split (the side that made the first differing call)
attributes most of that, but the other pair's errors then mix their
reply to the convention with their own use of it. With `side = "ns"`
only one pair has it, which is the "practice my card" question.

Deals with no reference auction (`rbb select --pbn` output) work: they get a
four-pass reference by `add_reference`, which both arms leave at the first
call. `--self-test` checks that path.

Each run is `compare` on every board of the scenarios (500 each; IMP
verdicts need them), through ./cpu-gate.sh, with --par, writing
`<out>/<name>.base.json` and `<out>/<name>.variant.json` (default out:
.rbb-cache/self-ab). `--reuse` keeps JSON files that are already there.

The verdict line: boards changed; the change in the actor's errors of
the judged kind, its contract errors p-weighted as errors_diff.py's
verdict is (`--p-model`, default the mean of BBA and Brill; `one` for
the p = 1 verdict; Rick, 2026-12-05), the p = 1 figure beside it; the
actor's errors (contract, doubling, p = 1; positive: the variant makes
fewer) and the other
side's; double-dummy IMPs to the actor; whether the even and odd board
halves agree in sign on the actor's errors; z, the actor's total over
its standard error; and the verdict: gains / loses when the halves
agree, the total is 3 IMPs or more and |z| >= 2, "leans" for
1 <= |z| < 2, else neutral.
"""
import argparse
import json
import os
import subprocess
import sys
import tomllib

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))
sys.path.insert(0, HERE)
import errors_diff  # noqa: E402

PBS = os.path.abspath(os.path.join(ROOT, '..', 'Practice-Bidding-Scenarios'))
if not os.path.isdir(PBS):
    # A worktree under .claude/worktrees: the sibling checkouts are beside
    # the main checkout.
    PBS = '/Volumes/Express2T/Development/GitHub/Practice-Bidding-Scenarios'


PACK = os.path.abspath(os.path.join(ROOT, '..', 'bridge-common-conventions'))
if not os.path.isdir(PACK):
    # A worktree elsewhere: the pack checkout is beside the main checkout.
    PACK = '/Volumes/Express2T/Development/GitHub/bridge-common-conventions'


def rules_args(a):
    """--rules for compare: the pack checkout (default), or none for `builtin`."""
    return [] if a.rules == 'builtin' else ['--rules', a.rules]

def set_args(changes, side):
    flag = {'ns': '--ns-set', 'ew': '--ew-set'}.get(side or 'both', '--set')
    out = []
    for c in changes:
        out += [flag, c]
    return out


def add_reference(pbs, scenarios, work):
    """A PBS-shaped directory whose boards all carry an `[Auction]`.

    `compare` replays a reference auction and takes the boards of a file
    that has none for nothing (0 boards). A self A/B has no reference:
    both arms are our own bidding. Deals straight from `rbb select --pbn`
    therefore get a four-pass auction by the dealer, which our engine departs
    from at its first call, so both arms bid every board in full. Only the
    scenarios that need it are copied (to `work`); `pbs` itself is left
    alone, and the other folders (bbsa, btn) are linked. Returns the
    directory `compare` should read (`pbs` when nothing needed it)."""
    import re
    todo = {}
    for name in scenarios:
        f = os.path.join(pbs, 'bba', name + '.pbn')
        if not os.path.exists(f):
            continue
        text = open(f, errors='replace').read()
        parts = re.split(r'(?m)^(?=\[Event )', text)
        if all(('[Auction ' in b) or not b.startswith('[Event ') for b in parts):
            continue
        out = []
        for b in parts:
            if b.startswith('[Event ') and '[Auction ' not in b:
                m = re.search(r'\[Dealer "([NESW])"\]', b)
                dealer = m.group(1) if m else 'N'
                # before the first tag that follows the deal's own, or at the end
                b = b.rstrip('\n') + f'\n[Auction "{dealer}"]\nPass Pass Pass Pass\n\n'
            out.append(b)
        todo[name] = ''.join(out)
    if not todo:
        return pbs
    os.makedirs(os.path.join(work, 'bba'), exist_ok=True)
    for entry in os.listdir(pbs):
        dst = os.path.join(work, entry)
        if entry != 'bba' and not os.path.lexists(dst):
            os.symlink(os.path.join(pbs, entry), dst)
    for f in os.listdir(os.path.join(pbs, 'bba')):
        dst = os.path.join(work, 'bba', f)
        if f[:-4] not in todo and not os.path.lexists(dst):
            os.symlink(os.path.join(pbs, 'bba', f), dst)
    for name, text in todo.items():
        open(os.path.join(work, 'bba', name + '.pbn'), 'w').write(text)
    return work


def self_test():
    import tempfile
    with tempfile.TemporaryDirectory() as d:
        os.makedirs(os.path.join(d, 'pbs', 'bba'))
        os.makedirs(os.path.join(d, 'pbs', 'bbsa'))
        deal = '[Deal "N:AQ.K.J.T 2.3.4.5 6.7.8.9 A.B.C.D"]'
        bare = f'[Event "X"]\n[Board "1"]\n[Dealer "S"]\n[Vulnerable "None"]\n{deal}\n\n'
        full = f'[Event "Y"]\n[Board "1"]\n[Dealer "N"]\n{deal}\n[Auction "N"]\n1C Pass\n\n'
        open(os.path.join(d, 'pbs', 'bba', 'Bare.pbn'), 'w').write('% PBN 2.1\n' + bare + bare.replace('"1"', '"2"'))
        open(os.path.join(d, 'pbs', 'bba', 'Full.pbn'), 'w').write(full)
        pbs = os.path.join(d, 'pbs')
        # nothing to add: the directory comes back unchanged
        assert add_reference(pbs, ['Full'], os.path.join(d, 'w0')) == pbs
        w = add_reference(pbs, ['Bare', 'Full'], os.path.join(d, 'w1'))
        assert w != pbs
        t = open(os.path.join(w, 'bba', 'Bare.pbn')).read()
        assert t.count('[Auction "S"]\nPass Pass Pass Pass') == 2, t
        assert t.startswith('% PBN 2.1'), t
        # a file that has its auctions is linked, not copied; the source is untouched
        assert os.path.islink(os.path.join(w, 'bba', 'Full.pbn'))
        assert '[Auction' not in open(os.path.join(pbs, 'bba', 'Bare.pbn')).read()
        assert os.path.islink(os.path.join(w, 'bbsa'))
    print('self_ab self-test: ok')


def run_compare(scenarios, changes, side, out, a):
    if a.reuse and os.path.exists(out):
        return
    pbs = add_reference(a.pbs, scenarios, os.path.join(os.path.dirname(os.path.abspath(out)), '_pbs'))
    cmd = [os.path.join(ROOT, 'cpu-gate.sh'), os.path.join(ROOT, 'target/release/rbb'),
           'compare', *scenarios, '--pbs', pbs, *rules_args(a),
           '--par', '--dd-cache', a.dd_cache, '--json', out, *set_args(changes, side)]
    print('$', ' '.join(cmd), file=sys.stderr)
    r = subprocess.run(cmd, cwd=ROOT, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    if r.returncode != 0:
        sys.exit(f'compare failed:\n{r.stderr[-2000:]}')


def verdict(name, spec, base_path, var_path, a):
    base = json.load(open(base_path))['boards']
    var = json.load(open(var_path))['boards']
    judge = spec.get('judge', 'contract')
    cells, n, skipped, by, cnt, changed = errors_diff.diff(base, var, judge, a.p_model)
    N = n[0] + n[1]
    tot = lambda k: sum(cells[k])
    # The actor's own errors of the judged kind (Rick, 2026-10-31):
    # contract for a bidding convention, doubling for a doubling one;
    # the contract errors p-weighted (--p-model; Rick, 2026-12-05).
    act = list(cells[errors_diff.verdict_cell(judge)])
    old = sum(cells[f'{judge} actor'])
    a_tot = act[0] + act[1]
    agree = (act[0] > 0 and act[1] > 0) or (act[0] < 0 and act[1] < 0)
    # z: the actor's total over its standard error (board swings taken
    # as independent).
    g = [c[2] for c in changed]
    sd = (sum(x * x for x in g) / len(g) - (sum(g) / len(g)) ** 2) ** 0.5 if g else 0
    z = a_tot / (sd * len(g) ** 0.5) if sd else 0.0
    if N == 0 or abs(a_tot) < 3 or not agree or abs(z) < 1:
        word = 'neutral'
    elif abs(z) < 2:
        word = 'leans ' + ('gain' if a_tot > 0 else 'loss')
    else:
        word = 'gains' if a_tot > 0 else 'loses'
    side = spec.get('side', 'both')
    line = (f"{name:24} {','.join(spec['scenarios'])[:60]:60} side={side:4} "
            f"changed {N:4} (skip {skipped})  judge={judge}  p={a.p_model}  "
            f"verdict {a_tot:+6.0f} (as doubled {old:+5})  actor: contract {tot('contract actor'):+5} "
            f"doubling {tot('doubling actor'):+5}  other: contract {tot('contract other'):+5} "
            f"doubling {tot('doubling other'):+5}  DD-to-actor {tot('side IMPs (actor)'):+5}  "
            f"halves {act[0]:+.0f}/{act[1]:+.0f} {'agree' if agree else 'differ'}  z {z:+.1f}  {word}")
    worst = sorted(changed, key=lambda z: z[2])[:a.worst]
    return line, worst


def one(name, spec, a):
    os.makedirs(a.out, exist_ok=True)
    bp = os.path.join(a.out, f'{name}.base.json')
    vp = os.path.join(a.out, f'{name}.variant.json')
    side = spec.get('side')
    # The base gets the side treatment too, so the two runs differ only
    # in the convention.
    run_compare(spec['scenarios'], spec.get('base', []), side, bp, a)
    run_compare(spec['scenarios'], spec.get('variant', []), side, vp, a)
    print(f'== {name}: base {spec.get("base", [])} -> variant {spec.get("variant", [])} '
          f'side {side or "both"}', flush=True)
    sys.stdout.flush()
    subprocess.run([sys.executable, os.path.join(HERE, 'errors_diff.py'), bp, vp, '--top', str(a.top),
                    '--judge', spec.get('judge', 'contract'), '--p-model', a.p_model])
    line, worst = verdict(name, spec, bp, vp, a)
    if worst:
        print('worst boards for the actor (scenario board actor IMPs side : first difference):')
        for s, b, g, sd, k in worst:
            if g < 0:
                print(f'  {s} {b} {g:+} {sd} : {k}')
    print(line, flush=True)
    return line


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--batch', help='TOML with [[ab]] tables')
    ap.add_argument('--only', help='comma-separated names from the batch')
    ap.add_argument('--name', default='ab')
    ap.add_argument('--scenarios', nargs='*', default=[])
    ap.add_argument('--base', nargs='*', default=[])
    ap.add_argument('--variant', nargs='*', default=[])
    ap.add_argument('--side', choices=['ns', 'ew', 'both'])
    ap.add_argument('--out', default=os.path.join(ROOT, '.rbb-cache', 'self-ab'))
    ap.add_argument('--pbs', default=PBS)
    ap.add_argument('--rules', default=PACK,
                    help='rules for compare: a pack checkout or snapshot (default: the sibling '
                    'bridge-common-conventions checkout, its working tree), or builtin for the compiled-in rules')
    ap.add_argument('--dd-cache', default=os.path.join(ROOT, '.rbb-cache', 'dd.jsonl'))
    ap.add_argument('--reuse', action='store_true', help='keep JSON files already written')
    ap.add_argument('--top', type=int, default=4)
    ap.add_argument('--worst', type=int, default=5)
    ap.add_argument('--p-model', default=errors_diff.P_DEFAULT, choices=errors_diff.P_PROFILES,
                    help="the doubling chance of errors_diff.py's verdict (default: the mean of BBA and Brill; "
                         "one: taken as doubled, the verdict before 2026-12-05)")
    ap.add_argument('--self-test', action='store_true', help='test the no-reference path and exit')
    a = ap.parse_args()
    if a.self_test:
        self_test()
        return
    if a.batch:
        specs = tomllib.load(open(a.batch, 'rb'))['ab']
        if a.only:
            keep = set(a.only.split(','))
            specs = [s for s in specs if s['name'] in keep]
        if a.side:
            # The whole sweep with one pair playing the variant (or both).
            specs = [{**s, 'side': a.side, 'name': f"{s['name']}.{a.side}"} for s in specs]
    else:
        specs = [{'name': a.name, 'scenarios': a.scenarios, 'base': a.base,
                  'variant': a.variant, **({'side': a.side} if a.side else {})}]
    lines = [one(s['name'], s, a) for s in specs]
    print('\n== verdicts (actor errors: positive = the convention makes fewer)')
    for line in lines:
        print(line)


if __name__ == '__main__':
    main()
