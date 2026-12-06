# Sacrifice double: a void in their suit (2026-12-06)

Rick's question (2026-12-06): the sacrifice double as merged (pack
bottom-review 67b524a, `rules/competitive/penalty-doubles.bid`:
`sac_trumps | sac_balance`, the balance branch being `we.hcp.min>=16`
with `sac_sound`) now doubles a hand he passed on 2026-11-30,
KQ854.A85..KQJ94, void in their suit. Should the double exclude a
void, or 0-1 cards, in their suit? Measurement only: no rule or engine
change.

## Verdict

**Keep the rule as merged: do not exclude a void, and do not exclude
0-1 cards.** Fairly sure. No exclusion gains in any population with
the power to tell; the experts say every one of them loses, beyond
noise with the halves agreeing, and BBA's auctions agree in sign
(within noise). By the method's rule (build only when BBA and the
experts agree in sign and the halves agree on a gain) there is
nothing to build.

- **Excluding a void from the balance branch** (against the merged
  rule, paired on the same positions): experts **-357 ± 326 IMPs**
  (halves -245 / -112) and **-35 ± 24** matchpoints against a par
  field (halves -26 / -9), on 339 changed positions; BBA -2 ± 42
  (halves +8 / -10); local Brill -27 ± 30; the robots pooled -29 ± 52;
  Rusty self-play +14 ± 27; the Brill field -76 ± 196 (two deals).
- **Excluding 0-1 cards from the balance branch:** experts **-2,361 ±
  934** (halves -1,580 / -781), MP **-147 ± 53**; BBA -24 ± 88; local
  Brill **-77 ± 48** (halves -42 / -35); robots pooled -101 ± 100;
  self-play -18 ± 45. A clear loss.
- **Excluding a void from the whole rule** (the 18-HCP branch too):
  experts -260 ± 703, BBA -34 ± 64, local Brill -61 ± 61, robots
  pooled -95 ± 88, self-play -44 ± 56. Noise everywhere, negative
  everywhere. With 0-1 cards excluded from the whole rule it loses
  beyond noise in the experts (-5,333 ± 1,333), local Brill (-209 ±
  100), the robots pooled (-333 ± 171) and self-play (-168 ± 91).

**Why the void does not hurt.** Within the balance branch the set rate
barely moves with the doubler's length in their suit. When the
balance is there (16 or more between my HCP and partner's shown
floor, a quick trick), the tricks come from the side suits, and a void
in their suit means partner holds more of their trumps. Rick's 2026-11-30
reasoning ("lack of sure tricks, and lack of good trumps") is about
the hand without the balance, which the merged rule does not double
either: the double now comes only when the auction has shown 16
between us.

Intervals: 95%, deal-clustered (one deal at many tables, or both
tables of a match board, counts once), on the IMP or MP sum, paired
against the merged rule. Scored against the call actually made (TOOLS
4, the default since 2026-12-06), static DD rescore.

## Set rate by the doubler's length in their suit

The balance branch (balance shown, a quick trick, no ten-card major
fit, their bid natural, not an all-offence hand), in the rule's
position (their five-level bid over our game, passed round to the
game bidder). P(set) at DD [95% Wilson]; expected IMPs a position if
doubled, against the call made (± 95%).

| doubler's length | 0 | 1 | 2 | 3+ |
|---|---|---|---|---|
| experts (positions) | 548 | 2,036 | 1,737 | 1,037 |
| P(set) | 0.76 [0.72-0.79] | 0.75 [0.73-0.77] | 0.73 [0.71-0.75] | 0.85 [0.82-0.87] |
| IMPs a position | +1.1 ± 1.0 | +2.2 ± 0.5 | +2.2 ± 0.5 | +4.5 ± 0.6 |
| BBA (positions) | 26 | 71 | 59 | 45 |
| P(set) | 0.73 [0.54-0.86] | 0.68 [0.56-0.77] | 0.81 [0.70-0.89] | 0.78 [0.64-0.87] |
| IMPs a position | +1.5 ± 2.3 | +1.1 ± 1.5 | +3.3 ± 1.3 | +2.4 ± 2.1 |
| local Brill (positions) | 12 | 30 | 28 | 8 |
| P(set) | 0.75 [0.47-0.91] | 0.83 [0.66-0.93] | 0.75 [0.57-0.87] | 0.75 [0.41-0.93] |
| IMPs a position | +3.9 ± 3.3 | +3.3 ± 1.9 | +3.2 ± 1.9 | +4.0 ± 3.8 |
| Rusty 300k (positions) | 10 | 14 | 32 | 44 |
| P(set) | 0.70 [0.40-0.89] | 0.93 [0.69-0.99] | 0.81 [0.65-0.91] | 0.86 [0.73-0.94] |
| IMPs a position | +3.3 ± 5.3 | +4.0 ± 2.1 | +5.0 ± 2.0 | +6.3 ± 1.9 |

The hands only the balance branch doubles (not the three-trump branch,
not the old 18-HCP or sure-defence branch), the ones an exclusion
would actually touch:

| doubler's length | 0 | 1 | 2 |
|---|---|---|---|
| experts | 339: 0.72 [0.67-0.76], +1.1 ± 1.0 | 1,262: 0.70 [0.67-0.72], +1.6 ± 0.7 | 935: 0.67 [0.64-0.70], +1.4 ± 0.6 |
| robots pooled | 17: 0.71 [0.47-0.87], +1.7 ± 3.0 | 55: 0.62 [0.49-0.73], +1.3 ± 1.5 | 46: 0.72 [0.57-0.83], +2.6 ± 1.7 |

In the experts the void's figure (+1.1 ± 1.0 IMPs a position, +0.10
MP against a par field) is the smallest of the three but still
positive, and its set rate is the highest. The doubles it would
remove gain on average; they gain a little less than the others. That
is what the paired -357 says.

## Positions the exclusion touches

Positions in the rule's spot where the variant's double differs from
the merged rule's, on 100,000 deals:

| | merged rule doubles | no void (balance) | 0-1 excluded (balance) | no void (whole rule) |
|---|---|---|---|---|
| Rusty self-play, 100k | 72 | 2 | 4 | 5 |
| BBA, 100k | 306 | 13 | 56 | 32 |
| local Brill, 100k (Rusty's seats, one table in two) | 142 | 4 | 16 | 24 |

So about 2-13 positions per 100k deals for the void exclusion in the
balance branch: rare in any case. Experts: 339 of 16,850 rule
positions (2%).

## Where it is thin

- The void cells are small outside the experts: 26 BBA, 12 local
  Brill, 10 self-play positions in the balance branch. The verdict
  rests on the experts' 548 (339 balance-only) and the sign agreement
  of BBA and local Brill, not on any robot's figure alone.
- The Brill field's void cases are 22 tables on two deals: nothing.
- The rescore is static: no redouble, runout or trick given away by
  the double. A void doubler cannot lead their suit; DD play accounts
  for the lead.
- Readings (partner's shown floor) are the engine's at pack 98b6228,
  as in the earlier studies; `known_min >= 16` is the merged
  `we.hcp.min>=16`.

## Method and reproduction

- `probes/double-features-sacrifice-void.toml`: the earlier studies'
  sources (Rusty 100k + 200k self-play, BBA on the 100k, the expert
  team games of bridge_deals_db, the Brill dailies' field, local Brill
  match run), the merged rule as `merged` (`old or sac or balance`),
  and the variants `balance_no_void`, `balance_two_plus`,
  `merged_no_void`, `merged_two_plus`, `pre_merge`, `never`, with
  groups `rule`, `balance_branch`, `balance_only`.
- Positions and readings reused from the part-score restudy's
  sacrifice rerun (actual-call baseline) and the Brill study; the local
  Brill positions were extracted again for the actual-call baseline
  (`run --only brill_local`; 2,381 positions, all readings cached).
- The paired tables (IMP and MP against a par field, both with the
  deal-clustered interval, by half) and the length tables came from a
  short script over `double_features.load_recs`; the tool's own report
  (`report --md`) gives the same variant sums.
- CPU: 74 s at 6 cores (extract and report) and 8 s at 2 (the paired
  tables): under 0.15 core-hours, since every reading was cached.

## Questions for Rick

- None new. If the 2026-11-30 hand still looks wrong to you, the
  question is the balance branch's threshold (16 known, chosen
  conservatively from a held-out 14-16), not the void.
