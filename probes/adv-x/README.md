# Advances to a takeout double (2026-12-11)

Rick 2026-12-11: standard meanings on our own card for every advance after
(1x) X (P), by an unpassed and a passed hand. The table and the choices are in
bridge-common-conventions `rules/competitive/takeout-double.notes.md`, "The
advances surveyed".

- `gen.sh`: the 24 grid specs (`adv-<opening>-<un|pa>-<card>.toml`, 500 random
  advancer hands each, IMP, none vulnerable) on 21GF-DEFAULT, 21GF-GIB and Brill.
- `tally.py GRIDDIR...`: BBA's calls per grid with HCP quartiles, the named
  suit's length, BBA's meaning (`bba_alert`) and how often we agreed.
  `bba-tally.txt` is the run of 2026-12-11 (rbb 0.22.0 at ca39696, pack
  brill-b4-reading WIP for the "ours" column).
- `brill_explain.py OUT.tsv`: Brill's `/explain` of every call, from the local
  container only (localhost:5200); `brill-explain.tsv` is that run.
