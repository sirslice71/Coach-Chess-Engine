# Standalone GPL Audit Utility

Uses sfbinpack 0.6.5, exactly the dependency already used by the trainer.
This utility is GPL-3.0-only and is not linked into the MIT Coach engine or
self-play binary. No GPL implementation was copied into the engine.
License: https://www.gnu.org/licenses/gpl-3.0.html
Only a 4096-byte user-provided dataset prefix is decoded (64 rows); no full
training dataset is uploaded or scanned by the agent.
