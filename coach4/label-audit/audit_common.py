"""Shared helpers for the self-play label audit. Standard library only, read-only."""
import csv, glob, json, math, os

PHASE_WEIGHT = {"n": 1, "b": 1, "r": 2, "q": 4}
RAW_BANDS = [(0, 49), (50, 99), (100, 149), (150, 249), (250, 400)]


def pools(root, pattern):
    """Finished V2 raw400 pools under root, oldest first."""
    found = []
    for path in sorted(glob.glob(os.path.join(root, pattern))):
        if not os.path.isdir(path):
            continue
        if not os.path.isfile(os.path.join(path, "COMPLETE")) or os.path.isfile(os.path.join(path, "INCOMPLETE")):
            continue
        if not os.path.isfile(os.path.join(path, "scores-00.tsv")):
            continue
        found.append(path)
    return found


def rows(pool):
    with open(os.path.join(pool, "scores-00.tsv"), newline="", encoding="utf-8") as handle:
        yield from csv.DictReader(handle, delimiter="\t")


def phase_of(fen):
    """Non-pawn material phase, 24 at the start: opening >= 20, middlegame 9..19, endgame <= 8."""
    board = fen.split()[0].lower()
    value = sum(PHASE_WEIGHT.get(c, 0) for c in board)
    if value >= 20:
        return "opening"
    if value >= 9:
        return "middlegame"
    return "endgame"


def raw_band(raw):
    a = abs(raw)
    for lo, hi in RAW_BANDS:
        if lo <= a <= hi:
            return f"{lo}-{hi}"
    return ">400"


def chance(cp):
    """Win chance used by the trainer's target (SCALE 400)."""
    cp = max(-2500.0, min(2500.0, float(cp)))
    return 1.0 / (1.0 + math.exp(-cp / 400.0))


def load_v2(datagen_dir):
    """The V2 map exactly as the relabel used it (label_transforms from the datagen worktree)."""
    import sys
    sys.path.insert(0, datagen_dir)
    from label_transforms import raw_spec, map_value, cap_value  # noqa: E402
    spec = raw_spec(map_file=os.path.join(datagen_dir, "maps", "leela-raw-cp-v2.tsv"))

    def to_label(raw_white):
        return cap_value(map_value(raw_white, spec["knots"], spec.get("extrapolation", "linear")), spec["cap"])

    return to_label


def write_json(path, payload):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as handle:
        json.dump(payload, handle, indent=2)
