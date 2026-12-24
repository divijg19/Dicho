# Mojo experiments

Optional, isolated experiments in numerical computing and Python interoperability.

Nothing here is a build or runtime dependency of `dicho`. A meaningful experiment should be paired with a Python reference implementation so its results can be compared, and should stay confined to this directory.

## Current audit

The core CLI is offline Rust and the data tooling is Python. The curated corpus is
100 entries (about 56 KB), and the Python data commands complete in under a second.
No Mojo toolchain is installed or required by CI, so there is no production case
for adding Mojo as a runtime or build dependency today.

## Candidate experiments

If a real Mojo toolchain is available, these are the only experiments worth
evaluating:

1. **Spanish analyzer parity**: port the syllable and written-accent rules from
   `src/spanish.rs` and compare outputs and latency against Rust goldens.
2. **Fold and drill parity**: compare folded tokenisation and drill calibration
   against `dicho_data.text.folded_words` and `dicho_data.drills` reference output.

Each experiment must include its reference implementation and golden cases,
produce deterministic results, and stay runnable only from this directory. A
result that cannot show a correctness or measured performance advantage should
be discarded rather than promoted into the application.
