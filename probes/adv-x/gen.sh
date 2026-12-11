#!/bin/bash
# Grid specs for advancer's call after (1x) X (P), unpassed and passed,
# on three cards (Rick 2026-12-11: standard advances to a takeout double).
cd "$(dirname "$0")"
for op in 1C 1D 1H 1S; do for st in un pa; do for c in 21GF-DEFAULT 21GF-GIB Brill; do
  case ${op:1} in C) i=3;; D) i=2;; H) i=1;; S) i=0;; esac
  if [ $st = un ]; then pre="$op X Pass"; d=W; lo=0; hi=16; wh="True"
  else pre="Pass Pass $op X Pass"; d=N; lo=0; hi=11; wh="not (max(L[0],L[1],L[2])>=6 and h>=5) and max(L)<=6"; fi
  python3 ../gen_hands.py adv-$op-$st-$c.toml --count 500 --hcp $lo $hi --max-major 7 --min-len 0 --max-len 7 \
    --prefix "$pre" --dealer $d --card $c --scoring IMP --vuls None --partners 20 --partner-any-shape \
    --partner-hcp 12 17 --partner-where "L[$i]<=2" --where "$wh" --seed 7 >/dev/null
  sed -i '' 's/^our     = \["general.style=bba"\]/our     = []/' adv-$op-$st-$c.toml
done; done; done
