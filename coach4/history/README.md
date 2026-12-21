# Optional Move-Ordering Histories

Branch codex/coach4-history, frozen base coach4/nnue at
d37a90f479189b0f6a795d18609256de130cf745. No matches, training, tuning,
merges, tags or release. Neither option changes existing defaults.

## UCI

- CaptureHistory: check, default false.
- ContinuationHistory: check, default false.
- true/false are case-insensitive. Other values print
  "info string OPTION rejected: VALUE" and retain the previous setting.
- Independent options, usable together, one Search instance per engine thread.
- Enabled settings survive position, ucinewgame, Clear Hash and Hash changes.
- Changing either clears score-bearing caches/correction history. EvalFile or
  KingSafety changes also clear the new histories. Tables clear at every
  search start, matching existing quiet-history lifetime, and on game reset.

## Implementation

Capture history: [12 signed moving pieces][64 destinations][6 victim types],
18 KiB of i32 entries, allocated only when enabled. Its total-order secondary key breaks ties AFTER the
existing capture score (SEE class/value, MVV-LVA, checks/promotions); TT remains
first. En passant uses its captured pawn type; capture promotions use the
moving pawn key. At main-search beta cutoffs reward the successful capture
and penalize earlier searched captures. Pruned moves are not penalized.

Continuation: two independent tables, 1-ply and 2-ply back:
[12 previous pieces][64 previous destinations][12 pieces][64 destinations],
4.5 MiB total i32 storage, allocated only when enabled. Both entries are added
to quiet (non-promotion) ordering scores, including staged and qsearch pickers.
Reward/penalty follows the existing quiet-cutoff policy. Previous moves may be
captures; a previous promotion is keyed as the promoted piece now on its square.
Current capture keys still use the original moving piece.

One shared scale: gravity h += bonus - h*abs(bonus)/3000, truncating toward
zero. Search bonuses retain min(depth*depth,400), including negative maluses.
No strength-based constant selection or sweep was performed.

LMR: adjust the existing reduction by -clamp((c1+c2)/1500,-1,1), with minimum
zero; positive history reduces LMR and negative increases it, at most one ply.
1500 derives from half the existing gravity range. Existing LMR eligibility,
check/extension/killer/pruning rules remain unchanged.

Contexts are ply-indexed and overwritten before descending, not inferred from
TT moves. Null moves are barriers: neither a fake immediate predecessor nor
a two-ply link through it is trained. Siblings, singular verification, root
tie verification, qsearch and timeout recovery cannot leak parent contexts.
UCI replays record the two real game moves even when the option is off, so
enabling it after position works. FEN alone has no known prior moves. Direct
Search callers can supply their real game moves via note_game_move.

## Verification

The Windows/Linux workflow runs full unfiltered release suites and strict Clippy for
default, default+coach4-nnue, plain coach2-search and NNUE-only builds.
New histories also run with debug assertions enabled. It also runs verify.ps1's no-default Clippy/release-test components; the match
runner portions are deliberately not invoked because Sir prohibited matches.

Off parity: 37 native-depth rows and RC57 at depth 10, with both HCE fallback
and the actual released NNUE net, compare bestmove, score, nodes, PV and bound
against the exact base. New UCI advertisement lines are the only header delta.

Bench: first 10 frozen search37 rows at depth 10, four alternating repeats,
one thread, Hash 16, opening variety off, default+corrhist+KS+NNUE,
Rust 1.100.1, x86-64-v3, no PGO. Base/off/capture/continuation/both use the
same published release net a7109845c620f5dce797ecf2dc71b2fe0d9403494efaaf23df4a9bf050e43d99.
The verifier downloads the public v4.0.0 release executable, verifies its
published SHA, and reads its embedded unencrypted net resource, verifying
the net SHA too. No private net or training data is uploaded or committed.

NPS means the existing UCI MAIN-node counter divided by go-to-bestmove wall
seconds, excluding position/hash/net setup and including pipe/reader overhead.
Quiescence leaf nodes are not included in that existing counter. Timings are
descriptive CI-host measurements, not Elo or a playing-strength claim.
Raw per-repeat and search results are CI artifacts. The final report records
both platforms' nodes and NPS, plus CI links.

The extra 20 RC57 STS positions come from the frozen v3.1.0 fixture at
8be187e301062810d0acd5d743971f54d37ff70b, read in a separate CI checkout.
Its JSON retains upstream MIT source/licence URLs and the frozen selection policy.
The engine comparison baseline remains d37a90f, not the fixture-source engine.

Completed evidence: [results/REPORT.md](results/REPORT.md), plus both
platform JSONs. CI50720046962 is green on Windows and Linux; the report
states the exact tested engine commit. Report-only commits skip redundant CI.
