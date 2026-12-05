#!/bin/bash
# play.sh IN.ben OUT.pbn LOG [seed]: BEN (game.py, GIB-BBO.conf) plays every board of IN.ben
# from its auction, all four seats. BEN defaults to the checkout's .rbb-cache/ben/ben-0.9.0.5.
set -e
HERE="$(cd "$(dirname "$0")" && pwd)"
BEN="${BEN:-$HERE/../../.rbb-cache/ben/ben-0.9.0.5}"
BEN="$(cd "$BEN" && pwd)"
cd "$BEN/src"
# game.py imports websockets (human.py) though console play never uses it; the venv lacks it.
export PYTHONPATH="$HERE/stubs"
# BGADLL (PIMC, NativeAOT) dlopens "dds" by bare name.
export DYLD_LIBRARY_PATH="$BEN/bin/BGA/macos/arm64"
exec "$BEN/../venv/bin/python" game.py --config config/GIB-BBO.conf --boards "$1" --playonly True \
    --auto True --outputpbn "$2" --seed "${4:-42}" --db dblexp_db > "$3" 2>&1
