"""Writes a random net with roughly the weight sizes of a trained Coach net.

Used only to check that code changes leave NNUE search output unchanged; it
plays nonsense chess. The sizes follow the first trained net's report
(mean |w| about 0.11 in the first layer and 0.55 in the output layer):
first layer N(0, 0.14) and biases N(0.2, 0.2) at QA 255, output layer
N(0, 0.7) at QB, clipped as the trainer clips (1.98, or 0.99 at QB 128).

Usage: python make_random_net.py OUT.bin [--hidden 256] [--qb 64] [--seed 1]
"""
import argparse
import random
import struct

QA = 255
INPUTS = 768

parser = argparse.ArgumentParser()
parser.add_argument("out")
parser.add_argument("--hidden", type=int, default=256)
parser.add_argument("--qb", type=int, default=64)
parser.add_argument("--seed", type=int, default=1)
args = parser.parse_args()
if args.hidden % 16:
    parser.error("--hidden must be a multiple of 16")
rng = random.Random(args.seed)
clip_out = min(1.98, int(127 / args.qb * 100) / 100)


def q(value, scale, clip):
    return int(round(max(-clip, min(clip, value)) * scale))


values = []
values += [q(rng.gauss(0, 0.14), QA, 1.98) for _ in range(INPUTS * args.hidden)]
values += [q(rng.gauss(0.2, 0.2), QA, 1.98) for _ in range(args.hidden)]
values += [q(rng.gauss(0, 0.7), args.qb, clip_out) for _ in range(2 * args.hidden)]
values += [q(rng.gauss(0, 0.05), QA * args.qb, clip_out)]
data = struct.pack("<%dh" % len(values), *values)
if args.qb != 64:
    data += b"CoachQB=" + struct.pack("<H", args.qb)
fill = b"bullet"
data += bytes(fill[i % len(fill)] for i in range((-len(data)) % 64))
with open(args.out, "wb") as f:
    f.write(data)
print(f"wrote {args.out}: (768 -> {args.hidden})x2 -> 1, QB {args.qb}, seed {args.seed}, {len(data)} bytes")
