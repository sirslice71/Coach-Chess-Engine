# Muse 46 Net-Pack Syntax Fix

Only codex/coach4-datagen changed. No training, matches or defaults changed.

The f4d8c46 edit left an unterminated tag regex and duplicated the suffix
containing the pack call and promotion block. Restored one block, with
the complete ^[a-zA-Z0-9_-]+$ regex and -Unattended:$Unattended forwarding.
Initial-best and post-match promotion paths retain their original NoPromote
guards; the current-best SHA check, confirmation and negative-answer guards
are unchanged. No promotion logic was relaxed.

New Windows CI gate parses every PowerShell file recursively under
coach4/pack, dashboard and coach4/dashboard when present. It reports all
file/line/column errors and fails on any parse error, without invoking any
script. It runs before dependency/build gates.

Regression tests require exactly one pack call, Unattended forwarding,
both guarded Set-Best paths and complete tag validation. Synthetic syntax
errors in all three directory roots prove the broad parser fails closed.
Native Windows PowerShell 5.1 local tests passed; CI additionally tests pwsh.

Read-only comparison: coach4/nnue at
d37a90f479189b0f6a795d18609256de130cf745 does NOT have this defect.
Its runner has one pack block and zero native PowerShell parse errors.
No coach4/nnue files or refs were changed.

The final delivery links full Windows/Linux CI for the implementation.
