# Household-owned camp farming

The Rust-only experimental generation option `--frontier-farming=household_v1`
lets resident farmers cultivate fields before their camp becomes a town. It is
independent of `--founding-communities=cofounding_v4`. Existing saves and defaults
retain their previous behavior. Activation requires actual founding households,
catchment food support and a completed-day boundary; missing or unsupported model
state stops execution rather than falling back to a reduced simulation.

Farmers use their declared personal hoe, durability and seed. Their named daily
choice must select the actual skilled worker; a household speaker cannot appoint
another person's kit. Work shares the ordinary labor reservations and fatigue
budget. Hunger keeps foraging, rest and an available ripe harvest in consideration;
harvest executes before that household's meal. Crops cannot produce food just
because a camp needs provisions.

Camp and established farming use the same crop arithmetic and independent
seed/biomass/owner-ledger checks: two preparation person-days, four seeds per
sowing, the existing climate and hemisphere-dependent sowing season, ninety days
to maturity, up to four tending actions at fourteen-day intervals and thirty days
to harvest ripe grain. Untended crops yield less; unharvested crops spoil. Hoe
uses, planted/recovered/lost seed, biomass, actual harvested food and labor remain
conserved. The existing two-field owner/eight-field local limits are retained;
this feature does not redesign those limits or agronomy.

`society.frontier.farming` records the model version, activation day and coordinate
parcels. Each parcel retains its actual plots, named allocations, harvest receipts
and later settlement transfers. No provisional settlement or graph node is
invented. Plots remain at their coordinates when their owner leaves. Maturity and
spoilage name the owner and refer back to the real sowing decision. Actual harvests
increase only the owner's household food, with a named work receipt, biomass
conversion, paired carried-stock values and cumulative `frontier_harvested_food`
ledger. Independent validation checks those receipts and prefixes.

When a real founding/admission action establishes the owner at the same location,
fields can move into that town's ordinary field registry, preserving IDs, owners,
crop state and all cumulative production. The parcel retains the transfer. This
is a change of administration at the same physical location, not transport of
land or a second harvest. Foreign fields are not appropriated. Fields that cannot
fit the existing local field limit remain owned at their original coordinates;
more sophisticated estate recovery and land-rights decisions remain future work.
Both frontier and settled fields contribute to each farmer's existing kit/seed/
production conservation checks. Historical native census rows remain owned and
serialized by the complete `NativeDocument`.

## Observed natural runs

Frozen source `f1a1f06` passes the integrated all-target no-fail-fast gate:
460 tests across 67 targets, no failures or ignored tests, 764.77 seconds; all tracked
source hashes remained unchanged. Three fixed normal CLI controls generated
8×8 forest regions spanning 512 km with 16 varied families and the two explicit
optional models. Default local claims, social friction and atlas policy stayed
active. No actor weights, requirements or starting resources were changed.

| Seed | Starting people | Alive at 365 | New living children | Shared camps ever established | Shared towns founded | Food harvested while camped |
|---:|---:|---:|---:|---:|---:|---:|
|42|90|91|1|1|1|171|
|43|93|93|0|0|0|0|
|44|98|98|0|1|0|0|

Seed42's Elin Fernley founds Mosswood on day 182 with 11 existing residents,
12 constructed housing places and 172 food. At365 it has 11 residents, condition 100,
148 food and growing status. Its fields preserve their frontier IDs and owners.
The earlier V4-only day120 control had finished shelters but only 18 food against
the 44-food founding requirement. Actual cultivated biomass supplied provisions;
the founding requirement and actor weights were not relaxed. Seeds43/44 establish
that proposal/camp activity does not guarantee a town. Zero frontier harvest is
reported as zero rather than inferred from field allocations.

All three annual outputs pass fresh-process native validation. Resuming each
actual day 200 checkpoint for 165 days also validates and matches the complete
uninterrupted decoded world, including independently verified compressed blocks.
Full file hashes differ: a separate recursive type audit finds only 16/27/17
pre-checkpoint wildlife option weights stored as whole floats versus integers
(for example 18.0 versus 18). This follows existing import-boundary normalization;
no other decoded value or type differs. No output is rounded, trimmed or excluded.
Actual native partial-job tests separately compare the complete output with an
independent ordinary reader starting from the same portable input boundary.

An additional seed42 day365→366 diagnostic enables stage, function and validation
profiling and compares with a separate unprofiled run. Complete output bytes match,
the input remains unchanged and fresh validation passes. Its 366 prior census rows
use 1,299,381 compressed payload bytes and zero plain fallback rows. Payload size
excludes metadata, current census and allocator overhead; it is not process RSS.
The DEBUG native 10.367 seconds comprise setup 5.697 (read 3.546/initial validation 2.151),
simulation 0.706, final validation 1.780, write 2.109 and teardown 0.073. These one-run
DEBUG diagnostics do not establish release throughput or large-population scaling.

Artifacts are under ignored `build/cofounding-compat-worktree/build/`:
`combined-gate/`, `multiseed-debug/seed-{42,43,44}/` (inputs, annual outputs,
checkpoints, resume results and serialization type audits), and `history-profile/`.
The release built from this source in 379.91 seconds. Its 1,000-resident day200→230
and 10,000-resident day240→250 controls preserve inputs, pass fresh native validation
and match the complete saved bytes of the previous `4bdf62a` release. Their advance/
fresh-validate times are 41.506/8.044 seconds and 467.753/90.986 seconds respectively.
Those references are retained exact outputs, not fresh paired timing trials;
these observations do not establish a speedup. Release executions of the same
three annual inputs also validate and match every byte of their DEBUG controls.

The integration preserves main's performance documentation and exactly the tested
runtime/build/data/test inputs. Its initial integrated release executable has SHA256
`71b28aa65e3c02b2a18848528851cde59820bf640f2cf5a04822eabbc9631e9f`,
with 104-input source fingerprint
`bea4749afdfb7a8d84c315a1db24df2cd81b89dd9fb989e85d909a8715280bef`.
Installation verifies that fingerprint against the actual main checkout, preserves
the previous executable, and verifies the installed capabilities and a generated
world. The workbench still explicitly generates `cooperative_v1`; the README's
new shared-camp/field flags remain opt-in and existing saves keep their policies.
Artifacts include `release-controls/` alongside the controls above, and main's
`build/release-adoption/` provenance and installed-command check.

The later [voluntary-exit correction](CooperativeFounding.md#food-emergencies-preserve-voluntary-exit)
has its own accepted release and is included in main. It preserves the previous
1,000-person default output and the corrected same-input camp replay; the earlier
10,000-person comparison belongs to the initial release above. Its installed
executable and validation provenance are recorded with that correction.

A separate release control now runs 250 varied founding families (1,401 actual
initial residents) through a requested 365 days on 128×64 forest sectors spanning
4096 km, retaining all models, checkpoints and opt-in stage/function/validation
profiles. This larger new-model run is still in progress; no outcome, throughput
or long-history memory claim is established for it. The three small annual
worlds do not prove century-scale stability, broad biomes or universal survival.
Pre-founding sharing, recruitment, estate handling and larger new-model memory
measurements remain open. Controlled domain fixtures explicitly declare habitat,
kits and work; they do not substitute for natural resident choices.

## Durable event evidence

New co-founding transactions and field incorporation are durable chronicle
milestones. Successful camp sowing/harvest receipts use the established farming
event kinds; crop growth and spoilage refer to the actual retained sowing event.
Frontier-origin fields keep those links when incorporated into a town, and later
settled sowings refresh their own receipt. Names and decision evidence remain
inspectable after recent caches are evicted, without consulting current character
names. Historical events already lost by an older prototype are not reconstructed
from current state; evidence capture begins when the actual event is recorded.
