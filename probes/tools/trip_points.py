#!/usr/bin/env python3
"""Trip points: the chance a higher contract must have to be worth bidding.

    probes/tools/trip_points.py [--markdown]

For IMPs: bid the higher contract (game, small slam, grand) or stop in the
lower one, which makes with the same tricks. The higher one either makes
or fails by one trick. The break-even chance is loss / (gain + loss), in
IMPs on the WBF scale. Undoubled and doubled failures are both shown.
Matchpoints and board-a-match score only who wins the comparison, so a
binary choice against tables in the other contract breaks even at 50%.
docs/BIDDING-MODEL.md section 6.1 has the table and the caveats.
Standard library only.
"""

import argparse

# WBF IMP scale: upper bounds of each band (0..23 IMPs; 24 above 3990).
IMP_BOUNDS = [10, 40, 80, 120, 160, 210, 260, 310, 360, 420, 490, 590, 740,
              890, 1090, 1290, 1490, 1740, 1990, 2240, 2490, 2990, 3490, 3990]


def imps(diff):
    sign = 1 if diff >= 0 else -1
    return sign * sum(1 for b in IMP_BOUNDS if abs(diff) > b)


def score(level, strain, tricks, vul, doubled=False):
    """Duplicate score for the declaring side (no redoubles)."""
    need = level + 6
    if tricks < need:
        down = need - tricks
        if not doubled:
            return -(100 if vul else 50) * down
        if vul:
            return -(200 + 300 * (down - 1))
        return -[100, 300, 500, 800, 1100, 1400, 1700][down - 1]
    per = 20 if strain in 'CD' else 30
    trick_score = per * level + (10 if strain == 'N' else 0)
    if trick_score >= 100:
        s = trick_score + (500 if vul else 300)
    else:
        s = trick_score + 50
    if level == 6:
        s += 750 if vul else 500
    if level == 7:
        s += 1500 if vul else 1000
    return s + (tricks - need) * per


CASES = [
    ('Game', '4S over 3S', (4, 'S'), (3, 'S'), 10),
    ('Game', '3NT over 2NT', (3, 'N'), (2, 'N'), 9),
    ('Game', '5C over 4C', (5, 'C'), (4, 'C'), 11),
    ('Small slam', '6S over 4S', (6, 'S'), (4, 'S'), 12),
    ('Small slam', '6NT over 3NT', (6, 'N'), (3, 'N'), 12),
    ('Small slam', '6C over 5C', (6, 'C'), (5, 'C'), 12),
    ('Grand', '7S over 6S', (7, 'S'), (6, 'S'), 13),
    ('Grand', '7NT over 6NT', (7, 'N'), (6, 'N'), 13),
]


def trip(high, low, tricks, vul, doubled):
    gain = imps(score(*high, tricks, vul) - score(*low, tricks, vul))
    loss = imps(score(*low, tricks - 1, vul) - score(*high, tricks - 1, vul, doubled))
    return gain, loss, loss / (gain + loss)


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument('--markdown', action='store_true', help='print the table as Markdown')
    a = ap.parse_args()
    rows = []
    for kind, what, high, low, tricks in CASES:
        cells = []
        for vul in (False, True):
            for doubled in (False, True):
                g, l, p = trip(high, low, tricks, vul, doubled)
                cells.append(f'+{g}/-{l}: {100 * p:.1f}%')
        rows.append((kind, what, cells))
    if a.markdown:
        print('| Decision | Contracts | NV | NV, doubled | Vul | Vul, doubled |')
        print('|---|---|---|---|---|---|')
        for kind, what, cells in rows:
            print(f'| {kind} | {what} | ' + ' | '.join(cells) + ' |')
    else:
        for kind, what, cells in rows:
            print(f'{kind:11} {what:13} ' + '  '.join(f'{c:16}' for c in cells))


if __name__ == '__main__':
    main()
