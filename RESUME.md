# we.compete engine work: resume note (2026-12-11; remove before merge)

## Done (all pushed, PRs open against main, stacked)
- #134 we-compete-term: E1+E2+E7 (term, `compete [name] [enforce] when`, tuning keys, shadow mode,
  call --json `compete`, tests) + `model.rs` (PartnerModel, TrickModel, score/compare/imps/break_even, shared for we.game).
- #135 we-compete-choose: E3 (act/double force with reader check, never misdescribe, stop ceiling).
- #136 we-compete-read: E4+E5 (pass denial, condition bounds, pass_forcing, forcing pass, defer, tests/compete.rs, docs).
- #137 we-compete-tools: E6 (bid rules `compete:` block, compare counts by scope).
- #139 unread-natural-five: decision 6 (no auction changes on 342 / o1 / i1).
- Pack: bridge-common-conventions branch `compete-scope` (P1, shadow scopes; not for merge).

## Identity (old main ca39696 vs branch, pack bottom-review 3fd10b6; digests in bcc-worktrees/wc-runs)
- bid test identical for PR1-4 and P1 shadow. 342: 0 changed for PR1, PR2, PR3, PR4, PR1/PR4 shadow.
- o1/o2: 0 changed (PR4, PR4 shadow; o1 also PR1). i1/i2: auctions+replays 0 changed; 2-4 boards differ in
  a recorded non-auction field (1NT-Texas-4NT-6M boards), same in base and branch on isolated reruns: large-run nondeterminism.
- Shadow counts (342, PR4+P1) in wc-runs/all-pr4s.txt; v0 answers `double` very often (model artefact, for v1).

## Not finished
- The model.rs refactor was rebased into the stack after the runs: workspace tests pass on it, but the
  342 identity rerun (wc-rbb-pr4r, tags pr4r/pr4rs) was stopped at the pause. Next: `wc-runs/run.sh pr4r <bin> <pack> "all"`
  and compare with `cmp.py all-base.tsv all-pr4r.tsv`; then update the PR bodies with the identity table and counts.
