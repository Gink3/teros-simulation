# Recovery event validation reuse

This Rust-only candidate restores immutable event-block proof eligibility when a
world declares the supported recovery model. It is isolated from experimental
food sharing and is not installed on main pending the acceptance on Teros card508.

The generic replay candidate requires six codec fields, including `days`, when
passed a world context. Ordinary event blocks have five fields. Passing the
recovery declaration through that replay argument therefore caused a full decode
on every validation, even after the same block had passed full validation.

The event-specific candidate retains the ordinary event codec shape, hashes the
actual block bytes and metadata, and separately binds the recovery declaration
under a domain-separated digest. No-recovery keys are unchanged. Extended or
unproved blocks fall back to full validation. Existing cache limits, error/reset
behavior and native ownership remain intact. Live time, index, ordering, reserves
and permissions still undergo their existing validation. No resident decision,
resource rule, RNG counter or history outcome changes.

The regression reproduces absent event proofs on otherwise valid accepted
history before the fix. Natural R16 integration coverage compares cold and warm
validation, corrupts model declarations, payloads, indexes and current settlement
reserves, and checks exact errors and unchanged complete document bytes. A second
case resumes actual partial jobs and reloads the complete native document against
the independent ordinary representation.

Two failed test attempts are retained under ignored
`build/core-event-proof-tests/`: the first mutated a frontier party field that
the cold validator accepted; the second required a settlement before this natural
fixture had founded one. The fixture now waits within a bounded limit for an
actual resident-founded settlement, without manufacturing sites or forcing
choices, before corrupting its existing authoritative `food_reserve`.

Focused native integration: **2 passed, 0 failed**, 89.39 seconds. The original
red eligibility regression failed as expected before the fix and passed afterward
(1 case, 1.12 seconds). The current all-target no-fail-fast gate now passes **619 cases across84 targets
(83 nonempty), zero failed or ignored**, in1019.77 seconds including compilation.
Raw test-result rows and the complete236-file frozen manifest were independently
rechecked; this is not release acceptance. Failed attempts and the frozen complete source manifest remain
available in the ignored evidence directory.

Release acceptance remains pending. It requires the complete all-target gate,
matched full controls, the original 1,401-resident active month, complete mature
and opening saved-year validation/publication/reload comparisons, and preserved
invalid-history refusal. Smaller fixtures do not establish long-run performance.
The separate food-sharing annual trials remain unchanged and mandatory for their
own feature acceptance. Reference Teros/Python/Godot sources remain unchanged.

## Frozen release review

Candidate `4c036ee` differs from accepted main `ac92b12` in only the two Rust
validation files, this document and the native integration test. The complete
236-file source/data/build/test/example manifest is
`03b53371a8c526bdd145a1ddf3e37200faccb4fa11c7e733844db5a29af04ed6`.

The prepared 20-case protocol preserves all 16 controls' exact inputs, flags and
horizons; adds the original 1,401-resident mature world's 30-day active R16 month
with checkpoints every ten days; and compares reference, ordinary publication
and reused terminal publication on three complete saved worlds. Each saved-world
output also undergoes a further actual day through native reload. Protocol SHA256:
`b8ca86c4d515be0ea907949f862db41f9df02a0c3404e15c0d93d15a12dd3c55`.
The immutable accepted reference binary is
`899a29b37c6a33ef5bef61b3507827fcfa909db17043347161ef02956f483a9d`.

`build/core-event-proof-release/preflight-review.json` confirms this contract;
it does not establish completed trials. The independent `review_completed.py`
recomputes complete output/checkpoint hashes, source/build/gate identity,
inspection summaries, actual jobs and model counters, reload outputs, publication
accounting, memory measurements and invalid-history refusal from raw artifacts.
It refuses incomplete runs. Its frozen input registry SHA256 is
`3eb19fdb151c13cefd1e71296e80bcf2f8fb7537a8c18f1bda7485792cfdad38`.
Only Rust reads the simulation documents; the reviewer parses bounded derived
reports and streams file hashes. All evidence paths are ignored build artifacts.


The accepted-core gate result SHA256 is
`05a9e86601f5dd7dc855b06668700fbe41c831c8b94024b0ee067e7d1ee30b80`.
Raw logs and the independent source review are in
`build/core-event-proof-tests/`. The normal release verification has completed
from the frozen tested sources; its resulting pinned engine is now running the
prepared release comparisons. No candidate is installed on main. Full20-case
release acceptance and the separate original food-aid annuals remain pending.


Normal locked release verification passed (582.50s; initial prebuild648.54s is
retained separately). The actual candidate executable SHA256 is
`c4fcbe14f5918fb22ad54cb65c26d52e3eb64b22552a096845e1ea204dce11bc`,
core fingerprint `2b96a52fd2f648ba6a4f7742d64237b4557071ffcc04ef2747da13aa36eea906`
(115 source/build inputs). Independent release review rechecked binary hashes,
actual capabilities, complete tested manifest, successful gate binding and frozen
protocol/reviewer scripts. Its artifact is
`build/core-event-proof-release/release-source-review.json`
(SHA256`d002cb8047fb9b06e32afa2c2558609964a14cd05c52663b1de8f7af4af9f1c9`).
The full pin artifact SHA256 is
`a4522ef0cd98c047049a3c4d9f9e6a2bd984d2d09039dce62fc7da21e305c014`.
These provenance checks permit the planned trials to start; they do not establish
completed release acceptance or a speedup. All20 cases remain mandatory before
adoption, and main remains unchanged.


The first two complete matched pairs independently pass: `control-legacy1000`
(all30 days/1,000 residents) and `control-cooperative-v1` (all120 days). Complete
outputs, every checkpoint, initial/final summaries, all stage jobs and model
function counters match the immutable accepted reference and their preserved
expected output hashes. Both final outputs pass fresh complete validation.
The independent partial review retains the original20-case protocol,619-case
gate and frozen source/build bindings;18 cases plus the negative matrix remain
pending. This is not release acceptance or a measured recovery-mode speedup.

The review reads a frozen runner-result snapshot, preserving its referenced
bytes while the live controller continues; the final full reviewer remains
unchanged. Retained evidence: `build/core-event-proof-release/first-two-control-`
`review.json`, `first-two-control-result.json` and `first-two-control-reviewer.py`.
The review SHA256 is
`80c7e1d28b2875ca624febfbfa9ea0a7841efb2baaca17f1b5a5079ae0519f47`.
All original food-aid horizons remain separate and unchanged; main is not updated.


Subsequent partial review now verifies **5/20** complete positive pairs, including
the original1,401-person day100+30 control with all original actors. Both engines
end at day130 with1400 living residents and67 sites; the same death and complete
history are preserved. Whole saved outputs, every checkpoint, all summaries,
actual jobs and model counters match the accepted reference and preserved output
hashes. Fresh full validation passes on both outputs. This supersedes the earlier
two-case pending count; the original20-case contract remains unchanged.

| Complete control | Reference advance s | Candidate advance s | Reference/candidate peak RSS KiB |
| --- | --- | --- | --- |
| control-legacy1000 | 65.90 | 66.96 | 410980/410824 |
| control-cooperative-v1 | 2.83 | 2.85 | 64916/64824 |
| control-v4-seed42-off | 35.86 | 38.06 | 71040/70896 |
| control-v4-seed42-on | 39.00 | 39.37 | 72604/72608 |
| control-original1401-off | 518.07 | 521.53 | 446524/446120 |

Retain the slightly slower default-mode observations. These concurrent whole
command measurements do not establish a causal regression or a recovery-mode
speedup. In the original-population control, simulation itself takes504.37/508.41s;
checkpoint validation3.11/2.92s and final validation2.99/2.73s are separately
accounted. Remaining recovery controls, original active R16 month, complete
saved-year publication/reload cases and invalid-history checks are still pending.
The independent food-aid annuals remain mandatory and unchanged.

Frozen evidence: `build/core-event-proof-release/first-five-control-review.json`
(SHA256`6a35e93ebe4e0cde7ec493a22c44ab1d21d8f0c1a31e2b931fb439ff8f2b315e`)
and `first-five-control-result.json` (SHA256`dc2ad877939dd795b1ba3df1e02c69925b191a58b5f08f330021a936a62919a9`).
The partial reviewer remains separate from the unchanged strict final reviewer.
This evidence does not authorize installation; main remainsac92b12.


The first full R16 recovery-year pair now independently passes, bringing the
partial matrix to **6/20**. All365 days and original seed42 actors are retained;
complete outputs/checkpoints and every job/model counter match the immutable
accepted reference and preserved output hash. Both outputs pass fresh full
validation. This verifies actual eligibility in a natural accepted-mode run:
reference retains0 event proofs, candidate139 (both11 replay proofs).

| R16 seed42 full-year measure | Reference | Candidate |
| --- | --- | --- |
| Whole advance s | 106.67 | 92.30 |
| Simulation s | 81.34 | 79.19 |
| Four checkpoint validations s | 18.10 | 8.92 |
| Final validation s | 5.46 | 2.37 |
| Checkpoint decoded blocks | 1255 | 568 |
| Final decoded blocks | 420 | 142 |
| Checkpoint reused header rows | 1504 | 40199 |
| Final reused header rows | 704 | 16506 |
| Final header payload bytes | 14080 | 140496 |
| Peak process RSS KiB | 130392 | 130352 |

Proof payload bytes exclude map/Arc/allocator overhead. Current resident checks
still examine the same361 records across the four checkpoints and91 at final.
These concurrent single observations retain full pipeline/setup/save/teardown
costs; they do not establish a universal or isolated speedup. Earlier slightly
slower default-mode observations remain in the preceding table. No model or
survival rule changes accompany the validation optimization.

Frozen six-case review:
`build/core-event-proof-release/first-six-control-review.json`
(SHA256`e8328d25515c659cb96778f1ab7bdaf7fac892e9980470a320a1834bc71fedb3`),
raw snapshot `first-six-control-result.json`
(SHA256`ba2d243e3c8958377e8c4c55eb4e4129a084dc881b5d5ce6dc83b0cd7341ca24`).
Fourteen positives plus the negative matrix remain pending, including further
recovery scales/seeds and the original active month and saved-year cases. This
is not adoption or completion of the independent food-aid annual trials.


Independent review now passes **8/20** positive pairs, completing all three full
seed42 recovery scales R16/R64/R256. Each retains all365 days, original actors,
whole output/checkpoint equality, actual jobs/model counters and successful fresh
full validation. All three candidates retain139 actual event proofs versus0 in
their accepted references; each retains11 replay proofs and140496 header payload
bytes (allocator/map/Arc overhead excluded). The8192 combined-kind limit is not
a resident/job/history sampling limit; each kind remains capped at4096 blocks.

| Complete seed42 scale | Whole advance ref/candidate s | Four checkpoints ref/candidate s | Final validation ref/candidate s | Peak RSS ref/candidate KiB |
| --- | --- | --- | --- | --- |
| R16 | 106.67/92.30 | 18.10/8.92 | 5.46/2.37 | 130392/130352 |
| R64 | 104.80/92.06 | 16.78/8.65 | 5.66/2.33 | 130416/130264 |
| R256 | 103.20/92.56 | 17.07/8.73 | 5.62/2.29 | 130368/130252 |

These are concurrent descriptive measurements, not repeated isolated benchmarks
or independent seed evidence. Keep the slower defaults and full phase costs from
earlier reports. Twelve positives and the invalid-history matrix remain pending,
including seeds43/44, the original active R16 month and the complete saved-year
publication/reload cases. Separate food-aid annual acceptance is unchanged.

Frozen eight-case review: `build/core-event-proof-release/first-eight-control-review.json`
(SHA256`fca709e89ba58bfced8f1bed82b97f43843feb188c2dfbedfa3793f69877ea19`)
and raw snapshot `first-eight-control-result.json`
(SHA256`04aa2e09cd1d730663abb072ea5815a9f44e37126f482e9af8c1fe12cd0eae9e`).
No source/binary/protocol change or main installation accompanies this evidence.


Independent review now verifies **12/20** complete positive pairs: all required
seed42 and seed43 controls, including all six full365-day recovery years at
R16/R64/R256. Every complete output/checkpoint, actual job/model counter and
fresh full validation matches the immutable accepted reference and preserved
expected output hashes. The seed43 recovery candidates retain140 event proofs
versus0 in reference; their current resident checks still run.

| Additional seed43 control | Whole advance ref/candidate s | Four checkpoints ref/candidate s | Final ref/candidate s | Peak RSS ref/candidate KiB |
| --- | --- | --- | --- | --- |
| control-seed43-food-work-only | 19.33/20.03 | 0.86/0.89 | 0.29/0.33 | 70148/70176 |
| control-seed43-scale16 | 77.17/67.79 | 15.57/8.54 | 5.60/2.84 | 122620/122708 |
| control-seed43-scale64 | 78.35/64.75 | 16.77/8.02 | 5.34/2.41 | 122660/122600 |
| control-seed43-scale256 | 75.74/62.68 | 15.59/7.95 | 5.55/2.18 | 122912/122648 |

Retain the slower H1-only observation alongside the improved recovery-mode
observations. These are concurrent descriptive comparisons, not repeated isolated
benchmarks or a universal speed guarantee. Eight positives plus invalid-history
checks remain pending: seed44 controls, the original active R16 month and all
complete saved-year publication/reload cases. Independent food-aid original
annual acceptance remains required and unchanged.

Frozen twelve-case review:
`build/core-event-proof-release/first-twelve-control-review.json`
(SHA256`a752dab3696db5ce6437009640617a5acfd70f9ee5486a9ae49a06f9676198b0`)
and raw snapshot `first-twelve-control-result.json`
(SHA256`214307c595373a4b913e3b6d05d87a998ea8b8b98d18cba45eac7afec43a89e6`).
The619-case gate, source/binary/protocol and strict final reviewer remain unchanged.
Main remainsac92b12, with no candidate installation implied by this partial report.
