# The hand index and `rbb select`

Phase 1 of the design in `bcc-worktrees/index-design/design.md` (Rick's
amendments of 2026-12-11 apply). Derived files live under
`.rbb-cache/index/` of the main checkout (gitignored; `RBB_INDEX` overrides),
never in git.

| File | Built by | From | Holds |
|---|---|---|---|
| `pavlicek.feat` | `rbb index pavlicek` | `../rpdd-library/rpdd.zrd` (unmodified) | per rpdd index, 64 bytes: 4 rotations x 4 seats x (hcp, shape code, flags) |
| `expert.bin` | `rbb index expert` | `../bridge_deals_db/releases/current` | one 32-byte record per distinct expert deal, sorted by deal key, with its DD table when known |

Both have a 128-byte header (magic, version, record length, count, source
length and fingerprint, a notice). A reader refuses a file of another
version or built from another `rpdd.zrd`. The record layouts are in the
module comment of `crates/cli/src/index.rs`; `numpy.memmap(path,
dtype=..., offset=128)` reads them.

**Licence.** Pavlicek's deals and tables are (c) 2007 Richard Pavlicek,
rpbridge.net, used with his permission; the features header carries that
line. bridge_deals_db has no licence: `expert.bin` is built locally, never
published, never committed, never used in a test or fixture.

## Seats and rotations

Seats are indexed N E S W. Rotation `r` moves every hand `r` seats clockwise
(the North hand sits East when `r = 1`); the DD table moves with it. The
features hold each rotation seat-relative, so "the 1NT opener in any seat"
is a rotation, not a re-derivation.

## Expert double-dummy tables

`rbb index expert` takes a table, in this order, from `FullDeals.csv`'s
`DD_<declarer>_<strain>` columns, else from its or `deals.csv`'s `DDS`
(the JSON source's dictionary). A table that does not fit its deal
(`bridge_types::is_solved`) is dropped and counted. Deals still without one
are solved once with `rbb dd` (the overnight job), and
`rbb index load-dd .rbb-cache/dd.jsonl` (or the `rbb dd` stdout, or any
file of those lines) fills them in, keyed by the deal. `rbb index info`
counts what has a table.

## `rbb select`

Conditions are dealer3's language (parsed and evaluated by its crates), over
a deal the index supplies, with the stored table behind `tricks()`, `dds()`
and `par()` (never solved; a deal without a table is skipped and counted
when a condition uses one).

```
rbb select --from pavlicek[:1M@3] | expert
           --where '<condition>' [--rotate] [--limit N] [--vul none|ns|ew|all]
           [--count] [--rate '<cond>' [--by '<expr>']]
           [--pbn FILE] [--ids FILE[.bin]] [--json FILE|-]
```

- `--pbn`: PBN 2.1, one board a hit, `[Dealer]`/`[Vulnerable]` from the
  source (Pavlicek: from the output board number), `[Deal]`, `[Source]`
  (`rpdd`, `bddb`), `[DealKey]` (the 13 deal bytes in hex, the join key),
  `[RecordIndex]`, `[Rotation]`, `[OptimumResultTable]`.
- `--ids`: lines `index rotation`; a `.bin` file is u32 little-endian
  `index << 2 | rotation`, for the sim.
- `--json`: one JSON line a hit with `board`, `dealer`, `vul`, `deal`,
  `tricks` (by declarer N E S W, strain C D H S NT), `par_ns`, `par` as
  `bid-pbn --json` and `rbb dd` write them, plus `source`, `record`,
  `rotation`, `key`.
- `--rate`: rows by `--by`, n, rate, Wilson 95% interval, even and odd halves
  (by position in the view).
- The features file prefilters top-level `&&` conjuncts of the forms
  `hcp(SEAT) OP N` and `shape(SEAT, any 4333 + any 4432 + any 5332)`;
  `--no-prefilter` turns it off (the answers agree).
