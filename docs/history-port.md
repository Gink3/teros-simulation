# Portable history and map observations

Rust records named decisions and their causal receipts, bounded diagnostic events,
sparse census charts, compressed durable chronicle blocks and indexed map replay.
The Python readers inspect these records without executing simulation rules.
Different gzip encoders may produce different bytes; parity checks independently
verify both checksums and decoded meaning before comparing observations.

Saved replay validation checks stream identity, dates, event cursors, day indices,
compressed blocks, keyframes, delta chains, tail sizes and the final saved frame.
Census values retain numeric and map bounds. The standalone census accepts up to
4096 historical groups, covering the configured founder roster. The reference
engine's fixed 528-group historical census limit rejects a 2500-family opening
world before simulation begins; such large exports target the standalone core
and Python workbench and are not guaranteed to load in the old engine.

`tests/history_port.rs` checks causal retention after diagnostic eviction,
compression integrity, exact replay across block boundaries, chart retention and
rejection of corrupt replay indices, checksums and saved bases. Full month and
native partial-day continuation fixtures additionally compare complete state and
history against the reference implementation. Exhaustive validation of every
legacy action-specific historical payload remains separate from these checks.
