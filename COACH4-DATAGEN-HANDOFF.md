# Datagen Handoff: WDL Score Units Are Now Schema 3

Only codex/coach4-datagen. Verified code a340c315856686a6b2e3a82a927c87a71e0ad803.
CI 50597912538 green Windows/Linux: 217 default / 257 datagen tests per
platform, strict Clippy/format/locks, PS7 and Windows PS5.1, generation/replay/
validator, frozen 64-row Leela audit and all lifecycle controls passed.
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50597912538
Report: coach4/results/score-units-20261219/REPORT.md.

CRITICAL: Old schema 2 self-play data must NOT train or resume. Start fresh;
latest selection and trainer require schema 3 and wdl-logit-400-cap-1000-v1.
SF19 ShowWDL enabled. White p=(W+D/2)/1000; label=round(400*logit(p)), cap +/-1000.
Raw cp and W/D/L retained. Weight on capped-label chance gap >10 percentage
points, not cp; new --disagreement-wdl / -DisagreementWdl default 10.
Trainer SCALE 400 and default 0.3 game-result blend unchanged.
Book plus 0-2 random legal plies; SF gate |raw cp|<=150, skipped starts counted.
SF scans all played positions, including tactical moves; first >=1000 raw cp
or mate stops further sampling permanently. Game/result/PGN still finish.
Coach fixed 5000 nodes; teacher default 50000; no search/eval code changes.

Only the explicitly authorized original 4 KB prefix and its 64 decoded rows
are in coach4/datagen/test-fixtures/leela-january, under ODbL v1.0 with NOTICE.
THIRD_PARTY_NOTICES.md links them. Full file SHA from Sir is recorded, not
independently rehashed. No other dataset content was committed. Standalone
GPL decoder is not linked into MIT engine; original Leela WDL is absent, so
audit verifies format/target mapping, not empirical calibration.

Prior reliability fixes and controls retained: S1-S5/Muse37/38, PGN lock before
dataset mutation, all lengths checked before truncation, latest skips zero-game
skeletons/prints counts, honest refusal messages, saved summaries, read-only
checker, STOP/ACTIVE_RUN, progress/ETA, graceful drains, persistent dedupe and
journalled PGN recovery. Windows console close remains OS-time-limited; use
STOP/Ctrl+C and wait for COMPLETE. Abrupt kill/disk failure cannot promise cleanup.

Sir paths: G:\coach4-datagen; G:\nnue-data; BEST_NET from G:\coach4\coach4\pack.
Full cmd.exe lines in report/README. Do not disturb an ongoing older binary;
update only after exit. No GPU training or real production generation run by
agent. No merge/tag/release or coach4/* branch pushes. Task complete; wait for
Sir. Next sensible check is a fresh schema 3 real-net run and quality review,
not immediate training. Preserve the below-5%-remaining usage handoff rule.
