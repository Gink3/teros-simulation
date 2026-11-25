# Border-party lifecycle acceptance

Teros card #445 repairs a real long-run invariant failure. Its original fresh
10,000-resident year exited 1 after 4591.537 seconds, having logged day180 without
publishing a day180/final checkpoint. The preserved error is `Border party lost
its live graph row`. Neither that failed run nor later interrupted continuations
is reclassified as a successful year.

## Cause and repair

Rust reproduction from the last valid original day150 checkpoint finds the first
missing row on day161. Rust atomic tracing locates job5081, stage11
`scout_dispatch`, after a validated day160 prefix. The before/after group counts
are 494 and 455, with 89 accepted scout departures and 128 retirements. The missing
row belongs to `border-party/1`, Sela Larkdale (`person/founder/1670/1`), who returned
on day138 with zero cargo. An empty terminal graph row still belongs to its
retained expedition record; generic capacity cleanup must not remove it alone.

The retained retirement-prefix analysis places that row at rank13 of the old
eligible ordering. The nineteenth accepted departure (Iona Hazelborne 2) is the
inferred cleanup trigger. This is explicitly an ordering/count inference: old
receipts contain no direct retirement list. Invalid snapshots remain diagnostic
wrappers, never accepted world publications. This audit reads bounded derived
reports and streams complete file hashes; it does not rerun the historical Python
retirement-analysis script or parse worlds in Python.

Fix `b365da6` excludes border-owned rows from generic cleanup. The expedition
subsystem retires its record and graph row together only after its own terminal,
empty-cargo rules allow it. Ordinary candidate ordering, current/latest-census
eligibility and 64-slot headroom remain. Validators still reject missing active
or terminal owned rows, orphan records and altered cargo. There is no synthetic
row restoration, resident deletion or global validation relaxation.

Four focused ownership tests cover source-equivalent generic ordering/headroom,
a real validated closed expedition fixture under foreign capacity pressure,
missing active/closed rows, orphan records and corrupt cargo. They pass in the
accepted parent 777-test/92-target gate. The original fix gate passed 317 tests
across54 targets in307.943 seconds, zero failures/ignored; release276.094 seconds.
The separately running request-component gate is not counted as completed here.

## Pinned execution and full year

The actual matched day160 input reproduces failure on the old release in87.009
seconds, while the fixed release completes day161 in90.676 seconds. All other
core fields and retained group rows match the old invalid daily observation,
**excluding** history, audited group membership and refreshed export date. This
is a qualified bug-fix comparison, not whole-world parity. The changed membership
retains `border-party/1` and retires one ordinary empty scout instead. Unaffected
1,000-resident and authored32-person complete outputs match pinned controls.

The fixed day161→180 continuation completes in1124.249 seconds under the original
8 GiB guard. A separate Rust CLI reload (the ordinary Value reader on that pre-owner release)
validates its complete day180 export and
reports10,000 retained identities,9,999 living residents and the closed zero-cargo
border row still present. This continuation is not a fresh year.

A later pinned native-owner engine (`de3859c`, executable SHA256
`a80ab5a89325b0e5f79dc31b2c33b88822869f52c4629e451d266ca8dfc95449`)
completes the original full fresh10,000-resident day0→365 assignment: same original
input, all enabled models, original8 GiB guard,37 checkpoints, exit0 in18483.03
seconds. A separate same-pinned-native process validates the final full export.
The [storage acceptance audit](NativeStorageAcceptance.md) rehashed all37
checkpoints and documents exact provenance and the absent ordinary full365 control.
The corrected year is not assembled from interrupted pieces, and is not a new
execution on the unfinished request component.

## Evidence

Retained local artifacts:

- `build/residents-10000-year/`: original failure and prefixes.
- `build/border-party-year/{trace-f7cd75e6/,release/,checks.json,tests.log}`:
  Rust atomic trace, qualified inference, matched release/control worlds and gate.
- `build/border-party-year/corrected-long/continuation161-180/`:
  continuation, ordinary reload log and independent census.
- `build/cold-owner/fresh10000-year/`: completed pinned fresh year and corrected
  native-reload provenance.
- `build/border-acceptance-audit-20261125/`: this review, bindings, retained initial
  review and strengthened final checks against actual control bytes.

These satisfy #445's original repair/verification scope. Broader resident scaling
and request/response behavior remain separate tasks. No new simulation, validator
change, Python UI or Godot change accompanies this audit.

The strengthened evidence review passes in11.126 seconds with30 bound files;
`build/border-acceptance-audit-20261125/result.json` SHA256:
`23133d542cc9a8bf592be5b01a4d16b1eeba43e8b761388b0b12312bd7534880`.
No integrated gate or simulation was rerun for this documentation audit.
