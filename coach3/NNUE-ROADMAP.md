# NNUE Roadmap (Coach 4.0)

Status: first build done on branch `coach4/nnue` (Dec 18): trainer, inference behind the `coach4-nnue` feature, checks and Windows scripts. See [../coach4/README.md](../coach4/README.md). The feature is named `coach4-nnue`, not `coach3-nnue`.
Code drafts the user shared (Rust evaluator, Bullet trainer) and their review notes: [NNUE-DRAFTS.md](NNUE-DRAFTS.md).
Recorded 2026-12-17 from a written plan the user shared (drafted by another AI assistant) and the user's own decisions. The assistant's claims below are unverified until checked; Claude's notes and disagreements are marked **Claude note**.

## Versioning (user decision, 2026-12-17)

- **Coach 3.0** is the hand-written engine: the Coach 2.0.0 port plus measured gains (correction history; TimeManagerV2 only if its pack passes). When finished it is tagged and frozen as a release.
- **Coach 4.0** is NNUE, on its own branch started from the finished 3.0, and every NNUE match is tested against 3.0.
- The 3.0 tag name, its contents and any GitHub release need the user's separate go-ahead before they are created.
- The Coach 2.0.0 parity path (`coach2-eval`, `coach2-search`, `--parity` builds) stays frozen and is not touched by NNUE work.

## 1. Training data

The user wants the strongest licensed outside data, not self-play, for the first net. The user's PC has an RTX 3080.

| Source | Format | Notes |
| --- | --- | --- |
| Pre-converted Bullet data uploaded by `linrock` on Hugging Face | Bullet 32-byte records | Ready to train. Recommended first pick. Check the licence on each dataset page before use. |
| `official-stockfish/master-binpacks` on Hugging Face (for example one test80 binpack, about 11 GB) | Stockfish `.binpack` | Listed as ODbL. Convert with `bullet-utils` (interleave and convert, dropping checks, captures and mate scores). Attribution needed. |
| Raw Leela (Lc0) training chunks | Lc0 chunk format, very large | Needs a separate converter that is reported not to handle the newest chunk format. Skip for v1. |
| Coach self-play | Written straight from Rust | Fully ours, but far weaker labels. Later, for a "fully self-trained" milestone. |

ODbL in plain words: training our own weights on it and shipping Coach publicly is fine with attribution; a modified copy of the database itself must stay under ODbL. We do not redistribute training data in this repository.

**Claude note:** confirm each dataset's licence on its own page at download time and record it in `THIRD_PARTY_NOTICES.md` with the exact file names. Record the SHA-256 of every training file used, so a net can be traced to its data.

## 2. Hardware and setup (Windows + RTX 3080)

- Trainer: Bullet (`jw1912/bullet`), run in WSL2 Ubuntu.
- Windows keeps the NVIDIA display driver; no Linux display driver inside WSL2. Inside Ubuntu: build tools, a CUDA 12 toolkit, Rust via rustup. Check with `nvidia-smi` and `nvcc --version`.
- Keep training data on the WSL2 file system, not under `/mnt/c/`, or disk reads starve the GPU.
- Estimate given: a first net of 100 to 200 million positions takes roughly 15 to 60 minutes of GPU time. Unverified.

**Claude note:** every install on the user's PC is the user's to do; Claude writes the steps and the training config, and the user runs them.

## 3. First network

- `(768 -> 256)x2 -> 1`, with 512 as an option. 768 inputs = 2 colours x 6 pieces x 64 squares, one accumulator per side.
- Activation SCReLU (squared clipped ReLU).
- Quantisation: QA = 255 (feature layer, i16), QB = 64 (output weights, i16), SCALE = 400.
- No king buckets in v1, so accumulator updates stay simple and testable.
- Loss: eval blended with game result, 50 to 75 percent eval.

**Claude notes:**
- In Bullet the blend is set as the share of the *game result* (`wdl` proportion), so "50 to 75 percent eval" means a result share of 0.25 to 0.5. Easy to set backwards.
- The plan's dequantisation line is off. With SCReLU the dot product is at scale QA x QA x QB, but the output bias is at scale QA x QB. The usual order is: sum the products, divide by QA, add the bias, then multiply by SCALE and divide by QA x QB. Match whatever Bullet's export uses and prove it with a test against Bullet's own float output on a few positions.
- An i32 sum can overflow in the worst case (255 squared x a large weight x 512 terms is over 2^31). Use i64 for the sum, or clip output weights in training and prove the bound in a test.

## 4. Inference in Rust

Behind a new feature `coach3-nnue`, off by default, safe Rust only (the crate has `#![forbid(unsafe_code)]`), weights embedded with `include_bytes!`.

- One accumulator pair per ply, copied from the parent and updated by adding and removing only the changed features. Computing it lazily when `evaluate` is called saves work at pruned nodes.
- Updates: quiet move, capture, promotion, en passant (the captured pawn is not on the target square) and castling (cozy-chess encodes castling as king takes own rook, so move both pieces correctly).
- Unmake just drops back a ply.
- Pick one square convention (a1 = 0, as cozy-chess and Bullet use) and mirror with `sq ^ 56` for Black's view.
- Feed side-to-move's accumulator first.

Required tests:
1. Incremental accumulator equals a full rebuild at every node over many random games and perft walks (debug assertion plus unit test).
2. Overflow bound test as above.
3. A position and its colour-flipped mirror give the same score.
4. Integer output matches Bullet's float output within a small tolerance on fixed positions.

**Claude note:** Coach's search margins (futility, razoring, aspiration, the eval-drop trigger in TimeManagerV2 and correction history) were tuned on the hand-written eval's scale. Measure the NNUE score scale first and retune margins as a separate, measured step.

## 5. Testing and later upgrades

- Fixed-time paired matches (fastchess, 8moves_v3, `-repeat`), 10+0.1 first, then a longer check. Same search, Hash and OpeningVariety=false on both sides; Coach 4.0 candidate vs frozen Coach 3.0.
- First net: wide SPRT (elo0 = 0, elo1 = 50). Later patches: elo0 = 0, elo1 = 5 or 10.
- Expected gain given: +150 to +400 Elo. Unverified; a large gain is likely but the number is a guess.
- Later order: check speed with x86-64-v3 + PGO; king input buckets; output buckets by material; wider first layer; retune search margins; then re-test correction history on top of NNUE and optionally add self-play data.
