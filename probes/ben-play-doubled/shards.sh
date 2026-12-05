#!/bin/bash
# shards.sh TAG BEN... : play each .ben in parallel (one BEN process each, ~3.7 cores apiece),
# writing benplay-TAG-i.{pbn,log} into BENPLAY_DIR. Run it through ./cpu-gate.sh -c 4.
D="$(cd "$(dirname "$0")" && pwd)"
OUT="${BENPLAY_DIR:-$D/../../.rbb-cache/ben-play-doubled}"
mkdir -p "$OUT"
tag=$1; shift
i=0
for b in "$@"; do
    "$D/play.sh" "$b" "$OUT/benplay-$tag-$i.pbn" "$OUT/benplay-$tag-$i.log" &
    i=$((i+1))
done
wait
