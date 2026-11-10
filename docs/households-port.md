# Household simulation port

`src/households` translates resident invitations, host responses, household entry,
owned-tool upkeep and office succession. The scheduler runs admission responses
before toolwork and farming. Invitations preserve actual consent and existing
housing; they cannot create residents, beds, property rights or rations.

`tests/households_reference.rs` compares request, host response and entry against
complete Godot before/after fixtures (including historical receipts). The source
exporter is `tools/export_rust_household_fixtures.gd` in Teros. Additional tests
verify finite tree/durability use, two-person repairs and rejection of forged
entry goods/pending indexes.

The toolwork port deliberately corrects two reference proposal defects. The
reference literal contains duplicate `workers` fields (count and observations),
and writes `previous` outside `expected` although commit reads
`expected.previous`. Rust retains an integer worker count and puts observed
workers, previous receipt, population and reserve in explicit expected inputs.
This is an intentional compatibility correction, not an exact proposal fixture
match. It preserves the intended one-person gathering/two-person repair rules.

Negotiated handovers and coercive succession are integrated with municipal and
conflict systems. Source-backed action fixtures compare the complete changed
state and history for both. The durable scheduler preserves admission, toolwork,
handover and seizure cursors; current source checkpoint fixtures resume to the
same completed day. Unknown and inconsistent cursor states are rejected.
