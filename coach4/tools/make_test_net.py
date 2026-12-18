"""Write a hand-made test net in bullet's quantised layout (no training).

The net counts material (pawn 3, knight and bishop 9, rook 15, queen 27, in
QA units) for each side, with a small bonus for central knights and bishops
and advanced pawns, so its scores look like a real evaluation's (start
position 0, about 100 cp a pawn in the middlegame). It is for speed tests and
for checking that builds and match scripts load a net. It does not play well.

Usage: python make_test_net.py OUT.bin [--hidden 256]
"""
import argparse
import struct

parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
parser.add_argument("out")
parser.add_argument("--hidden", type=int, default=256)
args = parser.parse_args()
H = args.hidden
if H % 16:
    parser.error("--hidden must be a multiple of 16")

values = [3, 9, 9, 15, 27, 0]
l0w = []
for feature in range(768):
    own = feature < 384
    piece = (feature % 384) // 64
    square = feature % 64
    rank, file = divmod(square, 8)
    central = 2 <= rank <= 5 and 2 <= file <= 5
    for j in range(H):
        w = values[piece] if own else 0
        if own and piece in (1, 2) and central and j % 2 == 0:
            w += 1
        if own and piece == 0 and rank >= 4 and j % 4 == 0:
            w += 1
        l0w.append(w)
l1w = [90] * H + [-90] * H
data = l0w + [0] * H + l1w + [0]
raw = struct.pack("<%dh" % len(data), *data)
raw += (b"bullet" * 20)[: (-len(raw)) % 64]
with open(args.out, "wb") as f:
    f.write(raw)
print(f"wrote {args.out}: (768 -> {H})x2 -> 1, {len(raw)} bytes")
