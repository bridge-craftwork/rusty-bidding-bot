# Part of the 2026-12-08 fallback-stops sim check (docs/reviews/2026-12-08-fallback-stops.md).
# Args: TOOLS_DIR (probes/tools, for brill_report) and/or WORK root holding rbbsim/ (built rbb with crates/sim), bcc/ (pack checkout) and fs/sim/.
import json, sys, collections
sys.path.insert(0, sys.argv[1]); import brill_report as br
S = sys.argv[2]
pos = json.load(open(f'{S}/fs/sim/positions.json'))
D='/Volumes/Express2T/Development/GitHub/rusty-bidding-bot/.rbb-cache/brill/2026-12-07/'
field = {}
for kind, f in (('mp','daily-mp-strongest-hand'),('imp','daily-imp-strongest-hand')):
    ts,_ = br.tables_of(br.parse_pbn(open(D+f+'-2026-12-07-field.pbn').read()), 'Rusty')
    for t in ts: field.setdefault(f"{kind}{t['board']}", []).append(t)
class T: pass
dd = br.dd_tables([{'deal': q['deal'], 'vul': q['vul']} for q in pos], f'{S}/rbbsim/target/release/rbb', f'{S}/fs/dd.jsonl')
def contract_of(q, call):
    calls = q['auction'].split() + [call, 'Pass', 'Pass', 'Pass']
    return br.final_contract([(c, None) for c in calls], q['dealer'])
for q in pos:
    row = dd[q['deal']]
    others = [t for t in field[q['id']] if not t['ours']]
    oth = [br.ns_score(t['contract'], br.dd_of(row, t['contract'][3], t['contract'][1]) if t['contract'] else 0, q['vul']) for t in others]
    res = []
    for c in q['candidates']:
        con = contract_of(q, c['call']) if 'call' in c else (int(c['contract'][0]), c['contract'][1], 0, c['contract'][-1])
        tr = br.dd_of(row, con[3], con[1])
        sc = br.ns_score(con, tr, q['vul'])
        rel = br.mp_percent(sc, oth) if q['scoring']=='MP' else br.cross_imps(sc, oth)
        res.append(f"{c.get('call', c.get('contract'))}: {br.fmt_contract(con, tr)} NS {sc:+d} field-DD {rel:.1f}")
    print(q['id'], 'par', row['par'], '|', ' | '.join(res))
