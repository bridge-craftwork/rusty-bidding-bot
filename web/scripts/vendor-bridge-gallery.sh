#!/usr/bin/env bash
#
# Vendor bridge-gallery's shared bridge components (the plain-JS renderer, the
# core it draws from, and the CSS) into web/vendor/bridge-gallery/. They are
# dependency-free ES modules, so the files are copied as they are, from a
# pinned commit, never from the working tree. The source rather than the
# gallery's dist/ bundle: the page needs the core too (buildPlan, the auction
# rows, the bidding box state), which the bundle does not export.
# Run by hand when the pin moves; web/build.sh only copies the result.
#
#   BG_DIR=../bridge-gallery web/scripts/vendor-bridge-gallery.sh [REF]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
web=$(cd "$here/.." && pwd)
ref=${1:-de4dfd3}
bg=${BG_DIR:-$web/../../bridge-gallery}
commit=$(git -C "$bg" rev-parse "$ref^{commit}")

out="$web/vendor/bridge-gallery"
rm -rf "$out"; mkdir -p "$out"
git -C "$bg" archive "$commit" src/core src/js src/css LICENSE-MIT LICENSE-APACHE | tar -x -C "$out"
mv "$out"/src/* "$out"/ && rmdir "$out/src"
cat > "$out/MANIFEST.json" <<JSON
{
  "source": "https://github.com/bridge-craftwork/bridge-gallery",
  "commit": "$commit",
  "paths": ["src/core", "src/js", "src/css"],
  "note": "Copied unchanged by web/scripts/vendor-bridge-gallery.sh; do not edit. Change the components in bridge-gallery."
}
JSON
echo "vendored bridge-gallery $commit into ${out#"$web"/}"
