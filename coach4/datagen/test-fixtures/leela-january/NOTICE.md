# Leela Chess Zero Training-Data Extract

This extract comes from Leela Chess Zero training data:
`test80-2024-01-jan-2tb7p.min-v2.v6.binpack`.
Original dataset SHA-256 (provided by Sir):
`8278a51bfb9de55d64b59b025fae99f75cc4aa311fe7e1fd17a6c5bf66c1d7d3`.
The full 9 GB file has NOT been rehashed by this audit.

The data is licensed under the Open Database License (ODbL) v1.0, and this
extract (including decoded-64.json) stays under ODbL v1.0, NOT the repository's
MIT software license. Attribution: Leela Chess Zero contributors/training-data
community. Any rights in individual database contents remain under the Database
Contents License (DbCL) v1.0 as stated by the source project.

- ODbL v1.0: https://opendatacommons.org/licenses/odbl/1-0/
- DbCL v1.0: https://opendatacommons.org/licenses/dbcl/1-0/
- Source project's license statement: https://lczero.org/blog/2021/06/the-importance-of-open-data/

Authorized scope: the first 4096 ORIGINAL bytes (base64-encoded, unchanged)
and exactly 64 rows decoded from that prefix, plus provenance/validation fields
for those same rows. The chunk header still advertises its original larger
chunk; this is intentionally a prefix, not a complete binpack. Nothing else
from the dataset is committed. The standalone GPL decoder is separate from
these ODbL data fixtures and is not linked into the MIT engine.
