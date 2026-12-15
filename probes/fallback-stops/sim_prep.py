# Part of the 2026-12-08 fallback-stops sim check (docs/reviews/2026-12-08-fallback-stops.md).
# Args: TOOLS_DIR (probes/tools, for brill_report) and/or WORK root holding rbbsim/ (built rbb with crates/sim), bcc/ (pack checkout) and fs/sim/.
import json, sys, collections
sys.path.insert(0, sys.argv[1])
import brill_report as br
D='/Volumes/Express2T/Development/GitHub/rusty-bidding-bot/.rbb-cache/brill/2026-12-07/'
spec = {('mp',4): (3, ['Pass','4S']), ('mp',5): (6, ['Pass','4H']), ('mp',6): (5, ['Pass','2D','3C']),
        ('mp',8): (3, ['3S','4S']), ('imp',1): (6, ['Pass','2H','3H']), ('imp',4): (7, ['Pass','X','4D'])}
out = []
for kind, f in (('mp','daily-mp-strongest-hand'),('imp','daily-imp-strongest-hand')):
    ts,_ = br.tables_of(br.parse_pbn(open(D+f+'-2026-12-07-field.pbn').read()), 'Rusty')
    if kind == 'imp': ts_imp = ts
    for t in ts:
        k = (kind, int(t['board']))
        if not t['ours'] or k not in spec: continue
        n, cands = spec[k]
        calls = t['calls'][:n]
        seats = [ "NESW"[("NESW".index(t['first'])+i)%4] for i in range(n)]
        meanings = [ (m or '') if s in 'EW' else '' for (c,m),s in zip(calls,seats)]
        field = collections.Counter(br.fmt_contract(x['contract'], None) for x in ts if x['board']==t['board'] and not x['ours'])
        out.append({'id': f'{kind}{k[1]}', 'hand': t['hands']['S'], 'auction': ' '.join(c for c,_ in calls),
                    'dealer': t['first'], 'vul': t['vul'], 'scoring': kind.upper(), 'seat':'S',
                    'candidates': [{'call': c} for c in cands], 'meanings': meanings,
                    'deal': t['deal'], 'field': dict(field), 'actual': br.fmt_contract(t['contract'])})
for t in ts_imp:
    if t['ours'] and t['board']=='7':
        field = collections.Counter(br.fmt_contract(x['contract']) for x in ts_imp if x['board']=='7' and not x['ours'])
        out.append({'id':'imp7','hand':t['hands']['N'],'auction':'1NT Pass 2H Pass 3H Pass','dealer':'S','vul':t['vul'],
                    'scoring':'IMP','seat':'N','candidates':[{'contract':'3S:S'},{'contract':'4S:S'}],
                    'meanings':['']*6,'knowledge_file':sys.argv[2].replace('positions.json','imp7-seats.json'),'seat_extra':['S=hcp(south) >= 16 and spades(south) >= 4 and hearts(south) == 2 and shape(south, any 4333 + any 4432 + any 5332)'],'deal':t['deal'],'field':dict(field),'actual':br.fmt_contract(t['contract'])})
json.dump(out, open(sys.argv[2],'w'), indent=1)
for o in out: print(o['id'], o['auction'], o['meanings'], o['field'], o['actual'])
