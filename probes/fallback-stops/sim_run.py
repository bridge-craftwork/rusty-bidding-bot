# Part of the 2026-12-08 fallback-stops sim check (docs/reviews/2026-12-08-fallback-stops.md).
# Args: TOOLS_DIR (probes/tools, for brill_report) and/or WORK root holding rbbsim/ (built rbb with crates/sim), bcc/ (pack checkout) and fs/sim/.
"""Pass vs the strong call on the six Brill 2026-12-07 positions with rbb sim."""
import json, subprocess, sys, os
S = sys.argv[1]; R = f'{S}/rbbsim/target/release/rbb'; RULES = f'{S}/bcc'
pos = json.load(open(f'{S}/fs/sim/positions.json'))
N = int(os.environ.get('SIMN', '500'))
# partner's knowledge for the tight variant
know = {}
p = subprocess.run([R, 'call', '--batch', '--knowledge', '-c', '21GF-GIB', '--rules', RULES],
                   input=''.join(json.dumps({k: q[k] for k in ('id', 'hand', 'auction', 'dealer', 'vul', 'scoring')}) + '\n' for q in pos),
                   capture_output=True, text=True)
for l in p.stdout.splitlines():
    d = json.loads(l); know[d['id']] = d['knowledge'][-1]['seats'] if d['knowledge'] else None
lines = []
for q in pos:
    base = {k: q[k] for k in ('hand', 'auction', 'dealer', 'vul', 'scoring', 'seat', 'candidates')}
    base.update(deals=N, per_deal=True)
    if q.get('knowledge_file'):
        base['knowledge'] = json.load(open(q['knowledge_file']))
    if q.get('seat_extra'):
        base['seat_extra'] = q['seat_extra']
    lines.append({**base, 'id': q['id'] + ':base'})
    lines.append({**base, 'id': q['id'] + ':theirs', 'meanings': q['meanings'], 'their_explanations': 'calls'})
    pi = 'NESW'.index('NESW'[('NESW'.index(q['seat']) + 2) % 4]); pn = ['north','east','south','west'][pi]
    k = know[q['id']][pi]  # partner
    lo, hi = k['hcp']['lo'], k['hcp']['hi']
    thi = max(lo + 3, round(lo + 0.6 * (hi - lo)))
    lens = [x['hi'] for x in k['len']]  # C D H S
    cond = f'hcp({pn}) <= {thi}'
    for suit, mx in zip(('clubs', 'diamonds', 'hearts', 'spades'), lens):
        if mx > 6:
            cond += f' and {suit}({pn}) <= 6'
    lines.append({**base, 'id': q['id'] + ':tight', 'seat_extra': base.get('seat_extra', []) + [f'{"NESW"[pi]}={cond}']})
args = [R, 'sim', '--batch', '-c', '21GF-GIB', '--rules', RULES, '--referee', 'dd', '--p', 'none']
p = subprocess.run(args, input=''.join(json.dumps(x) + '\n' for x in lines), capture_output=True, text=True)
sys.stderr.write(p.stderr[-3000:])
open(f'{S}/fs/sim/results.jsonl', 'w').write(p.stdout)
