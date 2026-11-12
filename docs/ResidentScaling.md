# Resident scaling and borrowed work eligibility

Card435 advances the benchmark acceptance of parent375. The Rust engine must keep
actual named residents, independent choices, finite stocks, shared workdays and
exact JSON continuation while reducing avoidable execution costs. This increment
changes neither the model nor its saved representation.

## Measured cause and change

In the 1,000-resident default-model opening, the first30 days spent36.973 seconds
in crop work out of49.642 seconds end to end. Each feasible farm proposal built
`json!({"society": state})` solely to ask whether its owner could work. Serde
materialized a deep copy of the full society, then dropped it. This was repeated
when the proposal was revalidated for commit. Bandit planning contained the same
wrapper for its living-member lookup.

Farm proposals now query one existing person by key against borrowed state.
The shared workday predicate retains the original age, same-day labor claims and
militia restrictions. The direct check also retains actual location, life state
and authoritative household-roster membership. It stores no cache and therefore
sees moves, deaths, service changes and new claims immediately. Bandit planning
borrows the existing member-selection function directly. Random draws, proposal
order, plots, receipts, resource transfers and domain job cursors are unchanged.

## Measured runs

Both binaries were pinned before measurement. Inputs are identical per comparison:
seed42, forest region,128×64 sectors spanning4096 km, four-person families, current
CLI defaults including cooperative founding, neighborhood friction and catchment
food support. No resident sampling, disabled systems or forced successful choices
were used. Generation and compiler costs are outside the measured child processes.

| Opening residents | Days | Before total | After total | Before crop work | After crop work | Complete output |
|---:|---:|---:|---:|---:|---:|---|
|100|30|2.852s|3.159s|0.384s|0.066s|Identical bytes|
|1,000|30|49.642s|15.843s|36.973s|1.197s|Identical bytes|

The 1,000-person case retains all1,000 living residents at day30. All stage job
counts match in both cases, including1,329 and12,355 crop-work jobs respectively.
The1,000-person output is34,677,974 bytes. Process peak RSS was431,408 KiB before
and431,232 KiB after: this experiment does not establish a peak-memory reduction.
The100-person case has no end-to-end improvement; its small crop savings are
outweighed by other costs and load variation.

These are single local observations, not medians or general throughput promises.
The old10,000-resident baseline ran concurrently during the changed-engine trials;
compiler and machine load also varied. End-to-end totals include process startup,
read/parse, validation, advancement, serialization, publication and shutdown.
Stage costs nest inside those totals and must not be added again. Kernel sampling
is restricted on this host; attribution uses actual stage timings, source inspection
and the matched state-preserving intervention.

Pinned build/source identities (Rust1.75, release, x86_64 Linux):

- Before: `75a69dce25828c9d9b7d6100cf5fa257fb2618245ccd902f466b4623d12653dd`.
- After: `c82908c2abe1b1881488b78d1d32c6117568d5d81f24142f79421bba6dcbaada`.

Ignored artifacts are under `build/scaling-current/`: pinned executables,
capabilities, opening worlds, process logs, per-stage/cycle profiles, peak-RSS
records, `baseline-results.json` and `borrowed-results.json`. A report row's
`source_sha256` identifies its **input world**; executable source identity is in
the capability/profile build metadata. The complete saved-output checksums match,
including the compressed history, rather than comparing only current population.

## Verification and remaining acceptance

`cargo test --all-targets` passed233 cases across40 targets in162.94 seconds.
The optimized build passed in339.61 seconds. The focused eligibility test compares
single-person and ordinary roster APIs through moves, missing/empty rosters,
children, death, unknown people, changing claims, future labor days and militia
service. Existing source-backed annual farming/economy, bandit, household and
partial-day fixtures also pass. An additional100-person debug execution produces
the same full30-day output as the pinned pre-change release.

The changed-engine10,000-person30-day run reached day30 but **failed final
validation** after902.718 seconds: the regional graph and sustainable-food policy
still impose prototype-wide256-record limits. No successful saved output or full
profile was published. Peak native RSS was1,421,700 KiB. This is a failed scale
check, not a completed throughput result. Card436 tracks an explicit atlas-scaled
capacity repair; reducing the population or disabling systems is not acceptance.

The original pinned baseline remains live. Preserve its handle and artifacts; do
not restart it because a polling window expires. Card435 stays In Progress pending
capacity repair and successful matched scale evidence. Parent375 additionally
retains longer100/1,000/10,000-resident horizons, detailed candidate/backlog
instrumentation, political scenario coverage and broader scale validation.

Selected [internal component timings](SimulationRuns.md#internal-execution-components)
now distinguish frontier choices/options, execution, meals and history costs to
support further evidence-led optimization. This instrumentation does not fix the
capacity failure or prove that planetary/century-scale histories are ready.
