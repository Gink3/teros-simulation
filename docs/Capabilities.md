# Standalone client handshake

Rust card **428** adds a cheap build/capability query for workbenches, agents and
experiment runners:

```sh
cargo build --release
target/release/teros-simulation capabilities
```

The command takes no options and writes exactly one JSON object plus a newline to
stdout. Success has exit status zero and no status prefix. It neither loads a world
nor writes files, invokes Git, inspects the current checkout or runs simulation.
It also works when the executable is copied outside the repository. An unknown
option fails with the ordinary CLI error on stderr and nonzero exit status.

## Versioned response

Clients should require `kind: teros_simulation_capabilities` and a supported
`format_version` (currently 1). Ignore unknown additive object fields. The response
contains package version, supported command names, optional feature IDs, export
envelope kind/version and explicit execution/compatibility boundaries. Feature IDs
are protocol identifiers, not a declaration that the feature is enabled in a
particular world. For example `latent_magic_v1` means potential and inheritance;
awakening and spell casting are explicitly false.

The export envelope version does not certify every domain's historical policy,
every old save, or Godot's acceptance of enlarged Rust worlds. Validate each actual
world with `validate --input=FILE`; optional models may require adapted consumers.
The capability list is a small handshake, not a complete option/schema registry.

## Build identity and freshness

`build` contains:

| Field | Meaning |
|---|---|
| `source_fingerprint_version` | Algorithm/input-set version, currently 1 |
| `source_sha256` | Hash of the build's declared execution inputs |
| `source_file_count` | Number of files included in that hash |
| `profile` | Cargo build profile category supplied to the build script |
| `target` | Compilation target triple |
| `rustc` | Compiler version string |

The source hash covers `Cargo.toml`, `Cargo.lock`, `build.rs`, `build_support.rs`,
all `.rs` files recursively under `src/`, and all `.json` files recursively under
`data/`. It includes relative paths and exact bytes, sorted by path. Each entry is
framed by a little-endian unsigned 64-bit path-byte length, UTF-8 path bytes, an
unsigned 64-bit content-byte length and content bytes. SHA-256 starts with the
domain tag `teros-simulation/source/v1` followed by a zero byte. Source symlinks
are rejected so external inputs cannot silently escape the declared source tree.

Cargo watches both input directories and the four root files. A change, addition,
removal or rename triggers fingerprint generation at the next build. Paths are
relative to the package root; no username, checkout path, credential, Git directory,
timestamp, test fixture, documentation or generated output is embedded. Identical
source inputs in different checkout locations produce the same source identity.
New embedded formats or execution-input directories must extend the algorithm/input
set deliberately and bump its version when needed.

This is a **source identity**, not the executable's SHA-256 or a reproducible-build
claim. Compiler/target/profile are separate fields; linker, environment, custom
flags and host libraries can affect the binary. Record an independent executable
hash when exact artifact identity matters. No Git commit or clean-tree claim is
inferred from a hash: uncommitted source bytes are included too.

For experiments, save this small response alongside the seed/configuration, world
hash, validation results and run timings. A client can compare its expected source
identity and required feature IDs before launching expensive work. Package version
alone is insufficient because development builds can share the same version.
A binary cannot know whether a separate checkout has changed since compilation;
clients need an expected fingerprint or must build before selecting the artifact.

## Integration boundary

The Python launcher still selects the existing executable path. This Rust-only
change provides the query; it does not add a Python freshness check, build the
release executable automatically, or reject existing workbench sessions. Future
client integration should invoke `capabilities` once per selected artifact, check
the contract/required features, and retain the result in experiment provenance.
Existing world persistence, deterministic choices, random streams and historical
receipts are unchanged.

`tests/capabilities.rs` covers actual build/source agreement, copied-binary use,
stable read-only output, rejection without file effects, input sensitivity,
location/directory-order independence and exclusion of documentation/artifacts.

`protocols.validation_profiling: 1` advertises the optional `advance`
`--profile-validation` flag and per-phase validation diagnostics. See
[cycle profiling](SimulationRuns.md#detailed-validation-profiling). It is an
independent diagnostic protocol and does not enable a world model or alter
saved-state format versions.

The experimental `cofounding_v4` feature identifies the explicit generation option
`--founding-communities=cofounding_v4`: named local invitations, independent adult
ballots, shared camps, conserved work and deferred founding. It requires catchment
food support and resident-scaled action retention. It neither changes existing
worlds/defaults nor claims that every camp can provision a sustainable town.
Standalone draft books without the policy remain non-executable; older signed terms
do not gain new permissions. See [cooperative founding](CooperativeFounding.md) for
current natural-run limits and the remaining survival work.

`frontier_farming_v1` identifies `--frontier-farming=household_v1`: personal seed,
hoe and labor at physical camps, the established crop calendar, owned harvest
receipts and same-location incorporation into a real town. It is separately
opt-in and does not grant shared-pantry rights or create additional starting tools.
See [household-owned camp farming](FrontierFarming.md).
