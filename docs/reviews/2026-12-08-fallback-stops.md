# Big hand stopped by a fallback call (2026-12-08)

Measurement only, no rule change. Rick's request after the Brill
2026-12-07 strongest-hand boards; the last-chance feature is his idea
the same day. Engine: rbb origin/sim-engine merged with main (0.21.0),
rules: the pack's `bottom-review` branch (8645127). Tool:
`probes/tools/fallback_stops.py`; files: `probes/fallback-stops/`.

## Detector

A call is flagged when a fallback rule chose it (priority <= -10, a floor
explanation: "No further bid", "Minimum", "Competes", "Sign-off", ...,
or Pass the only candidate; only passes, doubles and bids below game)
and the hand is big for it: HCP or HCP + length points 3+ over what the
seat now shows (`over-max`), a 6-5 with 10+ HCP (`6-5`), or 6+ HCP over
the shown minimum with 15+ (`extras`). A weaker kind, `top` (15+ HCP at
the top of the shown range), is reported apart.

**Last chance**: the call's cell (pass or bid; partner's last call none
/ pass / limited / unlimited; the contract's level and holder after the
call; whether a pass ends the auction), measured on the 100k: how often
the caller's side calls again. Under 15% and no force of ours on partner
is a last chance. 73% of all passes fall in such cells (our side calls
again 2.1% of the time there); the other passes see a further call 40%
of the time.

Validation (the six 12-07 positions, today's engine): **4 of 6** by the
strict kinds (MP b4, b5, b8; IMP b4), **6 of 6** with `top` (IMP b1, MP
b6). Last chance: MP b4, MP b5, IMP b4 (3 of 6); IMP b1 (17%), MP b6
(22%) and MP b8's 3S (31%) are not.

Results: `random-100k-report.md` (22,993 flags in 110,061 fallback
choices of 347,420 big-hand positions), `brill-since-1101-report.md`.

**Does last chance separate the costly flags? No.** On the 100k, big +
last chance: 12,181 flags, 3.57 IMPs a flag; big with partner still to
speak: 1,862, 3.80. The last-chance group holds most of the cost because
it is most of the flags, not because each costs more. `over-max` costs
more than `extras`. Costs are the board's contract errors for the
caller's side, so they include errors elsewhere in the auction.

**Corrected 2026-12-08** (report regenerated from the same engine
answers). The first version counted 288 flags (8.34 IMPs) as "passed
partner's force"; all were game-forcing auctions already at game or slam,
so slam-judgment losses, not missed forces: a game force now counts as met
once the contract is at game (`at_game`). It also reported a stale force
after 1a-1b-1c-1N; that was this tool comparing the engine's lowercase
`none` case-sensitively, not the engine. Real passed forces were then
found and fixed in the pack (bottom-review a26158f).

## Simulation (rbb sim, N = 500, DD, p none)

Our readings unless said: `theirs` conditions the opponents on Brill's
explanations call by call; `tight` caps partner's HCP at 60% of the shown
range and suits at 6. Biased: every declarer one trick fewer.
IMP b7 (North after 1NT P 2H P 3H P, Q9872.532.AT43.9) was added: our
engine now reads 3H as "Runout: our best known fit" (base.bid:234, it
denies 4 spades with 16+), so South was conditioned explicitly (16-17,
4+ spades, two hearts, balanced) on the knowledge after 2H.

See `sim-results.md` for every variant; `sim-real-deals.txt` for the
real deals at DD against the field.

Known weakness: per-suit ranges are loose, and in the doubling pilot
contracts that made went down 45% of the time; the biased column is the
sensitivity check for that.
