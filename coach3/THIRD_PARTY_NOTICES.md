# Third-Party Notices and Provenance

Coach's UCI handling, position/history wrapper, search, evaluation, benchmarks,
tests, and scripts in this repository were newly authored for this project
with AI assistance, under Sir Slice's direction. They are not a translation
of Reckless or Stockfish and do not incorporate Coach 2.0/Muse source.

The bitboard representation, legal move generation, attack tables, board
updates, and base Zobrist hashing are provided by these pinned dependencies:

| Component | Version | Author | License |
|---|---|---|---|
| cozy-chess | 0.3.4 | analog-hors | MIT |
| cozy-chess-types | 0.2.2 | analog-hors | MIT |

Source: https://github.com/analog-hors/cozy-chess

These are rules/move-generation libraries, not another engine's search or
trained evaluation. This dependency is intentional and must remain credited.
Their MIT notice is reproduced below and must accompany binary distributions.
Cargo.lock pins the exact packages and registry checksums.

```text
MIT License

Copyright (c) 2021 analog-hors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:
The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.
THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

Research references from the preceding architecture discussion:

- Reckless: https://github.com/codedeliveryservice/Reckless (AGPL-3.0).
- Stockfish: https://github.com/official-stockfish/Stockfish (GPL-3.0).

Neither engine's source, weights, tuned constants, or binary is bundled here.
Do not copy/translate their implementations into this MIT project without a
separate licensing decision. General search concepts are implemented
independently; this project makes no claim to reproduce either engine's
playing strength or precise search behavior.

The six standard perft reference positions/counts are correctness fixtures,
not strength-tuning data. No held-out Coach validation set was accessed.
