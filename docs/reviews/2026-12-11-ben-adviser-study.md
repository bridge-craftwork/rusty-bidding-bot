# BEN's call as an adviser: the ceiling (2026-12-11)

Rick, 2026-12-10: curiosity only, lowest priority; how big is the ceiling
of BEN's bidding network as an adviser to Rusty? Numbers only; no
integration design, no adoption recommendation. Record:
`probes/results/ben-adviser-study.toml`.

## Setup

- Deals: the 10,000 Pavlicek boards from record 5,000,000, against BEN
  GIB-BBO (the usual BEN match), IMPs at double dummy, seats swapped.
- Rusty: card 21GF-GIB with the opponents' meanings, rbb at 44b84ae's
  crates, pack main ed9d414 (rules 39). Base and adviser runs use the
  same pack and binary, so they are like for like; the pack is not the
  bottom-review branch.
- Adviser (`match.py` robot `rustyadv`): at each Rusty call where two or
  more distinct calls qualify (outcome `chosen` or `outranked` in
  `rbb call --batch`), BEN-21GF (full config, search on) is asked; when
  its call is one of those and differs from ours, it is made, and Rusty
  bids on.
- Edge flag (the "edge only" run): the best qualifying rule for another
  call has the chosen rule's priority and a descriptiveness within 0.10
  of it. No grey level exists in the engine yet; this is the
  close-candidate flag.
- Sign: NEW − OLD, from boards.jsonl (`match.py --run NEW --paired OLD`
  agrees to the third decimal).

## Results

| | all positions | edge only |
|---|---|---|
| Rusty calls | 102,483 | 102,648 |
| positions with 2+ calls | 25,118 (24.5%) | 25,442 |
| BEN asked | 25,118 | 2,871 (edge) |
| BEN's call outside our candidates (dropped) | 4,092 (16.3%) | 208 (7.2%) |
| BEN agreed with us | 15,788 | 2,109 |
| our call replaced by BEN's | 5,238 | 554 |
| boards whose auction changed | 4,021 | 540 |
| boards whose contract changed | 3,013 | 429 |
| **IMPs a board, NEW − base** | **−0.085 (95% −0.157 .. −0.013)** | **−0.026 (95% −0.056 .. +0.003)** |
| even boards | −0.044 (−0.144 .. +0.056) | −0.013 (−0.052 .. +0.026) |
| odd boards | −0.126 (−0.230 .. −0.023) | −0.040 (−0.084 .. +0.005) |
| IMPs a changed-auction board | −0.211 | −0.487 |

Base: −1.161 IMPs a board against BEN (v0.22 rules 39 baseline −1.163).
Adviser, all: −1.246; edge: −1.187.

Boards whose contract changed, by the largest kind of change at either
table (IMPs NEW − base):

| kind | all: boards | all: IMPs | edge: boards | edge: IMPs |
|---|---|---|---|---|
| declaring side | 860 | +124 | 82 | +54 |
| strain | 809 | −344 | 148 | −136 |
| game vs part score | 391 | −47 | 37 | +46 |
| level within tier | 353 | +46 | 34 | +13 |
| same contract, other hand | 220 | +27 | 50 | +9 |
| slam vs game or less | 197 | −490 | 72 | −260 |
| doubling only | 183 | −166 | 6 | +11 |

Errors a board (two tables together, IMPs against par):

| | Rusty contract | Rusty doubling | BEN contract | BEN doubling |
|---|---|---|---|---|
| base | 5.230 | 1.286 | 4.470 | 0.872 |
| adviser, all | 5.115 | 1.382 | 4.549 | 0.656 |
| adviser, edge | 5.252 | 1.282 | 4.473 | 0.866 |

## Reading

- Taking BEN's call wherever it is one of ours loses 0.085 IMPs a board
  (both halves negative, the even half within noise); at close-candidate
  positions only, −0.026, within noise. The ceiling of this adviser, at
  this protocol, is not positive.
- The losses are on boards where the slam or strain choice changed;
  boards where the declaring side changed gain (+124 / +54).
- Rusty's own contract errors fall with the adviser (5.230 → 5.115), but
  its doubling errors rise and BEN's doubling errors fall by 0.22.
- BEN's pick is outside our candidate list at 16% of the positions asked
  (7% at edge positions).

Cost: 10,655 s for the all-positions run, 2,705 s edge, 1,240 s base,
each at 2 workers (`cpu-gate.sh -c 2`).
