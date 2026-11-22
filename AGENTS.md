# Teros simulation agent workflow

This repository owns standalone setting generation and macro simulation execution.
The sibling `../teros` repository owns the Python setting workbench and Godot
presentation. The Rust core must not invoke Godot or a GDScript interpreter.
Reference-only fixture exporters may run the original implementation for comparison.

Use production Teros Kanban board 8 as the task source. Read
`../teros/docs/KanbanWorkflow.md` and use the private Dashboard-Personal CLI with
an explicit production origin and board. Keep credentials and their locations
in private agent configuration. Do not add credentials here. Read current cards
before changing tracked work, and record validation, limitations and commit IDs.

Inspect both working trees before editing. The source Teros tree can contain
unrelated ongoing work: preserve it and stage only authorized files. Avoid changing
reference rules to make a parity test pass. Keep source hashes and intentional
compatibility differences in the port documentation.

Preserve named decisions, deterministic ordering/random counters, finite resources,
resident labor claims, action receipts and persisted job boundaries. An absent
execution branch must fail explicitly, rather than silently run a reduced model.
Separate expected action refusals from scheduler failures according to source rules.

Native CLI worlds use `native_document::NativeDocument` to own older census rows
outside the mutable JSON tree. Run kernels and validators through `with_world`;
serialize and clone the complete document, never its borrowed execution Value.
That Value intentionally contains only the latest census. New historical readers
must use owner-aware helpers; foreign worlds, errors, reloads and clones must not
inherit another owner's rows. Keep the ordinary Value path as an independent
reference and test actual CLI save/load, partial jobs and inspection boundaries.

Run tests appropriate to each change. `cargo test --all-targets` is the integrated
Rust gate; source-backed fixtures compare state and decoded historical meaning.
Compressed blocks must independently pass integrity checks. A passing smoke or
small fixture does not establish long-run parity or performance. Measure release
builds on matched inputs, including setup, validation, serialization and teardown;
record source/build provenance and population/horizon. Keep generated artifacts
under ignored `build/` or `target/`.

Automatically create a local commit after each completed logical change and before
handing work back. Inspect the diff, stage only related changes and record test
results. Do not push, amend commits or rewrite history unless requested. Keep
cards In Progress until their acceptance criteria are met.
