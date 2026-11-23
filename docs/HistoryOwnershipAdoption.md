# History ownership on the accepted core

Card 503's owned-history change first completed its own 593-case, 79-target gate
and all five declared matched release pairs on the recovery candidate. Every
whole export, actual stage-job count, function counter and component call count
matches. All ten outputs freshly validate; both engines and all input hashes
remain unchanged. This establishes the behavior of that isolated source, not
completion of the recovery model's full original annual experiments.

| Workload | Trial order | Advance A / B | Peak RSS A / B, KiB |
|---|---|---:|---:|
| Original 1,401 residents, active recovery, day100–130 |AB|442.92 /411.42s|962068 /960820|
| Normal seed42, 90 initially, all365days |AB|83.72 /80.26s|415284 /415568|
| Same normal input and full365days |BA|87.66 /76.10s|415524 /415676|
| Same normal input and full365days |AB|77.20 /81.05s|415568 /415432|
| Original 1,401 residents, recovery/planning disabled, day100–130 |AB|501.88 /487.29s|445624 /445760|

Normal paired advance ratios have median0.95866, with two faster candidate
trials and one slower. The medians of the three separate elapsed samples are
83.72s and80.26s. These are descriptive concurrent-host observations, not a
quiet-run statistical or universal speed guarantee. There is no material
measured RSS improvement. Function timings are inclusive and overlap; setup
contains read/initial-validation/initialization, so those fields are not added
again to obtain elapsed totals.

Full matched outputs are:

- Original active:58,632,563bytes,
  `e127141b2c0c3b0f43101d9f6caaae37926c43d69bcb3752405c046d8ecbe651`.
- Normal active, all six outputs:18,015,534bytes,
  `73fd919f0358cb6c25cfbb327979d3399cc83c3b7af4dcec0b21dcd73dd613a7`.
- Original disabled:44,649,020bytes,
  `79a27b96e40d7ad2d9f8b92ebc87dc1f32cd000291eddd6384d1ac63f2fb19a5`.

Reference66eea80 uses engine77315010/core009540bb; candidatef984979 uses
enginec164f4ba/core94ce2317. Full digests, source identities, predeclared AB/BA
order, all phase/validation/caller/RSS data, complete worlds, independent streaming
hash/counter checks and unchanged input evidence are under
`build/history-owned-benchmark/`. Both matched and review controllers are
completed and inactive. No resident, day, action, history or older census was
sampled or omitted. Those month diagnostics never replace the separate original
mature265day and opening365day recovery acceptance runs.

## Isolated accepted-core port

The ownership patch applies cleanly to the accepted planning/clock core on
main d859a8f without importing recovery execution or its model flags. The port
changes only `history.rs`, `chronicle.rs` and the two independent public-boundary
history tests, plus documentation. The source changes are the same ownership
transformations: consume the owned payload, borrow current immutable decision
context for one call, copy parent-derived evidence when it aliases the payload,
canonicalize equivalently in place and move the final value into the row. Causal
expansion borrows ring rows until their single canonical owned archive copy and
moves the canonical evidence map into its envelope.

No decision-ID cache survives the call. Existing current/departure/parent
attribution precedence, immutable earlier receipts, numeric canonical semantics,
unknown extensions, causes, archive codecs/order and strict validation stay.
The tests cover all attribution routes, Unicode/extensions, integral/fractional
floats, negative zero, large integers and same-ID context enrichment, along with
whole native-owner serialization and unchanged observed society.

This port has its own source and acceptance. Its targeted history/native/camp/
planning checks, complete 525-case/74-target gate, pinned normal release and
preserved-mode/actual original-input controls must pass before replacing the
currently placed accepted engine. Gates or trial counts from
other sources cannot substitute for this port's gate. The original recovery
annuals and camp-observation comparisons continue on their immutable engines.
No Python UI or Godot source is changed by this port.

The isolated-port targeted run passes35cases across5targets, zero failed or
ignored,69.24s including a fresh build: owned payloads, history port, native CLI,
retained planning traces and camp daily transactions. Full gate and release
controls remain required. Logs are under `build/ownership-core-tests/`.
