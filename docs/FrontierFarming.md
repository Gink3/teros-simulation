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

## Observed natural run

An unmodified seed42 CLI forest region (8×8 chunks,512km,16 varied families,
default local claims/social friction/atlas policy), with the two explicit optional
models enabled, retained all90 initial residents through day240. Residents made
nine local field allocations and harvested171 food while still camped. Elin
Fernley founded Mosswood on day182 with11 existing residents,12 actual housing
places and172 food. At day240 it had11 residents,condition100 and121 food. Its
fields included the same frontier plot IDs, continuing under their original owners.
The earlier V4-only day120 control had finished shelters but only18 food against
the44-food founding requirement. The requirement, resident weights and declared
starting supplies were not relaxed; actual crop production supplied provisions.

These are functional DEBUG controls, not release speed or universal survival
claims. Multiple seeds, longer histories, large resident counts, food sharing,
recruitment/estate handling and production-memory profiling still need acceptance.
Controlled domain tests explicitly declare their starting habitat, kits and work;
they do not substitute for natural resident choices. File/native comparisons
start both paths at the same portable input boundary, retain every resulting
simulation field and include the CLI export-envelope bookkeeping. The initial
native test incorrectly compared an in-memory f64 with a decimal-parsed input;
bounded diagnostics found one ULP of temperature difference in a prior decision.
No resulting simulation output is rounded or excluded to make parity pass.

## Durable event evidence

New co-founding transactions and field incorporation are durable chronicle
milestones. Successful camp sowing/harvest receipts use the established farming
event kinds; crop growth and spoilage refer to the actual retained sowing event.
Frontier-origin fields keep those links when incorporated into a town, and later
settled sowings refresh their own receipt. Names and decision evidence remain
inspectable after recent caches are evicted, without consulting current character
names. Historical events already lost by an older prototype are not reconstructed
from current state; evidence capture begins when the actual event is recorded.
