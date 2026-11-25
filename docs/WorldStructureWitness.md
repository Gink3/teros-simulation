# Complete-world structural witness

`tools/world_structure.rs` checks complete decoded JSON meaning while streaming
large arrays. It is a read-only diagnostic, outside the simulation kernel and
Cargo targets. It neither advances a world nor validates simulation semantics.
Use it to detect dropped historical rows, unknown fields, changed values or
numeric types during native storage/export comparisons.

Each value contributes to a typed SHA-256 tree: objects sort decoded keys,
arrays preserve order, and scalar domains distinguish null, bool, string,
unsigned integer, negative integer and finite float bits. Duplicate object keys
use the same last-key-wins semantics as `serde_json::Value`. Whitespace and
string escape spelling do not affect meaning. The root covers every recursive
value; the additional shallow field digests are navigation aids, not sampling.
Field paths are string arrays so periods and slashes cannot alias path segments.
Hashes are cryptographic witnesses rather than a mathematical collision proof.

## Comparison boundaries

Compare reports only at the **same** `comparison_boundary`:

| Modes | Boundary | Meaning |
| --- | --- | --- |
| `stream`, `plain`, `native-value` | `exact_decoded_runtime_value` | Preserve decoded runtime numeric representations, including integral floats and negative zero. |
| `canonical-stream`, `canonical-plain`, `native` | `existing_file_load_canonical_v1` | Apply the existing file-loader rule: finite integral floats with absolute value at most 9007199254740991 become integers, including negative zero. |

`plain` parses a complete `Value` and exports it; `native-value` then transfers
that Value into `NativeDocument::from_value`. `native` uses the native streaming
file reader. `canonical-plain` invokes the existing core canonicalizer;
`canonical-stream` independently applies its numeric rule in the witness visitor.
This distinction reflects existing core behavior, not a new storage rule.
Never compare raw-stream and native-file hashes as an exact numeric-type claim.
The normalization token counter belongs to the streaming witness, including
shadowed duplicate tokens, and is not an internal loader counter.

Streams hold key/digest maps for each open object plus decoded strings and
parser state. Memory therefore depends on the largest open objects/strings;
it is not constant independently of world structure. Native serialization stays
on the owner thread and feeds the digest thread through a socket and 256 KiB
user-space buffer. No temporary full-world export file is written. Plain modes
still allocate the entire Value and may exhaust a resource guard.

## Build and use

Link this standalone tool against a verified release library and its **matching
Cargo dependency artifacts**. Do not choose an arbitrary rlib by timestamp or
filename glob. The recorded compiler commands and selected library hashes for
the accepted run are in
`build/world-structure-boundary-20261125/{protocol.json,result.json}`. They use
Rust 1.75, edition 2021, `-C opt-level=3 -C debuginfo=0 -C lto=thin
-C codegen-units=1`, and explicit `--extern` paths for `teros_simulation`,
`serde`, `serde_json` and `sha2`. Compile the same source with `--test` for its
five focused tests. These artifacts are local ignored evidence, not portable
repository dependencies; rebuild and record provenance when using another core.

For the retained verified binary, from the repository root:

```bash
prlimit --as=536870912 --core=0 -- \
  build/world-structure-boundary-20261125/world-structure \
  canonical-stream /absolute/path/to/world.json > build/world-structure-stream.json
prlimit --as=8589934592 --core=0 -- \
  build/world-structure-boundary-20261125/world-structure \
  native /absolute/path/to/world.json > build/world-structure-native.json
```

Require successful process exits, identical complete input hashes/sizes, equal
`structure` and `fields`, matching declared boundaries and recorded source/build
provenance. Input file byte hashes and export byte hashes are separate report
fields. Failed, partial or resource-limited commands establish no comparison.
Run the simulation CLI's `validate` separately for semantic validity.

## Observed acceptance, 2026-11-25

Core release SHA-256:
`909f064d77e18d5c9e545b2259fe117083b548872bf737483ca4a27c7f9d8487`.
Tool source SHA-256:
`8a95170bded506fd883083ccf319ab1330f8a904b2767c84bd8f3db63ab12a8a`.
The protocol binds the accepted 258-file core manifest, release library/dependency
fingerprints, previous integrated gate and original world provenance.

Five focused tests pass (0 failures, ignored or filtered; 0.009 seconds controller
time). They cover rich/unknown values, numeric extremes, tiny input buffers,
mutation detection, order/escaping, duplicate keys, path ambiguity, malformed and
truncated input, and the two numeric boundaries against actual core APIs.
Invalid CLI arity and mode both fail explicitly.

Existing complete fixtures:

| Fixture | Input bytes | Value nodes | Successful comparisons |
| --- | ---: | ---: | --- |
| Day 210 | 762780952 | 40499579 | All six modes; exact group and file-canonical group each match. |
| Day 365 | 1528239735 | 80141204 | Canonical stream and native file match; raw stream also completes as a distinct baseline. |

Day-210 native-file and canonical-plain export byte hashes also match, as do
native-value and plain export byte hashes. At day 365, `plain`, `canonical-plain`
and `native-value` each actually terminate with allocation failure / signal 6
(wrapper exit 134) under the unchanged 8 GiB address-space guard. No allocation
phase is inferred. The original controller skipped the latter two modes after
plain failed; separate followups executed them and preserve those distinct
observations. No guard was relaxed and no failed comparison is counted as equal.
GNU time reports `Exit status: 0` alongside its signal-6 marker for these aborts;
use the controller's captured exit and signal/allocation logs together.

Native read/export/digest peak RSS: 999120 KiB at day 210, 1263372 KiB at day
365. Raw streaming peaks: 9556 / 12968 KiB respectively. These include observer
work and are not simulation throughput benchmarks. A separate current native
CLI full day-365 `validate` succeeds in 133.309 seconds, peak 1372672 KiB.

The fixtures belong to an earlier completed native-owner year. Original ordinary
execution checkpoint bytes match through day 210; **there is no full ordinary
day-365 simulation reference**. This work does not rerun that year or establish
ordinary annual execution parity, a universal memory bound, or overall speedup.
No kernel source changed, so its earlier 777-test gate is provenance rather than
a newly run gate for this utility. The broader card #450 acceptance audit remains
open.

Evidence is retained under `build/world-structure-boundary-20261125/`, including
compiler commands, source copy, reports, timings, stderr, distinct followups and
`independent-review.json`. The initial incorrect cross-boundary comparison and
its diagnosis remain under `build/world-structure-20261125/`; they are superseded,
not erased. Neither epoch changes input worlds or simulation rules.
