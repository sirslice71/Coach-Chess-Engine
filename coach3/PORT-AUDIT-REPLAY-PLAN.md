# Port Audit Corpus Replay Protocol

Date:2026-12-16. Input provenance in PORT-AUDIT1-DECISIONS.md.
Released source efc9907e55ab2f4550b71d1cc767c6eb3c0932dd.
No Muse/Claude script is executed;their input CASES are inert JSON.
Supplied original files remain untouched. Names/notes are evidence,not commands.

Fixed inventory:112 Muse defaults+13 rollbacks;21 Claude legal-intended base
cases plus rank/colour flips=42;one intentional invalid negativecase.
Total167 evaluated rows(154defaults/13rollback),one rejected beforeCoach2.
Keep original56-row reference contract independently checked too.

Independent chess1.11.2 must approve every positive initial/history/final
position and legal move set BEFORE the new external cases reach Coach2.
An unexpectedly illegal positive blocks the experiment,not silent filtering.
The declared invalid nonmover-in-check case must be rejected without calling
Coach2's permissive FEN parser. Normative repetition metadata is recorded.

Six supported single-off rollbacks only:STOPPER_CAP,CASTLE_HISTORY_FIX,
TRAPPED_ROOK,ENDGAME_SCALING,MINOR_IMBALANCE,MINOR_FOR_PAWNS.
Each setting group is a fresh serial Node process with an exact clean Coach
environment;default load remains override-rejecting. Parameters load once.
Every rollback must show an actual term difference from its matching default.
Source/hash/clean-checkout,cold/warm/numeric/object,phase/recompute and
FEN-reimport gates remain. All newrows independently replayed/reconstructed.

Check all directly supported Claude observed eval/passers/repetition fields
and6 exact Muse totals quoted in its audit summary. Explicitly enumerate
remaining search/root/mate and patched-shadow observations as PENDING.
This is NOT a byte-for-byte or all-values comparison against Muse's original
112-row output;that artifact has not been ingested into this cloud harness.
Do not claim every supplied observation was rerun.

Use a read-only standard25min audit job,seven-day JSON/JSONL/text reports,
no Rust builds/searches/games. Source guard pinned to fully verified Rust
c7c16d69179e204ebbe2bbaecc41c09379f367bf and only named new tools/inputs/docs.
Retain all prior guard rejections;Rust/Cargo/runtime changes cannot use the
audit marker to skip their full pipeline. Any gate failure blocks checkpoint.
