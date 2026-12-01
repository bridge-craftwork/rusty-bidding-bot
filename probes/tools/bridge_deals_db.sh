#!/bin/bash
#
# bridge_deals_db.sh - keep the sibling checkout of bridge_deals_db current.
#
#   probes/tools/bridge_deals_db.sh [--rawdb] [--dir DIR]
#
# bridge_deals_db (github.com/ureshvahalia/bridge_deals_db: expert team
# games, BBO Vugraph 2020-25, Pavlicek's collection, lovebridge, Balcerak)
# keeps its data in GitHub release assets, not in git. This pulls the
# checkout, asks `gh` for the latest release and, when it is newer than
# releases/current, downloads Analysis.tar.gz (and RawDB.tar.gz with
# --rawdb) into releases/<tag>/, extracts it there and moves the
# releases/current symlink. Idempotent: an up-to-date checkout costs one
# `git pull` and one release query; an interrupted download is redone.
#
# The data has no licence: internal measurement only, never commit any of
# it (releases/ is listed in the checkout's .git/info/exclude).

set -euo pipefail

REPO=ureshvahalia/bridge_deals_db
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
DIR=""
RAW=0
while [[ $# -gt 0 ]]; do
    case $1 in
        --rawdb) RAW=1 ;;
        --dir) DIR=$2; shift ;;
        -h|--help) sed -n '2,18p' "$0"; exit 0 ;;
        *) echo "bridge_deals_db.sh: unknown argument $1" >&2; exit 2 ;;
    esac
    shift
done
if [[ -z $DIR ]]; then
    # The sibling of the main checkout (a worktree's ROOT is under .claude/worktrees).
    main=$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir 2>/dev/null | xargs dirname)
    DIR=$(dirname "${main:-$ROOT}")/bridge_deals_db
fi
if [[ ! -d $DIR/.git ]]; then
    echo "bridge_deals_db.sh: cloning $REPO into $DIR" >&2
    git clone -q "https://github.com/$REPO.git" "$DIR"
fi

git -C "$DIR" pull -q --ff-only
mkdir -p "$DIR/releases"
grep -qx 'releases/' "$DIR/.git/info/exclude" 2>/dev/null || echo 'releases/' >> "$DIR/.git/info/exclude"

tag=$(gh release view -R "$REPO" --json tagName -q .tagName)
cur=$(readlink "$DIR/releases/current" 2>/dev/null || true)

fetch() {  # asset name, directory
    local asset=$1 out=$2 stamp=$2/.$1.done
    [[ -f $stamp ]] && return 0
    echo "bridge_deals_db.sh: $tag: downloading $asset" >&2
    gh release download "$tag" -R "$REPO" -p "$asset" -D "$out" --clobber
    tar -xzf "$out/$asset" -C "$out"
    rm -f "$out/$asset"
    touch "$stamp"
}

out=$DIR/releases/$tag
mkdir -p "$out"
if [[ $cur == "$tag" && -f $out/FullBoards.csv ]]; then
    touch "$out/.Analysis.tar.gz.done"   # extracted by hand before this script existed
fi
fetch Analysis.tar.gz "$out"
[[ $RAW == 1 ]] && fetch RawDB.tar.gz "$out"
if [[ $cur != "$tag" ]]; then
    ln -sfn "$tag" "$DIR/releases/current"
    echo "bridge_deals_db.sh: releases/current -> $tag (was ${cur:-none})" >&2
else
    echo "bridge_deals_db.sh: up to date ($tag)" >&2
fi
