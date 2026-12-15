#!/usr/bin/env bash
#
# Vendor convention-card's card importer (js/importCard.js, acblPdfImport.js,
# bridgodexPdf.js and what they import, pdf-lib included) into
# web/vendor/convention-card/, bundled with esbuild from a pinned tag, and
# write the small PDF fixtures the tests read (web/scripts/fixtures/).
# Run by hand when the pin moves; web/build.sh only copies the result, so a
# build needs no checkout and no network. The explorer loads it only when a
# PDF is uploaded.
#
#   CC_DIR=../convention-card web/scripts/vendor-convention-card.sh [TAG]
#
# CC_DIR is a checkout of convention-card with node_modules installed (it
# supplies esbuild and pdf-lib); the sources are read from the tag with
# `git archive`, never from its working tree.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
web=$(cd "$here/.." && pwd)
tag=${1:-v0.64.0}
cc=${CC_DIR:-$web/../../convention-card}
[[ -d $cc/node_modules ]] || { echo "vendor: $cc has no node_modules (npm ci there)" >&2; exit 1; }
commit=$(git -C "$cc" rev-parse "$tag^{commit}")

src="$web/.cache/cc-src"
rm -rf "$src"; mkdir -p "$src"
git -C "$cc" archive "$tag" js spec assets package.json crates/bridge-card/tests/fixtures/21_intermediate_card.json | tar -x -C "$src"
ln -s "$cc/node_modules" "$src/node_modules"

out="$web/vendor/convention-card"
rm -rf "$out"; mkdir -p "$out"
"$src/node_modules/.bin/esbuild" "$src/js/importCard.js" "$src/js/acblPdfImport.js" \
    --bundle --splitting --format=esm --minify --target=es2022 --outdir="$out" --log-level=warning

pdflib=$(node -p "require('$src/node_modules/pdf-lib/package.json').version")
esb=$(node -p "require('$src/node_modules/esbuild/package.json').version")
node - "$out" "$tag" "$commit" "$pdflib" "$esb" <<'JS'
const [out, tag, commit, pdflib, esbuild] = process.argv.slice(2)
const fs = require('fs'), zlib = require('zlib'), path = require('path')
const files = fs.readdirSync(out).filter((f) => f.endsWith('.js')).sort().map((f) => {
  const b = fs.readFileSync(path.join(out, f))
  return { file: f, bytes: b.length, gzip: zlib.gzipSync(b).length }
})
fs.writeFileSync(path.join(out, 'MANIFEST.json'), JSON.stringify({
  source: 'https://github.com/bridge-craftwork/convention-card', tag, commit,
  entries: ['importCard.js', 'acblPdfImport.js'], pdf_lib: pdflib, esbuild,
  note: 'Bundled by web/scripts/vendor-convention-card.sh; do not edit. Loaded only when a PDF card is uploaded.',
  files,
}, null, 2) + '\n')
JS

# Fixture: an ACBL Classic card exported from the repository's own 2/1 seed
# card, with the embedded card removed, so only its boxes carry the settings
# (what a filled-in card from anywhere looks like).
fx="$web/scripts/fixtures"; mkdir -p "$fx"
(cd "$src" && FX="$fx" node --input-type=module -e "
import fs from 'fs'
import { PDFDocument, PDFName } from 'pdf-lib'
import { setAssetLoader, TEMPLATE_FILES, FONT_FILE, BOLD_FONT_FILE } from './js/assets.js'
import { renderAcblPdfBytes } from './js/acblClassicFillPdf.js'
setAssetLoader({
  template: (n) => fs.readFileSync('assets/templates/' + TEMPLATE_FILES[n]),
  font: () => fs.readFileSync('assets/fonts/' + FONT_FILE),
  boldFont: () => fs.readFileSync('assets/fonts/' + BOLD_FONT_FILE),
})
const seed = JSON.parse(fs.readFileSync('crates/bridge-card/tests/fixtures/21_intermediate_card.json', 'utf8'))
const bytes = await renderAcblPdfBytes({ name: 'Seed 2/1', card_data: seed }, 'classic')
const pdf = await PDFDocument.load(bytes)
pdf.getInfoDict().delete(PDFName.of('BridgeClassroomCard'))
fs.writeFileSync(process.env.FX + '/acbl-classic-boxes-only.pdf', await pdf.save({ updateFieldAppearances: false }))
")
echo "vendored convention-card $tag ($commit) into ${out#"$web"/}"
