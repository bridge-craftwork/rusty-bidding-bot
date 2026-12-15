# Part of the 2026-12-08 fallback-stops sim check (docs/reviews/2026-12-08-fallback-stops.md).
# Args: TOOLS_DIR (probes/tools, for brill_report) and/or WORK root holding rbbsim/ (built rbb with crates/sim), bcc/ (pack checkout) and fs/sim/.
import json, sys, math, re
sys.path.insert(0, sys.argv[1]); import brill_report as br
S = sys.argv[2]
pos = {q['id']: q for q in json.load(open(f'{S}/fs/sim/positions.json'))}
def parse(c):
    m = re.match(r'([1-7])(NT|[CDHS])(XX|X|xx|x)? ([NESW])', c)
    return int(m[1]), 'N' if m[2] == 'NT' else m[2], {None: 0, 'X': 1, 'XX': 2}[m[3] and m[3].upper()], m[4]
def ours(con, tricks, vul, seat):
    lvl, st, dbl, decl = con
    s = br.contract_score(lvl, st, dbl, tricks, br.vulnerable(vul, decl))
    return s if (decl in 'NS') == (seat in 'NS') else -s
rows = []
for l in open(f'{S}/fs/sim/results.jsonl'):
    d = json.loads(l); pid, var = d['id'].split(':'); q = pos[pid]
    if d.get('error') or d.get('empty'):
        print(pid, var, 'ERROR/EMPTY', d.get('error')); continue
    cons = [None if c['contract'] in ('Pass', 'passed out') else parse(c['contract']) for c in d['candidates']]
    names = [c['name'] for c in d['candidates']]
    pd = d['per_deal']; n = len(pd)
    for bias in (0, 1):
        sc = [[ours(cons[i], max(0, r['tricks'][i] - bias), q['vul'], q['seat']) if cons[i] else 0 for i in range(len(cons))] for r in pd]
        for j in range(1, len(cons)):
            diff = [s[j] - s[0] for s in sc]
            better = sum(x > 0 for x in diff) / n; worse = sum(x < 0 for x in diff) / n
            im = [br.imps(x) for x in diff]; mi = sum(im) / n
            se = math.sqrt(sum((x - mi) ** 2 for x in im) / (n - 1) / n)
            mp = (sum(x > 0 for x in diff) + 0.5 * sum(x == 0 for x in diff)) / n
            con = cons[j]; ours_decl = con and ((con[3] in 'NS') == (q['seat'] in 'NS'))
            makes = (sum(r['tricks'][j] - bias >= con[0] + 6 for r in pd) / n) if ours_decl and con[2] == 0 else None
            rows.append((pid, var, 'biased' if bias else 'plain', names[0], names[j], n, d['samples']['acceptance'],
                         bool(d.get('fallback')), better, worse, mi, se, mp, makes))
print('| pos | var | DD | static | call | N | acc | fb | P(better) | P(worse) | IMPs +- se | MP | P(makes) |')
print('|---|---|---|---|---|---:|---:|---|---:|---:|---:|---:|---:|')
for r in rows:
    mk = '' if r[13] is None else f'{r[13]:.0%}'
    print(f'| {r[0]} | {r[1]} | {r[2]} | {r[3]} | {r[4]} | {r[5]} | {r[6]:.4f} | {"fb" if r[7] else ""} | {r[8]:.0%} | {r[9]:.0%} | {r[10]:+.2f} +- {r[11]:.2f} | {r[12]:.2f} | {mk} |')
json.dump(rows, open(f'{S}/fs/sim/summary.json', 'w'))
