# Short Packed Scratch Trial

Date: 2026-12-16. Status: prospective, not implemented or measured.

## Hypothesis And Fixed Treatment

Packed ordering preserved1072 exact results and showed broad17-21% hosted
throughput ratios plus more completed-depth tails, but its scratch array still
has256 u64 slots even for short tactical lists. Keep eager scalar sorting,
reduce the logical zero-initialized array to16 slots for list lengths2..16,
and use the original256-slot capacity for17..256. Length0/1 still does no sort.

Feature packed-small-scratch depends on packed-ordering, default OFF.
One prospectively fixed threshold16: no threshold/host/seed tuning to get a
favorable result. Complete scalar key/move encoding, priorities, history,
search nodes/TT/eval/clocks and original disabled full-scratch body unchanged.
Do not use unsafe/MaybeUninit, heap allocation, uninitialized reads, a new
domain library or external engine implementation.

Logical scratch bytes/slots are not actual store counts or measured stack
frame/CPU bandwidth: optimizer inlining/branch allocation may erase or reverse
the hoped-for gain. Keep neutral/slower results.

## Gates And Accounting

- Complete exact tuple/scalar ordering oracles across2560 legal boards,
  existing special moves/history/mined gates and signed key roundtrips.
- Explicit lengths0,1,2,15,16,17,255,256 and adversarial reverse-key inputs;
  preserve every move and all ties. Empty/singleton never calls key closure.
- Preserve original full-scratch function literally under disabled feature.
- Separate profile-only packed scratch stats (not frozen SearchProfile): actual
  sort invocations,small/large routes,moves,logical initialized slots.
  Counters only describe chosen algorithm, not hardware writes/time.
  In same-source control all nontrivial sorts use256; candidate short uses16.
  Require route/move/slot partitions, sorted-sequence identity and reset/lifecycle
  sentinels; reference-ordering precedence and lazy compatibility remain sound.
- Full strict/release/profile/compatibility and literal disabled root/q/eval/
  ordering/layout guards. All prior992 exact+80 mined comparisons preserved,
  all pre-existing counters identical. New targeted scratch counters alone
  may differ, with expected exact arithmetic; no selective/root policy changes.
- Same-source and pinned500c60871c3f1d763d17d3f5b2e07ca9cfc1eebc controls use
  preferred filter/tables/probe/batch/source +packed ordering, with andwithout
  PVS/history/reserve. Aspiration/cache/check-eval/heaps OFF.

One standard hosted job<=60min, all normalized builds/tests before serial
uninstrumented timing. Fixeddepth5, one warmup/six alternating measured rounds,
same-source/pinned/ordinary disabled/A/A diagnostics and per-fixture short/
time-share summaries. Seven-day report-only artifacts. No local use,
matches,default/version/main/release changes or reroll of unchanged forms.
