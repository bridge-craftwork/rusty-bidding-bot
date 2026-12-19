"""Where a probe tool finds a stock card as a file.

The stock cards (21GF-DEFAULT, SAYC, Brill, ...) live in the rules pack
(bridge-common-conventions `cards/`, published in its snapshot as
`stock_cards`), not in this repository. A tool that needs one as a file
asks here:

    stock_cards.card_file("Brill")                    # JSON where it has one, else .bbsa
    stock_cards.card_file("21GF-GIB", ("bbsa",))      # the .bbsa only
    stock_cards.card_dir("bbsa")                      # a folder of them

The folder is the pack checkout's `cards/` when RBB_PACK_DIR names one
(the cards under edit), else the cards of this checkout's `pack/pack.json`
(the compiled-in copy, as `rbb` plays them) written out under
`.rbb-cache/stock-cards/`. `rbb -c NAME` needs none of this: it takes the
name.
"""
import json
import os

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
EXT = {"bbsa": ".bbsa", "json": ".json"}


def card_dir(kind, root=ROOT):
    """A folder holding the stock cards of `kind` ("bbsa" or "json")."""
    pack = os.environ.get("RBB_PACK_DIR")
    if pack and os.path.isdir(os.path.join(pack, "cards", kind)):
        return os.path.join(pack, "cards", kind)
    out = os.path.join(root, ".rbb-cache", "stock-cards", kind)
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(root, "pack", "pack.json")) as f:
        cards = json.load(f).get("stock_cards", {})
    for name, parts in cards.items():
        text = parts.get(kind)
        if text is None:
            continue
        path = os.path.join(out, name + EXT[kind])
        if not os.path.exists(path) or open(path).read() != text:
            with open(path, "w") as f:
                f.write(text)
    return out


def card_file(name, kinds=("json", "bbsa"), root=ROOT):
    """The stock card `name` as a file (the first of `kinds` it has), or None."""
    for kind in kinds:
        path = os.path.join(card_dir(kind, root), name + EXT[kind])
        if os.path.isfile(path):
            return path
    return None


if __name__ == "__main__":
    import sys
    # `stock_cards.py [bbsa|json]...`: write the cards out, print the folders.
    for k in sys.argv[1:] or ["bbsa", "json"]:
        print(card_dir(k))
