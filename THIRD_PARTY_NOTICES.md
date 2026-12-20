# Third-Party Notices

Engine/library notices: [coach3/THIRD_PARTY_NOTICES.md](coach3/THIRD_PARTY_NOTICES.md).

## Leela Chess Zero Test Fixtures

The 4096-byte prefix and 64 decoded rows in
[coach4/datagen/test-fixtures/leela-january](coach4/datagen/test-fixtures/leela-january/NOTICE.md)
come from Leela Chess Zero training data, file
`test80-2024-01-jan-2tb7p.min-v2.v6.binpack`, SHA-256
`8278a51bfb9de55d64b59b025fae99f75cc4aa311fe7e1fd17a6c5bf66c1d7d3`
(supplied by Sir). These fixtures remain under ODbL v1.0, not MIT.
See the adjacent NOTICE for attribution, license links and exact extract scope.
Nothing else from that dataset is included.

## Standalone Binpack Audit Tool

The separate coach4/datagen/scale-audit utility links sfbinpack 0.6.5 (GPL-3.0)
and is GPL-3.0-only; its complete license is in that directory. It is NOT linked
into the MIT engine/datagen executable. The ODbL data fixtures have their own
license independently of this tool. No GPL implementation was copied into engine
search, evaluation or move generation.
