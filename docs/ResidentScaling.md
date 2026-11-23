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

The original pinned baseline also reached day30 and failed the same final
validation after4,526.558 seconds, with peak RSS1,802,684 KiB. Its failure log and
result manifest are preserved; neither failed run supplies a saved-world match.
Card435 stays In Progress for successful matched scale evidence. Parent375 additionally
retains longer100/1,000/10,000-resident horizons, detailed candidate/backlog
instrumentation, political scenario coverage and broader scale validation.

Selected [internal component timings](SimulationRuns.md#internal-execution-components)
now distinguish frontier choices/options, execution, meals and history costs to
support further evidence-led optimization. This instrumentation does not fix the
capacity failure or prove that planetary/century-scale histories are ready.

## Atlas-capacity continuation evidence

Commit `a3e56c6` adds [explicit atlas-scaled capacity](AtlasCapacity.md) without
changing resident choices or resources. Its integrated gate passed 241 cases
across 43 targets in 454.22 seconds; the release build took 389.44 seconds.
The pinned release source fingerprint is
`7692b866bbf647fee24f340607d1559848a25149a88b055993870aa009772fae`.
The original 10,000-resident 30-day input successfully completes with
`--enable-atlas-capacity`, and the saved output independently passes native
`validate`. All10,000 residents remain alive. There are693 settlements
(692 occupied) and693 real food ledgers. Only2,772 residents are located in
settlements; the living total also includes residents still camping or traveling.
The result is161,572,755 bytes, SHA256
`7f211566b32d2f71cbef42e05ab4efeab6bd766e760f57f40857ed24f5cbda98`.
The original input checksum is unchanged. End-to-end child time was962.109s,
with peak RSS1,425,908 KiB. Setup took1.795s, simulation952.519s, final
validation4.488s, publication1.385s and teardown1.769s. The run retains
cooperative founding, neighborhood friction, catchment food support and actual
named choices; no residents were sampled or systems disabled.

Largest stages were subsistence274.786s, frontier159.285s,
reproduction115.873s, shelter79.544s, day finish79.143s and
institutions72.858s. Selected component counts include62,443 frontier choices
and executions,124,886 option evaluations and169,650 history recordings.
These are overlapping component/stage measurements. This successful capacity
run is not a byte-matched comparison against the old executors, whose validation
failures prevented publishing a complete output. The single local timing also
includes concurrent compilation, tests and the original baseline.
Artifacts: `build/scaling-current/capacity-results.json`,
`capacity-10000-summary.json`, `capacity-10000-validate.log`, the saved world,
profile and process log. A30-day success is not long-horizon scale acceptance.
Reloading that saved world and advancing one further day also succeeds, publishing
a validated day31 output in56.24s with peak RSS1,457,592 KiB. See
`capacity-10000-day31*` artifacts; this continuation is not a before/after match.

The same existing 100-resident opening completed 365 days with explicit capacity
activation, all ordinary saved models retained, and stage/component profiling
enabled. The saved result reloads and independently passes native `validate`.
It contains 101 living residents, 17 settlements and 33,396,478 output bytes.
End-to-end child time was 46.18 seconds, with peak RSS 421,672 KiB. Native phase
times were 1.326s setup (including 0.154s read/parse and 1.172s initial validation),
42.378s simulation, 1.694s final validation, 0.313s serialization/publication and
0.411s teardown. These are one-run observations under concurrent baseline and
10,000-resident execution, not a matched speed comparison or evidence of
century-scale stability.

The largest measured annual stages were institutions (6.287s), associations
(5.234s), subsistence (4.781s), day finish (4.734s) and reform review (3.358s).
Selected inclusive component totals include 19,335 `history.record` calls at
8.952s, with 7.221s nested in `history.archive`. These overlapping timings must
not be summed. The archive measurement identifies a further optimization
candidate; it does not justify dropping causal history or resident decisions.
Artifacts are `build/scaling-current/capacity-100-day365.json`,
`capacity-100-year-profile.json`, `capacity-100-year-rss.txt` and the corresponding
run log. Cards 435/375 remain open for larger and longer matched evidence.

## Borrowed causal-history lookup keys

The annual profile identified causal-history archiving as a measurable cost.
Each major receipt rebuilt ordered lookup maps over the diagnostic event ring,
copying action and decision ID strings. Retention now builds lookup-only hash
maps with borrowed string keys in one pass. It prepares retained rows before
mutating the archive, so no diagnostic-ring copy or persistent cache is needed.
The hash maps are never iterated to select or order output. Causal worklists,
last-recorded decision selection, ordered proof/row maps, missing-reference
evidence, block sealing and seeded simulation counters retain their behavior.

Matched fresh-child annual trials use the same existing100-resident opening,
365days, explicit atlas activation and stage/component profiling. Complete saved
worlds are byte-identical, including compressed history; all stage job counts
match. Both outputs have SHA256
`5ece0d890a398d1c650b8c8ea984bca50aa6aecb7cf66035628e35bf2f029354`.

| Measurement | Before | After |
|---|---:|---:|
| End-to-end child time |29.420s|27.771s|
| Native simulation phase |26.971s|25.277s|
| History archive,19,335 calls |4.626s|3.814s|
| History record, including archive |5.704s|4.855s|
| Peak RSS |421,012 KiB|421,492 KiB|

This is one sequential pair under changing load, not a statistical speed or
memory claim. It must not be compared directly with the earlier46.18s annual
observation: the long-running original baseline finished between experiments.
The full integration gate passes242 cases across43 targets in463.58s; the
release build passes in452.82s. The added history case checks ordered sibling
retention, named proofs, unresolved ancestors, independent hash seeds and JSON
reload. Source-backed month/year and partial-day cases remain in the full gate.
Pinned after-source fingerprint:
`718dd3cf6bdd8632886566cf9dbcb0898124cde1971f509051adbb935dfcf865`.
Ignored artifacts are `build/scaling-current/archive-pair.json`, pinned
executables/capabilities, annual saved worlds, profiles and run logs.
No10,000-resident archive-optimization comparison is established by this pair.

## Reuse the roster already read for a work decision

Work decisions read an ordered living-resident roster, then previously called
the ordinary worker-list API, which read the same roster again. They now filter
the first roster through the existing keyed worker-eligibility predicate. The
same immutable state supplies both reads; this introduces no persistent cache.
Current age, location, authoritative household membership, shared labor-day
claims, future labor-day refusal and militia restrictions still apply. Adult
speaker selection and special frontier food-work rules are unchanged.

The full gate passes242 cases across43 targets in348.95s; the release build
passes in325.10s. Existing worker-lookup tests cover roster changes, missing or
empty rosters, children, death, labor claims, future workdays and militia.
The CLI profiling case additionally verifies the new food/member/meal timing
rows and exact full-output equality with diagnostics disabled or enabled.

Release acceptance uses the same actual10,000-resident day30 checkpoint and
advances to day31. A diagnostic after-run, followed by a throughput pair with
stage/function timings disabled, all publish exactly the pinned baseline bytes.
The163,130,458-byte results have SHA256
`92d18a78f41057b46569360028018e79939c2451a7f443aaa9eedee5a9e2bcb7`.
Input SHA256 remains
`7f211566b32d2f71cbef42e05ab4efeab6bd766e760f57f40857ed24f5cbda98`.
Final native validation runs before publication in each child process.

| Stage/function timings disabled | Before | After |
|---|---:|---:|
| End-to-end child time |55.124s|53.046s|
| Setup, including read and validation |5.301s|5.376s|
| Simulation |43.592s|41.567s|
| Final validation |4.370s|4.224s|
| Serialization/publication |0.958s|0.983s|
| Teardown |0.770s|0.779s|
| Peak RSS |1,457,692 KiB|1,457,836 KiB|

These are single sequential observations, not statistical speed or memory
claims. Both retain pipeline profiling; compiler costs are excluded. The earlier
diagnostic baseline ran during compilation and took66.99s, so it is unsuitable
as the throughput comparator. That earlier output also exactly matches the
capacity build's day31 output, extending archive-output equivalence to this case.

The after diagnostic run took52.388s and records15,907 membership calls at
16.190s,2,407 food-support evidence calls at7.746s,693 settlement-food jobs at
9.779s,2,500 political meal calls at4.629s and2,499 reproductive meal calls at
2.318s. Membership/evidence rows aggregate all callers; meal/component/stage
totals overlap. These identify remaining repeated scans, not a call-tree sum.
Source identity before is
`718dd3cf6bdd8632886566cf9dbcb0898124cde1971f509051adbb935dfcf865`;
after is `1617482cf9f9f77fa98251d34f7a2d53016c417336d828c927094ef0a5976f21`.
Artifacts: `build/scaling-current/roster-results.json`, pinned binaries,
capabilities, profiles, RSS records and full before/after worlds. This one-day
continuation does not replace the remaining longer-horizon scale matrix.

## Share a meal's roster between observers

Reproductive food observations already read the current ordered living roster.
Political food observations now reuse that roster immediately, with their own
existing political-model and per-person checks. The reproductive observer only
changes food observations, so membership remains valid for this operation.
The public reproduction meal API is preserved. If reproduction is disabled,
political observations still obtain their own roster. No roster persists across
meals, moves, deaths, household edits, scheduler jobs or saved-world boundaries.
Food shares,12-digit rounding, named causes, day resets and saturation retain
their existing behavior.

Two added behavioral cases cover all four model-gate combinations, fractional
successive meals, children, authoritative household exclusion, empty rosters,
new-day saturation, later moves/deaths/admissions and direct reproductive-only
observation. Full `cargo test --all-targets` passes244 cases across44 targets
in335.48s; release build passes in321.47s. Source-backed annual, political,
reproductive and serialized continuation cases remain in the integrated gate.

The same actual10,000-resident day30 checkpoint advances to day31 in the
diagnostic after-run and a fresh throughput pair. All three saved worlds match
the existing163,130,458-byte baseline exactly, including validated compressed
history; inputs remain unchanged. Output SHA256 is
`92d18a78f41057b46569360028018e79939c2451a7f443aaa9eedee5a9e2bcb7`.
All stage job counts match. Membership calls decrease from15,907 to13,408,
exactly2,499 removed lookups, while political and reproductive meal counts
remain2,500/2,499 and settlement-food jobs remain693.

| Stage/function timings disabled | Before | After |
|---|---:|---:|
| End-to-end child time |52.468s|50.395s|
| Setup, including read and validation |5.316s|5.215s|
| Simulation |41.001s|39.036s|
| Final validation |4.180s|4.267s|
| Serialization/publication |0.995s|0.930s|
| Teardown |0.835s|0.805s|
| Peak RSS |1,457,104 KiB|1,458,072 KiB|

These are single sequential local measurements, not a statistical throughput
or memory claim. Both throughput trials retain pipeline profiling only; build
costs are excluded. Diagnostic membership time is14.037s and political meal
time2.404s, compared with the earlier16.190s/4.629s observation under different
load. Inclusive timings overlap; no sum or precise causal speedup follows from
that cross-run timing comparison. The removed-call count is direct evidence of
eliminated work. Before source identity is
`1617482cf9f9f77fa98251d34f7a2d53016c417336d828c927094ef0a5976f21`;
after is `7f3f94ef3eb77e95e235b110f8f85d3d2634df5d0742b75085b504c0f1f62086`.
Ignored artifacts: `build/scaling-current/meal-results.json`, capabilities,
pinned executables, full worlds, profiles and RSS/run logs. Longer1000/10000
resident horizons and further membership/evidence scans remain open.

## Validated 1,000-resident annual baseline

The pinned meal-roster build (source
`7f3f94ef3eb77e95e235b110f8f85d3d2634df5d0742b75085b504c0f1f62086`)
completes365 days from the same existing1,000-resident opening, with saved
cooperative founding, neighborhood friction and catchment food support retained.
Capacity activation is explicit. This is a real named-resident run with no
sampling or disabled simulation domains. Validated checkpoints are published at
days100,200,300 and365; final output independently reloads and passes native
`validate` too.

All1,000 opening residents survive, and12 recorded offspring bring the living
total and person-record count to1,012. There are286 settlement sites,189
occupied. This one annual outcome does not establish long-term population
stability or political scenario acceptance. The unchanged input SHA256 is
`68f5f1ecfbf1b363b6511d8ad77176fa1f8dd5645e603be4c4f413889b2417f1`.
Output is207,502,695 bytes, SHA256
`14bbdff71919a271b67ee1817fd45a75d5130c909051dc5b68e77ba4c37ef338`.

End-to-end child time was785.688s and peak RSS1,714,796 KiB. Native phases:
setup0.958s (read/parse0.142s, initial validation0.816s), simulation704.789s,
checkpoint validation45.217s, checkpoint writes3.449s, final validation28.116s,
final publication1.390s and teardown1.585s. Stage/function profiling was enabled;
concurrent development compilation/tests and load varied. Compiler costs are
excluded. This is acceptance evidence and a profiling baseline, not a matched
before/after throughput result.

The dominant stages differ from the opening-month scale run: connections134.362s,
subsistence102.745s, institutions91.463s, day finish80.470s and
associations51.116s. There are309,110 association jobs,67,917 subsistence jobs,
704,273 membership calls and215,990 history recordings. Selected inclusive
component time includes70.890s in membership,50.190s in history recording and
31.636s in food-support evidence. These overlap other stages and components.
Future optimization priorities must account for this changing workload.

Ignored artifacts: `build/scaling-current/residents-1000-year-result.json`,
`residents-1000-year-summary.json`, the native validation log, profile, RSS log,
saved world and checkpoint directory. Further annual/longer matched comparisons
and10,000-resident long horizons remain open under435/375.

## Reuse current conception rosters and support evidence

The reproduction stage already builds complete living-person location rosters.
Conception checks now use that roster for adult support and pregnancy
reservations instead of scanning all people. This is the full location roster,
including visitors, rather than an authoritative household membership list.
Life state, location, age, work preferences, pregnancies and site balances are
read afresh for each proposal. Earlier births and conceptions therefore affect
actual population, free beds and reserved births. New people created during this
stage are newborns, which supply neither adult labor nor pregnancy reservations.
The index lasts for this stage only and is reconstructed after reload.

One support observation now supplies both capacity and the eventual conception
receipt; the previous successful check computed that same immutable evidence
twice. The public evidence/capacity APIs retain their full-population behavior.
Only the private reproduction caller uses the complete stage roster. Two added
cases cover visitors, model versions, current work/location/life facts, newborn
population changes, updated reservations and refusal at the housing/food bounds.
The full gate passes246 cases across44 targets in341.88s; release build passes
in337.92s.

Actual10,000-resident day30-to31 diagnostic and throughput runs retain identical
saved-world bytes and all stage job counts. Inputs are unchanged. The output
remains163,130,458 bytes, SHA256
`92d18a78f41057b46569360028018e79939c2451a7f443aaa9eedee5a9e2bcb7`.

| Stage/function timings disabled | Before | After |
|---|---:|---:|
| End-to-end child time |49.773s|44.907s|
| Setup, including read and validation |5.297s|5.274s|
| Simulation |38.439s|33.337s|
| Final validation |4.216s|4.277s|
| Serialization/publication |0.900s|1.088s|
| Teardown |0.775s|0.785s|
| Peak RSS |1,457,692 KiB|1,458,196 KiB|

These are single sequential local observations, not statistical throughput or
memory claims. Both throughput trials retain pipeline profiling only. Diagnostic
observations record reproduction5.483s before and0.274s after, with one stage job
in both. Food-support evidence calls drop2,407 to2,346; the remaining calls now
include roster-backed observations as well as full scans. Inclusive timing rows
overlap and came from different runs/load. Before-source fingerprint is
`7f3f94ef3eb77e95e235b110f8f85d3d2634df5d0742b75085b504c0f1f62086`;
after is `7e327e65b9848219ff2cc1ea9fdecf97cd8f116d5df6066e93e732cdf03774ea`.
Artifacts are under `build/scaling-current/conception-*`.

The matched1,000-resident365-day run now completes with the same checkpoint
schedule. All four checkpoint worlds (days100,200,300,365) and the complete
207,502,695-byte final world match the validated baseline exactly, including all
12 offspring and their parentage, inheritance and recorded decisions. All stage
job counts match, input is unchanged, and final output SHA256 remains
`14bbdff71919a271b67ee1817fd45a75d5130c909051dc5b68e77ba4c37ef338`.
Checkpoint checksums are retained in
`build/scaling-current/conception-year-checkpoint-comparison.json`.

Observed annual child time is755.972s after versus785.688s before; simulation
678.355s versus704.789s and reproduction11.176s versus22.585s. The after run
uses setup0.930s (read0.144s, initial validation0.786s), checkpoint validation
44.368s/write3.499s, final validation25.541s, publication1.636s and teardown
1.473s. Peak RSS1,714,536 versus1,714,796 KiB is effectively unchanged. These
are single local runs with varying concurrent development load, not statistical
speed or memory claims. This establishes annual output/continuation equality
for this case; larger and longer horizons and the full political matrix remain
open. See `conception-1000-year-result.json` and its profile/run artifacts.

## Borrow the surveyed tile's report fields

Settlement surveys previously cloned every regional site, including unrelated
food-action windows, before searching for one target tile. They now borrow the
first matching settlement and copy only the fields that enter its report. Empty
terrain produces no observation as before. Named work claims, survey order and
cursor, legacy first-match behavior, occupied/unoccupied reports, report eviction
and durable receipts retain their behavior. Route algorithms and work refusal
rules are unchanged. New opt-in connection component rows distinguish project
work, route planning, survey-ring construction and observation lookup.

The focused survey case checks resource exclusion, legacy first-match selection,
unoccupied settlements, observer names/dates/distances and empty terrain. Full
`cargo test --all-targets` passes247 cases across44 targets in316.26s; release
build passes in318.15s. The profiling contract verifies the added stage row and
unchanged saved worlds with instrumentation disabled or enabled.

Release comparison advances the actual1,000-resident day100 checkpoint to130.
The diagnostic after-run and a fresh throughput pair all match the pinned
baseline's complete56,560,402-byte saved world. All stage job counts match;
inputs remain unchanged. Output SHA256:
`03cae943d10511cc90e7c31cd92be86324e450bb8300117a64c4fdd7187fbd1f`.
Input SHA256:
`80d7d8af66bb8439fbc1bb79830134803a182dedf1485958227af7d726abb746`.

| Stage/function timings disabled | Before | After |
|---|---:|---:|
| End-to-end child time |31.358s|28.812s|
| Setup, including read and validation |2.051s|1.978s|
| Simulation |24.875s|22.347s|
| Final validation |3.652s|3.718s|
| Serialization/publication |0.352s|0.343s|
| Teardown |0.350s|0.354s|
| Peak RSS |603,984 KiB|604,516 KiB|

These are single local sequential observations, not statistical speed or memory
claims. Both throughput trials retain pipeline profiling only. Diagnostic
connection-stage time is0.858s after versus3.363s in the earlier baseline run
under changing development load. The after run records5,034 project-work calls
at0.319s,87 route plans at0.008s,652 survey rings at0.034s and168 observation
lookups at0.007s. Inclusive component times overlap. This case supports removing
the graph copy; route planning is not its dominant cost. Different seasons and
later settlement development still need profiling.

Before-source identity is
`7e327e65b9848219ff2cc1ea9fdecf97cd8f116d5df6066e93e732cdf03774ea`;
after is `55e4b171b0d05da06559dca2444e2d6d03a037c23421ee902360825a16aa6df4`.
Ignored artifacts are `build/scaling-current/connections-results.json`, pinned
executables/capabilities, growth-period worlds, profiles and RSS/run logs.
The whole-year survey comparison also completes with identical final-world
bytes, all stage job counts and all four checkpoint hashes (100/200/300/365).
It retains1,012 living residents and the same12 offspring, parentage and causal
history. Final output SHA256 remains
`14bbdff71919a271b67ee1817fd45a75d5130c909051dc5b68e77ba4c37ef338`.
Checkpoint hashes are in `connections-year-checkpoint-comparison.json`.

Observed annual connection time falls132.515s to21.065s, with365 stage jobs
in both. After rows include59,623 project-work calls/9.351s,841 route plans/
0.335s,8,340 survey rings/0.594s and3,187 observation lookups/0.329s. Child
time is697.542s versus755.972s; simulation611.377s versus678.355s. After setup
is1.072s (read0.209s, initial validation0.863s), checkpoint validation48.066s/
writes3.595s, final validation29.811s, final publication1.678s and teardown
1.754s. Peak RSS1,713,780 versus1,714,536 KiB is effectively unchanged.
Compilation/tests and machine load varied; these remain single observations,
not statistical speed or memory promises. The preserved whole year establishes
this scenario's survey equality, not the remaining long-horizon scale matrix.
See `connections-1000-year-result.json`, its profiles/world/checkpoints and run
logs under the ignored artifact directory.

## Check one organizational worker directly

The shared organization offer builder used the complete worker-list API solely
to ask whether one named person was eligible. It now uses the existing keyed
worker predicate. Age/life/location checks, authoritative household rosters,
same-day and future labor claims, militia purpose permissions and fresh proposal
revalidation are preserved. The voter/citizen algorithms and actor ordering are
unchanged. The added civic-offer case covers roster exclusions, travel-group
movement, claims, death/age and the distinction between permitted civic/command
work and ordinary association work during militia service.

Full `cargo test --all-targets` passes248 cases across44 targets in350.28s;
release build passes in348.42s. The existing worker-list/keyed-lookup equivalence
case now also checks association, voting, authority and return purposes. The
profiling contract covers the new government stage row. Selected government and
organization rows aggregate all callers, including fresh checks and, when
checkpoints are enabled, validation within the advance loop.

The actual1,000-resident day200 checkpoint advances to230. Diagnostic and fresh
throughput results all match the pinned111,330,195-byte baseline world exactly,
with unchanged inputs and stage job counts. Output SHA256:
`2d6fdec1b9a713bc56e7527ab9c8fa562928b2e00cc710bf3ac62819293d9bdf`.
Input SHA256:
`7648988fcc4f5cd69cf9dfbfdc503df54e8a36732d4de68acf922cc215d7ffc0`.

| Stage/function timings disabled | Before | After |
|---|---:|---:|
| End-to-end child time |63.130s|61.870s|
| Setup, including read and validation |4.812s|4.615s|
| Simulation |50.118s|48.822s|
| Final validation |6.802s|6.998s|
| Serialization/publication |0.663s|0.694s|
| Teardown |0.618s|0.634s|
| Peak RSS |1,006,620 KiB|1,006,820 KiB|

These are single sequential local observations, not statistical speed or memory
claims. Both throughput runs retain pipeline profiling only. The diagnostic
comparison eliminates19,797 membership calls (75,170 to55,373). The after run
records19,797 organization-base calls/0.980s,9,642 government proposals/10.112s,
and1,839 citizen queries/13.819s across all callers. Citizen-query time exceeds
the11.540s institution stage because it also occurs in other phases. The earlier
institution-stage baseline17.814s ran under different concurrent development
load and is not the throughput comparator. Citizen enumeration remains a major
target; the measured total improvement here is modest.

Before-source identity is
`55e4b171b0d05da06559dca2444e2d6d03a037c23421ee902360825a16aa6df4`;
after is `cca603f6ecbdb4bfc7c78f57c7366f4dca641897e1cf28441eebb5d39aa7069c`.
Ignored artifacts: `build/scaling-current/civic-results.json`, capabilities,
pinned executables, full worlds and phase/component profiles and logs. This
month-long comparison does not establish the remaining larger/longer matrix.

The annual civic repeat also completes with identical final-world bytes, all
stage job counts and all four checkpoints (days100/200/300/365), including the
same1,012 living residents and12 offspring. Final output SHA256 remains
`14bbdff71919a271b67ee1817fd45a75d5130c909051dc5b68e77ba4c37ef338`.
See `civic-year-checkpoint-comparison.json` and `civic-1000-year-result.json`.
Observed annual total is687.210s versus697.542s, simulation602.060s versus
611.377s and institutions93.124s versus97.824s. After setup is0.945s (read
0.142s, initial validation0.802s), checkpoint validation47.335s/write5.147s,
final validation27.918s, publication1.939s and teardown1.642s. Peak RSS1,714,240
versus1,713,780 KiB is effectively unchanged. Concurrent development load
varied, so these remain single observations. The14,113 citizen queries taking
112.955s aggregate all callers, including checkpoint validation, and identify
a separate remaining cost. Larger90-day before/after10,000-resident runs are
queued after this completed annual check; their success is not established by
this annual match.

## Index addresses within a citizen query

Citizen enumeration previously searched every site/group address for each living
adult. It now builds borrowed first-by-ID maps once per immutable query and
uses a shared resolver for both indexed enumeration and the public linear home
API. Current settlement takes precedence, then an established household's
address, then the mobile group's source. No address, age, life-state or
membership cache survives the query. Every living adult is still evaluated;
citizenship remains independent of worker claims and militia availability.
First-match legacy IDs and unknown addresses retain their behavior. Queries
with no living adults avoid constructing the maps.

Two added cases check address precedence, claims/service independence, later
moves/household changes/sites, births/deaths/age boundaries and comparison with
the public home API through legacy duplicates and absent data. Full
`cargo test --all-targets` passes250 cases across45 targets in399.29s; release
build passes in386.96s.

Actual1,000-resident day200-to230 diagnostic and throughput worlds all match
the pinned111,330,195-byte baseline exactly, with unchanged inputs and stage
job counts. Output SHA256 remains
`2d6fdec1b9a713bc56e7527ab9c8fa562928b2e00cc710bf3ac62819293d9bdf`.
Input SHA256 remains
`7648988fcc4f5cd69cf9dfbfdc503df54e8a36732d4de68acf922cc215d7ffc0`.

| Stage/function timings disabled | Before | After |
|---|---:|---:|
| End-to-end child time |81.175s|64.696s|
| Setup, including read and validation |5.428s|6.830s|
| Simulation |66.665s|46.376s|
| Final validation |7.501s|9.775s|
| Serialization/publication |0.813s|0.957s|
| Teardown |0.634s|0.657s|
| Peak RSS |1,006,476 KiB|1,006,668 KiB|

The larger10,000-resident baseline ran concurrently and machine load varied.
These are single sequential observations, not statistical speed or memory
claims. Throughput trials retain pipeline profiling only. The fresh diagnostic
baseline records1,839 citizen calls/18.195s, versus1,839 calls/1.241s after
(the earlier13.819s observation was from a different run/load). New institution
time is4.230s across30 jobs. Inclusive counters aggregate all callers and overlap
other components. The retained call count and complete-world equality establish
that this optimization does not sample people or skip citizen queries.

Before-source identity:
`cca603f6ecbdb4bfc7c78f57c7366f4dca641897e1cf28441eebb5d39aa7069c`;
after: `f2dc7229bfabb897392f3a2e667932c084453b102456adcb3c3caf5482040871`.
Ignored artifacts are `build/scaling-current/citizens-results.json`, pinned
binaries/capabilities, full worlds and phase/component/RSS logs. Annual citizen
equality and the separate10,000-resident day40 comparison remain pending; these
month-long results do not establish the remaining larger/longer scale matrix.

### Ten-thousand-resident day-40 continuation verification

The indexed citizen build completed the unchanged 10,000-resident day-30 input
through day 40, including native initial/final validation. Its 135,168,706-byte
saved world exactly matches the pinned connections build's validated day-40
checkpoint: SHA256
`6d770fc415c6fba8d3e066eadf786ef5c677afd6773c0cececb8d77b9482dfa9`.
Both files were rehashed after completion; the input is unchanged. This verifies
the combined civic-worker and citizen-address changes against that earlier
baseline. The baseline is a checkpoint within a 60-day run with periodic
validation, whereas this trial runs ten days with final validation only. Their
wall times are not a matched throughput comparison and stage-job equality for
the ten-day interval has not been established separately.

This profiled trial took 353.394s end to end, with setup 7.509s (read/parse
2.719s, initial validation 4.790s), simulation 334.090s, final validation 8.776s,
publication 1.525s and teardown 1.305s. Peak native RSS was 1,437,636 KiB.
Other benchmark processes ran concurrently. The largest stage was subsistence
at 88.143s across 7,132 jobs. Inclusive function diagnostics report 130,343
resident membership queries taking 154.933s, 21,852 food-support observations
taking 54.740s and 9,177 available-at queries taking 34.540s. These nested
measurements identify further population-scan costs; they must not be summed
or treated as independent time savings.

Provenance: citizen source fingerprint remains
`f2dc7229bfabb897392f3a2e667932c084453b102456adcb3c3caf5482040871`;
comparison checkpoint was produced by source
`55e4b171b0d05da06559dca2444e2d6d03a037c23421ee902360825a16aa6df4`.
Artifacts are `build/scaling-current/citizens-10000-day40-result.json`, the
corresponding world/profile/log/RSS files and
`civic-10000-continuation/before/checkpoints/day-0000000040.json`.
The 365-day citizen repeat and the separate paired day-90 runs remain pending.

### Annual citizen-index parity

The citizen-index build also completed the unchanged 1,000-resident opening
through day 365. All four native-validated checkpoints (100, 200, 300 and 365),
the complete 207,502,695-byte world and all stage job counts match the preceding
civic build. The files were rehashed after completion. Final SHA256 remains
`14bbdff71919a271b67ee1817fd45a75d5130c909051dc5b68e77ba4c37ef338`;
the matching world retains 1,012 living residents, including 12 offspring.
See `citizens-year-checkpoint-comparison.json` and
`citizens-1000-year-result.json` under `build/scaling-current/`.

Observed total time was 774.055s versus the preceding 687.210s, with simulation
676.783s versus 602.060s. Concurrent benchmark and development load varied;
this annual pair establishes equality, not an overall speed improvement.
Citizen queries retained 14,113 calls, taking 13.463s versus 112.955s inclusive;
institution stage time was 48.127s versus 93.124s. Other work became slower,
including subsistence at 160.990s in this run. Setup was 1.094s (read 0.174s,
initial validation 0.919s), checkpoint validation 58.669s/write 5.129s, final
validation 28.543s, publication 2.147s and teardown 1.514s. Peak RSS was
1,714,680 KiB versus 1,714,240 KiB, effectively unchanged. Profiling rows include
nested callers and periodic checkpoint checks. Source provenance is the same
`f2dc7229bfabb897392f3a2e667932c084453b102456adcb3c3caf5482040871`
citizen build as the day-40 verification; no simulation source changed between
those experiments. The separate 10,000-resident day-90 comparisons remain open.

## Index candidate locations within an institution pass

The institution stage queried available residents separately for each settlement,
including physically present mobile groups. These repeated location scans were
part of the measured 10,000-resident bottleneck. The stage now indexes all named
resident addresses once, after existing bills are processed and before visiting
settlements. This index is private to that single stage call: institution actions
change claims, consent and public resources, but do not move, create or remove
residents. It is neither persisted nor reused by a subsequent job or day.

Each query still checks current life state, location, age, authoritative household
membership, labor day/claims and militia eligibility with the existing keyed
worker predicate. Group locations/status are read currently; candidates retain
outer registry identities, sorted/deduplicated results and original group rules.
Public organization queries and all non-institution membership APIs are unchanged.
Two focused differential cases cover roster authority, visitors, duplicate groups,
missing data, age boundaries, deaths, claims, held service and rebuilding after
moves/new residents. Full `cargo test --all-targets` passes 252 cases across
45 targets in 341.78s, and the release build passes in 340.74s.

Actual 1,000-resident day-200-to-230 diagnostic and throughput worlds all match
the preceding citizen-index baseline bytes, with unchanged input and identical
diagnostic stage jobs. Final world SHA256 remains
`2d6fdec1b9a713bc56e7527ab9c8fa562928b2e00cc710bf3ac62819293d9bdf`.
The diagnostic retains all 7,898 available-at queries: 5,078 now use the private
institution index, and 2,820 retain the public path. Thirty index builds take
0.020s; indexed queries take 0.359s. Membership enumerations fall from 55,373
to 48,487, avoiding 6,886 repeated enumerations. Institution time is 3.170s
versus the preceding 4.230s, while the whole diagnostic run is slightly slower
(61.442s versus 59.978s) under varying load. Inclusive rows overlap; this is not
an overall diagnostic speedup.

The fresh throughput pair disables function/stage timings while retaining
pipeline timing. Total time is effectively unchanged: 63.792s before versus
64.089s after. Peak RSS is 1,006,684 versus 1,006,912 KiB, effectively unchanged.
Concurrent 10,000-resident work ran throughout. These single observations do not
establish a total speed or memory improvement for this month. Complete phase
costs, build identities and outputs are retained in
`build/scaling-current/civic-locations-results.json` and related files.
Before-source fingerprint is
`f2dc7229bfabb897392f3a2e667932c084453b102456adcb3c3caf5482040871`;
after is `c61c85d90cb9bdb0f8c96c43be4798ab2f76195a9387328d3ebaadf27ec62cec`.
The larger 10,000-resident day-30-to-40 comparison is active; its acceptance and
longer-horizon results remain pending.

### Ten-thousand-resident institution-index verification

The institution-index build completed the same 10,000-resident day-30-to-40
continuation with native validation, unchanged input and exact saved-world
identity. SHA256 remains
`6d770fc415c6fba8d3e066eadf786ef5c677afd6773c0cececb8d77b9482dfa9`
for the 135,168,706-byte output. All stage jobs match the preceding citizen
build. The same 9,177 availability queries are retained: 7,143 use the private
index and 2,034 retain the public organization path. Ten index builds take
0.080s; indexed queries take 0.080s. Membership enumerations fall from 130,343
to 123,200, exactly 7,143 avoided enumerations. Institution stage time is
3.636s versus 31.435s for the same ten jobs.

Observed end-to-end time is 290.328s versus 353.394s, simulation 273.708s versus
334.090s. This is one profiled comparison under changing concurrent load, not
a statistical or quiet-throughput claim. Setup takes 6.507s (read 2.542s,
initial validation 3.965s), final validation 7.939s, publication 0.936s and
teardown 1.069s. No periodic checkpoints were requested in either ten-day case.
Peak RSS of 1,437,880 versus 1,437,636 KiB is effectively unchanged. Inclusive
member/availability times overlap their callers.

Source remains
`c61c85d90cb9bdb0f8c96c43be4798ab2f76195a9387328d3ebaadf27ec62cec`;
see `build/scaling-current/civic-locations-results.json`, the day-40 artifacts
and pinned binary/capabilities. The queued annual institution-index comparison
has now started, using that immutable binary. The independent paired day-90
10,000-resident queue remains active. These do not yet establish longer-term
acceptance or the full scaling matrix.

### Annual institution-index parity

The pinned institution-index build completed the 1,000-resident opening through
day 365. All four native-validated checkpoints, the final 207,502,695-byte world
and all stage job counts match the preceding citizen-index build. The files were
rehashed after completion; final SHA256 remains
`14bbdff71919a271b67ee1817fd45a75d5130c909051dc5b68e77ba4c37ef338`.
The identical world retains 1,012 living residents and 12 offspring, and the
input is unchanged. See `civic-locations-year-checkpoint-comparison.json` and
`civic-locations-1000-year-result.json` under `build/scaling-current/`.

All 75,817 availability queries remain: 52,725 indexed institution queries and
23,092 public organization queries. The 365 index builds take 0.290s and indexed
queries 5.054s. Membership enumeration calls fall from 591,135 to 527,996,
avoiding 63,139 enumerations. Institution time is 32.390s versus 48.127s.
Observed annual total is 735.552s versus 774.055s, simulation 646.777s versus
676.783s. Setup takes 1.293s (read 0.208s, initial validation 1.086s), checkpoint
validation 50.396s/write 3.600s, final validation 29.747s, publication 1.705s and
teardown 1.829s. Peak RSS is 1,714,304 KiB versus 1,714,680 KiB, effectively
unchanged. These are single profiled runs under changing concurrent load;
inclusive rows overlap and no statistical speed/memory claim is made.

Source fingerprint remains
`c61c85d90cb9bdb0f8c96c43be4798ab2f76195a9387328d3ebaadf27ec62cec`.
This annual proof covers the institution index, not the subsequent uncommitted
history food-index experiment. The independent 10,000-resident day-90 matrix
remains incomplete.

## Share physical-location groups within a history sample

Daily history sampling previously scanned every named person independently for
each settlement's food-support observation. It now lazily groups borrowed person
records by their recorded location once within the immutable sample. Each site
still receives the existing evidence calculation and its own ledger/properties.
The index includes visitors; it does not substitute household membership or map
travelers to a group's physical stop. No resident facts are cached across samples,
jobs or saves. Public single-site snapshots retain their full-population scan.
Disabled food support and maps without settlements avoid building the index.
Food production, capacity proposals, meals and reproduction are unchanged.

Two additional integration cases compare indexed samples against full-scan
snapshots across policy versions, quarter boundaries, slashed IDs, duplicate site
rows, moves/deaths/new arrivals/newborns, JSON reloads and model activation. They
check manual adult/labor/ledger values and lazy profiling behavior. Full
`cargo test --all-targets` passes 254 cases across 45 targets in 382.95s; release
build passes in 390.51s. Tested debug and pinned release source fingerprints match.

Actual 1,000-resident day-200-to-230 diagnostic and throughput worlds match the
111,330,195-byte preceding institution-index world exactly, with unchanged input
and identical diagnostic stage jobs. SHA256 remains
`2d6fdec1b9a713bc56e7527ab9c8fa562928b2e00cc710bf3ac62819293d9bdf`.
All 15,750 food observations remain. Thirty physical-location index builds take
0.017s. Inclusive food-evidence time is 1.961s versus 2.848s, and finish-stage
time 4.104s versus 5.102s for the same 30 jobs. Whole diagnostic time is slower
at 64.458s versus 61.442s under varying load; no overall diagnostic gain is claimed.
The new `history.sample` row takes 4.019s across 30 calls and overlaps finish.

| Fresh throughput pair, function/stage timing disabled | Before | After |
|---|---:|---:|
| End-to-end child |65.955s|61.931s|
| Setup |4.816s|6.628s|
| Simulation |50.224s|46.261s|
| Final validation |9.302s|7.650s|
| Publication |0.722s|0.641s|
| Teardown |0.759s|0.610s|
| Peak RSS |1,006,520 KiB|1,006,844 KiB|

Setup includes read/parse 1.017s/1.563s and initial validation 3.799s/5.064s.
These single runs retain pipeline timing and have no periodic checkpoints.
Concurrent larger-world work and load varied: this is an observation, not a
statistical speed or memory claim. Inclusive component rows must not be summed.
See `build/scaling-current/history-food-results.json` and related logs/worlds.
Before-source fingerprint is
`c61c85d90cb9bdb0f8c96c43be4798ab2f76195a9387328d3ebaadf27ec62cec`;
after is `b9bf2c9c6ad66d23a2c2e3fdc71b0c978d8aeb4398ae3a10909e9c0cd40c8d93`.
The 10,000-resident day-40 comparison is active. A latest-build 10,000-resident
same-input day-30-to-90 run is queued behind that comparison, with validated
10-day checkpoints for comparison against the existing pinned baseline. Those
larger/longer results and the overall scaling matrix remain pending.

### Ten-thousand-resident history food-index verification

The history food-index build completed the unchanged 10,000-resident day-30-to-40
input with native initial/final validation. Its 135,168,706-byte output matches
the institution-index baseline exactly, SHA256
`6d770fc415c6fba8d3e066eadf786ef5c677afd6773c0cececb8d77b9482dfa9`.
All stage jobs and all 21,852 food observations match. Ten lazy food indexes
take 0.063s. Finish-stage time is 9.732s versus 37.614s for the same ten jobs;
new inclusive `history.sample` time is 9.686s. Food-evidence time is 27.137s
versus 49.557s across the same calls. These rows overlap rather than add.

Observed profiled total is 270.375s versus 290.328s, simulation 255.229s versus
273.708s. Setup takes 5.979s (read 2.154s, initial validation 3.826s), final
validation 6.861s, publication 0.980s and teardown 1.158s. No periodic checkpoints
were requested in either ten-day case. Peak RSS of 1,437,772 versus 1,437,880 KiB
is effectively unchanged. This is a single profiled pair under varying concurrent
load, not a statistical or quiet-throughput guarantee. Input remained unchanged.

Artifacts and tested source identity are in
`build/scaling-current/history-food-results.json`, related profiles/capabilities
and pinned `history-food-engine`. After this successful comparison, the queued
latest-build 10,000-resident day-30-to-90 run started with the same immutable
input and validated 10-day checkpoints. Its command, input/build/binary hashes,
status and results are retained in `history-food-10000-continuation/result.json`.
It will compare all six checkpoints, complete final output and stage jobs against
the earlier pinned baseline if that baseline succeeds. Neither that new quarter
run nor the older paired queue is complete yet; the broader matrix stays open.

## Completed ten-thousand-resident day-90 baseline

The pinned connections build (source
`55e4b171b0d05da06559dca2444e2d6d03a037c23421ee902360825a16aa6df4`)
completed the unchanged 10,000-resident day-30 input through day 90. Initial,
six periodic checkpoint and final native validations passed; all six checkpoint
files and the final world were rehashed after publication. Final output is
280,658,366 bytes, SHA256
`3e427b139ae3e1a312f599ec859b7c807a2548cd24b9182c3a9b6e09f07a856f`.
This establishes a longer baseline, not completion of either optimized comparison.

There are 10,000 retained person records and 9,999 living residents: 4,863 in
settlements, 5,003 at founding-party addresses and 133 in ordinary mobile groups.
The saved day-90 history sample also reports 9,999; all living addresses are
accounted for. Founding parties must be included when computing census totals.
There are 1,274 settlements, 1,246 occupied/active, three polities and 22 movements.
No new person was born after day zero. The 5,000 records with parent links include
opening children and must not be reported as new births. Current retained
registries contain no militia, campaign, clash, handover or seizure records;
this run does not establish those scenario acceptances or long-term demography.

Observed total is 4,495.575s, native simulation 4,351.469s, setup 7.517s
(read 2.626s, initial validation 4.891s), checkpoint validation 89.267s/write
10.659s, final validation 31.229s, publication 2.471s and teardown 2.613s.
Peak native RSS is 2,380,556 KiB. Institution time is 1,866.562s across 60 jobs;
subsistence is 747.897s across 55,907 jobs, open 400.718s and finish 332.098s.
Profiling is enabled and concurrent development load varied; no matched speedup
or memory claim is made from this baseline alone.

Command/build/input hashes, native profiles, RSS, six checkpoints and final state
are retained in `build/scaling-current/civic-10000-continuation/queue.json` and
its `before/` directory, including `publication-rehash.json` and
`state-summary.json`. The queue has started its pinned civic-worker after case.
The separate history food-index quarter run remains active against this baseline.
The newer candidate-roster worker optimization is being checked separately and
is not part of either running pinned binary.

## Restrict household work queries to their declared candidates

Development, tool work and both connection-work paths previously enumerated all
available workers at a location and then filtered by a household's declared roster.
They now use a shared fresh query over those candidate identities. Existing
ownership, skill, meal/tool and worker-limit filters remain in each caller.
Public full-location APIs are unchanged. No roster or eligibility cache survives
a call. Current life/location/age, labor day/claims and militia-purpose rules
still use the same keyed worker predicate.

At ordinary locations the helper sorts/deduplicates candidate keys to match a
full registry scan's unique identity order. Where an authoritative location
roster exists, it retains the original full-roster path before filtering, including
legacy duplicate multiplicity. Two focused differential cases compare against the
original full-location query across life/move/age/new-person changes, claims,
service, sparse inputs and legacy duplicates/coercions. Full
`cargo test --all-targets` passes 256 cases across 45 targets in 381.84s; release
build passes in 437.06s. Tested and pinned release source fingerprints match.

Eight release executions cover the actual 1,000-resident day-200-to-230 input,
the 100-resident opening through day 30, and the 10,000-resident day-30 input
through days 31 and 40. Every after world matches its corresponding baseline
bytes and all inputs remain unchanged. Diagnostic stage jobs and food-observation
counts match. The 100-person cases both explicitly pass `--enable-atlas-capacity`;
no population or model is disabled. Its matching 14,518,362-byte world SHA256 is
`d1f8a867cbbd118482054f02b7fd4d01d949078bde6bd3316950fa6b1d07b80d`.
The existing larger-world hashes remain `2d6fdec1...d9bdf` (1,000-person month),
`92d18a78...e2bcb7` (10,000-person day 31) and `6d770fc4...82dfa9` (day 40);
complete hashes/inputs are retained in the result artifact below.

| Fresh throughput, function/stage timing disabled | Before total | After total | Before simulation | After simulation |
|---|---:|---:|---:|---:|
| 100-resident opening, 30 days |3.393s|3.821s|0.844s|0.860s|
| 1,000-resident day 200, 30 days |76.940s|78.932s|59.553s|61.960s|
| 10,000-resident day 30, one day |52.118s|43.256s|34.776s|26.908s|

The smaller cases do not show a total improvement. The larger one-day pair shows
an observed improvement, not a statistical guarantee. Its setup is 9.747s/7.514s
(read 3.310s/2.723s, initial validation 6.436s/4.790s), final validation
5.653s/6.367s, publication 0.989s/1.127s and teardown 0.802s/1.117s. Peak RSS
1,457,964/1,458,076 KiB is effectively unchanged. All other phase/RSS measurements
are retained in `build/scaling-current/roster-workers-results.json` with complete
commands, source/binary/input identities and output hashes. No periodic checkpoints
were requested in these comparisons; pipeline timing remains enabled.

In the 1,000-person diagnostic, 1,683 roster queries take 0.022s and remove exactly
1,683 membership enumerations (48,487 to 46,804). The whole diagnostic is slower,
73.560s versus 64.458s. In the 10,000-person ten-day diagnostic, 7,833 queries take
0.127s and remove exactly 7,833 enumerations (123,200 to 115,367). Shelter falls
from 40.227s to 16.629s for the same ten jobs, and connections 4.765s to 2.139s.
New enclosing proposal rows measure development 2.274s/27,384 calls and tool work
0.405s/25,000 calls, including refusals/revalidation. The whole ten-day diagnostic
is slower, 286.318s versus 270.375s, with simulation 266.740s versus 255.229s.
Its setup is 8.223s (read 3.020s, initial validation 5.203s), final validation
8.574s, publication 1.210s, teardown 1.363s and RSS 1,437,804 KiB. Other concurrent
worlds grew during testing and load varied. Inclusive rows overlap; these results
do not establish a general total speedup or memory improvement.

Before-source fingerprint:
`b9bf2c9c6ad66d23a2c2e3fdc71b0c978d8aeb4398ae3a10909e9c0cd40c8d93`;
after: `7f68e7256cdcdcec7df786e2ff24fc570869a3be515a303a80c8608fa4fafbf0`.
The candidate-roster quarter comparison is queued in
`roster-workers-10000-continuation/result.json`, behind successful completion of
the already-running history food-index quarter. It uses the same immutable
10,000-resident input, validated 10-day checkpoints and complete final/job/checkpoint
comparison to the completed earlier baseline. Both longer results and the wider
political/demographic scaling acceptance remain pending.

## Completed cumulative optimization quarter comparison

The history food-index build (`b550232`, source
`b9bf2c9c6ad66d23a2c2e3fdc71b0c978d8aeb4398ae3a10909e9c0cd40c8d93`)
completed the unchanged 10,000-resident day-30 input through day 90. All six
native-validated checkpoints, the complete 280,658,366-byte final world and
all stage job counts match the completed connections-build baseline. Input
remained unchanged. Final SHA256 remains
`3e427b139ae3e1a312f599ec859b7c807a2548cd24b9182c3a9b6e09f07a856f`.
The matched state therefore retains the same 9,999 living residents, settled/
founding/mobile census, polities, movements and historical decisions.

Observed profiled total is 2,518.392s versus 4,495.575s, about 42.0 versus
74.9 minutes; simulation is 2,376.725s versus 4,351.469s. Setup takes 7.389s
(read 2.587s, initial validation 4.802s), checkpoint validation 93.900s/write
9.793s, final validation 25.311s, publication 1.796s and teardown 3.144s.
Peak RSS is 2,380,184 KiB versus 2,380,556 KiB, effectively unchanged. Both
cases use stage/function profiling and 10-day validated checkpoints, but timing
coverage expanded with the changes and concurrent load varied. This is one
profiled comparison, not a statistical or quiet-throughput guarantee.

The comparison covers cumulative civic-worker, citizen-address, institution-pass
and history-food changes since the pinned connections source; it must not be
attributed to the food index alone. Institution time falls from 1,866.562s to
44.569s for the same 60 jobs; finish falls from 332.098s to 86.833s. Other
stages are slower in this observation: subsistence 747.897s to 803.229s, open
400.718s to 431.504s and frontier 245.993s to 296.977s. These remaining costs
still merit investigation. Inclusive rows and checkpoint-validation calls overlap.

Complete command/build/input identities, profiles, six hash comparisons and
results are in `build/scaling-current/history-food-10000-continuation/result.json`.
This success does not cover the later candidate-roster worker change `c08ed2e`.
Its own same-input quarter run has now started after the predecessor passed all
checks, retaining validated 10-day checkpoints and comparison to the same
completed baseline. The original civic-worker-only after case also remains
active. Wider scenario and long-term demographic acceptance remain open.

## Completed civic-only and household-roster quarter checks

The original paired civic-worker queue has finished. Its civic-only after build
(source `cca603f6ecbdb4bfc7c78f57c7366f4dca641897e1cf28441eebb5d39aa7069c`)
retains all six validated checkpoint hashes, complete final world and stage jobs
of the connections baseline. Input is unchanged. Observed profiled total is
4,996.841s versus 4,495.575s, simulation 4,855.938s versus 4,351.469s: this
case does not demonstrate an overall quarter speed improvement. Setup is 7.554s
(read 2.764s, initial validation 4.790s), checkpoint validation 94.023s/write
9.483s, final validation 24.930s, publication 2.189s, teardown 2.462s and peak
RSS 2,380,616 KiB. Its institution time is 2,083.634s versus 1,866.562s.
Timing coverage/load varied. See `civic-10000-continuation/queue.json` under
`build/scaling-current/`; the queue now reports success for equality, not speed.

The later household-roster build (`c08ed2e`, source
`7f68e7256cdcdcec7df786e2ff24fc570869a3be515a303a80c8608fa4fafbf0`)
also completed day 30 through 90. Its six checkpoints, 280,658,366-byte final
world and all stage jobs match the same baseline exactly, with unchanged input.
Final SHA256 remains
`3e427b139ae3e1a312f599ec859b7c807a2548cd24b9182c3a9b6e09f07a856f`.
Observed total is 2,342.113s versus the preceding cumulative build's 2,518.392s,
simulation 2,197.016s versus 2,376.725s. Setup is 7.774s (read 2.804s, initial
validation 4.970s), checkpoint validation 93.212s/write 9.023s, final validation
30.019s, publication 2.109s and teardown 2.717s. Peak RSS 2,380,288 KiB is
effectively unchanged. These are single profiled runs with changing load/coverage,
not statistical or quiet-throughput guarantees.

Its 33,095 fresh candidate queries take 0.489s and avoid exactly 33,095
membership enumerations (759,336 to 726,241). Shelter falls from 126.740s to
38.919s across the same 60 jobs, and connections 77.052s to 34.252s. Subsistence
still takes 789.493s, open 420.837s and frontier 290.431s. Results and all six
comparisons are in `roster-workers-10000-continuation/result.json`. This verifies
the household worker helper; it does not cover the newer per-food-job roster
sharing. That newer source has passed its own 258-case gate, release build and
eight smaller release comparisons, and its annual repeat is running separately.
The wider scenario/long-term demographic acceptance remains open.

## Share physical rosters within each settlement food job

A supported settlement food job now gathers complete physical registry identities
once for food evidence and its fresh named work decision. The physical list
includes visitors and dead records; existing evidence predicates read current
life/age/work facts. Logical decision membership still honors an authoritative
household roster, including its duplicate multiplicity, rather than equating
physical presence with household membership. Cached decisions retain their
original early return before another membership query.

The list is a Rust local rebuilt for each site/job, with no persisted cache or
scheduler-cursor changes. Food-ledger and decision writes between these two reads
do not move/create residents. Public preparation/work/decision APIs retain their
full-scan path, and disabled food support avoids constructing the list. Labor,
choice, stock, receipt and meal rules are unchanged. Two added differential cases
compare complete evidence/ledger changes and named decision/claim/history outcomes,
including visitors, authority, deaths/moves/new arrivals/newborns, claims, refusals,
cached retries and JSON reloads. Full `cargo test --all-targets` passes 258 cases
across 45 targets in 382.97s; release build passes in 430.77s. Tested/release
source fingerprint matches:
`0c1b2947166077252bd4d9f5f56eecb8612cfdabe8d3178db11b551cb73b1464`.
Before source is `7f68e7256cdcdcec7df786e2ff24fc570869a3be515a303a80c8608fa4fafbf0`.

All eight release comparisons at 100/1,000/10,000 residents pass complete-world
byte equality, unchanged-input checks and diagnostic stage/food-observation counts.
The established month/day-31/day-40 hashes remain unchanged; full provenance and
phase measurements are in `build/scaling-current/food-roster-results.json`.
Both 100-person cases pass `--enable-atlas-capacity`, with other models retained.

| Fresh throughput, function/stage timing disabled | Before total | After total | Before simulation | After simulation |
|---|---:|---:|---:|---:|
| 100-resident opening, 30 days |2.321s|2.324s|0.575s|0.592s|
| 1,000-resident day 200, 30 days |46.653s|46.069s|34.022s|33.407s|
| 10,000-resident day 30, one day |30.931s|28.580s|19.809s|17.590s|

The small case is effectively unchanged. The larger one-day setup is 5.245s/5.205s
(read 1.722s/1.729s, initial validation 3.523s/3.475s), final validation
4.150s/4.170s, publication 0.822s/0.769s and teardown 0.786s/0.728s. Peak RSS
1,458,000/1,458,236 KiB is effectively unchanged. These are single observations,
not statistical guarantees; pipeline timing remains enabled and no periodic
checkpoints are requested. Earlier assigned simulations had finished before this
set of comparisons, unlike the historical diagnostic references below.

The 1,000-person diagnostic retains all 15,750 food observations. Its 6,673
physical reads take 0.681s; 1,441 derived logical queries take 0.006s and avoid
exactly 1,441 membership enumerations (46,804 to 45,363). Its total is 46.231s.
The 10,000-person ten-day diagnostic retains all 21,852 observations and 7,132
subsistence jobs; 7,132 physical reads take 16.214s, while 4,256 derived logical
queries take 0.039s and avoid 4,256 enumerations (115,367 to 111,111). Physical
construction occurs outside the preparation sub-timer and must not be treated as
free. Enclosing subsistence time includes it: 56.591s versus the older 98.248s.
The old diagnostics ran under different concurrent load; their total reduction
from 286.318s to 177.832s is not attributable solely to this change. Inclusive
rows overlap. After setup is 5.151s (read 1.728s, initial validation 3.423s),
simulation 165.050s, final validation 5.893s, publication 0.693s, teardown 0.929s
and peak RSS 1,437,572 KiB.

An actual 1,000-resident opening also completes 365 days with all four native-
validated checkpoints, final 207,502,695-byte world and stage jobs matching the
previous validated annual baseline. Input is unchanged; SHA256 remains
`14bbdff71919a271b67ee1817fd45a75d5130c909051dc5b68e77ba4c37ef338`,
retaining 1,012 living residents and 12 new offspring. Annual total is 502.756s,
setup 0.914s (read 0.160s, initial validation 0.755s), simulation 429.003s,
checkpoint validation 41.666s/write 3.173s, final validation 25.169s, publication
1.265s and teardown 1.416s, with peak RSS 1,713,828 KiB. This is annual equality,
not an isolated annual performance pair against the immediate predecessor.
See `food-roster-1000-year-result.json` for all four hash comparisons. Its successful
completion released the queued same-input 10,000-resident quarter run, now active
under `food-roster-10000-continuation/result.json`. That result and broader
scenario/demographic acceptance remain pending.

### Reuse food-job identities for receipt-backed meal observations

The same settlement food job now carries its complete physical identities through
receipt completion to reproductive and political meal observations. The food
claim, graph stock/ledger updates and intervening history writes do not move or
create people. At completion, the meal derives logical membership from current
life/location facts and authoritative household membership, including legacy
multiplicity. Selected workers are never substituted for the full meal roster.
The hint is an explicit Rust argument, not a saved cache; public action completion
and meal APIs retain full-query fallbacks, and other action kinds ignore it.
Disabled food support still uses the original path rather than constructing an
otherwise unnecessary physical list.

An added complete-state differential case covers reproductive/political models
independently enabled/absent, zero population, same-day accumulated meals,
duplicate household entries, visitors/children/dead/away people, life/location
changes after roster construction, real and zero receipt IDs, repeated completion
and JSON reloads. `cargo test --all-targets` passes 259 cases across 45 targets,
none ignored, in 303.88s. Tested source fingerprint is
`e0169057604e233cbac468dad7c7292ed9402339f613e02f1bc7e5095a573b62`.
The release build also passes in 375.57s with the same source fingerprint.
Complete-world comparisons are recorded below when finished;
`build/meal-completion/` contains the checks, pinned binaries and comparison
manifests. The existing `food-roster-engine` quarter remains a separate run of
the previous source. Neither that quarter nor this local test case establishes
longer demographic/political acceptance for cards 435/375.


### Completed shared-food-roster 10,000-resident quarter

The separate `5599cc5` / source `0c1b2947` continuation from day 30 to 90 is
now terminal success (`food-roster-10000-continuation/result.json`). All six
native-validated checkpoints (40/50/60/70/80/90), complete 280,658,366-byte world,
unchanged input and stage job counts match the established baseline. Final SHA256
is `3e427b139ae3e1a312f599ec859b7c807a2548cd24b9182c3a9b6e09f07a856f`.
This also preserves the baseline's 9,999 living residents, including founding
parties; it does not establish new births or conflict scenarios for this quarter.

Total child runtime is 1,791.921s versus the preceding roster-worker run's
2,342.113s. Peak RSS is 2,380,808 KiB versus 2,380,288 KiB, effectively unchanged.
Setup is 5.302s (read 1.830s, initial validation 3.473s), simulation 1,665.257s,
checkpoint validation 82.489s/write 8.990s, final validation 25.175s, publication
2.061s and teardown 2.414s. Enclosing subsistence is 533.147s/55,907 jobs versus
789.493s previously; its complete physical reads are included (55,907 calls,
133.434s). All 163,765 food observations remain. Derived logical reads are
39,754/0.408s; total membership calls fall from 726,241 to 686,487, exactly 39,754.

These are single profiled observations under changed concurrent load, not an
isolated quarter speed guarantee. The new meal-completion change above is not
part of this completed run. It retains a separately pinned executable and new
comparison/annual artifacts. Cards 435/375 remain In Progress.


### Matched meal-completion release comparisons

All eight executions in `build/meal-completion/comparisons.json` pass unchanged
inputs and complete-world byte equality against the established hashes. These
are fresh sequential before/after pairs using pinned `food-roster-engine`
(source `0c1b2947`) and `meal-completion/engine` (source `e0169057`), after the
older quarter and release build finished. Quiet pairs retain pipeline timings
but disable stage/function diagnostics and periodic checkpoints.

| Quiet case | Before total | After total | Before simulation | After simulation |
|---|---:|---:|---:|---:|
| 100-resident opening, 30 days |2.410s|2.463s|0.630s|0.576s|
| 1,000-resident day 200, 30 days |46.828s|45.829s|34.159s|32.856s|
| 10,000-resident day 30, one day |29.040s|26.271s|17.779s|14.927s|

The small total does not improve; these remain single measurements under ambient
load, not statistical guarantees. The 10,000-person quiet pair's setup is
5.158s/5.303s (read 1.727s/1.797s, initial validation 3.431s/3.506s), final
validation 4.197s/4.202s, publication 0.949s/0.928s and teardown 0.831s/0.786s.
Peak RSS is 1,458,340/1,457,700 KiB, effectively unchanged.

The fresh ten-day diagnostic pair preserves all stage jobs, all 7,132 subsistence
jobs and all 21,852 food observations. Total is 179.305s/154.358s; simulation is
165.601s/140.943s. Subsistence, including physical-roster construction and meal
completion, is 56.711s/31.374s. Complete physical reads remain 7,132
(16.304s/16.097s); deriving logical members grows from 4,256 to 11,363
(0.040s/0.080s). Membership enumerations fall exactly 7,107, from 111,111 to
104,004, matching those additional meal derivations. Reproductive and political
observer counts remain 24,973/24,998. Political meal is 23.942s/0.759s and its
nested reproductive meal is 23.583s/0.400s. Inclusive rows overlap and must not
be summed with stage or pipeline costs.

Diagnostic setup is 5.211s/5.315s (read 1.829s/1.763s, initial validation
3.382s/3.552s), final validation 6.470s/6.140s, publication 0.906s/0.888s,
teardown 0.976s/0.953s and peak RSS 1,437,824/1,437,880 KiB. Final ten-day SHA256
remains `6d770fc415c6fba8d3e066eadf786ef5c677afd6773c0cececb8d77b9482dfa9`.

The current-source 1,000-resident annual validation is now active under
`build/meal-completion/year-result.json`, checking all four validated checkpoints
and complete world/stage jobs against the previous annual run. On success its
controller starts the separately guarded 10,000-resident day-30-to-90 comparison
under `quarter-continuation/result.json`, checking all six checkpoints. These
current-source long runs remain pending; do not mistake the prior source's
completed annual/quarter proofs for their completion or restart them on a timeout.
Broader scaling and demographic/political acceptance on 435/375 remains open.

### Completed meal-completion annual validation

The separately pinned `00a2de5` build (source
`e0169057604e233cbac468dad7c7292ed9402339f613e02f1bc7e5095a573b62`) now
completes the actual 1,000-resident opening through day 365. All four native-
validated checkpoints (100/200/300/365), complete final world and stage jobs
match the preceding annual baseline; input is unchanged. The final 207,502,695-
byte world independently rehashes to
`14bbdff71919a271b67ee1817fd45a75d5130c909051dc5b68e77ba4c37ef338`.
Direct registry comparison against the opening confirms 1,012 living residents
and 12 new identities/offspring, rather than counting opening children as births.

Child runtime is 539.283s. Setup is 0.950s (read 0.148s, initial validation
0.801s), simulation 458.214s, checkpoint validation 46.651s/write 3.674s, final
validation 26.654s, publication 1.443s and teardown 1.504s; peak RSS is
1,713,080 KiB. Tests and fixture-export compilation ran concurrently: this is
annual equality evidence, not an isolated performance improvement over the
preceding 502.756s annual observation.

The successful result (`build/meal-completion/year-result.json`) released the
assigned current-source 10,000-resident quarter, native PID 2910735 under
`build/meal-completion/quarter-continuation/result.json`. That quarter and the
broader demographic/political/scaling acceptance remain pending. Preserve the
assigned process and inspect terminal evidence before claiming completion.

### Neighborhood review address index

The open stage repeatedly asks for current workers on each side of each nearby
settlement pair, including when no known report ultimately permits a decision.
Previously each ordinary settlement query enumerated the whole resident registry.
The preparation pass now builds a private complete-address index after encounters
have applied returns and deaths. It stores outer registry identities, including
dead records, rather than eligible-worker snapshots. Every review derives current
logical membership and rechecks age, living/location state, current/future labor,
militia purpose and the existing local-embodiment filter. Authoritative household
rosters retain exact duplicate multiplicity and ordering.

A successful border launch can move only its selected actor during this loop.
After each launch the index refreshes that actor's address, including an arrival
at an address already in the index. No new residents are created during the pass;
the index is discarded before the next job/save and rebuilt after any later
encounters. Defenders outside preparation retain the original query API. Candidate
order, resident reports, weighted choices/counters, finite rations, guardians,
claims and durable receipts remain unchanged.

Two new differential cases compare against the original adult queries across
household authority/duplicates, current and future claims, militia purposes,
18-year age boundaries, local embodiment, life changes, refused/repeated launches,
departures/arrivals, JSON reload and reconstruction after new arrivals/births.
The integrated gate passes 261 cases across 45 targets (none ignored) in 317.95s,
including actual neighborhood conflict, travel and partial-save continuation.
Tested source fingerprint is
`9ab4c47c99cef42e18c41b33ac4f8e269603854eb6479e4d562ef7e230924ebc`.
Generated checks, fixture exporter and comparison artifacts live under ignored
`build/neighborhood-roster/`. Release comparisons include an authored 32-person
conflict input based on the existing neighborhood regression scenario, rather
than treating quiet default histories as evidence of actual conflict behavior.
Its input carries explicit delivered reports, confrontation weights and review
rules; these are scenario endowments, not changes to default simulation behavior.

The neighborhood release build passes in 360.72s with the same tested source
fingerprint. All ten before/after release executions in
`build/neighborhood-roster/comparisons.json` pass complete-world byte equality
and unchanged-input checks. Immediate predecessor source is `e0169057`; current
source is `9ab4c47c`. The assigned preceding 10,000-resident quarter remains live
throughout these pairs, with its process command recorded at each run's start
and finish. These are single observations under concurrent/changing load, not
isolated throughput or memory guarantees; do not compare them as quiet repeats
of earlier timing tables.

| Pipeline-only pair | Before total | After total | Before simulation | After simulation |
|---|---:|---:|---:|---:|
| 100-resident opening, 30 days |3.224s|3.094s|0.746s|0.739s|
| 1,000-resident day 200, 30 days |62.963s|59.760s|45.517s|43.247s|
| 10,000-resident day 30, one day |33.923s|29.985s|19.621s|15.340s|

The 10,000-person one-day setup is 7.403s/7.296s (read 2.730s/2.695s, initial
validation 4.673s/4.601s), final validation 4.885s/5.006s, publication
0.965s/1.080s and teardown 0.891s/1.085s. Peak RSS 1,458,196/1,458,040 KiB
is effectively unchanged.

The fresh ten-day diagnostic pair preserves every stage job, all 7,132 food jobs
and all 21,852 food observations. Total is 195.667s/164.882s; simulation is
178.125s/147.399s. Open stage is 38.756s/3.576s. Exactly 8,888 membership
queries are removed (104,004 to 95,116), matching 8,888 indexed review queries
(0.109s). Logical roster derivations grow by the same count, 11,363 to 20,251.
The ten physical index constructions cost 0.115s; complete neighborhood preparation
is 0.652s. These new scopes have no preceding-source counterpart. Inclusive
scope times overlap the open stage and must not be summed. Other stages and
pipeline phases can vary under load even though all worlds/jobs match.

Diagnostic setup is 7.439s/7.099s (read 2.759s/2.631s, initial validation
4.680s/4.468s), final validation 7.543s/7.873s, publication 1.074s/1.061s,
teardown 1.317s/1.279s and peak RSS 1,437,244/1,437,596 KiB, effectively
unchanged. The established day-40 world hash remains
`6d770fc415c6fba8d3e066eadf786ef5c677afd6773c0cececb8d77b9482dfa9`.

The separate 32-person authored conflict scenario advances from day 60 to 68
with five real expeditions and four battles in each complete final world. Stage
jobs and food observations match; final SHA256 is
`54829c43077e8a9584d7234505e353bec583ff682b78f8e64e4e16a244998aef`.
Input SHA256 is `4df1959377b4a7bf5367feffab3e7b847418f112da93da5a0201632b6735fcc9`.
Its 0.587s/0.503s totals are small scenario checks, not scaling evidence. Real
claims, departures, encounters, named decisions, receipts and full history remain
identical, complementing the integrated partial-save regression.

The guarded `build/neighborhood-roster/long-queue.json` controller (PID 2911873)
waits for the preceding meal-completion quarter's controller (PID 2910732) to
publish success before starting this source's actual 1,000-person annual and
10,000-person quarter. It then checks all four/six native-validated checkpoints,
full worlds and stage jobs against those immediate predecessor results. The
queued current-source runs and broader 435/375 acceptance remain pending. Inspect
those process/report identities rather than restarting on observation timeouts.

### Completed meal-completion 10,000-resident quarter

The separately assigned `00a2de5` / source `e0169057` day-30-to-90 run is now
terminal success. Input is unchanged; all six native-validated checkpoints and
the complete 280,658,366-byte world match the established baseline, as do all
stage job counts. Independently rehashing all seven publications confirms the
controller's comparisons. Final SHA256 remains
`3e427b139ae3e1a312f599ec859b7c807a2548cd24b9182c3a9b6e09f07a856f`.
This preserves the baseline census (9,999 living including founding parties);
it does not add evidence of new births or conflict scenarios in this quarter.

Child runtime is 1,665.006s versus 1,791.921s for the preceding food-roster build.
Setup is 6.675s (read 2.437s, initial validation 4.238s), simulation 1,527.918s,
checkpoint validation 83.017s/write 9.023s, final validation 33.852s, publication
1.952s and teardown 2.301s. Peak RSS is 2,379,856 KiB versus 2,380,808 KiB,
effectively unchanged. Enclosing subsistence is 339.406s/55,907 jobs versus
533.147s previously, including the unchanged 55,907 complete physical reads
(133.272s). All 163,765 food observations remain. Membership queries fall by
exactly 55,263, from 686,487 to 631,224; logical roster derivations grow by the
same count, 39,754 to 95,017. Political/reproductive observer counts remain
153,226/152,582. Their inclusive times are 14.943s/12.309s and overlap subsistence.

Tests, compilation and later paired simulations ran concurrently. The observed
quarter totals are not an isolated performance guarantee; other stages and IO
changed under load. Full provenance is in
`build/meal-completion/quarter-continuation/result.json`.
The successful result released the separately guarded `bdf4915` neighborhood
annual (`build/neighborhood-roster/year-result.json`, native PID 2916001), which
will in turn release its own quarter comparison. Those current-source results
and broader 435/375 acceptance remain pending.

### Completed neighborhood-index annual validation

The pinned `bdf4915` / source
`9ab4c47c99cef42e18c41b33ac4f8e269603854eb6479e4d562ef7e230924ebc` build
completes the actual 1,000-resident opening through day 365 with unchanged input,
all four native-validated checkpoints and all stage jobs matching the immediate
meal-completion predecessor. The complete 207,502,695-byte final world also
matches and independently rehashes to
`14bbdff71919a271b67ee1817fd45a75d5130c909051dc5b68e77ba4c37ef338`,
preserving the established 1,012 living residents / 12 new offspring and their
full resident histories.

Child runtime is 513.199s. Setup is 1.145s (read 0.179s, initial validation
0.966s), simulation 436.462s, checkpoint validation 43.917s/write 3.310s, final
validation 25.441s, publication 1.328s and teardown 1.443s; peak RSS is
1,714,444 KiB. Concurrent integrated checks/release compilation make this equality
evidence rather than an isolated comparison with the prior 539.283s annual.

The successful `build/neighborhood-roster/year-result.json` released the assigned
same-source 10,000-resident quarter, native PID 2916896, under
`build/neighborhood-roster/quarter-continuation/result.json`. That comparison
retains all six checkpoints and the complete-world/job-count checks. It and the
broader demographic/political/scaling acceptance remain pending; the ongoing
construction optimization is a separate source and run namespace.

### Complete-address rosters for construction decisions

Shelter proposals already query declared household workers, but recording each
fresh named work decision still enumerated the whole site population. A single
construction pass now lazily builds complete physical-address identity lists when
its first real proposal appears. Construction changes stock, structures, skills
and claims without moving or creating residents; the lists are discarded when the
pass ends. A decision still derives current logical membership and rechecks every
worker fact, household authority and duplicate multiplicity. Household worker IDs
are not substituted for complete site identities (including visitors/children).

The action lease remains ahead of decision preparation. Capacity refusal therefore
does not create decisions, history or random-counter changes. Public claim/begin
APIs retain full-query fallbacks, and the existing cached-decision early return,
proposal revalidation, refusal leases and finite construction accounting remain
unchanged. Two added complete-state differential cases compare actual construction
passes and claims against the original query path, covering completed shelters,
authoritative duplicates, reloads, full capacity, refusal, future/shared claims,
duplicate actions and a cached decision after participant death.

`cargo test --all-targets` passes 263 cases across 45 targets, none ignored, in
270.69s. Release passes in 347.60s with matching tested/release source fingerprint
`07be1d409985ebcaa45cbcadcffc2def1400bcb27cf747c83ec8af0b3847020e`.
All ten release executions in `build/development-roster/comparisons.json` retain
unchanged inputs and complete-world byte equality against the immediate
neighborhood-index predecessor (`9ab4c47c`). Diagnostic stage jobs and food
observation counts match, including the separate authored scenario's five
expeditions/four battles and complete conflict world hash `54829c43077e8a9584d7234505e353bec583ff682b78f8e64e4e16a244998aef`.

| Pipeline-only pair | Before total | After total | Before simulation | After simulation |
|---|---:|---:|---:|---:|
| 100-resident opening, 30 days |2.648s|3.172s|0.699s|0.772s|
| 1,000-resident day 200, 30 days |56.230s|56.475s|40.800s|40.954s|
| 10,000-resident day 30, one day |27.748s|25.816s|14.249s|13.007s|

The small total regresses in this observation; the 1,000-person pair shows no
total improvement. The assigned preceding quarter is live throughout the pairs,
recorded at their start/finish. These are single observations under concurrent,
changing load, not statistical or isolated speed guarantees. Larger one-day
setup is 6.578s/5.917s (read 2.475s/1.884s, initial validation 4.103s/4.033s),
final validation 4.810s/5.041s, publication 1.031s/0.954s and teardown
0.928s/0.780s. Peak RSS 1,458,148/1,458,220 KiB is effectively unchanged;
IO/validation differences are not a construction-only saving.

The ten-day diagnostic pair retains all 7,132 food jobs and 21,852 food
observations. Construction proposals/revalidations remain 27,384 and decision
preparations remain 7,056. Exactly 2,384 membership queries are removed, 95,116
to 92,732, matching additional logical roster derivations (20,251 to 22,635).
Ten lazy index constructions cost 0.091s. Shelter, including this construction,
falls from 13.138s to 4.378s; decision preparation is 9.986s/2.054s. Inclusive
rows overlap and cannot be summed. Total is 152.927s/144.325s; simulation is
136.309s/127.918s. The established day-40 world hash remains unchanged.

Diagnostic setup is 6.979s/7.248s (read 2.457s/2.458s, initial validation
4.522s/4.790s), final validation 7.477s/6.892s, publication 0.892s/0.988s,
teardown 1.124s/1.129s and RSS 1,437,496/1,437,780 KiB, effectively unchanged.
The small authored-conflict totals 0.551s/0.575s are equality/scenario checks,
not scaling gains.

The guarded `build/development-roster/long-queue.json` controller (PID 2917467,
session 68821) waits for the assigned neighborhood quarter's controller
(PID 2916893, native PID 2916896) to finish successfully before running this
source's annual and then its six-checkpoint 10,000-resident quarter. Both use
immediate predecessor complete worlds/jobs and all four/six validated checkpoint
hashes. Current-source long validation and broader 435/375 acceptance remain
pending; preserve assigned processes rather than restarting on timeout.

### Completed neighborhood-index 10,000-resident quarter

The pinned `bdf4915` / source `9ab4c47c` day-30-to-90 run is now terminal
success. Unchanged input, all six native-validated checkpoints, the complete
280,658,366-byte final world and every stage job count match its immediate
meal-completion predecessor. Independently rehashing all seven publications
confirms the controller's results. Final SHA256 remains
`3e427b139ae3e1a312f599ec859b7c807a2548cd24b9182c3a9b6e09f07a856f`,
preserving the baseline's 9,999 living residents including founding parties.
This quiet quarter does not establish new births or conflict scenarios.

Child total is 1,299.117s versus the preceding 1,665.006s observation. Setup is
5.566s (read 1.965s, initial validation 3.600s), simulation 1,164.916s,
checkpoint validation 88.657s/write 10.253s, final validation 25.253s,
publication 1.759s and teardown 2.488s. Peak RSS is 2,380,372 KiB, effectively
unchanged. Open stage is 29.441s/60 jobs versus 390.168s previously. Exactly
107,532 membership queries are removed, 631,224 to 523,692, matching indexed
review queries (107,532/1.160s). Logical derivations grow 95,017 to 202,549.
All 55,907 food jobs / 163,765 observations remain. Sixty index constructions
cost 0.890s and enclosing neighborhood preparation 11.996s; these inclusive
rows overlap the open stage and are not additive totals.

Concurrent checks, compilation and paired runs varied throughout this run, so
these single measurements are not isolated speed or memory guarantees. Complete
provenance is in `build/neighborhood-roster/quarter-continuation/result.json`.
Successful completion released the construction build's annual, now running under
`build/development-roster/year-result.json` (native PID 2919388). Its annual and
quarter comparisons, the separate replay-validation optimization and broader
435/375 acceptance remain pending.

### Completed construction-roster annual validation

The pinned `8f09dd2` / source `07be1d40` build completes the actual
1,000-resident opening through day 365 with unchanged input, all four native-
validated checkpoints and every stage job matching the neighborhood predecessor.
The complete 207,502,695-byte final world independently rehashes to
`14bbdff71919a271b67ee1817fd45a75d5130c909051dc5b68e77ba4c37ef338`,
preserving the established 1,012 living residents / 12 new offspring and their
full histories.

Total is 564.713s. Setup is 1.041s (read 0.141s, initial validation 0.900s),
simulation 486.375s, checkpoint validation 45.136s/write 3.268s, final validation
25.728s, publication 1.482s and teardown 1.513s. Peak RSS is 1,713,172 KiB.
Concurrent checks, compilation and diagnostic validation probes make this equality
evidence rather than an isolated performance comparison with the preceding
513.199s annual observation.

Success released the assigned same-source 10,000-resident quarter, native
PID 2922838, under `build/development-roster/quarter-continuation/result.json`.
It retains all six checkpoint, complete-world and job comparisons. This active
model run remains separate from the validation-only replay optimization; neither
its completion nor broader 435/375 acceptance is established by this report.

### Replay validation avoids discarded archived-row size calculations

A separate diagnostic Rust probe (`build/validation-probe/`) times the actual
validation domains on the completed 1,000-resident annual world. History dominates;
its replay validator reserialized every decoded archived row to calculate a byte
count used only for the active tail. Sealed block byte counts and both payload/raw
checksums are already verified by `codec::decode`, including gzip integrity and
trailing-data checks. The validator now performs canonical tail-size accounting
only for active-tail rows. Every archived row's metadata, census, index and delta
chain is still checked, and producer/wire/simulation rules remain unchanged.

The diagnostic builds use identical `lto=false`, `codegen-units=16` settings,
separate from production's thin-LTO/single-unit binaries. On the same unchanged
annual input, history validation is 11.998s/8.386s and replay alone is
10.288s/7.259s; chronicle alone is 0.975s/0.960s. These inclusive rows overlap and
were observed under concurrent load. Every domain returns zero errors. They
locate the cost; they are not production throughput measurements. Build/input
identity and component errors are in the probe's before/after depth reports.

The integrated `cargo test --all-targets` gate passes 264 cases across 45 targets,
none ignored, in 308.38s; production release passes in 349.79s. Tested/release
source fingerprint matches
`61b147465598814564f22704be8c63256e727a3d32ccdeb111b9cd61a5f1b2b0`.
New coverage repacks semantically invalid archived rows with valid checksums and
confirms that broken delta chains and decoded censuses still fail. The corruption
suite also checks active-tail size mismatch alongside checksum/index/base failures.
Artifacts and paired production runs live under `build/replay-validation/`.

For this read-only validator change, long-world compatibility is checked directly
against the four completed construction annual checkpoints and six completed
neighborhood quarter checkpoints, using both pinned validators. This retains full
archive decoding and semantic checks across those real saved states. The separate
construction model quarter continues; the validator patch does not require another
model annual/quarter merely to exercise unchanged simulation rules. Long-world
validator acceptance and a completed current-source model run are distinct claims.
Broader demographic/political/scaling acceptance on 435/375 remains open.

All twelve production executions pass unchanged-input and complete-world equality
checks against pinned construction (`07be1d40`) and replay-validation (`61b14746`)
binaries. Diagnostic stage jobs and food observations match. This includes the
existing five-expedition/four-battle scenario and a new one-day continuation from
the completed 1,000-resident annual world. That continuation's complete day-366
world SHA256 is `4f02810ee6730c584e3895347e815dc16b346c6f79449e32763b9c622a641c78`
in both runs. The assigned construction quarter is live throughout the pairs;
these remain single observations under concurrent/changing load.

| Pipeline-only pair | Before total | After total | Before simulation | After simulation |
|---|---:|---:|---:|---:|
| 100-resident opening, 30 days |3.186s|2.478s|0.791s|0.680s|
| 1,000-resident day 200, 30 days |57.780s|55.180s|41.551s|42.290s|
| 1,000-resident day 365, one day |31.593s|26.060s|1.339s|1.522s|
| 10,000-resident day 30, one day |27.370s|24.647s|14.457s|12.685s|

The annual-world short cycle directly measures the target cost: initial validation
11.723s/8.354s and final validation 13.844s/10.716s. Setup is 14.248s/11.502s
(read 2.525s/3.147s), publication 1.075s/1.182s, teardown 0.905s/0.948s and peak
RSS 1,747,664/1,747,680 KiB, effectively unchanged. Its simulation phase does not
improve; this change targets validation, not model execution.

The larger one-day setup is 6.057s/6.280s (read 2.347s/2.769s, initial validation
3.710s/3.511s), final validation 4.881s/3.909s, publication 1.021s/0.877s,
teardown 0.819s/0.756s and RSS 1,458,200/1,457,984 KiB, effectively unchanged.
Differences outside validation are not attributable solely to this patch.

The 10,000-resident ten-day diagnostic retains every stage job, all 7,132 food
jobs and 21,852 observations. Its total regresses from 145.620s to 147.455s as
simulation changes 129.123s/133.711s under load. Initial validation still falls
4.516s/3.658s and final validation 7.612s/5.738s. Setup is 6.804s/5.999s
(read 2.288s/2.341s), publication 0.905s/0.891s, teardown 1.022s/0.979s and
RSS 1,437,544/1,437,384 KiB, effectively unchanged. No overall speed guarantee
is established. The established day-40 and conflict-world hashes remain unchanged.

A separate release acceptance matrix compares nine inputs with both binaries
(18 native validations), preserving exact exit code, stdout and stderr. It accepts
the unchanged world and a valid whitespace-reencoded archive. It rejects compressed
and raw checksum corruption, gzip CRC damage, trailing compressed data,
checksum-valid invalid delta chains/censuses and altered active-tail byte counts.
Every input remains unchanged. Full responses and hashes are in
`build/replay-validation/validation-matrix.json`; producer/wire portability and
rejection rules remain intact.

The saved-long-world validator matrix is now terminal success. Both production
binaries accept all four actual construction annual checkpoints (days
100/200/300/365) and six actual neighborhood quarter checkpoints (40 through 90),
20 native validations in total. Exact exit code, stdout and stderr match, each
input rehashes to its producer's verified checkpoint hash, and every input remains
unchanged. Full producer/build identities, child durations and responses are in
`build/replay-validation/long-world-validation.json`. This establishes compatible
validator acceptance across these long histories; it does not relabel them as
newly executed model histories. The separate construction quarter remains active,
and broader 435/375 acceptance remains open.

### Completed construction-roster 10,000-resident quarter

The pinned `8f09dd2` / source `07be1d40` day-30-to-90 run is now terminal
success. Unchanged input, all six native-validated checkpoints, the complete
280,658,366-byte final world and every stage job count match the neighborhood
predecessor. All seven publications independently rehash to the controller's
recorded values. Final SHA256 remains
`3e427b139ae3e1a312f599ec859b7c807a2548cd24b9182c3a9b6e09f07a856f`,
preserving the baseline's 9,999 living residents including founding parties.
This quiet quarter does not establish new births or conflict scenarios.

Child total is 1,260.694s versus 1,299.117s previously. Setup is 5.554s
(read 2.029s, initial validation 3.525s), simulation 1,133.672s, checkpoint
validation 82.876s/write 8.843s, final validation 25.115s, publication 1.896s
and teardown 2.486s. Peak RSS is 2,380,216 KiB, effectively unchanged.
Shelter is 14.870s/60 jobs versus 33.897s previously, including sixty lazy
index constructions (0.547s). Exactly 5,332 membership queries are removed,
523,692 to 518,360, matching additional logical derivations (202,549 to 207,881).
Construction proposals/revalidations remain 155,332. These inclusive rows overlap
stage costs; concurrent checks, compilation and other runs prevent isolated or
statistical performance claims.

Provenance is in `build/development-roster/quarter-continuation/result.json`.
No assigned model quarter remains running at this point. The separate replay
validator change has already been checked against completed long-world checkpoints;
new optional activity counters and broader 435/375 acceptance remain open.

### Optional exact activity observations for scaling reports

The existing `--profile-functions` flag now collects bounded aggregate counters
alongside timing rows. Coverage is declared in `functions.counter_scope`: shared
resident decision writes/cache hits, successful frontier choice evaluations and
action lease checks. These are current-run observations rather than reconstructed
history, unique people, completed actions or a world-wide decision census.
Candidate-entry totals retain repeated evaluations and legacy roster multiplicity.
Accepted records retain the source intention flag even when a later effect fails;
cache hits remain separate from fresh records. Capacity refusal observations are
not treated as a durable queue/backlog measurement.

The collector evaluates observation closures only in an active session, avoids
clocks/row allocation/pool traversal when disabled, isolates threads and session
generations, and reports saturation rather than wrapping counts. The default/off
profile shape is unchanged. No diagnostics enter world saves or feed decisions,
random counters, labor, stock, receipts or history. `docs/SimulationRuns.md`
defines each counter and its interpretation limits.

`cargo test --all-targets` passes 267 cases across 45 targets, none ignored, in
215.18s; release passes in 262.43s. Tested/release source fingerprint matches
`3966fec4faad11e21f3d3204bef1813d33ffadcf3c34ee131f215564cebbbbeb`.
Tests cover disabled laziness, overflow, replacement sessions, thread isolation,
exact fresh/cache/pool counts, capacity/duplicate/invalid-index outcomes, and
CLI equality with stage timings on/off. The CLI reports identical counter values
in function-only and combined profiling modes while preserving complete worlds.

All fourteen release executions in `build/activity-counters/` retain unchanged
inputs and complete-world byte equality against the established hashes. The
12-run comparison set includes 100/1,000/10,000-person cases, annual-world one-day
continuation and the actual five-expedition/four-battle scenario. Two further
instrumented 100/1,000-person runs match their uninstrumented worlds; the existing
10,000-person diagnostic provides the third measured scale. Stage jobs and food
observations match the pinned predecessor where compared. Counter arithmetic
checks pass without saturation. No other assigned simulation remains live during
these pairs; ambient load and single observations still limit timing conclusions.

| Actual run | Fresh records / cached reads | Accepted/declined records | Eligible entries | Frontier evaluations | Lease attempts |
|---|---:|---:|---:|---:|---:|
| 100 opening, 30 days |208 / 0|175 / 33|306|615|969|
| 1,000 day 200 to 230 |3,929 / 78|3,234 / 695|5,271|1,737|21,479|
| 10,000 day 30 to 40 |7,056 / 0|6,144 / 912|13,452|17,866|34,167|

These differing populations, dates and horizons are not interchangeable growth or
throughput trials. Location pool entries are 832/14,527/28,404 respectively;
adult-context entries are 416/7,175/14,196. Offered frontier alternatives are
2,050/5,301/54,556, all with positive weights in these particular runs. Every
successful frontier evaluation makes a weighted action draw here. The reports
retain actual zero-weight behavior rather than imputing a draw. None of these
covered lease checks observes a capacity refusal; that does not establish absent
pressure or a zero backlog outside the measured checker.

This feature adds observability, not a speed claim. Pipeline-only before/after
totals are 2.378s/2.381s for the 100-person month, 41.744s/41.881s for the
1,000-person month, 19.912s/20.922s for annual-world one-day continuation and
20.695s/21.000s for the 10,000-person one-day case. The ten-day diagnostic is
115.868s/114.891s. Additional counter-enabled runs take 2.374s and 42.619s at
100 and 1,000 residents; peak RSS is 276,764 and 1,006,964 KiB. The 10,000-person
diagnostic peak is 1,437,632 KiB. Timing, phase costs, build/input identities,
commands, outputs and raw counters remain in `comparisons.json`,
`metrics-results.json` and their profiles. The completed preceding quarter is
recorded above; this diagnostic-only change does not queue redundant model runs.

Coverage remains partial for parent 375: domain-specific choice writers outside
the shared record path, actual pending-work/backlog measures, broader political
acceptance scenarios and workbench presentation still need their own acceptance.
Cards 435/375 remain In Progress; these counts do not imply their completion.

### Native repeated benchmark provenance and activity

The native `benchmark` command now includes the same optional simulation-only
component/counter collector used by `advance`. Each trial starts a fresh session
after setup and closes it before final validation. Stage jobs remain enabled in
all benchmark modes. The off shape stays unchanged and diagnostics never enter
the world. Report version1 and existing fields remain compatible.

Input SHA256 is calculated from the exact buffer parsed, then that buffer is
released before validation/trials. Reports include capabilities build identity,
input byte count, actual start/end dates, and all-location living/retained-record
endpoints. They distinguish read, parse/normalization, input digest, input-buffer
teardown, initial validation including portable bodies, and source teardown.
Per-trial phases additionally expose metadata refresh, registry counting and
output digest. No registry growth is mislabeled as births. Small report/loop
costs are not presented as part of a fictitious complete process total.

`docs/SimulationRuns.md` documents the command and timing boundaries. External
wall/RSS measurements include report publication and process exit. Unlike
`advance`, this command retains a full immutable source alongside a trial clone;
its process peak is not interchangeable with single-world simulation memory.

The integrated Rust gate passes **268 actual cases across45 targets**, none
failed/ignored, in213.76s. Release build passes in264.10s. Tested/release source
fingerprints match
`e6e7b059ead736ffe44255ce1c4ddbf5ec8341ccd7e37be1e140a74acabc17db`.
CLI tests verify provenance, phase fields, all-location population endpoints,
invalid flags before IO, immutable input, repeated-counter reset, profile mode
parity, and equality with a direct `advance` world's serialized body.

Nine sequential release commands each run two independent trials: eighteen
validated final worlds have equal serialized-body digests, output sizes and stage
job counts across the pinned predecessor and both updated profile modes. All
three inputs remain byte-identical. Every updated report's input/build identity
matches independent measurements; profiled counters repeat exactly without
saturation. Reports hash the serialized JSON body, excluding the newline that
`save` adds when publishing a world, so these digests are not file digests.

| Actual input/horizon, two trials each | Previous process seconds | Updated off | Updated profiled | Profiled process peak KiB |
|---|---:|---:|---:|---:|
|100 opening,30 days|4.054|4.228|4.002|354,896|
|1,000 day200 to205|23.725|23.396|23.501|1,684,284|
|10,000 day30 to31|39.997|40.696|40.087|2,869,264|

These are whole command totals including shared validation and two trial cycles,
not per-trial simulation timings. Tests/compilation finished before the pairs;
ordinary desktop load is uncontrolled. This observability change does not claim
a statistical speed or memory improvement. The100-person benchmark intentionally
uses the source's original policy, without the explicit capacity upgrade used in
some earlier `advance` comparisons; cross-command state hashes are not conflated.

All three living/record populations remain100/1,000/10,000 at their endpoints.
Per-trial fresh/cache observations are208/0,804/11 and762/0; frontier evaluations
are615,268 and1,807; lease attempts969,3,579 and3,549. The1,000-person trial sees
two duplicate lease refusals; none of these trials observes a capacity refusal.
These are partial current-hook observations, not a global backlog or political
acceptance proof.

In the profiled10,000-person command, shared read/normalize is2.005s, input digest
0.720s, initial validation2.821s, source teardown0.696s. Trial1 setup is1.062s,
simulation10.412s, final validation3.210s, serialization0.555s, output digest
0.747s and trial teardown0.733s; trial2 has its own measured phases. This makes
previously omitted validation and digest costs visible without changing rules.

Artifacts: `build/benchmark-report/checks.json`, tested/release capabilities,
`comparisons.json`, `executables.json`, `environment.json`, command reports,
raw logs and external process time/RSS files. Pinned predecessor executable SHA
`8efac2bea8cfc55ee0900a3f92c351899d5513119afa99159c24e57c3988d4e7`; updated executable SHA
`d455a82248413d2c799130b359dd282046a7cab85ba191373c4822fbcd8ddd11`.
Cards435/375 remain In Progress for residual scaling, additional decision-hook
coverage, actual backlog and broader political/UI acceptance. No new long model
run is needed to validate this report-only change.

### Municipal-pass citizen candidates by civic home

The completed10,000-resident construction-roster quarter records4,226 ordinary
citizenship queries/31.535s. Repeated electorate checks are a remaining full
population cost even after worker-address indexing: proposals, reform sponsors,
and commit revalidation independently reconstruct current citizens.

A lazy, owned candidate index now groups complete registry identities by resolved
civic home for one municipal pass. It includes children and dead records, then
each query checks current life, age and resolved home for those candidates.
Home resolution preserves physical-settlement precedence, established-household
fallback, mobile-group source and first-match legacy graph rows. The same index
retains graph row positions and reads current row values, avoiding both per-query
graph-index rebuilding and per-candidate linear graph scans in larger towns.
Civic commits
change ballots, resources, controllers and constitutions, but do not create or
move residents, change household addresses or replace/reorder graph site/group
identities.
The index is scoped to that invariant: initialize after reconciliation on the
first actual query, discard before the municipal job returns, never serialize it.

Both proposals and commit revalidation use the same candidate index while
rereading current authority, labor, preferences, wallets, votes and sponsor facts.
Public proposal/commit/citizenship/reform APIs keep their ordinary current-state
queries; other scheduler stages and later jobs do not inherit a cache. An
inactive/completed pass or one without an electorate query does not build it.
Optional components `government.index_citizen_homes` and
`government.citizens_from_home_roster` distinguish construction/query costs from
remaining ordinary citizenship calls. No world counters, random ordering, named
labor, finite assets, refusal reasons or receipts are changed.

The final integrated gate passes272 actual cases across45 targets, none
failed/ignored, in229.98s; release passes in266.02s. Tested/release source matches
`f307500527d76df0d6304800597817581afd706fa33bbed4a7455cd278837b5c`
(84 source files, Rust1.75.0, production thin-LTO/one-codegen-unit release).
The initial candidate implementation also passed its gate, but review found a
per-candidate linear graph lookup cost for large towns; the final row-position
version above received this fresh full gate/build before measurement.

New cases compare scoped and ordinary proposals/commits against all four frozen
source fixtures: charter enactment, contribution and accepted/refused incumbent
reform. They retain full state, source results and duplicate/stale refusals after
current life, age, purse and future labor-day changes. Complete active municipal
passes and next-pass JSON reloads match the ordinary path. Candidate tests cover
physical-settlement/household/group-source precedence, dead/child eligibility,
unknown addresses, duplicate legacy graph rows, changed/reordered addresses and
new arrivals on a rebuilt pass, sparse input and unused lazy contexts. Existing
source-backed compressed-history and scheduler continuation gates remain intact.

All16 release executions in `build/citizen-roster/comparisons.json` pass: pipeline
and detailed modes at100/1,000 residents over30 days, annual-world day365-to366,
10,000-resident day30-to31 and detailed day30-to40, plus the authored conflict
scenario. Every complete saved-world SHA matches the pinned predecessor and,
where specified, the established expected hash. Inputs remain unchanged. Detailed
stage jobs, complete activity counters and food evidence call counts match. Each
removed ordinary citizenship call is accounted for by one indexed query; index
constructions never exceed municipal passes. The authored scenario retains its
five expeditions/four battles; it is not a spontaneous-conflict acceptance claim.

| Diagnostic horizon | Before ordinary citizenship calls/time | After ordinary calls/time | Indexed queries/time | Constructions/time | Municipal pass time before/after |
|---|---:|---:|---:|---:|---:|
|1,000 day200-to230|1,839 /0.939s|713 /0.363s|1,126 /0.006s|30 /0.029s|2.262s /1.707s|
|10,000 day30-to40|417 /2.740s|0 /0s|417 /0.002s|10 /0.114s|3.196s /0.533s|

The100-person opening month makes no citizenship query and constructs no home
index. Unchanged default models, named workers and every action remain active;
no cohort sampling, skipped systems or altered proposal/random ordering is used.
Other public/full query paths remain measurable instead of being mislabeled as
removed. Inclusive components overlap their parent stages.

Pipeline-only process totals before/after are2.417s/2.567s at100 residents,
41.978s/40.890s for the1,000-person month,20.399s/20.845s for annual-world one-day
continuation and21.051s/20.671s for10,000-person one-day continuation. The detailed
10,000-person ten-day run is114.258s/111.474s, simulation102.749s/100.242s and peak
RSS1,437,328/1,437,908KiB. Its setup is4.683s/4.531s (read1.861s/1.777s,
initial validation2.823s/2.754s), final validation4.882s/4.736s,
publication0.834s/0.833s and teardown0.975s/0.985s. No assigned model run or
compilation overlaps these pairs; ordinary desktop load remains uncontrolled.
These single observations support the scoped lookup reduction, not a statistical
whole-cycle speed/memory guarantee. Both faster and slower totals are retained.

Provenance: `builds.json`, tested/release capabilities, `checks.json`, native logs,
raw profiles and RSS files under `build/citizen-roster/`. The pinned predecessor
is the benchmark-report engine/source
`e6e7b059ead736ffe44255ce1c4ddbf5ec8341ccd7e37be1e140a74acabc17db`;
updated executable SHA256 is
`3c6c923b73c0cb21d1b0a68cab0a854ae148703797637044a334599b01cccb5f`.
Actual phase costs are measured, not extrapolated to years. A new matched
1,000-resident year followed by the10,000-resident quarter is assigned separately;
its completion must be checked before claiming long-run acceptance of this index.
Cards435/375 remain In Progress, including residual population scans, decision
coverage/backlog and broader political/UI acceptance.

### Completed civic-home-index annual verification

The pinned88f0538 engine/source
`f307500527d76df0d6304800597817581afd706fa33bbed4a7455cd278837b5c`
completes the actual1,000-resident365-day run. All four validated checkpoints
(day100/200/300/365), the207,502,695-byte final world and every stage job count
match the completed development-roster baseline. Input remains unchanged. An
independent pass rehashes the input, final publication and four checkpoint files
against the controller's recorded digests; all six checks pass. Final SHA256 is
`14bbdff71919a271b67ee1817fd45a75d5130c909051dc5b68e77ba4c37ef338`.
The registry has1,012 living records,12 identities beyond the1,000 founders,
and286 settlements/189 occupied. Parent-linked opening children are not counted
as new identities.

Actual total is471.852s with peak RSS1,714,236KiB. Setup is0.924s
(read0.162s, initial validation0.762s), simulation411.505s, checkpoint
validation34.045s/write3.338s, final validation19.476s, publication1.042s and
teardown1.357s. The run overlaps native debug tests, the atlas-cursor failure
investigation and related inspection, so these are measured costs rather than
isolated throughput guarantees. The older baseline also predates replay-validation
and activity instrumentation changes; do not attribute its full-cycle difference
to civic indexing alone.

Citizenship queries remain14,113 total:7,353 ordinary/4.568s and6,760 indexed/
0.042s. There are326 lazy index constructions/0.408s across365 municipal passes;
municipal processing is18.481s. The earlier baseline made14,113 ordinary queries/
11.048s, with26.624s municipal processing. Named outcomes and complete saved
histories remain identical across the horizon, including new resident identities.

Artifacts are `build/citizen-roster/year-result.json`, `year-independent.json`,
`year-profile.json`, `year-checkpoints/` and the pinned executable. On annual
success the existing controller automatically starts the assigned10,000-resident
day30-to90 quarter. That quarter is live, not yet accepted; preserve session70429
and verify its live handle/process and final six checkpoint comparisons before
claiming completion. The separate atlas durable-cursor bound bug is tracked on437;
this successful annual run publishes completed-day checkpoints and does not prove
its unsupported pre-fix large frozen-roster checkpoints.

### Atlas-sized durable food-roster repair (437)

An independent source review found the remaining256-entry frozen-roster bound in
`scheduler::cursor_errors`. The old atlas partial-day test stopped after57 jobs,
often during crop work before `day_work.settlements` was populated. Changing the
pause to the actual food-stage boundary reproduces `Invalid durable regional
cursor` in the resident-built >256-settlement fixture (89.95s before-fix run).
The pinned88f0538 release also rejects the existing10,000-resident day30 world
when `step --jobs=3049` reaches the693-settlement food opening (7.671s, no output).
Neither reproduction injects sites, residents, food or completed work.

The repaired validator derives the frozen-roster bound from the verified atlas
policy, preserving legacy256 and all sorted identity, completeness, stage/index
and food-cause checks. Invalid/missing/inflated policies cannot grant a larger
bound. This changes checkpoint acceptance only, without advancing state, changing
world formats or weakening model/history rules. Details are in
[AtlasCapacity.md](AtlasCapacity.md). New tests validate opening/first-food-job
checkpoints, serialized continuation and rejection without state/calendar mutation,
including resource identities under an otherwise structurally valid capacity.

`cargo test --all-targets` passes273 actual cases across45 targets, none
failed/ignored, in278.07s. Release passes in365.08s. Tested/release source matches
`551c580c694d449f238ab7a5efd2a712afd88e3b868bb98b247411f2c47211ba`
(84 source files, Rust1.75.0, thin LTO/one codegen unit). Pinned executable SHA is
`72473932eb187b7fed436af213bd509504dc6c2123a68fa7e7202dc240177850`.
The active civic quarter and debug checks overlap compilation/measurements, so
these durations are not isolated throughput comparisons.

All28 native acceptance executions pass with unchanged inputs:11 expected accepts
and17 explicit validation-error exits (not arbitrary nonzero exits). The repaired
release publishes/reloads the actual693-settlement opening and first-meal cursor,
resumes to validated day31, and retains byte-identical legacy one-job output.
Both old/new executables reject eight mutation cases: missing/inflated/wrong-grid
policy, legacy bound, duplicate/omitted roster entry, invalid index and missing
food cause. New source-backed corruption tests also cover invented/resource IDs,
premature stage, malformed roster and malformed cause values.

The initial native harness's raw-SHA assertion correctly exposed a16-byte resumed
file difference. Investigation proves exactly eight1.0-to1 normalizations in the
first family's political/reproductive food observations, matching the existing
load-boundary numeric contract. A diagnostic Rust comparator checks every other
value with strict types, canonical numeric equality, and independent full integrity
decoding for104 compressed block pairs; encodings are identical. No decision,
stock, labor, resident, graph, wildlife or historical-row difference is present.
This is not resumed-file byte equality. Resumed SHA is
`b820d1262388b741a7d0249e0a134fc52e1913318a36946134b268b2d80ca31b`;
new uninterrupted day31 still matches the established SHA
`92d18a78f41057b46569360028018e79939c2451a7f443aaa9eedee5a9e2bcb7`.
The original failed byte assertion is retained, rather than silently relabeled.

Actual opening/first-meal `step` totals are12.467s/11.617s and revalidation is
7.852s/7.955s. Resumed/direct one-day totals are24.926s/25.990s, including setup,
validation, publication and teardown; their complete phase profiles are retained.
Old checkpoint rejection is intentionally faster because it never performs full
validation/publication, so it is not a comparable successful throughput baseline.
Artifacts: `build/atlas-cursor/reproduction.log`, `native-reproduction.json`,
`checks.json`, tested/release capabilities, `acceptance.json`, native command logs,
profiles, retained corrupted inputs and `resumed-state-comparison.json`.
This validator-only change does not assign a redundant long model run. The
separate civic-index quarter uses its immutable88f0538 engine.

### Completed civic-home-index 10,000-resident quarter

The assigned88f0538/source
`f307500527d76df0d6304800597817581afd706fa33bbed4a7455cd278837b5c`
day30-to90 continuation is terminal success. All six validated day40/50/60/70/80/90
checkpoints, complete280,658,366-byte final world and every stage job count match
the completed development-roster baseline. Source input remains unchanged. All
seven publications are independently rehashed against the controller's recorded
values. Final SHA256 is
`3e427b139ae3e1a312f599ec859b7c807a2548cd24b9182c3a9b6e09f07a856f`.
Independent registry inspection finds9,999 living/10,000 retained identities and
1,274 settlements/1,246 occupied, matching the baseline's one death. This remains
a quiet quarter, not evidence for richer conflict or long-term survival scenarios.

Actual total is1,171.215s; peak RSS2,383,648KiB. Setup is4.791s
(read1.975s, initial validation2.815s), simulation1,073.498s, checkpoint
validation61.185s/write8.565s, final validation18.890s, publication1.873s and
teardown2.192s. Native tests/compilation, checkpoint acceptance checks and the
Rust full-state comparator overlap this run; older baseline software also predates
replay-validation/activity changes. These measured phases are not isolated or
statistical full-cycle attribution to civic indexing.

The4,226 citizenship queries are preserved:218 ordinary/1.935s and4,008 indexed/
0.022s, with60 lazy constructions/0.778s. The predecessor made4,226 ordinary
queries/31.535s. Municipal processing is7.540s across60 calls versus38.398s
previously, retaining complete named state/history. All subsequent jobs rebuild
from their own current addresses; no across-day candidate cache is saved.

Artifacts: `build/citizen-roster/quarter-continuation/result.json`,
`independent-final.json`, `population-summary.json`, native profile, checkpoints
and logs. Session70429 has completed successfully; no assigned year/quarter model
run remains live. The atlas durable food-roster repair is independently committed
asfdf86c9 with source551c580c; it changes validation, not this verified model.
Cards435/375 remain open for residual population scans, broader political/scenario
acceptance, decision-hook/backlog coverage and presentation work outside the
current Rust-only scope.

### Physical resident addresses within an uninterrupted food pass

The completed civic-index quarter still records55,907 calls/131.945s in
`residents.physical_members`, nested in55,907 food jobs/321.665s. A complete
registry scan per settlement remains expensive despite sharing each job's roster
between evidence, work and meal observers.

The uninterrupted day executor now owns a lazy complete physical-address index
only during its food stage. It includes all registry identities, including dead
records, children and visitors, with the same sorted registry keys as ordinary
physical queries. Food evidence/eligibility still rereads life, household authority,
current labor, skills, reservations, stocks and meals. Food jobs and the remaining
cross-domain food-stage operations do not move/create people; death synchronization
only updates body life state. Before later stages can move residents or create
identities, the executor drops the index. A direct complete-food-pass call owns
an equivalent local context.

This scope does not cross public job boundaries. Public `process_job`, economic
job and single-settlement food APIs use the ordinary fresh roster path. Full-day
calls have exclusive mutable world access and no external callbacks between their
internal jobs. Starting a new call from a partially saved food phase rebuilds
from its current world; errors and returns discard the local context. No index is
serialized or reused across days, reloads or external calls. The old individual
job path remains an independent execution reference, not a changed fixture rule.

New tests compare complete states, samples and activity counters with that public
reference over multiple days in catchment and legacy food modes. They compare a
reloaded mid-food checkpoint and next day, plus direct complete-food versus
separate settlement calls. Detailed observations assert one construction per
uninterrupted pass, the same number of physical queries, no full physical scans
on the indexed path, and no construction when food support is disabled. Raw index
tests retain children/dead/visitor keys, unknown/sparse addresses and current facts;
new identities/addresses are discovered by a rebuilt context.

The final integrated gate passes277 actual cases across46 targets, none
failed/ignored, in219.30s; release passes in263.36s. Tested/release source matches
`6bb58b2e8caeb3c1bf1e06677c9200fddcfbb4852f76d2ab63f151505ccc7688`
(85 source files, Rust1.75.0, production thin LTO/one codegen unit). The pinned
predecessor is the atlas-cursor engine/source551c580c, with unchanged model rules.
Updated executable SHA256 is
`f9888562f6566d616c75b6785684cf70ff43ce0cceb0aa0a61a8b13f781922e0`.

All18 release executions pass with unchanged inputs and complete saved-world byte
matches: pipeline/detailed100/1,000-resident months, annual-world one-day
continuation,10,000-resident one/ten-day runs, actual mid-food checkpoint resume,
and the authored five-expedition/four-battle scenario. Detailed stage jobs,
complete activity counters and food evidence call counts match. Every old physical
query is accounted for by an indexed query plus any ordinary fallback; index
constructions are bounded by the actual uninterrupted passes, not settlement count.
The real mid-food continuation retains its established raw SHA
`b820d1262388b741a7d0249e0a134fc52e1913318a36946134b268b2d80ca31b`.
This is before/after equality from the same partial input; the earlier comparison
with uninterrupted input still has its documented whole-number encoding difference.

| Actual diagnostic run | Before physical queries/time | Indexed queries/time including construction | Constructions/time nested within query | Food jobs time before/after |
|---|---:|---:|---:|---:|
|1,000 day200-to230|6,673 /0.747s|6,673 /0.024s|30 /0.020s|5.986s /5.148s|
|10,000 day30-to40|7,132 /16.466s|7,132 /0.093s|10 /0.082s|31.556s /10.700s|
|10,000 resumed first-meal checkpoint to31|692 /1.548s|692 /0.007s|1 /0.006s|2.853s /0.944s|

Indexed query timing includes the lazy first construction: do not add the nested
construction row again. No per-settlement full physical scans remain in these
indexed paths; all ordinary public individual jobs still have their fresh-query
behavior. These counts are repeated address queries, not unique residents or
world-wide decision/backlog metrics.

Pipeline-only totals before/after are2.410s/2.362s at100 residents,
40.590s/40.422s for the1,000-person month,21.162s/21.156s for annual-world one-day
continuation and20.591s/18.888s at10,000 residents for one day. The100-person
instrumented pair is slower overall (2.246s/2.431s); its outcome is retained.
The10,000-person ten-day diagnostic totals113.063s/91.829s, simulation101.497s/
80.234s and peak RSS1,437,388/1,437,768KiB. Setup4.563s/4.683s comprises
read1.768s/1.775s and initial validation2.795s/2.908s. Final validation is5.019s/
4.928s, publication0.900s/0.859s and teardown0.945s/1.006s. The actual mid-food
resume takes19.963s/17.912s. These are single observations under ordinary desktop
load; no other assigned model job or compilation overlaps the pairs. They support
the avoided-scan mechanism, not a statistical or universal throughput/memory claim.

Provenance: `build/day-food-index/checks.json`, tested/release capabilities,
`builds.json`, `comparisons.json`, raw command logs/profiles and RSS files.
A new matched1,000-resident year followed by the10,000-resident quarter will be
assigned with this immutable engine. Short comparisons do not prove that horizon;
check their actual completion/checkpoint results before claiming long acceptance.
Cards435/375 remain In Progress for residual costs, decision-hook/backlog coverage
and broader political/scenario/UI acceptance.

### Completed food-address-index annual verification

The pinned83ff7d7 engine/source
`6bb58b2e8caeb3c1bf1e06677c9200fddcfbb4852f76d2ab63f151505ccc7688`
completes the actual1,000-resident365-day run. All four validated checkpoints
(day100/200/300/365), complete207,502,695-byte final world, full activity counters
and every stage job count match the completed civic-index baseline. Input remains
unchanged. Independent rehashing of input, final output and four checkpoints
passes all six checks. Final SHA remains
`14bbdff71919a271b67ee1817fd45a75d5130c909051dc5b68e77ba4c37ef338`;
byte identity retains the baseline's1,012 living records/12 new identities and
286 settlements/189 occupied, including the complete named history.

The67,908 physical-address queries remain67,908 indexed queries, with356 lazy
constructions during365 days (the initial days have no settlement food jobs).
Query time including construction is0.288s, of which0.234s is the nested
construction row. The preceding same-model run made67,908 ordinary scans/8.958s.
Food jobs are73.707s versus86.705s previously. No complete physical query was
skipped or replaced by a population aggregate.

Actual total is450.992s, peak RSS1,713,932KiB. Setup is1.000s
(read0.157s, initial validation0.843s), simulation390.336s, checkpoint
validation33.615s/write3.330s, final validation19.773s, publication1.262s and
teardown1.522s. The run overlaps the next frontier-query investigation, compilation
and tests. These measured phases are not isolated/statistical throughput claims.

Artifacts: `build/day-food-index/year-result.json`, `year-independent.json`,
`year-profile.json`, native logs and four checkpoints. On successful annual
verification the same controller starts the assigned10,000-resident day30-to90
quarter. Session53248 remains live for that quarter; six checkpoint comparisons
and final state are pending. Preserve and verify its actual handle/process before
resuming; do not restart solely from a report/status file. This result proves the
food-index annual horizon, not the newer local frontier-query change or broader
political/scenario/backlog acceptance on435/375.

### Reuse the first current-chunk settlement within an option query

After food-address reuse, the10,000-person day30-to40 diagnostic records35,732
frontier option evaluations/14.032s, nested in24.759s frontier processing. The
option builder repeatedly resolves the identical first exact-chunk settlement
for ruin food/timber/project checks and searching-household arrival/claim checks.
All inputs to one option evaluation are immutable.

That first matching borrowed row is now resolved once per option query. Existing
ruin helpers retain current ownership, eligibility, stock, quote and project
rules; public helper APIs still resolve current graph data on every invocation.
No result survives a query or is reused between choosing and executing an action.
The separate project-ID lookup for reassessment remains separate, as do admission
and community queries with different match predicates. This preserves first-row
legacy duplicates and the source's exact Value chunk equality rather than
silently widening it to canonical numeric equality.

Two new cases assert current option weights, one identical physical lookup,
resource-row skipping, duplicate first-match versus project-ID behavior, numeric
chunk representation, graph reorder and changed stock/ownership on the next call.
The frozen named frontier/admission reference suites still pass unchanged. The
full Rust gate passes279 actual cases across46 targets, none failed/ignored,
in275.55s. Release and matched large-world measurements are recorded after they
complete; this local immutable-query change does not imply broader scenario or
long-horizon acceptance.

The production release passes in362.47s, with tested/release source fingerprint
`74bf9e6e8fb72de39baf57f69119358cfccb3a5202c8ced2ec87246de306956d`
(85 source files, Rust1.75.0, thin LTO/one codegen unit). Pinned executable SHA is
`cab26b2007fc7df31babd7c1fb9d6588b374a552298d06c8ec59b45d23bb7c66`.
Compilation overlaps the preceding food-index quarter; it is not a comparable
isolated build-speed measurement. That quarter finishes before the paired runs.

All18 matched release executions pass with unchanged inputs and complete
saved-world byte equality against83ff7d7/source6bb58b2e. They cover100/1,000-person
months, annual-world day365-to366,10,000-person one/ten-day cases, the actual
first-food-job checkpoint resume and authored five-expedition/four-battle case.
Detailed stage jobs, complete activity counters, food evidence/index observations
and frontier option evaluation counts remain identical. No decisions, repeated
proposal validation, finite stocks, labor or historical rows are skipped.

| Diagnostic horizon | Option evaluations | Option time before/after | Frontier time before/after | Whole process before/after |
|---|---:|---:|---:|---:|
|1,000 day200-to230|3,474|0.517s /0.410s|1.598s /1.506s|39.993s /40.019s|
|10,000 day30-to40|35,732|13.806s /9.837s|24.454s /20.805s|90.687s /88.441s|
|10,000 mid-food resume to31|3,614|3.626s /2.998s|4.906s /4.250s|18.308s /17.497s|

The newly visible lookup row measures94,257 calls/6.854s in the10,000-person
ten-day case, including35,732 option-query lookups and fresh queries elsewhere;
misses count too. Its earlier total is not available because that scope was not
instrumented in the predecessor. Do not infer a removed global-query count from
this new row or sum it with its inclusive parent timings. Remaining searches
outside a single option query are deliberately fresh.

The10,000-person ten-day run has simulation78.987s/76.517s, setup4.596s/4.638s
(read1.741s/1.782s, initial validation2.855s/2.857s), final validation5.165s/5.288s,
publication0.818s/0.859s and teardown0.981s/0.996s. Peak RSS1,437,676/1,437,704KiB
is effectively unchanged. Pipeline-only totals are2.638s/2.432s at100 residents,
40.034s/39.545s at1,000 residents over30days,19.914s/19.530s for annual-world1day
and18.771s/18.337s at10,000 residents for1day. The instrumented1,000-person total
is slightly slower, retained above. These single observations under desktop load
support the avoided repeated lookup, not statistical/universal throughput or
memory claims. No assigned model run or compilation overlaps the pairs.

Artifacts: `build/frontier-site-query/checks.json`, tested/release capabilities,
`builds.json`, `comparisons.json`, native command logs/profiles and RSS files.
The preceding food-index year/quarter evidence remains distinct. A matched year
followed by the10,000-person quarter will use this immutable build; their long
results must be inspected before claiming that horizon for this new source.
Cards435/375 remain In Progress for residual costs, decision-hook/backlog coverage
and broader political/scenario/UI acceptance.

### Completed food-address-index 10,000-resident quarter

The assigned83ff7d7/source6bb58b2e day30-to90 continuation is terminal success.
All six validated day40/50/60/70/80/90 checkpoints, complete280,658,366-byte final
world, full activity counters and every stage job count match the completed
civic-index baseline. Input is unchanged. All seven publications are independently
rehashed against recorded digests. Final SHA remains
`3e427b139ae3e1a312f599ec859b7c807a2548cd24b9182c3a9b6e09f07a856f`;
byte identity retains the baseline's9,999 living/10,000 retained identities and
1,274 settlements/1,246 occupied. This is a quiet quarter, not a broader conflict
or long-term demographic stability proof.

The55,907 physical queries remain55,907 indexed queries, with60 constructions.
Indexed query time including construction is0.646s;0.532s is the nested
construction row. The preceding same-model quarter made55,907 full scans/
131.945s. Food processing is165.244s versus321.665s, preserving all food evidence,
named work, stock, decisions, meals and receipts. New towns/moves/death across
the horizon do not reuse an earlier food pass's address index.

Actual total is1,015.691s with peak RSS2,384,104KiB. Setup is4.729s
(read1.876s, initial validation2.853s), simulation915.119s, checkpoint
validation62.271s/write8.696s, final validation20.227s, publication1.943s and
teardown2.452s. The predecessor total is1,171.215s; this run overlaps frontier
lookup investigation/tests/compilation and publication checks, so full-cycle
attribution is not isolated/statistical and no memory improvement is claimed.

Artifacts: `build/day-food-index/quarter-continuation/result.json`,
`independent-final.json`, native profile, logs and six checkpoints. Session53248
has completed successfully; no food-index year/quarter run remains live. The new
frontier-query build is separately verified on its18 matched short executions;
its own assigned longer results must not be inferred from this older source.
Cards435/375 remain open for residual cost, decision/backlog coverage and broader
political/scenario/UI acceptance.

### Completed frontier-query year and quarter

Both long assignments for `e97565f` (source
`74bf9e6e8fb72de39baf57f69119358cfccb3a5202c8ced2ec87246de306956d`,
release executable
`cab26b2007fc7df31babd7c1fb9d6588b374a552298d06c8ec59b45d23bb7c66`)
are terminal success. Session71424 exited successfully; no frontier-query year or
quarter process remains live. The1000-resident365-day run and actual10000-resident
day30-to90 continuation match their food-address-index predecessors: complete
saved worlds, all four annual/six quarter checkpoints, every stage job count and
full activity counters. Both inputs remain unchanged. The two inputs, two final
worlds and ten checkpoint files were independently rehashed (14 checks), recorded
in `build/frontier-site-query/long-independent.json`.

Annual output remains207,502,695bytes/SHA
`14bbdff71919a271b67ee1817fd45a75d5130c909051dc5b68e77ba4c37ef338`.
The62,950 frontier-option queries are preserved, with measured inclusive option
time12.490s ->10.691s. Total451.151s is essentially unchanged from450.992s; peak
RSS1,714,216KiB. Setup0.974s (read0.163s, initial validation0.810s), simulation
389.614s, checkpoint validation33.798s/write3.317s, final validation20.229s,
publication1.490s and teardown1.566s are reported separately.

Quarter output remains280,658,366bytes/SHA
`3e427b139ae3e1a312f599ec859b7c807a2548cd24b9182c3a9b6e09f07a856f`.
The189,120 frontier-option queries are preserved, with inclusive option time
104.623s ->60.444s. Total959.521s versus1015.691s previously, peak RSS2,384,444KiB.
Setup4.627s (read1.761s, initial validation2.866s), simulation859.402s,
checkpoint validation62.352s/write8.598s, final validation19.926s, publication
2.083s and teardown2.295s are separated. These runs overlap development,
testing and compilation; observations do not establish isolated/statistical
speedups or a memory improvement. Exact state parity retains the previously
verified populations and all decisions, food observations, finite stocks,
labor claims, history, newly founded towns and named identities.

Artifacts are `build/frontier-site-query/year-result.json`,
`quarter-continuation/result.json`, profiles, logs, checkpoints and the independent
hash report. This completes the assigned long verification for this optimization,
not broad political/scenario acceptance or all remaining scaling work on375/435.

### Address candidates during association and civic reform review

The completed frontier-query 10,000-resident quarter measured 18,107 shared
`organizations.available_at` calls / 67.275s. That row includes both association
review and early civic reform, so it must not be attributed entirely to
association work. Both repeatedly materialized location membership through a
whole-population scan.

Association review now lazily builds complete raw-address candidates within one
uninterrupted association pass. It includes every registry key, including dead
identities and children. Each query still checks current life, age, location,
authoritative household membership, labor claims and militia permissions through
the existing worker predicate. Current group locations/status determine which
address candidates are queried; results retain their original sorted/deduplicated
order. No eligibility, preference, selected-person or political-authority result
is cached. Association jobs change membership, consent and labor, not resident
addresses or registry keys. The complete-day scheduler and direct complete-domain
API own separate contexts; public individual jobs remain fresh. No index survives
a stage, public call, saved job or day boundary, including a mid-review resume.

Early civic reform lazily reuses the existing municipal address index only in
its own uninterrupted per-site loop, after initial bill processing. Later civic
institution work owns a separate context. The current shared worker predicate
continues to revalidate claims and household authority at every query.

New inclusive profiling rows are
`organizations.available_from_address_index` (including its nested
`organizations.index_resident_addresses` construction) and
`government.reform_available_from_address_index` (including existing municipal
`government.available_at` and first-query `government.index_locations`). Nested
rows must not be added. Ordinary public queries retain
`organizations.available_at`. Matched diagnostics compare the previous shared
availability query count with the sum of the new indexed and remaining ordinary
queries, as well as complete state, activity counters and stage jobs.

Both ordinary and live `advance` use complete-day execution and receive the
association-pass reuse. `step` retains the source-compatible fresh public-job
behavior. Focused tests compare all public jobs with complete days, including
actual acquaintance activity, current claims and complete compressed history;
separate cases exercise a captured review reload and direct complete-domain API.

Validation for this increment: `cargo test --all-targets` passed 288 actual cases
across 47 targets, zero failures/ignored, in 222.220s. Release build passed in
267.434s. Tested/release source fingerprint is
`8204a3830e79f6a910be0b9d1dfbe3b3292db793bb757c898b463eace6b7bfd2`
(87 source files; Rust 1.75.0; release x86_64 Linux), pinned executable SHA
`ce3586473772431770f56e331f26b4b5a344338383cdd66870404b10ad18176b`.
The matched predecessor is the workload-report executable/source
`fef52f0634791ab201490184038d21464806125248bc27b0d331398a88d17cee`.

All 18 matched native executions are terminal success. All paired inputs and
complete saved outputs match byte for byte; inputs remain unchanged. Diagnostics
retain complete activity counters, every stage job count, food evidence/index
observations, frontier query counts and the total availability query count across
the split labels. All source/output files were independently rehashed and paired
input digests checked. The matrix covers 100/1,000-resident months with diagnostics
off/on, a 1,000-resident annual-world day366 boundary, 10,000-resident day30-to31
and day30-to40, the actual large mid-food checkpoint, and the authored eight-day
conflict (still five expeditions/four battles; not a spontaneous-default proof).
The partial checkpoint's earlier reform stage is absent, not a zero-cost stage.
Its complete output retains the previously documented load-normalization digest
`b820d1262388b741a7d0249e0a134fc52e1913318a36946134b268b2d80ca31b`.

In the 10,000-resident ten-day diagnostic pair, all 2,034 availability queries are
preserved: 1,002 association queries plus 1,032 civic reform queries. Combined
inclusive availability time is 6.163s -> 0.181s, including construction; ten
association constructions account for a nested 0.059s. Membership calls decrease
92,732 -> 90,698 (exactly 2,034 removed scans), while all selected work and saved
state remain identical. Reform jobs remain 290 (3.539s -> 0.263s); association
jobs remain 10,557 (6.576s -> 2.936s). Total is 87.557s -> 81.021s, simulation
76.003s -> 69.120s, peak RSS 1,437,228 -> 1,437,640KiB. New setup is 4.569s
(read 1.773s/initial validation 2.796s), final validation 5.191s, publication
0.934s and teardown 1.065s; checkpoint costs are zero for this short pair.

The 1,000-resident diagnostic month retains 2,820 queries (2,105 association plus
715 civic): availability 0.737s -> 0.189s, total 40.399s -> 40.363s. Without
component clocks total is 40.423s -> 39.827s. Quiet 100-resident throughput is
2.560s -> 2.452s, diagnostic total 2.283s -> 2.508s, with 42 queries costing
0.000600s -> 0.001181s including index overhead. The annual-world one-day total
is 19.904s -> 21.171s; no improvement is claimed there. Large ordinary day31 is
18.410s -> 17.819s. The actual large partial continuation retains 90 availability
queries (0.268s -> 0.00645s), total 17.447s -> 17.140s. These are single pairs,
not statistical or universal throughput/memory guarantees. No other assigned
native model run or compilation overlapped these short pairs; unmeasured external
load and cache effects remain possible.

Artifacts: `build/association-roster/checks.json`, `builds.json`,
`comparisons.json`, `independent-audit.json`, pinned engine, profiles, logs and
complete outputs. These short comparisons do not establish the new build's full
annual/quarter acceptance; cards435/375 retain longer horizons and broader work.

### Completed association-index resident year

The assigned `d02fdb8`/source8204a383 1,000-resident 365-day run is terminal
success. Its complete 207,502,695-byte world, all four day100/200/300/365
checkpoints, every stage job count and full activity counters match the completed
frontier-query baseline. Input is unchanged. The input, final world and four
checkpoints have been independently rehashed in
`build/association-roster/long-independent.json`. Final SHA remains
`14bbdff71919a271b67ee1817fd45a75d5130c909051dc5b68e77ba4c37ef338`, retaining
the baseline's named offspring and population changes across the year.

All 23,092 availability queries are preserved: 15,591 association queries and
7,501 civic reform queries. Combined inclusive time is 6.797s -> 2.344s, including
construction. Actual total446.506s versus451.151s previously; peak RSS1,713,716KiB.
Setup0.985s (read0.167s/initial validation0.818s), simulation385.994s,
checkpoint validation33.626s/write3.719s, final validation18.891s,
publication1.646s and teardown1.481s are separated. Overlapping development,
tests and compilation prevent isolated/statistical or memory improvement claims.

Artifacts: `build/association-roster/year-result.json`, `year-profile.json`,
`year-checkpoints/`, logs and independent hashes. The same session25229 controller
has started its assigned 10,000-resident day30-to90 continuation; that result is
pending and must not be inferred from annual parity. Keep375/435 In Progress.

### Completed association-index 10,000-resident quarter

The assigned source8204a383 day30-to90 continuation is terminal success;
session25229 exited0. Its complete 280,658,366-byte world, all six validated
checkpoints, every stage job count and full activity counters match the completed
frontier-query baseline. Input is unchanged. The input, final world and six
checkpoints were independently rehashed, completing all 14 annual/quarter file
checks in `build/association-roster/long-independent.json`. Final SHA remains
`3e427b139ae3e1a312f599ec859b7c807a2548cd24b9182c3a9b6e09f07a856f`, retaining
the baseline's 9,999 living/10,000 retained identities and 1,274 settlements/
1,246 occupied. No assigned association-index year/quarter process remains live.

All 18,107 availability queries remain: 10,203 association queries and 7,904
civic reform queries. Combined inclusive time is 67.275s -> 1.891s, including
construction. Total904.171s versus959.521s previously; peak RSS2,383,836KiB.
Setup4.646s (read1.751s/initial validation2.896s), simulation796.607s,
checkpoint validation69.046s/write8.549s, final validation20.432s,
publication2.166s and teardown2.460s are reported separately. This run overlapped
inspection development, tests, compilation and final publication checks; these
are observations, not isolated/statistical throughput or memory guarantees.

Artifacts are `build/association-roster/quarter-continuation/result.json`,
profile, logs, six checkpoints and independent hashes. This completes the
assigned long verification for this optimization. Broader political scenarios,
inspection/UI coverage and remaining scale matrix on375/435 remain open.

### Filter selected settlement jobs before allocating unrelated IDs

The corrected10,000-resident day161→180 continuation records38,294 food jobs
(235.733s inside food support) and38,294 settlement-loss jobs (114.524s), within
890.066s of simulation. Both single-settlement execution paths built and sorted
all settlement ID strings before retaining the requested ID. The address index
already avoids repeated full resident scans, but does not remove this graph work.

Each path now applies its selected-ID predicate before allocating strings and
sorting. Complete passes still return every settlement in the same sorted order;
single-site calls keep the same duplicate, missing/sparse-ID and kind filtering
semantics. The original site lookup, all proposal/revalidation/labor/resource
checks and each durable scheduler boundary remain unchanged. No new cache or
saved state is introduced. Existing full/partial/reference tests exercise the
actual operations rather than adding tests that duplicate the selection predicate.

An isolated release probe on the actual day180 graph has2,072 settlements. It
compares every selected output before timing two passes (4,144 calls). Original
selection takes5.135s versus2.264s with early filtering. This is a graph-selection
probe, **not** a simulation-throughput or complete-cycle performance result. The
probe parses the original full export and retains the complete graph; it does not
execute a reduced resident simulation. Artifacts are under
`build/settlement-selection/`.

The frozen candidate passes `cargo test --all-targets`:321 tests across54
actual targets,0 failures/ignored,385.76s. Release build takes416.81s.
Tested/release source is `a79072660ce31fc533773354ad36233589d0251730d0ce6269ed9cd99f30e239`
(92 inputs), executable `6905d9f4a7c023f04ae0eec97577bf8e700ec71893cafc7a6e23da9731f4433c`. The baseline is
committed `eb8e6d2`/source65da588e; its already completed executions and
outputs were rehashed and reused rather than rerunning accepted controls. Each
candidate uses exactly the same input, model switches and profiling/checkpoint
flags as its corresponding control. These are single observations with the
separate pinned annual run live, not isolated/statistical speed guarantees.

| Actual input | Process seconds before → after | Simulation seconds | Food seconds | Loss seconds | Peak RSS KiB before → after |
| --- | --- | --- | --- | --- | --- |
| mature1000 | 9.812 → 10.403 | 0.907 → 0.885 | 0.174 → 0.160 | 0.068 → 0.053 | 879,444 → 879,136 |
| large10000 | 21.392 → 22.352 | 9.696 → 10.023 | 1.139 → 1.227 | 0.278 → 0.128 | 1,473,116 → 1,473,296 |
| partial10000 | 20.738 → 22.344 | 8.927 → 9.578 | 1.130 → 1.095 | 0.277 → 0.155 | 1,473,052 → 1,473,092 |
| mature10000-day180 | 91.954 → 87.272 | 46.043 → 40.835 | 10.967 → 9.426 | 4.608 → 1.851 | 5,484,344 → 5,484,328 |

All four final worlds match complete saved bytes, all stage jobs/function
calls/activity counters, and all applicable same-day checkpoint bytes. Inputs
remain unchanged. The first three controls independently decode and compare all
historical blocks (260/104/104 pairs). For the600MB mature world, exact output
byte equality is followed by a fresh ordinary native reload validation, avoiding
holding two full decoded exports simultaneously. The mature continuation remains
a day180→181 check, not a completed fresh year. Its same2,072 food/loss jobs
produce byte-identical complete history and model state.

The smaller three process totals are slower in these observations; no overall
improvement is claimed there. Mature simulation is46.043s→40.835s, including
food10.967s→9.426s and loss4.608s→1.851s. Other phase fluctuations are not
attributed to ID filtering; process RSS is effectively unchanged. This removes
unnecessary allocation/sorting while preserving every job, not every remaining
full-graph or resident scan. Cards435/375 and the independent fresh-year445
acceptance remain open. Full commands, source/build identities, input/output
checksums, separate cycle phases, counters and RSS are in
`build/settlement-selection/release-acceptance.json`; gate evidence is in
`build/settlement-selection/gate-result.json`.

### Ordinary decision rosters inside a farming operation

Caller tracing identified36 ordinary decision-preparation membership queries in
an actual10,000-person day31 advance. The saved records identify35
`farm_prepare` decisions and one connection decision; the partial checkpoint
entered after farming retains only the connection query. A mature1,000-person
day201 input includes `farm_prepare` and `farm_tend`. These observations support
targeting farming, rather than treating all ordinary queries as one stable phase.

`farming::run_work_stage` now owns a lazy complete physical-address index for its
exclusive mutable-world invocation. Admissions/toolwork finish before this call;
farm work changes plots, kits, food, claims, decisions and history, but does not
create or move people. The index includes all registry keys, even for dead people,
children, visitors and unknown addresses. Shared preparation still reads current
life, household roster authority/multiplicity, age, labor, held-service and other
eligibility. Only addresses are reused. Stale proposals and already cached
decisions avoid unused construction. The operation drops its index on return or
error, before later stages can move residents or create births.

Public individual `farming::commit` continues to query the current world normally,
providing an independent reference and preserving external-edit boundaries. The
optimized complete operation matches that public propose/commit loop through all
four field actions with finite kits/seeds and reloads. This farming-domain
calendar harness is not a complete-world year. Separate current-fact tests cover
warmed candidates with changed life, labor, service and authoritative rosters;
a real saved admissions/toolwork job continues into farming with fresh candidates,
validates complete worlds/history and matches public scheduler jobs into the next
day. New arrivals/registry keys are discovered by new operations. No index is
saved and no cross-day, public-call or reload trust is introduced.


The integrated gate passes331 tests across56 targets,0 failures/ignored, in
671.67s (`cargo test --all-targets -- --test-threads=1`); serial cases share RAM
with the separate resumed annual verification. Release build passes505.94s.
Tested source is `4cf36f505494c9f4a9e45086089590e85dd8e60f602b6437d20772ec266b3167`
(93 inputs), executable `afcd31cf37ff12d7e971ed0deb7c659567d1ff2d0a1ed84951968667051da8f4`.
Interrupted earlier check attempts are preserved and not counted as passes.

Matched release controls reuse rehashed accepted c4d7ddf executions, source
0c0d1381/executable0419b4f9. All three candidate inputs remain unchanged; complete
world and checkpoint bytes, stage jobs, activity and decision counters match.
All old function call counts match except the expected3/35/0 ordinary membership
queries replaced by current-fact roster preparation. Index construction occurs
once for each nonempty farming operation and never for the post-farming partial
resume. Ordinary native reload validation independently passes each complete
candidate, including archive integrity; exact byte equality ties the historical
content to the previously independently decoded controls. A true default advance
with no profiling flags also matches the mature1000 control bytes.

| Actual input | Control process seconds | Candidate pipeline-only seconds | Candidate combined diagnostics seconds | Candidate combined peak RSS KiB | Replaced ordinary queries |
| --- | --- | --- | --- | --- | --- |
| mature1000 day200→201 | 9.778 | 12.161 | 12.245 | 879,692 | 3 |
| large10000 day30→31 | 20.442 | 27.050 | 27.902 | 1,473,416 | 35 |
| partial10000 day30→31 | 20.341 | 26.765 | 25.581 | 1,473,108 | 0 |

These single observations run alongside the separate annual verification; process
totals are slower and establish no overall speedup. The actual full10k operation
replaces35 whole-registry queries with one0.009194s address construction
(35 indexed lookups total0.009261s). RSS is effectively unchanged. The change
removes repeated work without reducing simulated residents or model activity;
remaining scans, history memory and annual acceptance are separate open work.
Full commands, input/build identities, cycle phases, counters and RSS are recorded
in `build/decision-rosters/release-acceptance.json`; the complete gate is recorded
in `build/decision-rosters/gate-result.json`.


### Lossless cold census storage: measured target and reader survey

A bounded-memory streaming inventory of the validated10k day210 export
(SHA `ce879bc0177d8b527fb719a74f25585c08f854bfda09f1f401ddf988b60c9664`)
counts40,499,579 JSON Value cells. The211 plain census snapshots account for
35,112,031 cells and2,308,642,330 of the estimated2,732,286,108 logical payload
bytes (84.5%). The estimate counts Value cells, key headers, key/string bytes;
it excludes tree slack, capacities and allocator overhead. It is neither RSS
nor a promised saving. All resident identity records together contribute about
77.9MB under this formula. The inventory reads the complete762,780,952-byte
input in17.84s/2,580KiB RSS under a512MiB address guard without constructing a
full world. Artifacts are in `build/world-memory/`.

The current reader survey identifies these integration requirements:

- `history::sample` captures replay from the complete new row, appends/replaces
  that row and selects retained census days using neighboring day fields. Keep
  its existing512-row retention policy exactly, including repeated-day updates;
  compaction must not add pruning or change which days survive.
- `history::validate` visits every census row in order, validates its complete
  required fields and date relationships, then validates chronicles/replay. Cold
  storage must reconstruct rows and preserve this error order; it grants no
  model validation trust.
- `conflict::bandit_scouting::retirable_group_ids` reads the latest census's
  `regional_groups` to prove group retirement. Keep the latest row plain and
  current, including its full ownership evidence.
- CLI live advance prints the latest opening census and each newly returned
  sample. Samples must remain full ordinary JSON with all unknown extensions.
- CLI load/save, partial jobs and checkpoints need streaming ingestion/export.
  Compacting only after allocating an entire mature world misses setup's peak.
  Ordinary portable output must contain every original field, never native
  references or envelopes. Incoming JSON must never create trusted references.
- Benchmark clones and serializes whole worlds directly. Inspection-session has
  its own file loader and reload lifecycle. Both require explicit integration;
  merely changing the advance loader is insufficient. Library callers retain an
  ordinary/plain reference path for independent parity tests.

The first foundation is `snapshot_storage::PackedSnapshot`, an opaque immutable
process-local binary representation with gzip compression. It streams encoding,
retains signed/unsigned integer and exact finite float representations (including
integral floats and negative zero), arbitrary JSON fields, key ordering and UTF-8.
Every unpack checks compressed and raw SHA256, lengths, gzip CRC/end, binary
structure and unique ordered keys. It is not the existing canonicalizing portable
archive codec and does not bypass any world validator. Its size/depth budgets
return plain fallback, never new world validity restrictions. Clones share only
immutable compressed bytes. This codec alone is not yet connected to simulation
execution: no engine RSS improvement or completed450 acceptance is claimed.


The intended integration should own cold rows beside the mutable world in a
native document type, rather than trusting references encoded in input JSON.
Streaming input can move each preceding row into typed storage while retaining
the newest complete row. Sampling and validation must explicitly operate on the
combined cold/plain sequence; export must serialize that sequence one row at a
time. An ordinary Value with only the latest row is not a complete export and
must never escape this owner through save, benchmark clone/digest or inspection
reload paths. Any execution context needs checked owner binding, nested-context
rejection and panic/error cleanup; foreign or replaced history must fail or be
rebound explicitly, never silently inherit another document's rows. Clone must
copy the whole document (sharing immutable packed bytes), not only its mutable
Value. This avoids making input-declared envelopes or handles into a second
trusted world format. These ownership and lifecycle changes remain to implement
and test; the plain library implementation remains the independent reference.


The release-optimized history-only scanner reads each entire matched input,
normalizes rows using the existing load rule, packs all but the latest row and
then independently unpacks every cold row. The reexported census array matches
its pre-pack normalized JSON byte hash, including every field. All three runs
finish under a1GiB address guard with zero fallbacks. They do not execute a
simulation, allocate the rest of the world or establish engine RSS savings.

| Actual history input | Census rows / cold rows | Cold gzip bytes | Latest plain JSON bytes | Scanner peak RSS KiB | Whole scan seconds |
| --- | --- | --- | --- | --- | --- |
| 1000 residents, day200 | 201 / 200 | 7,982,445 | 469,766 | 19,140 | 9.71 |
| 10000 residents, day30 | 31 / 30 | 4,089,798 | 1,699,658 | 39,188 | 8.59 |
| 10000 residents, day210 | 211 / 210 | 73,482,350 | 3,991,103 | 151,072 | 106.48 |

Buffered64KiB codec I/O removes an actual prototype cost: compression subsets
are15.333→1.997s,12.535→1.354s and181.352→20.366s respectively, with identical
compressed sizes and normalized array hashes. These are single concurrent
observations, not engine throughput claims. The day210 scan spends61.952s
reading/hashing/normalizing/compressing and calculating its reference digest,
44.429s fully unpacking/verifying/reexporting/hashing, and0.034s in teardown.
The encoded binary payload before compression is964,244,436B across cold rows;
only the73,482,350 compressed bytes are retained, plus metadata/latest plain row.
Raw binary length and logical JSON payload estimates are different quantities.
The checked-in codec uses bounded buffers; the initial unbuffered validation
attempt was deliberately superseded before a pass was claimed. Artifacts and
source/executable/dependency identities are in `build/cold-codec/`, including
`comparison.json`, `buffered/scan-results.json` and the actual scanner sources.


A separate typed-document loader/export prototype now checks the whole export,
not only census rows. Input is streamed into an owned cold sequence and a mutable
Value containing the latest plain census. No references are read from JSON.
Export restores the complete sequence while unpacking one row at a time. Source
world roundtrips, ordinary reference-looking fields, duplicate-key last-wins,
malformed rows,514-row input without pruning, tiny read chunks and whole-document
clones are covered by four compatibility tests (the standalone test executable
also includes the same five codec tests, not nine additional codec cases).
An independent streaming canonical JSON-byte baseline has its own test against
ordinary Value serialization, including numbers, arrays, escapes and Unicode.

| Actual full document | Ordinary text load/export peak RSS KiB | Compact prototype peak RSS KiB | Ordinary / compact process seconds |
| --- | --- | --- | --- |
| 1000 residents, day200 | 841,596 | 232,508 | 7.39 / 17.64 |
| 10000 residents, day30 | 1,541,248 | 927,412 | 8.94 / 14.65 |
| 10000 residents, day210 | not rerun | 991,792 | not rerun / 86.71 |

The two smaller complete normalized exports match the actual ordinary text
loader's byte hashes. The mature export matches an independent full-file streaming
normalization/serialization hash (25.30s/2,832KiB RSS), covering every field;
its ordinary allocating path was deliberately not rerun alongside the integrated
gate. Compact full-document measurements use a3GiB address guard, preserve all
1000/10000 retained person records and all201/31/211 census rows, and have zero
fallbacks. The smaller prototype process totals are slower; no throughput gain
is claimed. These are load/retain/export/digest/teardown measurements, with no
model execution or complete core validation. They establish lossless storage
and memory feasibility, not completion of450 or engine residency/performance.
Ownership/binding, sampling/pruning, full validation, partial/checkpoint and
inspection/benchmark execution integration remain necessary. Commands, source
and executable identities, complete checksums and separate phases are recorded
in `build/cold-codec/document-runs/result.json`; prototype and independent baseline
sources are `build/cold-codec/document.rs` and `canonical_hash.rs`.


The same full-document prototype also roundtrips the last published day240
checkpoint (902,207,022B, SHA
`b49511ae3f17353a0dbfa677cf043ce853b30af19e8da10434c0c1c5b412e142`).
Complete normalized output matches an independent full-file streaming byte hash
`b6d3fae8552ac97178d9328095a90b891b9e676cf395c5cc02f58bb8bfb3673d`.
The compact lifecycle finishes84.00s/1,036,936KiB peak RSS under3GiB; the
independent streaming baseline takes25.58s/2,996KiB under512MiB. All241 census
rows and10000 resident identity records remain present. This still excludes
simulation and full core validation. Evidence is in
`build/cold-codec/document240-runs/result.json`.

The210→365 native verification was interrupted after logging249; its last
published checkpoint is240 and its stderr/time file are empty. The process and
controller were confirmed absent, so no terminal exit code, model invariant
failure, memory failure or completed annual result is inferred. Its original
manifest is preserved and its `interruption-audit.json` records the actual scope.
This is distinct from the source lifecycle fix's earlier real invariant failure.


Codec foundation acceptance: `cargo test --all-targets -j1 -- --test-threads=1`
passes336 tests across56 targets,0 failures/ignored,588.24s, peak2,172,180KiB.
Release build passes394.92s. Tested/release source is
`0c5c21d53c77aea49f2adff96c52d480d6c9458c4447745ee4d0717341ed1c61`
(94 inputs), executable
`930609c2f8ae8e11d69192d2df914fb246d2a326e64b581603f874a9b3c3dca3`.
Earlier superseded/interrupted checks are retained and not counted as passes.

Frozen native release reruns mature1000, full10000 and actual partial10000
advances, both pipeline-only and combined stage/function/caller/validation
profiles, plus a true default1000 advance. All final world/checkpoint bytes,
stage jobs, function calls and activity/decision counters match the rehashed
accepted448 controls. Each combined output also passes fresh ordinary uncached
native reload validation, including archives. Inputs remain unchanged. Combined
process seconds/RSS KiB are9.445/879332,20.002/1473288 and20.060/1472932.
The codec is intentionally not yet invoked by execution, so this is a regression
check, not an engine memory or speed improvement. Full phase accounting,
commands, checksums and provenance are in
`build/cold-codec/native-acceptance/release-acceptance.json`; integrated checks
are in `build/cold-codec/gate-result.json` and `checks-recovered/result.json`.
Card450 stays In Progress for owner/execution integration and full annual
acceptance;435/375/445 also remain open.


### Native owner and CLI integration

Native execution now uses `NativeDocument`: a private mutable world plus immutable
prior census rows, with the latest census left plain. Typed compressed rows are
shared by whole-document clones; no input JSON field creates native references or
validity. Sampling preserves the original replacement/pruning algorithm, including
retention of the first row and newest32. Validation reconstructs each visited cold
row and applies the original census predicate and error order. Scoped owner binding
rejects foreign history/reset, nested execution, invalid clones and poisoned owners;
errors/panics release the active context. Oversized/deep snapshots retain ordinary
values rather than acquire new validity limits. The original library Value path
remains the independent sampler/reference.

CLI advance/step/checkpoint/live/validation/inspection and inspection-session
reload use the complete owner. Benchmark source/trial clones share immutable cold
bytes, hash input streams and encode complete output through a bounded digest
writer, preserving state hashes without a second whole JSON buffer. Profiling
and ownership contracts are documented in `SimulationRuns.md` and `AGENTS.md`.

The frozen integration source
`4a0d5f1ce45331ae64c6399f615d8d2cf0ad5b9339be88dfb245dfb1ea95aaf8`
(95 build inputs), executable
`a80ab5a89325b0e5f79dc31b2c33b88822869f52c4629e451d266ca8dfc95449`,
passes352 tests across57 targets with0 failures/ignored in1160.97s; release
build passes662.63s. Fourteen owner tests include real complete/partial jobs and
reload, foreign/reset/clone/panic/thread lifecycle, corruption, original error
ordering, exact source pruning/runtime numbers, latest-census retirement and a
valid64MiB plain fallback. Two CLI tests compare whole exports, live samples,
checkpoints/partial resume and benchmark hashes with ordinary public kernels.

Matched release1k/full10k/actual partial10k advances pass both pipeline-only and
combined diagnostics, plus true default1k. Complete world/checkpoint bytes, all
old function calls and activity/jobs match rehashed accepted e0b1a9b controls;
new cold store/read scopes are separate. Fresh ordinary old-loader validation
passes each small candidate. The actual mature10k day240 input also completes
241 under the same8GiB address guard on old and new engines, with complete world
and checkpoint bytes, old calls, stage jobs and activity counters equal. Its
output SHA is `1cf1b89b0891f74fd848148e61a75dfaaa2546ff5150ee11a3055a429246163d`.

| Actual input | Ordinary / cold process seconds | Ordinary / cold peak RSS KiB |
| --- | --- | --- |
| mature1000 | 9.445 / 37.375 | 879,332 / 393,820 |
| large10000 | 20.002 / 51.227 | 1,473,288 / 1,091,948 |
| partial10000 | 20.060 / 51.608 | 1,472,932 / 1,091,236 |
| 10000 residents, day240→241 | 233.701 / 305.473 | 7,909,400 / 1,160,188 |

Small controls reuse rehashed accepted prior executions; the mature pair is newly
executed sequentially. These are single observations with host/cache variation,
not statistical speed ratios. Memory is lower, but total runtime regresses. The
mature simulation portion is94.220→45.484s while total233.70→305.47s; cold
input/validation/export costs dominate the remaining tradeoff. At1k, cold census
reconstruction alone takes2.850s initially and3.174/3.125s at checkpoint/final
validation, with4.293/4.582s checkpoint/final writes. No throughput improvement
or completed year is claimed. Extended mature ordinary reload, benchmark and
inspection comparisons continue independently; full calendar acceptance remains
open on450/445/435/375.

All commands, models, hashes, phase/caller/validation profiles and RSS are under
`build/cold-owner/checks/` and `build/cold-owner/acceptance/`;
`gate-result.json`, `acceptance/release-acceptance.json` and
`acceptance/extended-result.json` distinguish completed from active evidence.
Tracked user services retain validation and acceptance status independently of a
tool session. Previous interrupted annual240 continuation logged254 without a
terminal code/new checkpoint; its audit preserves that scope rather than calling
it a model or memory failure.


Extended integration acceptance subsequently completes for the frozen de3859c /
4a0d5f1c executable. The ordinary loader independently validates the mature241
output in61.93s. Two mature10k benchmark trials retain10000 records/9999 living
residents and both match the complete ordinary advance JSON hash without its
transport newline. They agree on stage jobs, calls and activity. The full benchmark
process takes464.51s/2,053,940KiB peak RSS, including source load, two complete
owner clones, both model days, full validation, output hashes and teardown.

Newly executed matched1000-resident benchmarks agree on both trial world hashes,
byte counts, population, work estimates, all old calls/jobs/activity. Ordinary/cold
process times are23.48/37.22s and peak RSS1,663,128/603,716KiB. These are matched
entry points; the memory improvement still has a wall-time cost. Actual1000
inspection workload reports match the ordinary engine; inspection-session preserves
raw source SHA and atomic reload revision2. This completes the extended CLI/owner
boundary checks, not full-calendar acceptance. Complete reports and phase costs
remain in `build/cold-owner/acceptance/extended-result.json`.

A new fresh10000-resident0→365 verification now runs as the tracked user service
`teros-cold-owner-year-20261122.service`, using frozen de3859c /4a0d5f1c and the
same original input SHA0e58809b and8GiB address guard. It is a fresh continuous run,
not a sum of earlier interrupted pieces. Ten-day checkpoints preserve source
sampling and allow prefix comparisons; final completion is followed by an
independent uncached reload. Live progress/provenance are in
`build/cold-owner/fresh10000-year/`. Its result remains pending; later founding
changes in current HEAD are outside this pinned engine's scope.

Two isolated export/hash batching prototypes preserve complete normalized bytes
but show no convincing speed benefit on the measured1k input; they were not
promoted. A separate masked-JSON/exact-float-bits format experiment is private and
not part of the frozen engine or production source. No historical validation rule,
model activity or resident count was reduced to obtain these results.


Follow-up storage experiments (production unchanged)
--------------------------------------------------

The masked-JSON/exact-float-bits experiment now passes11 standalone tests in0.81s.
Besides source-world and exact finite-number round trips, these reject malformed
float counts, absent/excess placeholders, nonfinite bit patterns, duplicate or
unordered keys, trailing JSON, invalid Unicode and gzip CRC corruption with a
recomputed compressed checksum. These tests exercise an isolated prototype, not
Rust model execution or the complete integrated gate.

Three alternating-order1k/day200 load/export pairs retain identical normalized
whole-world hashes, output byte counts, all1000 resident records and201 census
rows. Median measured loading/packing is6.455s for the existing binary format and
5.695s for masked JSON; export/verification/digest is4.842s and4.488s. One binary
export outlier takes14.442s. The existing annual run and compiler activity share
the host, so these observations do not establish an isolated throughput gain.

On actual10k/day240, the complete-document prototype takes135.20s with the
existing binary format and121.03s with masked JSON. Peak RSS is1,036,944KiB and
1,021,688KiB. Export itself is56.366s and57.142s; loading/packing is77.708s and
63.126s. Compressed prior rows occupy89,982,398B and69,989,895B. All complete-world
normalized bytes match; this is document storage only, with no simulation or
world validation. Reports are `build/cold-json/{expanded-result.json,
repeat/result.json}`. The new format remains private and is not promoted: most
of its observed benefit is in packing, while changing the format and decoder
would add compatibility work.

A separate unchanged-binary-format experiment reconstructs from a bounded raw
row buffer with a single whole-row checksum. Its9 standalone storage/document
tests pass0.77s. Alternating1k pairs show no benefit (12.44/11.74s binary,
12.81/12.98s buffered). The mature10k pair takes102.15s binary and116.81s buffered;
CPU time is101.54s and103.03s, with peak RSS1,036,896KiB and1,043,524KiB. Complete
normalized bytes match, but there is no useful speed benefit and more temporary
memory. This experiment is not promoted. Evidence is
`build/cold-slice/{test-result.json,measure/result.json}`.

The subsequent checksum-batching experiment keeps the existing binary format and
streaming policy: a bounded64KiB buffer combines small tag/length writes before
Encoder hashes and compresses them. The existing size/depth fallback and complete
read verification remain unchanged. Its9 standalone storage/document tests pass
0.61s. Two alternating1k pairs take9.70/9.66s binary and9.05/9.23s batched, with
user CPU9.35/9.22s and8.74/8.91s. All full-world hashes/bytes, retained identities,
census rows and compressed sizes match. The mature10k result is103.93s binary
versus101.69s batched; CPU time is102.91s versus100.53s, while loading/packing is
55.648s versus55.507s. This mature pair is too close to establish a packing speed
benefit. These measurements share the host with the annual run and other work.
They cover document loading/export, not model execution or full validation.

The checksum-batching change is undergoing integrated validation. Frozen repaired source3fe0d5c1 /95 build inputs runs the
full gate and release build under
`teros-cold-batch-checks-repaired-20261122.service`. The first gate stops at
`cli_boundary`: two tests replace output by fixed index8, which newer founding
options shifted onto a flag. The preceding release rejects the same malformed
arguments before I/O. Commit8fadfe3 repairs only these test operands by locating
`--output`; all18 CLI boundary tests then pass in10.29s (10.50s process). The
failed gate remains recorded. The next gate reaches `communities_cli` and finds
an independent invalid parent-age default generation; after repairing ages, that
case also exposes the missing saved founding-spacing policy. Commits86f1dce and
3a31fe0 fix these generation defects without changing biological validation or
legacy fixed-four exports. The8 frontier checks,1 default CLI case and6 community
cases pass; complete legacy opening bytes match the preceding release. The newest
full gate uses `--no-fail-fast` to collect all target failures before another
repair. Neither previous failed gate is counted as a pass.

The preceding release binary was verified against exact HEAD source31afd018 and
pinned. The matched native controls advance existing legacy/fixed-four saves;
the newer generation-only repairs are inactive on these entry points. Do not
extend their timing/parity claim to new varied-family generation. The separately tracked acceptance service waits for successful gates,
then compares actual1k and mature10k full worlds/checkpoints, every function call,
stage job and activity counter, storage accounting and ordinary uncached reload
validation under the same8GiB guard. A default1k command is also checked. Results
are pending in
`build/cold-batch/{checks-repaired/result.json,native-acceptance-repaired/result.json}`;
prototype evidence is in `build/cold-batch/{test-result.json,measure/result.json}`.
Do not attribute a native throughput gain before those checks complete.

The fresh frozen de3859c annual run also publishes a day30 checkpoint whose
complete bytes match the ordinary engine prefix: SHA256
`7f211566b32d2f71cbef42e05ab4efeab6bd766e760f57f40857ed24f5cbda98`.
This is a verified prefix, not full365-day acceptance or coverage of newer
founding changes.

The fresh day60 checkpoint also matches the ordinary prefix exactly: SHA256
`99e236895592446c7a0fac007705dda5a0cbe96c3647326b8fefe3db81875916`.
Full-year acceptance remains pending on the pinned de3859c executable.

A read-only summary of the day80 checkpoint, using that pinned annual engine,
reports9,999 living residents and1,166 sites. Inspection completes in12.77s with
663,636KiB peak RSS under a separate3GiB inspection guard. This is a saved-state
summary, not an additional full validation or a completed year; provenance and
checkpoint hash are in `build/cold-owner/fresh10000-year/inspect80-result.json`.

The fresh day90 checkpoint matches the ordinary prefix exactly as well: SHA256
`8278c6e83cd08fd404b3653d96709a549b720f15766b05b88a81b309791a05fd`.

Combined new-default acceptance is queued separately after the native timing
controls, so it cannot compete with their measurements. It uses the repaired
release for16 seeded families and120 ordinary days with varied family sizes,
cooperative founding and local claims all selected through the default CLI.
Opening checks cover exact named headcount, scaled food and biological ancestry;
closing checks cover surviving people, a shared inhabited settlement, finite
housing and an independent fresh-process full validation. There is no forced
admission or altered resource/decision rule. The older annual save and existing
fixed-four community replay do not establish this combination's behavior.
Results are pending in `build/founding-default-acceptance/serial/result.json`
under `teros-founding-default-serial-acceptance-20261122.service`. Its first
waiting controller was intentionally rescheduled before any Rust execution;
that audit is preserved in the parent result, not labeled a model failure.

The repaired source (`3fe0d5c1`) passed the complete Rust all-target gate with
355 tests across 57 targets, zero failures or ignored tests, 825.80 seconds
elapsed and 2,171,316 KiB peak RSS. The gate rechecked all pinned source and
test hashes. The release build subsequently passes in612.23s with1,589,348KiB
peak RSS. Matched native comparisons and combined-default behavior acceptance
continue separately. The summary is in
`build/cold-batch/full-gate-repaired-summary.json`.

The tested source includes the test and founding repairs plus the checksum
batching committed as `c7d7381`. The older frozen annual engine used a separate
source revision.

The repaired release executable has SHA256
`abceddb7b569cac2802c54e58fac905f277c79acd210428ad9a2c9fd959d3e69`,
with source3fe0d5c1 /95 declared build inputs. The first matched native pair uses
actual1000-resident day200 input and advances one full day with a checkpoint,
functions/callers/stages/validation enabled and the unchanged8GiB guard.
Complete world and checkpoint bytes match, as do all calls, jobs, activity and
cold-storage accounting; the original input remains unchanged. The common output
SHA256 is `fe5e6a48795fa13b92aec4f42b5ad459e3d0525bb46bfd32e6a9dcb9e76a0deb`.
A fresh ordinary-loader validation passes in7.79s.

The native1000 pair takes27.60s baseline and27.52s batched, with peak RSS
393,468KiB and393,984KiB. This is no meaningful overall speed difference. Input
loading/packing is4.281s and3.879s, while initial validation is7.216s and7.497s;
all remaining phases are reported too. These are single observations on a shared
host, not an isolated throughput result. Mature10000 controls, ordinary reload
and the truly default command remain pending in
`build/cold-batch/native-acceptance-repaired/result.json`.

The separate frozen de3859c year run reaches a byte-identical ordinary day120
prefix, SHA256
`7244b2db144b837b3927b3646c0c5dc7b589d3a96bf44db04185f71d7f18d5b7`.
Full365-day acceptance remains pending and excludes the newer repaired source.

The mature repaired native pair subsequently matches full world/checkpoint bytes,
all calls/jobs/activity and storage accounting at10k/day240→241. Baseline/batched
processes take333.72/324.85s and peak1,160,652/1,160,520KiB RSS; output SHA256 is
`1cf1b89b0891f74fd848148e61a75dfaaa2546ff5150ee11a3055a429246163d`.
This shared-host pair does not establish a broad throughput gain. The separate
ordinary-loader validation then suffers a journal-confirmed OOM kill, including
its controller, before recording a terminal result. Its old running manifest is
stale: see `native-acceptance-repaired/interruption-audit.json` and the preserved
unit journal. It is not a model failure or a fresh ordinary-validation pass.

The same complete output bytes already passed earlier ordinary validation
(61.92s,7,880,492KiB peak), and that reference is rehashed. A separate recovery
uses a fresh pre-batching native-owner full reload plus the omitted default1k
command under the original8GiB guard. This avoids repeating the large ordinary
allocation while retaining complete model/history validation. Reused ordinary
proof and fresh owner reload must remain separately labeled. Recovery results
are in `build/cold-batch/native-reload-recovery/result.json`.

Combined default behavior acceptance fails despite generation and120-day advance
both exiting0: all90 founders remain alive, but six sites include only four
inhabited towns of3–5 people and no admission requests. This is not acceptance
for shared-community formation. The follow-up must count distinct established
households too, because a single8-person household is not a shared community.
See `build/founding-default-acceptance/serial/failure-analysis.json`.

Follow-up food-stage probes are committed as1e92644. Four focused profiling/index
cases across2 targets pass29.71s including compilation and preserve complete
exports/activity. The older355-test gate applies only to3fe0d5c1; broader tests
and mature diagnostic measurement remain pending. Commit477d77c separately fixes
an inverted travel predicate in approved admission housing demand. Two regressions
fail before that correction; all4 development cases pass afterward0.07s (12.44s
process), including finite four-day construction without adding beds or residents
before completion/entry. This downstream fix alone does not resolve the replay's
zero-request formation issue. The next full gate must cover both follow-ups.

The reload recovery completes: an independent pre-batching native-owner process
fully validates the mature repaired output in130.16s/1,100,556KiB peak RSS. The
unprofiled default1000 command completes20.29s/389,152KiB and matches the complete
profiled output hash. These are fresh owner/default results plus separately reused
ordinary exact-byte evidence; the interrupted ordinary attempt remains OOM.
See `build/cold-batch/native-reload-recovery/result.json` for the distinction.


## Food topology indexing: matched mature-world controls

Rust commit `4bdf62a` (parent `253428d`) shares address-only site, household,
road, scout and physical-resident indexes during one uninterrupted food phase.
Current eligibility, stock, life state, knowledge freshness and road condition
remain live. Public individual food jobs retain the independent scan path;
indexes do not survive job/save/day boundaries. The complete all-target gate
passed 370 cases across 57 targets, zero failed/ignored, in 680.02 seconds.
Release compilation passed in 460.52 seconds with unchanged source hashes.

Matched release controls advanced mature 1,000-person day200 and 10,000-person
day240 inputs by one day, all models enabled, an unchanged 8 GiB address-space
limit, and function/caller/stage/validation profiling enabled. Both sizes produced
identical complete world bytes, stage job counts and work counters. Inputs stayed
unchanged. Fresh parent-executable processes independently validated both outputs
(8.89 and 97.03 seconds respectively).

| Initial population | Parent whole process | Indexed whole process | Parent/indexed peak RSS (KiB) |
| --- | ---: | ---: | ---: |
| 1,000 | 16.71 s | 14.82 s | 390564 / 390080 |
| 10,000 | 204.86 s | 196.76 s | 1161052 / 1160432 |

In the 10,000-person pair, inclusive settlement-food processing fell from
10.8763 to 1.3353 seconds; simulation from 46.5270 to 38.9704 seconds. These are
single paired observations on a shared host, not statistical speed guarantees.
The full process improved only about four percent: input/initial validation
(setup: 96.47 / 94.97 seconds), final validation (29.02 / 29.75 seconds), and
serialization (32.11 / 32.48 seconds) remain substantial costs. The food-stage
ratio must not be presented as whole-application speedup.

Frozen parent executable SHA256:
`b5ed921627c4f06941640a4491a78842a883de62d6dc70798491c1beb504f86f`.
Indexed executable SHA256:
`b1fbae3a6da132ebd8da9e5a49729224a94236c52b6ce9f6e86a7d59d07cb791`.
Complete output hashes: 1,000-person
`fe5e6a48795fa13b92aec4f42b5ad459e3d0525bb46bfd32e6a9dcb9e76a0deb`;
10,000-person
`ec149a88c19c8436a6c9c2fcd709a43c92304f725b66170953e42e77e068e57f`.
Raw measurements, commands, provenance and reload logs are retained under ignored
`build/food-topology-worktree/build/food-topology-controls/`. This narrow parity
result does not establish annual acceptance, default shared founding, or normal
profiling-disabled multi-day throughput.


### Profiling-disabled multi-day follow-up

The same frozen parent253428d and indexed4bdf62a executables also pass complete
matched native cycles without any profiling flags. All models and the original
8 GiB address-space guard stayed enabled. Complete output bytes match at both
horizons, both inputs remain unchanged, and independent fresh parent-executable
processes fully validate both optimized outputs.

| Opening / horizon | Parent whole process | Indexed whole process | Parent/indexed peak RSS (KiB) | Fresh reference reload |
| --- | ---: | ---: | ---: | ---: |
| 1,000-person day200 +30days | 59.17 s | 56.24 s | 405052 / 404752 | 10.33 s |
| 10,000-person day240 +10days | 700.10 s | 597.31 s | 1227096 / 1226960 | 103.83 s |

Output SHA256: 1,000-person
`39677c954a66144e3abfb2f820c2417cea502e251171b596b0bf826cc48bb0cc`;
10,000-person
`7178a1e1187c20abf6ac650d02b97fb9130c5f579121cf95e83bb19e58c085e0`.
The 10,000-person input was the same 902207022-byte day240 checkpoint used in the
profiled one-day comparison, not the separately running fresh annual experiment.

These are single paired observations on a shared host with other work, including
focused test compilation, occurring during portions of the measurement window.
They demonstrate complete normal-mode multi-day parity and observed lower elapsed
time, not a statistical throughput guarantee, annual equivalence or shared-founding
acceptance. Profiler stage/work counters were not collected in this off-mode run;
the earlier one-day profiled comparisons provide that separate evidence. Whole
process times include setup, final validation, serialization and teardown.
Full commands, frozen binary provenance, hashes, time/RSS and fresh reload logs
are under ignored `build/food-default-controls/`; result.json is terminal completed.


## Fresh complete 10,000-resident native-owner year

The original pinned `de3859c` native-owner experiment now completes an
uninterrupted day0-to365 run and a separate fresh-process full validation. This
is not assembled from earlier resumed segments and does not use the current food
index optimization or experimental co-founding code. All enabled models, the
original 8 GiB address-space guard and ten-day/final checkpoint cadence stayed
unchanged. The 31,940,934-byte opening input remains unchanged, SHA256
`0e58809bbc8a32b91f2685bd4b0389accf9e9db69b78aa5b74f5ed0773277abe`.

The advance exits0 in 18,483.03 controller seconds (18,482.04 child elapsed),
peak RSS1,576,760 KiB. All37 checkpoints are published. Complete final export:
1,528,239,735 bytes, SHA256
`74cc6de4fe6abc192edf8ee25f5f786021d34dca53376f875e3a22cb09745a4a`.
The separate pinned-engine validation exits0 in166.92 seconds/1,369,196 KiB.
An additional bounded native inspection exits0 in57.57 seconds/1,214,644 KiB,
reporting day365,10,194 living residents and2,677 total sites. The site count
includes unoccupied sites; the population is a living total, not proof that every
original founder survived.

Source fingerprint:
`4a0d5f1ce45331ae64c6399f615d8d2cf0ad5b9339be88dfb245dfb1ea95aaf8`;
frozen engine SHA256:
`a80ab5a89325b0e5f79dc31b2c33b88822869f52c4629e451d266ca8dfc95449`.
The optional profile reports native total18,481.832 seconds, simulation15,448.548,
checkpoint validation1,467.095, checkpoint writing1,428.179, final validation61.003,
final serialization71.873 and teardown2.069. Checkpoint costs are separate from
simulation. Inclusive stage costs are not extra disjoint components. Larger stage
costs include subsistence3,715.809 seconds, associations2,655.955 and
frontier1,975.776. These old-source measurements guide investigation; they are not
current-release throughput guarantees or a matched annual optimization result.

Native storage retains365 prior rows plus the current row. Packed payload is
163,159,354 bytes,365 cold rows,zero plain fallbacks. This payload count excludes
metadata/current census/allocator overhead and must not be described as RSS.
Ordinary-reference checkpoint byte comparisons are exact at days30,60,90,120,150,
180 and210. No complete ordinary-reference day365 export exists; the fresh final
reload is the native-owner CLI path, not an ordinary Value reference execution.
The original result's independent_acceptance wording incorrectly says ordinary;
its saved command and audit/provenance.json clarify the actual native-owner scope
without rewriting the original manifest.

Evidence is retained under ignored `build/cold-owner/fresh10000-year/`, including
terminal result.json, full profile, all checkpoints and audit/{provenance,summary}
JSON. The service is terminal/exit0. This closes the pending uninterrupted native
year/reload observation, not every storage/scaling-card acceptance item or the
unmodified varied-family shared-founding requirement.

## Shared-agreement registry diagnostic

An experimental instrumentation-only successor, `e10266a`, distinguishes active
V4 founding and household frontier farming from the older V1 profile boolean.
It measures agreement copying, typed decoding and the unchanged strict proof/
resource validation. This source is separate from the installed exit correction
until its own integrated gate and release controls pass.

Three actual DEBUG processes start at the same normal seed42 opening: 128×64 forest
sectors spanning 4096 km, 250 varied households and 1,401 named people, with V4 founding,
frontier farming, local claims, social friction, catchment food and atlas capacity.
Each runs three complete days and freshly validates its output. Before instrumentation,
new source with function diagnostics off, and new source with function/caller/stage/
validation diagnostics on all preserve the input and produce identical complete
saved bytes, SHA256
`8bca7121f7fb87773be0f129f6951a572f12e4c7312c4d55261d12049dad3bc5`.
Native totals are 220.603/217.535/214.936 seconds. These are single observations under
concurrent load, not speedup evidence; this change adds measurements only.

In the instrumented process, 197.451 seconds are simulation, 8.976 setup, 7.036 final
validation, 1.170 serialization and 0.296 teardown. The frontier job accounts for
191.929 simulation seconds. Its measured registry work is:

| Inclusive component | Calls | Seconds |
|---|---:|---:|
|Registry read|2,563|131.236|
|Copy stored JSON, nested in the read|2,563|15.400|
|Decode owned typed records, nested in the read|2,563|37.419|
|Validate proofs and current resource bindings, nested in the read|2,563|78.314|

Those 131.236 seconds are about 66.5% of simulation time. Nested component times overlap
their parent; do not add this table as a total. The repeated loaded-book sizes sum
to 127,571 entries, not 127,571 different pacts or residents. Of 750 household choices,
registry reads nested directly in `frontier.choose` occur 1,462 times and consume
70.775 seconds. Execution still needs its separate current-state checks.

Code inspection finds that a choice queries signed offers while assembling options
and again while attaching the selected action's context, without intervening world
mutation. Reusing that one immutable query's prepared offers is a measured follow-up
candidate. It must preserve actual eligibility, actor-owned farm tools, seeded draw
order, final execution revalidation, named receipts, partial-job continuation and
complete saved output. No such optimization or larger-world speedup is established
by this diagnostic.

Build/source identities, full worlds, profiles, caller edges, commands and process
logs are retained under ignored
`build/cofounding-profile-worktree/build/profile-control/`, including `analysis.json`.
The separate 1,401-person annual experiment subsequently completed on its pinned
earlier source, as recorded below. This three-day DEBUG control itself does not
prove annual survival or release throughput. Profiling flags do not sample
residents or disable model work.


### Prepared-offer reuse with lossless reloads (2026-11-23)

The accepted candidate `a3d966a` combines the immutable-query offer reuse from
`7fae8c4`, opt-in registry diagnostics from `e10266a`, and exact JSON float parsing.
The comparison baseline `d70a77c` applies the identical parsing correction to
`e10266a`, so parser behavior cannot masquerade as an optimization benefit. A
previous unchanged-baseline mature save exposed the problem: parsing an archived
`20.649250000000002` as `20.64925` shortened its chronicle tail by ten bytes.
The correction preserves the original value and integrity checks; it does not
rewrite imported metadata or discard receipts.

Both frozen sources passed their own full all-target gates: candidate 465 cases
across 67 targets in 999.94 seconds, baseline 464/67 in 1,025.76 seconds, with no
failures or ignored cases. Their release builds completed in 525.61 and 516.94
seconds. Candidate runtime source fingerprint (104 inputs) is
`c6935446dcf2ce22436ba3b426847f0da1e5f2c02e4d6af8e8347100931c90a0`;
its pinned release SHA-256 is
`3240ab7e9ec0b96a8af3eda87ef228a498a466f1e0e66541b6962405dd68e7ad`.

Every paired release case preserves complete saved bytes, all stage job counts,
all non-registry function counters, unchanged inputs and fresh-process validation:

| Case | Horizon | Registry reads before / after | Native seconds before / after |
| --- | --- | --- | --- |
| 1,401-person opening | 3 days | 2,563 / 1,824 | 49.476 / 37.050 |
| Annual seed 42 | 365 days | 8,049 / 5,581 | 42.418 / 35.413 |
| Annual seed 43 | 365 days | 6,317 / 4,215 | 17.582 / 15.539 |
| Annual seed 44 | 365 days | 11,107 / 7,858 | 33.228 / 27.858 |
| Actual 1,401-person checkpoint 100 | 3 days | 1,035 / 735 | 49.860 / 37.596 |
| Legacy 1,000-person checkpoint 200 | 30 days | 0 / 0 | 54.458 / 54.396 |

The legacy result also matches the older pinned reference bytes, SHA-256
`39677c954a66144e3abfb2f820c2417cea502e251171b596b0bf826cc48bb0cc`.
This measured compatibility does not imply that arbitrary fractional inputs will
produce identical results under the old inaccurate parser.

Opening setup takes 1.446 / 1.268 seconds (including parse and initial validation),
simulation 46.409 / 34.401, final validation 1.282 / 1.074, serialization/write
0.182 / 0.167, and teardown 0.154 / 0.137. Peak RSS is 332,712 / 333,016 KiB;
no memory improvement is established. Timings are individual sequential pairs
with function/caller/stage/validation diagnostics enabled under changing concurrent
load, not statistical speed guarantees or unprofiled workbench latency. Annual
seed cases use their original smaller populations; the representative 1,401-person
cases retain their actual population and original three-day horizons.

Artifacts and both engines remain under
`build/json-roundtrip-worktree/build/{json-acceptance,exact-parser-offer-controls}`
and `build/exact-json-control-worktree/build/json-acceptance`. The original failed
old-parser matrix is retained separately under
`build/shared-offer-worktree/build/offer-release-controls`. The original failing
mature output freshly validates with the corrected release without rewriting its
bytes. Transient offer ownership ends at the immutable query; every later query,
meal, work reservation, action and deferred foundation still checks current state.


### Completed original 1,401-person annual experiment

The frozen `f1a1f06` release completed all 365 days from the original 250 varied
households in a 128 by 64 forest region spanning 4,096 km. It retains explicit
V4 founding, household farming and catchment food support. The old profile's
`cooperative_founding: false` reports its separate V1 marker, not absence of V4;
its metadata predates the explicit model IDs added by `e10266a`.

Initial population is 1,401; the completed export has 1,409 living residents and
96 sites. Owner-aware inspection finds 372 settled residents across 89 inhabited
sites, nine living nonfounder IDs, and 97 established, 77 camped and 76 searching
household parties. These outcomes demonstrate this run's survival and limited
settlement development, not universal prosperity or freedom from the camp food/
investment trap. The same run had 1,400 living residents at day 300.

The advance takes 8,830.56 seconds wall time, with 8,779.80 seconds of simulation
and 496,732 KiB peak RSS. Setup is 0.955 seconds, final validation 5.888,
serialization/write 6.648 and teardown 0.678; checkpoint validation/write consume
22.523/14.001 seconds. Setup includes initial parsing/validation, and checkpoint
costs are separate from final export. Frontier work dominates at 7,984.52 seconds;
all 365 frontier passes and the other scheduler stages remain enabled. The saved
122,984,316-byte result passes a fresh validation (10.19 seconds) and inspection.
Input hash remains unchanged. Whole output SHA-256 is
`94f66b500fad36b810c9aec57ec25d2da3f8519eac442b5783caf3cd49d8a0ee`.

This is the earlier engine
`71b28aa65e3c02b2a18848528851cde59820bf640f2cf5a04822eabbc9631e9f`,
source fingerprint `bea4749afdfb7a8d84c315a1db24df2cd81b89dd9fb989e85d909a8715280bef`.
It predates the subsequently integrated voluntary-exit, prepared-offer reuse,
exact JSON parsing and V4 local-facts corrections. It is not a current-kernel
annual acceptance or a matched performance comparison. Complete source, commands,
profiles, engine, checkpoints and original worlds remain in
`build/cofounding-compat-worktree/build/new-model-scale/`; read-only outcome reports
are under `build/annual-observations/`. Large exports are inspected through the
complete native owner rather than materializing them in Python.


### Completed accepted-physics baseline before household planning

The accepted `8e2a579` runtime (integrated as `c89f343`) completes the original
1,401-person, 250-varied-household annual input over all 365 days. The forest
region remains 128 by 64 macro sectors spanning 4,096 km, with existing V4
founding, household farming, catchment food and neighborhood rules. No actors,
systems or days are sampled. Household food/work planning is absent from this
engine and input; this is the reference before that explicit policy change.

The final world has 1,407 living residents and 96 sites. Its complete
126,049,361-byte export passes fresh-process validation in 10.86 seconds and
inspection in 4.21 seconds. The original input remains unchanged:

- Input SHA-256: `fb17238f8af12e63a4ada0a0c758d049bdbd278192002754bd806d2471651690`.
- Output SHA-256: `fceb13eb8bd83287e9f85a57215981460c1afd47c13eb3a654310237b88f0736`.
- Pinned release: `e095d976d9ed76397d5de280ecf195e76711db00c092a4bc753e15c20d398fc7`.
- Runtime source fingerprint (104 inputs): `7cf136bfa52e431358f624a1eb307621c573cf26eb4223ca1b4e1b48834d00b4`.

The native command takes 6,541.35 seconds (about 1h49m), with 504,544 KiB peak
RSS (about 493 MiB). The profile separates its full lifecycle:

| Phase | Seconds |
| --- | ---: |
| Setup, including read and initial validation | 0.961 |
| Read/parse within setup | 0.197 |
| Initial validation within setup | 0.764 |
| Simulation | 6,492.846 |
| Four checkpoint validations | 22.127 |
| Checkpoint serialization/writes | 12.809 |
| Final validation | 5.953 |
| Final serialization/write | 5.980 |
| Teardown | 0.663 |

The frontier stage accounts for 5,665.157 seconds across its full 365 passes.
Function/caller, stage and validation profiling remain enabled. Nested component
times are inclusive and must not be summed as independent costs. Setup's read
and initial-validation rows are its components, not additional phases.

This result is distinct from the older `f1a1f06` annual above, which ended with
1,409 living residents under an earlier kernel. Their physics and profiling
settings differ; their elapsed-time difference is not a matched optimization
speedup. The accepted baseline establishes one original-scale reference point,
not the entire 100/1,000/10,000-resident matrix or universal settlement health.
[Card435](https://dashboard.taylorkhomelab.com/tools/kanban?board=8) and #375
remain the acceptance sources for those broader requirements.

The completed controller, immutable pinned engine, source/input guards, complete
worlds, checkpoints and all runtime/validation/RSS profiles remain under
`build/household-planning-baseline/`. Inspect the large output through the complete
native owner; do not materialize the whole export in Python or serialize a
borrowed execution Value that omits older census rows.

### Borrowed founding-registry decoding

The accepted annual profile above identifies a specific remaining cost:

| Inclusive component | Calls | Seconds |
| --- | ---: | ---: |
| Registry load | 81,977 | 4,348.681 |
| Stored JSON copy within load | 81,977 | 1,519.074 |
| Typed decode within load | 81,977 | 1,421.270 |
| Validation within load | 81,977 | 1,407.682 |

These are overlapping nested measurements from the same complete original
1,401-person annual, not separate additions to total runtime. The next isolated
change deserializes the typed owned `Registry` directly from an immutable
borrow of its stored JSON, removing the temporary full JSON-tree clone. It
still decodes owned records and performs all existing schema, world/day,
ballot, commitment, camp-resource and foundation checks on every load. There
is no parsed-registry cache, persisted validity flag, or permission to reuse
older observations. Publication and NativeDocument ownership stay unchanged.

The previous owned `serde_json::from_value` decoder remains an independent
test reference for a real registered/partially consented pact and malformed
schema/numeric/nested proof inputs. Existing authority and native continuation
tests cover later ballots, exclusive commitments, camps and foundations.
The change removes the `cofounding.registry.copy` profiling scope deliberately;
load/decode/validation and records-examined counts should otherwise remain
unchanged on a matched execution. Removing that measured cost does not yet
establish an overall speedup, lower RSS, or annual/planetary performance.

Production card499 tracks targeted and integrated gates, a normal optimized
release, and unchanged-original-input before/after release comparisons with
complete saved bytes, all scheduler jobs, fresh validation, source/build hashes
and phase/RSS measurements. The accepted engine remains installed until those
checks pass. Baseline profiling evidence is retained in
`build/registry-decode-investigation/baseline-costs.json`; isolated candidate
artifacts belong under `build/registry-borrowed-decode-worktree/build/`.
This optimization is independent of the optional household-planning candidate
and cannot change its still-running annual evidence or recovery-choice limits.

Initial targeted validation passes all 63 cases across registry, camp,
foundation, construction and consent targets (2m34.60s including fresh build,
3.73s summed test execution, zero failed/ignored). This includes direct
owned/borrowed strict-codec equivalence; it does not replace the integrated
gate or real-world release measurements tracked on card499.

The first full candidate gate finishes with 467 passed and one failed case
across 67 targets (910.04s). Its function-profiling contract still required the
deliberately removed copy scope on every load. The corrected contract requires
that scope and its caller edges to be absent, keeps equal load/decode/validation
counts, and retains complete profiled/unprofiled output equality and fresh
validation. Both function-profiling cases then pass in 3.49s execution. The first
failed gate and its halted release-comparison record remain preserved under
`build/borrowed-registry-tests/attempt-ea70ced/` in the isolated worktree.
A fresh integrated gate and normal release are still required; this is a test
contract correction and changes no runtime source fingerprint.

The corrected `19c7865` slice passes its full 468-case/67-target gate with zero
failed/ignored cases in 677.28s and its normal release build in 569.34s. Pinned
release SHA-256 is `391acc241e470035198747f7dee92d6c27fb098fec826e2e80d4f97e0fb5e89e`;
104-input source fingerprint is
`e5970f0993961ab630d9d8cbcaae4a393ac3e0c9d967a0c20f115c1c99069d04`.

The original immutable 1,401-person checkpoint100
(`d74f9d05217adb93bb82d70b31ea42b089062fa4ce850181c2a2cbf816bdd496`)
then runs thirty complete actual days on independently pinned accepted and
candidate releases, without sampling actors or jobs. Both freshly validate,
end at 1,400 living residents/67 sites, and preserve all stage-job counts,
function counters and remaining function-component call counts. Exactly 7,246
redundant copy-component calls disappear; all 7,246 load/decode/validation calls
remain. The input hash is unchanged. All three complete checkpoint files match:

| Day | Complete saved bytes | SHA-256 |
|---|---:|---|
| 110 | 57,622,826 | `29b30c7f6f79de3273fbb7f0c9160b012033a3716eee7f7e27d711b7f77e3246` |
| 120 | 59,251,261 | `f310e3c486361a698b1c70a025d8888db9d33061f18f400ac14ae3a2239be161` |
| 130 | 44,649,020 | `79a27b96e40d7ad2d9f8b92ebc87dc1f32cd000291eddd6384d1ac63f2fb19a5` |

The last checkpoint and complete final export have the same hash in both runs.
This compares the complete native owner, including older census, not a borrowed
execution tree. Per-component counters and complete byte equality remain
separate from elapsed-time observations:

| Observed measurement | Accepted | Candidate |
|---|---:|---:|
| Native total seconds | 595.408 | 526.926 |
| Simulation seconds | 574.368 | 506.704 |
| Setup seconds | 3.587 | 3.380 |
| Checkpoint validation seconds | 7.814 | 7.316 |
| Checkpoint writes seconds | 5.139 | 4.861 |
| Final validation seconds | 2.627 | 2.498 |
| Final serialization/write seconds | 1.605 | 1.879 |
| Teardown seconds | 0.260 | 0.280 |
| Registry load seconds, inclusive | 397.120 | 358.612 |
| Registry copy seconds, within load | 120.532 | absent |
| Registry decode seconds, within load | 128.432 | 225.487 |
| Registry validation seconds, within load | 148.104 | 133.080 |
| Peak RSS KiB | 485,796 | 488,664 |

Borrowed decoding still allocates owned records and nested evidence, so some
work moves into the decode measurement. Removing the copy scope does not remove
its entire former elapsed time from the program. This one pair ran amid changing
concurrent development/simulation load; it is not a statistical, quiet-run or
annual speedup claim, and there is no measured RSS reduction. The broader
100/1,000/10,000-resident matrix and original annual outcomes remain separate.
No physics, militia authority check, survival policy or resource rule changes.

The complete corrected gate, pinned release, source guards, matched outputs,
fresh validations, function/caller and phase/RSS profiles, and separately
rehashed checkpoint parity are retained under
`build/registry-borrowed-decode-worktree/build/borrowed-registry-tests/` in
`gate-r2-result.json`, `release-engine-r2`, and `original-mature-comparison-r2/`.
The completed gate and comparison services are inactive with MainPID zero.


### Subsequent accepted planning and clock source

The accepted borrowed registry decoder remains in the subsequent
[planning and clock release](PlanningAdoption.md), now on main and placed at the
workbench's default Rust engine path. That report identifies its exact binary
and source hashes, 523-case own gate and full original planning-year acceptance.
The earlier391acc registry-only artifact remains preserved as historical measured
evidence. Later recovery and performance candidates retain separate engines and
acceptance; they have not been installed by this adoption.


The subsequent [accepted history ownership port](HistoryOwnershipAdoption.md#accepted-core-release-and-installation)
is now on main and installed after its own525-case/74-target gate and all eight
complete exact-output controls. It does not include recovery or camp-observation
changes. Mixed per-workload timings and placement evidence are documented there.
