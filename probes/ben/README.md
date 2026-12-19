# BEN as a local batch bidder

[BEN](https://github.com/lorserker/ben) (lorserker/ben, the neural-network
robot) bids PBN deals at all four seats on this Mac, written like a bba-cli
corpus so `rbb compare --pbs DIR` takes it as the reference. In the Brill
Challenge bidding at double dummy, BEN (BBOBen +0.45, BEN +0.20 IMPs a board)
ranks above BBA (-0.08). That makes it a candidate reference beside BBA.

## Setup (native arm64, once)

    probes/ben/setup.sh            # tag v0.9.0.5 by default

The script downloads the release's source tarball from GitHub (0.9 GB; the
networks are in git, not in LFS) and unpacks it to `.rbb-cache/ben/ben-0.9.0.5`
(1.5 GB). It then builds a Python 3.12 venv with uv at `.rbb-cache/ben/venv`
(1.6 GB): TensorFlow 2.21.0 and Keras 3.15.1 as BEN's requirements.txt pins
them, numpy 2.0, numba, scipy, onnxruntime. Nothing is installed system-wide.
The tarball already carries every native library for macOS arm64: EPBot
(`bin/BBA/macos/arm64/libEPBot.dylib`, a NativeAOT build, so no .NET is
needed), DDS 3 (`bin/dds3-darwin`) and bridge-solver (`bin/bsolver/macos-arm64`).

**Why native.** `ghcr.io/lorserker/ben-play:0.9.0.5` (the droplet's image)
is published for linux/amd64 only. Its manifest's second entry is an
attestation, not arm64. Under colima with Rosetta (`colima start -p ben
--vm-type vz --vz-rosetta`) it runs and bids the same auctions as native
(20 of 20 boards checked), but at 0.31 s a call on 4 vCPUs. Native takes
0.13 s a call on 4 threads, so it is 2.3 times faster, and it needs no VM.
The local clone `../ben` is the bridge-craftwork fork's main branch. It is
older than v0.9.0.5 (no `systems.conf`, `Brill-21GF.conf` or 8744 networks),
so it is not used.

## Run

    python3 probes/tools/ben_bid.py -i ../Practice-Bidding-Scenarios/bba/Basic_Major.pbn \
        -o /tmp/ben-gib/bba/Basic_Major.pbn --workers 4 [--config GIB-BBO] [--fast] [--limit 50]
    target/release/rbb compare Basic_Major --pbs /tmp/ben-gib --limit 50

- `--config`: a name in BEN's `src/config` or a `.conf` path. It defaults
  to `GIB-BBO`, which is probably what Brill's "BBOBen" plays: brill-data
  reads BBOBen's calls by the BBOGib system and calls it "BEN on BBO". The
  exact config and version Brill runs are not verified. `BEN-21GF`,
  `BEN-Sayc`, `Brill-21GF` and the rest work the same way.
- `--fast`: no search. It takes the network's top call (`search_threshold
  = -1`, `check_final_contract = False`). The default plays the config as
  written: when two or more candidates clear `search_threshold`, the samples
  are bid out and scored at double dummy. On Basic_Major, 28 of 120 auctions
  differ between the two modes.
- `--set section.key=value` overrides any config line. `--scoring
  pbn|imp|mp` gives BEN the deal's `[Scoring]` (default: the config's, IMPs
  for GIB-BBO).
- `--cc1/--cc2`: the card Rusty plays in compare (default by config:
  GIB-BBO 21GF-GIB, BEN-21GF 21GF-DEFAULT, BEN-Sayc SAYC). It is copied from
  the stock cards (the pack's `cards/bbsa/`) to `DIR/bbsa/` and named in `% CC1`/`% CC2`.
- `--resume` keeps the boards the output already has. `--stats FILE` writes
  the timing JSON.
- The input can be a corpus PBN or a `rbb deal run` output. For dealt deals
  with no double-dummy table, use `compare --par`.

Each call is made as BEN's REST `/bid` makes it: a fresh `BotBid`,
`explain_auction` first, then `bid`. A call depends only on the hand and the
auction (BEN seeds its RNG from them), so the auctions are the same at any
worker or thread count; this was checked at 1, 2, 4, 6 and 10 workers. An
alerted call gets EPBot's explanation as an `=n=` note, as bba-cli writes it.

## Speed

Measured on an M4 Pro (8P + 4E cores, 48 GB) with GIB-BBO on Basic_Major
(about 10 calls a board), on 120 boards in the default mode and 500 in fast
mode. The machine was shared with other sessions, so the throughput numbers
are approximate. s/call is the mean time a worker takes for one call. Each
worker takes about 2 s to start.

| mode | workers × threads | s/call | boards/hour | RSS per worker |
|---|---|---|---|---|
| default (search + DD) | 1 × 10 | 0.125 | 2,800 | 1.7 GB |
| default | 1 × 1 | 0.41 | 900 | 1.3 GB |
| default | 2 × 5 | 0.17 | 4,000 | 1.45 GB |
| default | **4 × 2** | 0.30 | **4,500** | 1.1 GB |
| default | 6 × 1 | 0.60 | 3,100 | 0.75 GB |
| default | 10 × 1 | 0.64 | 4,300 | 0.7 GB |
| fast (no search) | 1 × 10 | 0.005 | 62,000 | 0.57 GB |
| fast | 4 × 2 | 0.006 | 215,000 | 0.57 GB |
| fast | 6 × 1 | 0.006 | 311,000 | 0.57 GB |
| container (Rosetta, 4 vCPU) | 1 | 0.31 | ~1,150 | 1.1 GiB |

By default the threads per worker are `RBB_CPUS / workers` (TensorFlow
intra-op and the DD solver pool). The default mode stops scaling beyond
about 4 workers, probably because the search's DD solves and TensorFlow
compete for the performance cores. Use `--workers 4` for the default mode
and `--workers 6` for fast mode. For scale: the full PBS corpus (171,000
boards) takes about 38 hours in the default mode and about 35 minutes in
fast mode. Run it through `./cpu-gate.sh`.
