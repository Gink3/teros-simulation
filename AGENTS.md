# Teros simulation workflow

This repository owns the engine-independent Rust simulation. Python UIs remain in ../teros.
Track work on the production Teros Kanban board8 using ../teros/docs/KanbanWorkflow.md.
Keep credentials in private agent configuration, never in either repository.
Preserve existing uncommitted work in ../teros. Run cargo tests and behavioral parity checks before committing. Automatically create local commits for completed logical changes; do not push or amend without authorization. Generated outputs belong under build/ or target/.
Do not report a subsystem as ported until its source behavior and persistence contracts are covered; record partial implementations explicitly. No Godot runtime fallback may be presented as Rust simulation execution.
