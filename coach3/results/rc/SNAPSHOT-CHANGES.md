# RC expectation changes

No numerical released-output snapshot was changed or waived. The original telemetry expectation `score cp 63` remains in the source and passes in default KS-on, pawn-only and plain-parity builds. The rejected non-pawn cp 63/62 gating patch was NOT imported.

Port/default tests changed from bbfcf84:
- `coach2_search::uci::king_safety_option_tests::option_is_offered_default_off_validated_and_kept_across_positions` becomes `option_is_offered_default_on_validated_and_kept_across_positions`: advertised `option name KingSafety type check default false` -> `option name KingSafety type check default true`; initial getter false -> true. The persistence case now explicitly switches it off and verifies it remains off after ucinewgame/position. Invalid values still reject without changing state.
- `explicit_off_keeps_the_existing_search` becomes `explicit_on_matches_the_default_search`: compare implicit default vs explicit true (previously implicit default vs explicit false). The independent PGO comparison additionally verifies explicit off vs the original KS pack off.
- `time_manager_v2_tests::option_is_default_off_validated_and_persistent`: positional penultimate-line assertion -> contains-the-unchanged-TimeManagerV2-line plus final uciok, because KingSafety is advertised after TimeManagerV2. TimeManagerV2 remains false; no clock expectation changes.

Existing cfg gates on plain Coach2 search snapshots were not expanded. No tests were ignored or filtered by test name. Compile-time feature selection intentionally differs among the four builds.

Full unfiltered suite and fmt/Clippy: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50322041341 at source 48941b22eec438fd4bf11e441b8d8fe600d2d4c0.
