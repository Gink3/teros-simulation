# Teros simulation

Engine-independent Rust execution core for Teros world generation and resident-driven
history. The Python setting workbench remains in the sibling `teros` repository.

**Migration is in progress.** Generation, named opening families, selected food,
farming, reproduction, geography/wildlife and portable history components are being
checked against the existing implementation. Full daily execution is not accepted:
unported stages return errors instead of producing a reduced simulation. Do not
use the current port as a replacement for long-running worlds yet.

Build with Rust1.75 or newer:

```sh
cargo test
cargo build --release
```

The binary has `generate`, `advance`, `validate`, `inspect` and test-only `probe`
commands. `advance` preserves its input and writes a separate output only after
successful execution and validation. It emits the existing progress/sample protocol
for the Python background dashboard. Original prepared GDScript partial-day cursors
are rejected until an explicit, verified migration exists.

```sh
target/release/teros-simulation inspect --input=/path/to/world.json
# Generate reference fixtures from the original repository for a parity audit:
../teros/run.sh --headless --script res://tools/export_rust_parity_fixtures.gd
# Run probe from the original repository's working directory or use absolute paths:
target/release/teros-simulation probe --input=/path/to/reference.json --output=build/probe.json
python3 tools/compare_reference.py --reference=/path/to/reference.json --actual=build/probe.json
```

Python UI integration is explicit during migration:

```sh
TEROS_SIMULATION_BACKEND=rust python3 ../teros/tools/setting_workbench.py
```

Set `TEROS_SIMULATION_BIN` for a binary outside the default sibling release path.
Explicit Rust selection does not fall back to Godot. The core invokes neither
Godot nor a GDScript interpreter. Godot is used only by reference fixture tools.

The initial persistence boundary is `serde_json::Value`, retaining existing export
fields and normalizing integral JSON floats at import. Domain work must preserve
source rules, named decisions, finite resources, actor work budgets and deterministic
ordering before optimization or speed claims. No complete simulation speedup has
been measured yet. Source functions and hashes are inventoried in
[docs/source_inventory.json](docs/source_inventory.json); domain parity inventories
are in `docs/`. Work is tracked on the production Teros board8, cards377 and412–414.

Three parallel GPT‑6 Luna workers port geography/environment, residents/social
systems and economy/mobility. After geography verification, that worker handles
conflict and military rules. Root integration owns the scheduler, CLI, history,
Python boundary and cross-domain parity/benchmarks.
