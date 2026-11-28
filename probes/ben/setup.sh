#!/bin/bash
#
# setup.sh - BEN (lorserker/ben) for probes/tools/ben_bid.py, natively on
# macOS arm64: the release's source tree (networks, EPBot, DDS included)
# and a Python 3.12 venv beside it, under .rbb-cache/ben/ (gitignored).
#
#   probes/ben/setup.sh [TAG]        # default v0.9.0.5
#
# Needs uv (Homebrew). ~0.9 GB download, ~1.5 GB unpacked, ~1.3 GB venv.

set -euo pipefail
tag=${1:-v0.9.0.5}
root=$(cd "$(dirname "$0")/../.." && pwd)
dir=$root/.rbb-cache/ben
mkdir -p "$dir/dl"
tgz=$dir/dl/$tag.tar.gz
if [[ ! -s $tgz ]]; then
    curl -fSL -o "$tgz.part" "https://codeload.github.com/lorserker/ben/tar.gz/refs/tags/$tag"
    mv "$tgz.part" "$tgz"
fi
src=$dir/ben-${tag#v}
[[ -d $src ]] || tar xzf "$tgz" -C "$dir"
[[ -x $dir/venv/bin/python ]] || uv venv -p 3.12 "$dir/venv"
# The runtime subset of BEN's requirements.txt (no web server, notebooks or
# Windows build tools); versions as that file pins them for 0.9.0.5.
uv pip install --python "$dir/venv/bin/python" \
    "numpy>=2.0.0,<2.1.0" "numba>=0.60" scipy "keras==3.15.1" "tensorflow==2.21.0" \
    onnxruntime colorama psutil tqdm
echo "BEN $tag in $src, Python in $dir/venv"
