# Cooperative family founding and voluntary consolidation

Rust card **432** adds a versioned cooperative-founding policy. New CLI settler
worlds with clustered arrivals select `cooperative_v1`. The low-level geography API
keeps its legacy default, and imported worlds retain their saved behavior unless
explicitly upgraded at a completed-day boundary:

```sh
cargo run -- advance --input=build/old-world.json --days=100 \
  --enable-cooperative-founding --output=build/cooperative-world.json
```

For generation, `--founding-communities=legacy` keeps the prior behavior;
`--founding-communities=cooperative_v1` requests cooperation explicitly. The option
requires settler initialization. The workbench enables the policy on its imported
working copy at the next run; original files remain unchanged. Partial-day upgrades
are rejected, repeated activation is idempotent, and `=false` does not enable it.

## Behavior and audit finding

New CLI founding families consist of two adult parents and one to six children;
fixed-four mode retains two children. Four households share each declared
co-arrival group. They do not receive a prebuilt town, invented
housing, historical relationships, or free construction supplies.

The audit found that new frontier settlement records omitted `owner_household`,
while the existing co-arrival waiting rule looked up that field to identify a known
host. That weakened coordination as the first shelter appeared. Marked worlds now
record the actual founding household when it constructs a new settlement. For old
sites, current resident co-arrival hosts can be recognized without inventing an old
property claim or altering old founding history.

A supplied household can give greater weight to waiting near a co-arrival's active
construction or known occupied shelter. Travel remains possible; a zero willingness
to join disables this extra preference. Hunger still restores ordinary survival
choices. Actual admission requests, independent adult/host decisions, waiting,
construction, owned tools, timber, worker reservations and food gates remain in
place. No household is inserted into a town by a population target.

An approved household waiting at the host contributes its headcount to housing
demand. Traveling, expired or changed households and invalid hosts do not. Resident
workers still need owned tools, finite timber and actual construction labor; beds
appear only when a shelter finishes. Approval and housing demand do not add people
or bypass the separate admission entry transaction.

Small established communities can also consider a fresh report of an adjacent,
related co-arrival host with spare housing and adequate food. They do not read
remote current stocks after receiving the report. Stable known settlement IDs break
otherwise equivalent opportunities to prevent reciprocal healthy-town swaps. This
is an opportunity for the existing unanimous adult departure process, followed by
real travel and ordinary host admission; it is not an automatic merger. The recorded
family decision includes the report and consolidation context. Pending decisions
and commits recheck this evidence before withdrawing property or moving anyone.

## State, cost and compatibility

`society.frontier.cooperation` contains version 1, the actual activation day and a
cohort-to-household index derived from saved co-arrival declarations. Validation
checks the exact index and policy shape; declared new-world cooperation cannot
silently lose its policy. Cohort lookup examines the small actual group instead of
scanning every household for each household's daily option generation. Activating
on an existing world changes no people, material stock, action counter or prior
history, and does not retroactively write settlement owners.

These are cooperative ties, not biological kinship or an unconditional alliance
between every town. Social friction and hostile expeditions are separate work.
The legacy branch and source-backed fixtures remain unchanged when the policy is
off. Exact saved-job continuation, genuine multi-household admissions, refusal,
missing/stale report handling, policy tampering and CLI activation are covered by
`tests/communities.rs` and `tests/communities_cli.rs`.

## Observations

A normal seed 42 forest-region run with 16 families retained all 64 residents at day 120
and produced shared towns with populations 8–12 alongside a smaller town and people
still traveling. It used normal actor weights and finite housing/food, not scripted
admissions. A matched 256×128 planet using the user's seed 1467440510 reduced inhabited
settlements from 12 under legacy coordination to 7 under the initial cooperative
implementation at day 120, retaining all 64 people in both worlds. Its maximum town
population increased from 8 to 12. This pinned coordination audit preceded the
additional report-backed consolidation opportunity; artifacts and build identity
remain under ignored `build/communities-audit/`.

These observations do not guarantee that every co-arrival remains together, that
all households are admitted, or that all communities grow sustainably. Residents
can refuse, depart or die; capacity and resources continue to constrain outcomes.

## Resolve nearby claims during founding

New CLI openings use `--founding-spacing=local_claims_v1`. A camp or inhabited
town in the current or immediately neighboring atlas sector reserves space
against another founding claim. Diagonal neighbors count. Abandoned ruins and
searching households alone do not reserve space. This is the minimum local
clearance rule. It does not replace the food model's physical catchment accounting
or prohibit established towns from coexisting.

A searching household can move to a known host or join co-arrivals waiting at
the same camp site. Actual admission still needs named adult consent, host
approval, and real food and shelter. When households have no host opportunity,
their existing exploration choice prefers a step farther from the nearest
competing claim. A host refusal or guest dissent records a fourteen-day
avoidance of that host site, so the household can look farther afield. An existing camp that encounters a competing claim can abandon
its project through the current resource and labor rules. Founding choices retain
the locally visible claim locations with their decision evidence.

Use `--founding-spacing=legacy` for comparisons with the original rules.
Saved worlds without the new policy keep their existing behavior.

In cooperative worlds, successful local foraging also reveals an inhabited
settlement in the household's current sector. The named gathering action records
the encounter and updates local memory; neighboring settlements remain unknown.
This matters when hunger makes foraging take priority over surveying. The encounter
does not grant entry, reserve beds or transfer town reserves: adult consent, host
approval, food and finished housing remain separate admission requirements.
Legacy worlds without the cooperation marker retain survey-based discovery.

New cooperative admission requests offer the explicit
`housing_work: host_escrow_owned_tools_v1` term. Once every host accepts, a
visiting household may choose `help_build` on a host's already funded shelter.
Skilled adult helpers spend their own carried axe durability and reserve their
actual workday. The host's four escrowed timber stay with the project; helpers
cannot take depot tools, withdraw materials or start an unfunded shelter.
Eight combined construction person-days finish four housing places through
the same completion rule as resident builders. The finished building belongs to
the host. Visitor labor is a contribution, with no automatic admission or refund.

Helping is a weighted construction option alongside waiting and gathering.
Hunger and fatigue still constrain choices. Expiry, departure, host absence,
changed residents or withdrawn approval prevent further work. Completed work
and remaining host escrow stay at the site; visitors keep their remaining tools.
Each contribution retains its named decision and before/after project and tool
receipts, including after an invitation closes or daily decisions are pruned.
Existing invitations without these terms grant no construction permission.

Under need-first survival rules, fully ready town entry remains a weighted
choice alongside local foraging even when a household is hungry. The frontier
offers entry only after current approval, real beds, conserved food reserves
and sustainable support (including expected births) pass. Nearby wild food
must not hide that feasible route to shelter and meals. Final adult consent
still applies; the priority rule cannot create an unavailable entry offer.

## Founding household size

New CLI settler worlds use `--founding-households=varied_v1`. The world seed
and founding household ID select a size from three to eight. The two adult
parents keep their roles. The one to six children have individual ages,
recorded parent and caregiver links, and inherited traits. Opening food and its
ledger use 14 units per person. Tools and capital belong to the household and
the recorded opening census counts the actual named residents.

Use `--founding-households=fixed_four --founding-spacing=legacy` to regenerate
the old four-person fixture setup and claim behavior. Both generation policies
can be selected independently. Existing saved households retain their rosters.


## Voluntary shared founding before the first town

The contract below motivated the opt-in `cofounding_v4` implementation described
later in this document. The original `cooperative_v1` path remains the default;
it offers visitor construction and ready entry after an individual household
founds a town. V4 instead lets mobile households propose, independently consent,
camp, build and found together. [Frontier farming](FrontierFarming.md) can supply
real household provisions before founding. Pre-founding food sharing, recruitment
and estate recovery remain outside the implemented V4 permissions.

The historical fixed-four audit is not evidence for the varied-family plus local-
claims defaults. The original combined-default seed42 replay kept all90 founders
alive at day120 but failed shared-community acceptance. The isolated hosted-meals
experiment also has no naturally selected paid work in its tested worlds and is
not integrated. Later annual V4/farming controls are recorded separately in
[the current farming evidence](FrontierFarming.md#observed-natural-runs).

The present coordination rule can increase waiting near another family's camp,
while local claims prohibit a competing camp. The first family must therefore
finish housing, found a town, approve an admission request and fund more housing
before others can join. A hungry visitor can spend its available turns foraging
through that entire window. More waiting preference, longer invitations, forced
votes, or free beds would leave this missing shared-founding action unresolved.

### Agreement and individual authority

Add a versioned co-founding agreement between actual mobile households before
any settlement exists. A declared co-arrival cohort is evidence of contact,
not automatic consent or a biological relationship. Proposal candidates must be
physically present in the same sector, have locally observed that site, have no
conflicting active travel/project/admission commitment, and know the named other
participants through local contact. Unknown distant households cannot be queried
for their current stocks, opinions or willingness. An immutable proposal records
its site, household and adult rosters, planned capacity, ownership, material and
meal commitments, and terms. Every household's eligible adults independently
choose acceptance or refusal using their named decision profiles and counters.
Use the existing adult consent convention explicitly; do not silently substitute
reproductive eligibility for construction or political adulthood.

Persist proposal, response, active, withdrawn, abandoned and founded states.
Activation requires unanimous current consent by the proposed adult rosters;
arrival-group membership or a leader's choice cannot supply another person's
vote. A changed roster, death, travel, ownership or material commitment requires
revalidation before execution. Expected refusal/withdrawal is a model outcome;
invalid persisted authority or a missing implementation is an execution error.
One household cannot belong to two active founding projects. Stable IDs and
sorted candidate ordering resolve ties; no order-dependent hidden RNG draws.

Keep each person's household_id, parentage, assets and household record intact.
The agreement is an additional association, not a synthetic replacement family.
Do not mark participants as established, move their people into a not-yet-existing
site, or report a town in census/map history when they merely agree or camp.

### Finite shared work and survival

Create the joint camp only through an accepted named action at the agreed site.
Its one physical claim prevents duplicate camps/towns in that sector; other pact
participants are collaborators under that claim, not competing claimants. Nearby
nonparticipants retain the ordinary claim/refusal/exploration rules. Site viability
uses the participants' locally observed evidence and existing physical catchment;
an agreement neither creates resources nor grants control of neighboring land.

Use the established additional-housing construction unit for new shared work:
four timber and eight capable person-days produce four places. For a planned
population N, reserve ceil(N/4) such structures, with actual pregnancy reservations
included in the capacity check. Each structure has its own material escrow and
progress. Unfunded work cannot start; unfinished labor produces no beds. A family
of eight must not obtain eight new shared places from one four-timber project.
Keep old saved standalone projects under their original quoted rules.

Participants may choose gathering, supplying a specified owned material quantity,
constructing a funded unit, resting, withdrawal, or other actually feasible
activities. Shared construction is available to skilled workers from each signing
household, consumes their own finite tools, and uses the existing shared workday
claims. No person can forage and contribute a second full workday. Every supply
and work receipt records the named decision, ownership and exact before/after
stocks, tool uses, labor and capacity. Helpers cannot withdraw somebody else's
materials merely because they share a camp.

Meal sharing needs a separate explicit authorization in the same agreement.
Record each household's maximum contribution and preserve its own current meal
before lending a surplus; do not grant unlimited debit authority or count the same
food in two budgets. A sharing action transfers real carried stock with paired
ledgers. Only food already transferred, or a current enforceable authorization
whose current stock is checked atomically, can appear in the recipient's support
forecast. If an authorized transfer enables today's construction, settle it before
the recipient's ordinary meal, then record the meal and real work in order.
Insufficient stock must preserve hunger/refusal rather than create a meal.
Food support, spoilage, fatigue, finite habitat and population limits remain active.

A participant's withdrawal releases only its unspent committed property, by an
explicit recorded transaction. Completed work and spent tools stay spent; history
cannot be rewritten as though work never happened. Specify ownership of completed
structures in the signed charter. Never return the same material twice on retries,
reload, death, project abandonment or conflicting completion.

### Founding transaction and continuing rights

A named founding action rechecks the current signed rosters, physical presence,
all completed housing, food support and expected births. It establishes exactly
one site and transfers each household's real carried people and property once.
The site's founder_ids must include the actual living founders; no count-derived
or placeholder residents. Keep separately owned tools/material shares in the
existing household asset system, with explicit paired transfer ledgers. Real
housing, stock and population must agree with the current census after publication.

A single owner_household field cannot represent every co-founder's rights.
Record a founding charter with each household's authority over shared property
and admission decisions; integrate that authority with development, food work,
migration and host-response checks. Property ownership does not automatically
make the project coordinator a monarch. Existing single-household/admitted-member
rights remain compatible. No duplicate admission is required for an actual
co-founder, and being listed as a co-founder must not grant rights after departure.

### Compatibility, implementation order and proof

Introduce an explicit new founding policy/capability. Saved cooperative_v1 and
legacy worlds retain their previous choices, counters, project quotes and history.
Activation on an existing world is allowed only at a completed-day boundary and
must not retrofit old decisions or completed projects. Unsupported policy values
must fail explicitly in generation, import and execution. New-world defaults can
switch only after combined varied-family/local-claims acceptance passes; an
opt-in demonstration alone does not satisfy the initial-community requirement.
This work is Rust-only; no Python or Godot implementation is part of this change.

Implement in these dependent slices, each with an independently reviewable commit:

1. Agreement schema, named proposal/response execution, current-roster authority,
   version activation and strict validation; refusal and saved partial work tests.
2. Shared camp claim and finite structure escrows, cooperative worker/tool claims,
   authorized food transfers, withdrawal and idempotent resource receipts.
3. Atomic actual founding, co-founder asset/rights integration, complete census,
   causal history and native document save/reload support.
4. Unmodified new-world default controls with varied families and local claims
   together, then scaled runtime and population-support observations.

The acceptance matrix must exercise real available choices and naturally selected
named actions, not only unit-level calls with manually inserted agreements:

- No people, no eligible adults, refusal, unknown/distant peers, stale knowledge,
  changed rosters, deaths, travel and incompatible commitments prevent formation.
- At least two distinct real households voluntarily form an occupied settlement
  in representative combined-default worlds; one eight-person family does not
  count. Record opening headcount, surviving founders, children, shared housing,
  actual agreement/work/founding decisions and any failure by seed.
- Missing tools, wrong skills, exhausted durability, insufficient material/food,
  competed catchments and reserved workdays prevent the corresponding action.
  Boundaries include partial four-place structures and expected births.
- Sum all named food/timber/tool transfers and actual labor; preserve finite habitat
  and the initial import ledgers. Household ordering, duplicate retries and rejected
  actions must not duplicate resources, people, rights or settlements.
- Save before/after proposal, each vote, escrow, meal transfer, partial work,
  withdrawal and founding. An independently reloaded native document continues
  identically to uninterrupted execution, including historical rows and counters.
- Compare complete profiling-enabled/disabled worlds. Run the integrated all-target
  gate and measured release scenarios before changing generation defaults.

Keep cards376/455 open until these execution and behavior requirements are proved.


### Experimental consent kernel

The isolated `resident-cofounding` branch adds `residents::cofounding` as the
first implementation slice. A local proposal snapshots distinct living household
rosters, adult consent authority, observed viable land and expected births.
Its capacity quote uses four places per four timber/eight person-days. Typed
JSON records reject unknown fields; independent checks replay every saved ballot
from its recorded profile, seed, action and counter.

Each response requires the exact proposal in a named decision and actual reserved
work claims for that household's adults. Preconditions are checked before any
ballot counter changes. A duplicate or replayed action cannot consume more draws;
one adult's refusal prevents complete consent. Response records retain names,
weighted draws, the decision and compact work evidence after daily logs rotate.
Twelve focused tests cover these rules, stale knowledge/rosters/claims, finite
capacity quotes, failure atomicity, tampering and partial JSON continuation.

This is a consent kernel, not a generation mode or a full world executor.
The scheduler does not yet offer these actions. A world-owned agreement registry
must enforce exclusivity and publish causal proposal/response history before
activation. Shared camp claims, owned material and meal escrows, construction,
withdrawal, atomic founding, co-founder rights and native CLI partial-job tests
remain required. No family is moved or given resources by this kernel; complete
consent alone must never be treated as a completed settlement.


### Experimental world-owned draft registry

The `resident-cofounding-registry` branch extends the consent kernel with
`society.frontier.cofounding_drafts`. It is draft storage, not a generation mode.
The world/seed-bound typed registry retains proposal openings, every household's
ballots and named endings. Only actual accepted household ballots create exclusive
commitments; an unanswered invitation reserves nobody. A subsequent refusal
releases prior signers as a consequence of that named response. Signed withdrawal,
proposer cancellation and reconsideration of a stale plan require their own current
named work decisions. Staleness alone creates no history event or automatic merger.

The persisted commitment index must match the accepted, still-open records exactly.
Validation checks unique action IDs, conserved worker days, monotonic ballot
counters across old and new pacts, day bounds, world identity, terms and retained
proofs. Corrupt or foreign storage is rejected rather than replaced. Initialization
requires a completed-day boundary. Draft APIs publish through the ordinary named
history path and serialize only their registry field; NativeDocument owners retain
all prior census rows. A direct owner roundtrip test compares complete ordinary and
native exports, including opaque older observations and the continued draft ballot.
This is not a complete native scheduler job/save acceptance test.

The current 25 focused cases span consent and registry behavior, including refusal,
exclusivity, withdrawal, tampering and partial continuation. The generation API
rejects the unsupported draft policy. Actual scheduler offers, production policy
activation and shared camp/material/meal/founding/rights transactions remain absent.
Draft methods must not be reused as post-construction withdrawal transactions:
those will need the active project's explicit property and escrow rules. Likewise,
pre-signature Proposal::current checks searching households; a future active camp
needs phase-specific authority checks, not continued use of that draft predicate.


Until the shared-camp executor exists, both one-job and whole-day advancement
explicitly refuse any world carrying cofounding_drafts, before mutating its
cursor, counters or stocks. Drafts can be inspected and round-tripped; they cannot
silently fall back to the legacy frontier executor. Resident validation also
checks stored registries against the actual completed/partial-day boundary.
Ordinary worlds without draft storage keep the existing execution path.


### Experimental shared camp and owned timber escrow

The successor `resident-cofounding-camp` branch introduces explicit
cofounding_owned_camp_v2 charter terms. Existing v1 signatures remain valid for
their old draft purpose and cannot authorize a camp. The signed version survives
current-fact reconstruction; it is never silently upgraded or downgraded.

After every household's actual adult consent, a named establishment action can
claim one shared camp while retaining all original households and people. It
charges actual reserved service labor and fatigue; no town, beds, food or tools
appear. Active-camp presence checks are separate from pre-signature searching
eligibility. Material delivery requires an explicit named quantity, owned carried
timber, current authority and work claims. It moves stock into owner-tagged escrow
up to the real signed project budget, with paired stock/ledger receipts. The
registry validates those receipts against household supply/return ledgers.

The old draft-only ending API refuses active camps. A named camp release returns
unspent material to owners still physically at the camp. Absent owners' stock
remains there as their owned estate; it is not teleported, deleted, or transferred
to another family. Spent service labor remains spent. Replay and repeated ending
cannot supply or refund twice. Changed offers/work authority are normal refusal
outcomes; corrupt registries/ledgers remain errors.

Thirty-six focused cases across consent, registry and camp targets pass, including
complete native-owner roundtrip preservation of older observations, escrow and
release evidence. These fixtures explicitly declare finite starting timber and
invoke chosen actions; they are not unmodified-world formation or survival tests.
The full gate remains separate. Shared construction/tool spending, estate pickup,
food-sharing authorization, actual founding/co-founder rights, scheduler offers
and production activation remain absent. The execution guard stays in place.


### Experimental shared shelter construction

The `resident-cofounding-construction` successor requires explicit
cofounding_owned_shelters_v3 terms to spend jointly committed timber. V1 draft
and V2 camp signatures keep their original permissions. Completed shelters are
jointly owned by the signing households; individual material sources and actual
household person-day contributions remain attributed in each stable shelter record.
This is temporary camp housing, not automatic settlement founding or admission.

Each four-place shelter reserves exactly four real escrowed timber and requires
eight claimed capable person-days. Funding takes a stable ordered set of owners
and stays fixed while that unit is worked, including when more stock arrives.
An action must fit the remaining person-days; surplus workers cannot create extra
credit. Workers need building skill, their household's usable axe and a free work
claim. Each accepted work action spends one of that household's tool uses, records
all claimed labor, and charges fatigue. V3 delegates physical work to capable
members aged16 or over while political consent remains18; younger children cannot
supply labor. No neighboring household's tools are borrowed implicitly.

Typed ordered receipts reconstruct progress and capacity without a persisted
validity/progress flag. Interleaved deliveries and work retain their actual order.
The eighth person-day consumes the unit's four reserved timber once, records paired
owner spending ledgers and creates four places. Partial units create no capacity.
Upon release, unfinished reserved timber remains refundable under the existing
camp rules; spent tools and labor remain spent. Finished structures and their joint
ownership survive release and cannot be refunded as loose timber. Separate prefixes
cross-check construction tool, material and person-day costs against household
ledgers. Builders' historical birth dates are checked against their actual records.

The current50 focused cases across four targets include exact inputs and completion
costs, more than one shelter, interleaved deliveries, younger/adolescent helpers,
stale orders, exhausted tools, skills, overstaffed completion, repeat actions,
partial cancellation, tampering, standalone replay checks and complete NativeDocument
reload while partial work finishes identically. They use declared finite fixture
capital and explicitly selected actions, not natural-world or full native scheduler
acceptance. Full all-target regression and release/default-world acceptance remain
separate. Food sharing, estate recovery, actual founding/co-founder town rights and
policy/scheduler activation remain required. The unfinished-execution guard remains.


### Experimental atomic community founding

The `resident-cofounding-foundation` successor adds explicit
cofounding_community_v4 terms for founding and depositing current carried food into
a communal town reserve. V1/V2/V3 agreements keep their prior permissions. The
preflight requires all planned shelters complete, actual present households,
unchanged adult consent rosters, reserved births, four days of carried provisions,
current finite habitat and sustainable support from actual willing workers. A
child becoming an adult before founding requires renewed consent. Existing sites,
competing claims and stale banks prevent the transaction. Founding imports are
initial capital, never inferred recurring trade production.

One named founding action creates a standard themed/named settlement using the
already built stable shelter IDs. The actual founders move with their existing
identity, household, genealogy and profiles. Each family's axes, remaining tool
uses and loose timber move once into a separate household account in the shared
depot; actual carried food becomes the reserve. Existing household treasuries move
through the owner-preserving commerce path without pooling or minting coins. The
physical habitat bank transfers once and closes; no constructor-generated forage
stock is retained. Paired transfer ledgers and retained before/after evidence
conserve every supported input.

Current frontier capital supports axes, tool uses, timber and food. Unsupported
tool shapes fail explicitly before mutation; they are never silently dropped.
Settlement ownership has no single-household ruler. A retained founding charter
grants current resident rights to each actual co-founder, using the same worker,
development and host interfaces as admitted residents without creating fictional
admission events. A household that leaves no longer receives resident permission.
Owned accounts cannot overdraw the shared depot or another family's balance.
Historical founding deeds survive later residence/ownership changes.

The current61 focused cases across five targets include exact people/capital and
habitat transfers, continued support evidence, co-founder/outsider permissions,
current adult consent, capital replay, old permissions, missing housing/provisions,
competing claims, invalid tool schemas, treasury ownership, and complete native
owner save/reload performing identical founding while preserving older rows.
Both parity paths start at the same normalized portable-input boundary; outputs
are compared in full without post-execution normalization. The first comparison
incorrectly mixed an in-memory generator value with a file-normalized one; bounded
first-difference diagnostics identified 256.0 versus256 in plan metadata.

These remain controlled kernel fixtures, not actual native scheduler or natural
world-generation acceptance. The execution guard remains until policy and dispatch
are implemented. In particular, the household loop must account for EVERY member
household's daily survival before committing a group founding. Deferring the
selected named commitment until the end of the uninterrupted frontier job can
preserve meal order and the selecting character's authority; newly established
households must not be skipped before their daily meal. Food-sharing authorization,
estate recovery, rich census/cold-storage compatibility, actual versioned offers
and unmodified varied-family/local-claims acceptance remain required before default
activation. The full regression gate and release/scaling results are separate.

### Shared-camp daily execution (experimental successor)

The `resident-cofounding-dispatch` successor connects already signed V4 camps to
`frontier_day::choose` and `advance`. Current character weights determine whether
a household supplies its owned timber, builds, withdraws, reconsiders a changed
agreement, or attempts founding. The selected named speaker must belong to the
actual eligible crew. Construction crews fit the remaining person-days of the
current unit; owned axes, durability, material receipts and labor claims remain
authoritative. Ordinary finite foraging, timber gathering, fatigue recovery and
need-first survival remain available. Fellow signers are not rival camp claims.

Founding reserves the selecting household's action lease and work immediately,
but commits only after every household's daily action and meal in the uninterrupted
frontier job. It uses the original named decision without another random draw.
Current provisions, rosters, ownership, completed housing and support are checked
again at commit. A later meal, death or withdrawal can produce an ordinary retained
refusal. A completed shared town cannot cause later families to skip their meal.
The detached society, graph and plan move temporarily through the complete native
owner's execution context without cloning the world or its plan; error returns
restore those fields. Invalid or unsupported camp pointers fail before daily
cursor, meal or decision mutations.

At dispatcher commit `dccb1cf`, this was partial integration: proposal, ballot
and initial camp offers still required a separate policy. The policy below now
provides that runnable opt-in path. A standalone draft book without the explicit
V4 policy remains guarded. Estate recovery and authorized pre-founding meal sharing
still need implementation. Existing `legacy` and `cooperative_v1` generation stays
intact. Historical predecessor gates describe only their pinned sources; current
validation is recorded with the annual farming evidence.

### Opt-in resident proposal policy

The `resident-cofounding-policy` successor adds `--founding-communities=cofounding_v4`
to Rust generation. This is experimental and does not replace the CLI's existing
`cooperative_v1` default or activate imported worlds automatically. It requires
finite catchment food support and the resident-scaled action/decision budget.
Completed-boundary activation records an explicit version/day, installs the draft
book and preserves people and capital. Missing policy, unknown versions, unsupported
terms or lost capabilities fail before a scheduler job changes state. Draft storage
without this policy remains guarded. Existing V1/V2/V3 signatures are not upgraded.

Physically present co-arrivals with fresh local observations can consider a pact.
The selected named character chooses whom to invite: the recorded `local_coalitions_v1`
rule initially gives each possible group size equal weight and samples actual
candidates with seeded, purpose-specific draws in that daily decision slot. It
retains the full candidate proposal, selected members and counter. Independent
replay checks the selected roster, quote and draws; registration also checks the
actor's actual selection counter. Every invited household still needs independent
votes from ALL of its current adult members. Invitations alone reserve nobody.
Actual consent reserves the household against simultaneous promises; independent
claims cannot spend that promise while it is active. Withdrawal, cancellation,
stale reconsideration, travel, ordinary work and survival remain possible.

A refusal closes that particular pact and releases accepted commitments. The
14-day refusal memory tracks the actual refusing households, allowing other willing
families to propose a different coalition. An earlier implementation incorrectly
excluded every invitee after one family's refusal. A second limitation always
invited all available families, rather than letting the actor choose a coalition.
Both original failed natural runs are retained for comparison under `build/`.
Negotiation and ballots reserve actual named work; successful discussions charge
real person-days and fatigue. Camp establishment updates all participating parties;
subsequent supplies, construction and deferred founding use the existing conserved
transactions. Consent counters are captured AFTER the daily speaker-choice draw;
the ballot consumes each adult's next vote draw exactly once.

The unchanged seed42, 16-varied-family, local-claims forest control reaches nine
proposals, thirteen household responses and one shared camp by day120, retaining
all90 initial residents. That camp completes shelters but has not accumulated the
required four-day provisions to found its shared town. This is evidence of actual
proposal/consent/camp execution, not acceptance of the complete settlement-survival
contract. Pre-founding authorized food sharing, later recruitment/estate handling,
multiple-seed and longer/scaled survival controls remain outstanding. Do not relax
food, work, consent or capacity requirements merely to turn that control green.

New tests exercise actual partial scheduler jobs, complete native-owner save/reload
and newly captured census data against the independent ordinary path. A separate
CLI test generates with this explicit option, saves after fifteen jobs, advances
thirty days, validates in a fresh process and compares the entire result with the
ordinary reference. The reference includes `advance`'s `simulated_through_day`
export-envelope update; simulation fields are neither normalized afterward nor
excluded. The prior dispatcher commit `dccb1cf` passed its full gate:440 cases
across63 targets, no failures or ignored cases,612.39seconds, unchanged source.
That result does not validate this policy successor.

Existing clients may send `--enable-cooperative-founding` whenever the old V1
marker is absent. On an explicitly active V4 world that request validates and
preserves V4, including an actual partial-day save. It does not install the V1
policy beside it. A lost/invalid V4 policy or unsupported standalone draft book
still fails without mutation. Legacy worlds retain their completed-boundary V1
conversion and explicit generation requests keep their requested version.

### Food emergencies preserve voluntary exit

Need-first survival retains any currently offered `cofounding_withdraw`,
`cofounding_cancel` or `cofounding_reconsider` choice alongside immediate food
choices. It neither creates an unavailable offer nor increases its weight. The
ordinary named actor, signed terms, capable crew, labor reservation, real meal and
stock revalidation still apply. Owned unspent escrow is returned only to present
owners; completed shelters and already spent work remain recorded. Old worlds
without these offers keep their existing survival choices.

This corrects a conflict between the valid agreement offers and the subsequent
hunger filter, which previously suppressed exit whenever local foraging existed.
It does not provide extra food, a second worker-day, a relocation destination or
a guarantee of camp development. The observed foraging/rest investment trap still
requires real household food and labor planning.

A paired DEBUG replay of the unchanged seed44 day365 save reaches day 395 and freshly
validates in both engines. Among 60 decisions by the two camp households, the old
filter offers withdrawal zero times and the corrected filter offers it 41 times.
Both runs still choose 40 foraging and 20 rest actions and retain all 98 residents; no
withdrawal is forced. A separate controlled signed transaction verifies actual
withdrawal, owned refunds, preserved construction, ordinary meals, the original
named actor/counter and complete native-owner reload. This evidence establishes
exit availability, not recovery from the food/investment trap.


The correction's frozen source `fcca842` passes 462 tests across 67 targets with
no failures or ignored cases in 843.60 seconds. Its release builds in 484.50 seconds.
A 1,000-person day200→230 control freshly validates and preserves every byte of
the prior default-model output (advance 57.014 seconds, validation 12.054 seconds).
The unmodified seed44 day365→395 release control freshly validates and matches
all bytes of the corrected DEBUG replay (advance 3.502 seconds, validation 0.682 seconds).
These are single local observations under changing load, not speedup measurements.

Main merge `8b91423` preserves the existing release documentation and exactly
matches that tested runtime, dependencies, data and tests. The installed release
SHA256 is `8e7a5f95905acf016d750ace723346bfeea48007a6544537b103c85a5aa9d577`,
with 104-file source fingerprint
`9b3af778f32bc50a21b048a9edd2ddb729d2e9015273dfda19685fbb483c813e`.
The prior executable is preserved separately; installed capabilities, validation
of the actual camp replay and exact reproduction of the accepted opening pass.
Ignored evidence is under `build/cofounding-exit-worktree/build/exit-{gate,release,release-controls}/`
and main's `build/release-adoption-exit/`. The separately instrumented profiling
successor is not included in this release. The larger 1,401-person annual run still
uses the pinned earlier release; its results must not be attributed to this fix.

### Local settlement facts under V4

V4 private founding records the household performing the completed build as the
new settlement's `owner_household`. The existing founding action and named roster
supply that identity; no later resident lookup invents a historical deed. Loading
an older site without this metadata leaves its ownership unknown. Refounding and
shared foundations retain their separate ownership and charter transactions.

A successful named local foraging action can observe an inhabited settlement in
its current sector under either explicit V1 or V4 policy. The observation uses the
existing dated sector knowledge and retention rules. Remote sectors, zero or
refused gathering, and empty or ruined sites cannot create a town encounter. Food
still comes from the actual permitted local stock. Learning where a town exists
grants no beds, reserves, admission, tools or labor: adult and host decisions and
current food/housing checks remain necessary.

These two generic facts have an explicit mode-aware predicate. The V1
`communities::enabled` predicate retains its original meaning and cohort-index
requirements. V4 never installs that policy or upgrades old agreement signatures
as a side effect of observing or founding a settlement. Scheduler entry still
validates the requested V4 policy and required capabilities before mutation.

The native CLI continuation fixture uses sixteen varied households and local
claims so its thirty-day run exercises real private founding, rather than only
saving a pre-founding world. It compares the complete native partial-job result
with independent ordinary execution and continues an imported unknown-owner site
without manufacturing its missing deed. Focused foraging cases separately test
observation versus actual admission. This ownership/discovery routing does not
solve household food planning or establish long-term settlement survival.


#### Verified release coverage

The isolated implementation `8e2a579` passed 467 cases across 67 all-target Rust
suites in 730.06 seconds, with no failures or ignored cases. The gate disabled
debug symbols and incremental compilation to bound cache size; it retained all
model/test execution. Its ordinary release build passed in 540.74 seconds.
Runtime source fingerprint (104 inputs) is
`7cf136bfa52e431358f624a1eb307621c573cf26eb4223ca1b4e1b48834d00b4`;
pinned release SHA-256 is
`e095d976d9ed76397d5de280ecf195e76711db00c092a4bc753e15c20d398fc7`.

Matched release controls preserve complete saved bytes, all stage jobs and
non-registry counters against the accepted parent for a legacy 1,000-person
checkpoint continued thirty days and an explicitly generated V1 sixteen-family
world continued 120 days. Inputs remain unchanged and every result freshly
validates. A separate natural V4 sixteen-varied-family, 120-day release run
retains all 90 residents and records five private sites with actual owners:
`founders/5`, `/11`, `/14`, `/3`, and `/10`, founded on days 11, 12, 12, 60, and 67.
It retains no V1 cohort-policy marker. This is intentional V4 behavior acceptance,
not a claim that changed V4 output must match the prior missing-owner model.

The actual 1,401-person checkpoint at day 100 also advances the full three days
and its complete saved result freshly validates. The native CLI regression covers
real private founding, independent ordinary partial-job continuation and an older
site whose deleted owner metadata stays unknown after import and continuation.
Shared-charter rights and assets retain their independent foundation coverage.
These checks do not establish safe household investment, recruitment or thriving
shared towns. Food/work planning remains distinct from ownership and discovery.

Pinned engines, source guards, worlds and logs are under
`build/v4-local-facts-worktree/build/{local-facts-acceptance,local-facts-release-controls}`.


### Bounded household food-budget forecast

`residents::food_budget` is a pure query component for one existing investment
whose fatigue cost is one. Its input uses actual owned carried food BEFORE the
current meal, rather than the post-meal planning copy used by frontier urgency.
It checks today's meal and, if fatigue reaches six, the ordinary rest before
foraging. Every short meal is evaluated in order; later gathered food cannot pay
an earlier meal or reverse the third consecutive underfed day.

The earliest possible recovery meal is one or two days ahead. Projected gathering
is bounded by capable workers, the current observed local stock, capped renewal
and other households' possible withdrawals. The demand schedule can include
imminent births and cannot shrink by assuming deaths. Crop yield, private stock
belonging to other households and unsigned promises supply no spendable food.
A successful forecast requires a full recovery meal before a predicted fatal
shortage. Stale observations, unavailable foragers, fatigue, depletion and numeric
overflow return explicit refusal reasons.

This arithmetic component does not activate a saved-world policy, choose an
actor, schedule another resident's work or authorize an action. A world adapter
must establish local access, actual crew and competing demand. Any selected
investment still needs its ordinary current tool, seed, season, ownership,
consent and work checks. Forecasts describe conditional outcomes, not guaranteed
future choices or an entry in a food/labor ledger.


`residents::food_context` derives this input from actual society state and a
current local patch observation. It uses authoritative household rosters, living
presence, current foraging skills, the active food model's actual yield and
held-service restrictions. Imminent pregnancies add demand after the reproductive
stage; they do not add workers. Missing rosters and malformed observations cause
explicit refusals instead of falling back to a whole-population guess. Observing
stale stock does not refresh it or create food.

A private index stores only current household/site locations for one frontier
pass. Its observer rereads rosters, work claims and resources; moves, arrivals and
new settlements require index updates. Foreign contexts and expired days are
rejected. The public reference observer rebuilds its index on every call, so tests
can compare both paths after actual state changes. Already processed neighbors'
withdrawals are not deducted a second time today; future competition uses upper
bounds. Another household's carried provisions never enter the budget. Occupied
settlement habitat is refused here rather than assuming access to its reserves.
These are query components, not an active policy or permission to execute work.


### Explicit household food/work policy (development branch)

`residents::household_planning` connects the forecast to frontier choice and
execution. Its explicit `food_work_v1` marker is installed only by an explicit
new-world request or authorized completed-boundary `enable` operation. It requires the existing V4 policy,
household farming, catchment food support, need-first survival and resident action
budget. An already enabled valid policy can resume a partial day. A missing or
unsupported declared policy fails before scheduler mutation; activation cannot
repair a lost marker or reinterpret signed agreements. A day-zero request may
install the same need-first survival rule that day one normally installs, without
rebuilding any residents or spending capital. Older saved survival versions are
not upgraded. Loading alone never enables it.

After preparing ordinary offers for the actual selected speaker, the policy can
retain `frontier_farm_prepare`, `frontier_farm_sow`, `frontier_farm_tend` and
`cofounding_build` when urgency removed them and a conditional food budget passes.
The original offer must contain that speaker in its crew. Farming retains the
same twelve-fold urgency multiplier as forage; shared construction retains its
ordinary offer weight. The actor's existing preference, counter and sorted
weighted draw remain authoritative. The policy never forces an investment or
removes an existing healthy action, voluntary exit or admission alternative.
Private founding completion/refounding changes food custody and is not yet
covered by this camp-foraging projection.

One local location index is maintained alongside the existing frontier
occupation index. Choice records retain compact reviewed-action/refusal data;
only a selected restored investment retains full local facts and its forecast.
The ordinary meal is paid first. Before investment, the policy rereads local
facts and compares the actual post-meal state with the quoted meal, refusing
changed inputs without spending work. Existing execution still independently
checks current ownership, tool/seed/season inputs, consent and worker claims.
The forecast never becomes a food or labor ledger entry.

This branch is not yet accepted for the installed engine. Targeted checks cover
activation, fail-before-mutation, ordinary/native partial continuation retaining
day-zero census, affordable and unsafe offers, actual speaker membership, shared
construction, and post-meal invalidation. The first actual original 1,401-person
checkpoint diagnostic completes day101 with five real field preparations and
three sowings, each using the selected resident's normal labor claim. It retains
525 real scheduler jobs and passes complete owner-aware final validation. This
is a debug diagnostic of work execution, not release throughput, proof of the
next recovery meal, a conserved harvest, or long-run population acceptance.
Full gate, release controls, recovery/harvest and matched original-horizon runs
remain required under card498.


The next real scheduler day (102) also completes for the full original world:
all eight investing households independently choose forage, gather eight food
each and pay their full six-to-eight-person meal. Each resets hunger from two
to zero, with no forced choice, food grant or skipped job. The diagnostic retains
573 scheduler jobs and complete owner-aware validation. This establishes those
eight immediate recovery paths; it does not establish eventual harvest or
original-horizon population outcomes. Draft diagnostic source/build identities,
inputs, output worlds, named receipts and summaries are retained under
`build/household-planning-worktree/build/planning-policy-tests/`.

Targeted validation passes 219 distinct cases across seven targets in 143.66
seconds including compilation. The strict activation/scheduler/direct-frontier
entry and whole-native continuation target (four cases, included in those219)
passes again after final metadata and entrypoint guards in 36.38 seconds. A
separate fresh CLI reload validates the exported day101 world in 18.95 seconds.
The full all-target gate and pinned release controls remain acceptance work;
these targeted checks are not a replacement for either.


#### Generation and CLI controls

A new world can request the policy with
`generate --household-planning=food_work_v1`. This requires explicit
`--founding-communities=cofounding_v4`, `--frontier-farming=household_v1`,
settler initialization and catchment food support. Omission or explicit
`--household-planning=legacy` preserves the complete default output and adds no
planning declaration. The new-world initializer accepts only a pristine day-zero
export with an empty society, no sites/work cursor and empty history. A saved
world with lost residents or a lost policy cannot masquerade as new generation.

Existing compatible worlds can use `advance --enable-household-planning` (or
`=true`) at a completed-day boundary, including day zero. Activation preserves
all existing residents, resources, names, rights and history. If day-zero survival
is absent, the explicit operation installs the ordinary need-first rule; a failed
activation removes that tentative metadata. An older existing survival version
is refused. An already active valid policy may repeat the flag while resuming a
partial day; initial activation during a partial day is refused. Invalid flags or
missing declared policies publish no repaired output and preserve input bytes.

For a new experimental world:

```sh
target/release/teros-simulation generate --seed=42 --scope=region \
  --width=8 --height=8 --width-km=512 --biome=forest --settler-parties=16 \
  --founding-communities=cofounding_v4 --frontier-farming=household_v1 \
  --household-planning=food_work_v1 --output=build/planning-initial.json
target/release/teros-simulation advance --input=build/planning-initial.json \
  --days=365 --output=build/planning-year1.json
```

Clients discover `household_planning_v1` and `protocols.household_planning=1`
through `capabilities`. Pipeline profiles add `models.household_planning` only
when active, and existing optional function profiling measures
`household_food.observe` and `household_food.retain_investments`. No profiling or
planning mode is enabled by default. These controls do not make a population or
harvest target inevitable; ordinary named decisions and resource limits remain.

The control slice passes thirteen activation/generation/native CLI cases across
two targets in 7.84 seconds with a warm build, plus thirty-four existing
capability, CLI boundary, V1/V4 founding, frontier farming and geography-reference
cases across six targets in 112.77 seconds including compilation. These are
forty-seven distinct cases, not totals obtained by adding repeated runs. The
preceding kernel commit `2b71546` separately passes its full 496-case, 68-target
gate in 738.02 seconds; that gate does not cover these later controls.

The new command also enables planning at day zero on the unchanged original
1,401-resident annual input (SHA-256 `fb17238f8af12e63a4ada0a0c758d049bdbd278192002754bd806d2471651690`).
Its first full day retains 1,401 living residents and passes fresh CLI validation.
The debug profiling diagnostic takes 14.43 seconds including read, initial/final
validation, simulation, serialization and teardown, with peak RSS 291,412 KiB.
Simulation accounts for 1.12 seconds; this single debug day is neither a release
throughput measurement nor the required original 365-day comparison. Source
fingerprint (107 inputs) is `4f47ab738496de0537b008cc5858bee9450b36e86a08eb75cf9bd1fac45693d8`.
Pinned engine, complete input/output provenance, profiles and test logs are under
`build/household-planning-controls-worktree/build/planning-controls-tests/`.
Combined all-target/release acceptance, plan-trace auditing, conserved harvest and
matched original-horizon outcomes remain required before installed adoption.

#### Retained and auditable planning records

New planning reviews carry `format_version=1` and the actual pre-decision
selection seed/counter. Cold validation replays the recorded sorted weighted
choice without consuming an action or changing counters. Selected investment
quotes independently reproduce their food forecast and agree with the original
meal observation, household, recovery crew and conservative competitor totals.
Unknown fields, future-food credits, changed meals, foreign crew, altered
weights/draws and future dates are rejected; current proof stores also reject
a recorded seed different from the current world. Validation covers current decisions, shared-camp/farming/settlement proof stores,
and quotes embedded in portable or compressed historical events.

Planning decisions and their attributed outcomes now receive the explicit
`data.household_planning` retention marker. This makes preparation, tending,
refusal and recovery records survive both daily rings in the existing compressed
chronicle. Archive evidence retains the named decision. Marker classification
applies only to newly emitted events. Earlier experimental unmarked ring entries
remain readable without retroactively requiring nonexistent archive rows. Older
quotes without selection metadata retain their arithmetic checks; missing
historical counters remain unknown and are never manufactured on import.

The checks are read-only. A quote remains neither an action lease nor permission
to spend food, tools, seed, housing or labor. Existing work execution establishes
those rights and resources independently. Optional validation profiling reports
`household_planning.validate_retained` and
`household_planning.validate_quote`; these are cold checks, not a full population
scan for each household's decision.

Development checks pass 217 distinct cases across five targets: 184 library,
13 history, nine policy, four native CLI and seven trace cases. The first216
pass in 141.70 seconds including compilation; the seven trace cases (six
repeated plus one new real-data reference) pass in 1.70 seconds with a warm build.
Coverage includes ring eviction, real compressed blocks, checksum-valid logical
corruption, complete native-owner continuation retaining older census, legacy
unindexed-ring imports and current schema/draw/meal/crew refusals.

`tests/fixtures/household_food_harvest.json` is a small evidence excerpt from an
actual unsampled sixteen-family, 365-day development run, not a simulation world
or a replacement for full execution. Vera Mossley sows on day96 with two carried
food, six mouths and fatigue five. The recorded forecast budgets one mandatory
rest; actual decisions rest on day97 and forage eight food on day98 before the
third short meal. On day188 her same plot produces 497 biomass: four seed and
493 food reach the recorded harvest/household ledger, with actual named work.
Her tool ledger retains 80 opening uses, 13 spent and 67 remaining. The fixture
preserves original build/input/output/checkpoint provenance and tests continued
readability of that observed earlier trace format.

Three full-year development comparisons use the same pinned `c092f24` debug
engine and an unchanged seed-specific initial input for each off/on pair. All
six outputs freshly validate. No actors, jobs or days are sampled or skipped,
and no food, tools or preferred choices are granted:

| Seed | Living off/on | Sites off/on | Crop food off/on | Tool uses off/on | Known budgeted harvests / food |
|---|---|---|---|---|---|
| 42 | 91 / 91 | 6 / 7 | 6,371 / 9,038 | 89 / 119 | 6 / 2,606 |
| 43 | 93 / 93 | 6 / 8 | 8,490 / 10,489 | 101 / 125 | 6 / 3,409 |
| 44 | 98 / 98 | 5 / 5 | 2,791 / 7,624 | 44 / 96 | 8 / 4,833 |

The final column joins distinct actual harvests to earlier named budgeted sowing
records on the same plot/owner. It is not the net change in world production.
Older preparation/tending/refusal records can have aged out in this pre-retention
build, so retained-plan counts are not complete lifetime totals. The experiment
establishes natural conserved harvests, not universal survival, release speed or
the original 1,401-person annual acceptance. Complete worlds, profiles, hashes,
receipts and analysis remain under `build/household-planning-natural/`.


The final trace slice also advances the actual unchanged 1,401-person checkpoint
at day100 through all three original diagnostic days, explicitly enabling the
policy at that boundary. The new format/retention records pass owner-aware final
validation and a separate fresh CLI reload (14.57 seconds). The debug profiled
command takes 140.17 seconds and peaks at 466,816 KiB RSS; final validation
measures 396 quote checks taking 0.019 seconds inside its 6.409-second total.
These are component measurements, not independent test cases or a release-speed
comparison. Runtime source fingerprint (108 inputs) is
`f9b99fef046551a29aa2d840047b7ad26be7c4b4152aaf36746f40e77b0277da`.
A pre-retention natural day365 world also reload-validates without inventing
archive rows (3.77 seconds). Logs, pinned executable and profiles are under
`build/household-planning-traces-worktree/build/planning-trace-tests/`.
At this measurement point, the trace slice still required its own full gate and
pinned release acceptance; the subsequent evidence is recorded below.


#### Final-source release preservation and changed-mode controls

The exact runtime source of `47d22ea` passes its complete all-target gate:
513 cases across 70 targets, no failures or ignored cases, in 504.69 seconds.
Its normal optimized release build passes in 393.35 seconds. Pinned engine
SHA-256 is `bd7a5eb6138ebf456c2f45a6b12bc7a941b464c42eed13091a26829f34031951`;
source fingerprint remains the 108-input `f9b99fef...` recorded above.

The release matrix compares that candidate with the accepted `e095d976...`
release on unchanged original inputs. All five preserved-mode cases match the
complete saved bytes, all stage job counts and all function counters, including
registry counters. Every output freshly validates and every input hash remains
unchanged:

| Preserved case | Actual continuation | Complete output SHA-256 |
|---|---|---|
| legacy1000 | 30 days | `39677c954a66144e3abfb2f820c2417cea502e251171b596b0bf826cc48bb0cc` |
| cooperative-v1 | 120 days | `e0d4956a45bf8777549fb6a5970a04b33b09411fe766872c79d8cf812fc8ea14` |
| v4-seed42-off | 365 days | `8430c6ac4481bd36bc301522fda2db0d180a724e13add42a73e6dbdda801c920` |
| v4-seed43-off | 365 days | `449b94a83fc0cedc2383ac882dd0e173a8c5f7a5f8bc9ad1cf43ee62d2a7310c` |
| v4-seed44-off | 365 days | `9ff5a01d24f33100d5af0a003e0fd9ad3f212a5aebc9af608809a53f666d7834` |

The legacy case uses the original 92,186,175-byte checkpoint from the 1,000-person
scenario, retaining all its older census. It is read/executed/validated by Rust,
not materialized in Python. The explicit V1 case retains its original sixteen
fixed-four families and 120-day horizon. V4 off-mode controls retain all residents
of each sixteen-varied-family seed and the full 365-day horizon.

The three corresponding release treatments explicitly enable planning at day
zero on those same unchanged V4 inputs. Their population, sites, cumulative
farmer food/tool ledgers and six/six/eight budgeted-sowing harvests reproduce the
earlier development table exactly, now with the final trace source, optimized
release execution, fresh output validation and durable new-format records.
The twenty distinct linked harvests total 10,848 food; that remains distinct from
the net change in world production. Changed-mode saved bytes are intentionally
different. All phase/RSS measurements, complete outputs, source guards, hashes,
named evidence and analysis are under
`build/household-planning-traces-worktree/build/planning-trace-tests/release-matrix/`.

These checks do not complete original-scale acceptance. The same pinned release
runs the original unmodified 1,401-person opening over all 365 days separately.
An additional matched pair imports the original day100 checkpoint and runs every
remaining day through day365 with planning off/on (265 days each). It preserves
the entire earlier history and does not replace or shorten the day-zero annual.
The live/terminal state of those runs and remaining adoption work belongs to
card498 on the Teros board. No installed-engine change follows from this smaller
release matrix alone.

#### Mature partial-native continuation proof

A separate final-source check uses the unchanged original 1,401-person day100
checkpoint (`d74f9d05217adb93bb82d70b31ea42b089062fa4ce850181c2a2cbf816bdd496`).
It explicitly enables planning, executes fifteen actual public scheduler jobs,
validates that partial boundary, and writes the **complete NativeDocument**.
The original owner is dropped. Two independent reloads then continue that same
partial file through day103: ordinary `Value` execution and native-owner execution.
Both use public scheduler jobs; this does not benchmark the CLI's indexed path.

Both paths execute 1,612 remaining jobs and validate. Their complete 53,201,130-byte
exports are identical, SHA-256
`adee2476a387624d64cff4365f5392f9fc9aaf20821c1937e2a78ce2b27f2cce`.
All 104 census rows remain, beginning at day zero; the native owner retains 103
older rows in compressed storage and the current row in its execution tree.
Twenty-five actual selected new-format investment quotes remain in current
decisions, so this comparison exercises the new planning records as well as
older history. Fresh final-release CLI validations pass separately for ordinary
and native exports (5.62 and 6.08 seconds). The original input hash is unchanged.

The release-linked verifier takes 95.18 seconds and peaks at 583,244 KiB RSS,
including both executions, complete exports and boundary checks. This is neither
a per-path throughput measurement nor a substitute for the annual runs. Its
executable SHA-256 is
`ba16c2435a26270f91d0c07e3be71e120da6576f8e5a3d8b6db7bcfaf0f2194a`;
the linked library reports the same final 108-input `f9b99fef...` runtime source.
Source, both full worlds, partial export, hashes, validations and measurements
remain under `build/household-planning-traces-worktree/build/planning-trace-tests/`
in `mature_partial_parity.rs`, `run_mature_partial_parity.py` and
`mature-partial-parity/`.

The subsequent test-only commit `75aec21` adds a direct prepared camp-field
season/private-kit regression and extends unavailable-worker checks to death and
maximum fatigue. The frontier-farming target passes all ten cases in 1.92 seconds
after 1 minute 54 seconds compilation (the retained log is authoritative over the
commit body's approximate compilation figure). Its fresh integrated all-target
gate subsequently passes all 514 cases across 70 targets with zero failures or
ignored cases in 744.18 seconds. The completed report, log and RSS measurements
are `negative-audit-gate.json` and `negative-audit-all-targets.{log,time}` under
the same artifact root. This test-only addition changes no runtime source or
pinned release engine; the final `f9b99fef...` release evidence still applies.

#### Interim original-scale recovery limitation

The matched mature imports have both published day200 from the same original
day100 checkpoint, retaining every resident and all one hundred actual days.
Both intermediate exports freshly validate with the final pinned release. This
is an interim observation; their required day365 outcomes remain separate.

| Day200 measure | Planning off | Planning on |
|---|---:|---:|
| Living / recorded people | 1,400 / 1,401 | 1,394 / 1,401 |
| Sites | 77 | 77 |
| Farmer food contributed | 84,876 | 94,024 |
| Farmer tool uses spent | 1,326 | 2,075 |
| Physical plots | 252 | 360 |

Twelve distinct harvests in the treatment link to earlier budgeted sowings and
total 8,389 food. That is neither the net production difference nor evidence of
improved survival. Comparing actual dead-person IDs finds one shared death,
Neri Greymere, and six additional treatment deaths. Each additional death follows
a retained investment quote that forecast recovery foraging on the fatal day:

| Victim | Investment day / action | Forecast recovery day | Actual recovery actor / choice |
|---|---|---:|---|
| Neri Stoneshaw 2 | 102 / prepare | 103 | Orin Yewford / rest |
| Alden Thornwick | 104 / sow | 105 | Gareth Thornwick / rest |
| Sela Flintward | 105 / prepare | 107 | Jory Flintward / rest |
| Edric Clayshaw | 130 / tend | 132 | Kael Clayshaw / rest |
| Quinn Sedgeford | 162 / tend | 164 | Bram Sedgeford 2 / rest |
| Jory Hartdale | 163 / prepare | 165 | Wren Hartdale / rest |

The recovery decisions retain positive offered foraging weights (27,720–34,920)
and smaller positive rest weights (100–360). Each actor nevertheless draws rest
with zero carried food and two prior underfed days; the actual meal receipt
records the third short meal and death. Four quotes include one mandatory rest
before that forecast recovery day; two forecast next-day recovery. The named
future action was never reserved or committed by the quote, and the recovery
speaker can differ from the investing speaker. These are observed future-choice
failures, not proof of missing habitat food or incorrect quote arithmetic.
The current policy therefore establishes **conditionally affordable investment**,
not reliable recovery behavior or better population survival. Further resident
planning work must address that distinction without inventing food, forcing
sowing/founding, or silently changing existing policy versions.

Checkpoint hashes are `a7c7f8b68c1669b498ace7bcfb01f1ae2624605e931ca96f020913f65945ead6`
(off) and `4df1403fa1e289ed43e07421d0fa9c6221302438b7023160a8472ae640899592`
(on). Rust owner-aware extractors read the full worlds; Python combines only their
small reports. Full actor/quote/death receipts and provenance are retained in
`build/household-planning-traces-worktree/build/planning-trace-tests/`
at `mature200-recovery-analysis.json`, `inspect_mature_deaths.rs`, and
`original-mature-{off,on}/checkpoint200-{analysis,deaths,validate}.*`.

[Resident recovery plans](ResidentRecoveryPlans.md) defines the separate
card500 design for persistent intentions and current-choice consequence appraisal.
It preserves this observed policy/version and its ongoing annual references.

#### Rejected mature annual checkpoint

The original-scale mature treatment subsequently stops at checkpoint validation
after day300 with `Militia call militia-call/2 has no valid named authority decision`.
It has executed 200 actual days from the original 1,401-person day100 input;
the requested 265 remaining days through365 are **not complete**. Its pinned
`bd7a5eb6...` executable and `f9b99fef...` runtime source are unchanged. The failed
advance takes 4,153.20s and peaks at 505,068 KiB RSS. No day300 checkpoint or
day365 output was accepted. The controller is terminal failed, not still live.

The latest validated published checkpoint is day200, SHA-256
`4df1403fa1e289ed43e07421d0fa9c6221302438b7023160a8472ae640899592`.
An owner-aware Rust read using the same runtime source finds no militia calls at
that boundary and no militia validation errors. The first-invalid diagnostic
below subsequently establishes the cause; the rejected run remains a failure.

Card501 tracks first-invalid-state reproduction and correction; card498 depends
on it. The diagnostic uses the complete native owner and original resident/job
roster from that validated checkpoint, checks the militia domain after actual
days, and captures an invalid export solely as a diagnostic. It cannot replace
the required complete original horizon, waive the validator, or silently resume
the old failed command as though it succeeded. The independent opening and
mature-reference annuals retain their own handles and outcomes.

Original failed result, logs and GNU time remain in
`build/household-planning-traces-worktree/build/planning-trace-tests/original-mature-on/`.
Read-only extraction and pinned-source diagnostic tools/evidence are under
`build/militia-authority-investigation/`. A passing 514-case integrated gate and
the earlier partial-resume proof do not establish this missing long-run acceptance.

#### First invalid campaign transition (card501)

The exact-source diagnostic executes all jobs for 80 actual days from the
validated day200 owner. Day279 is militia-valid; day280 first fails. Cora
Foxdale (`person/founder/160/0`) actually starts `campaign/1` from
`militia-call/2`. That call was approved on day277 against
`authority-contest/1`, with its original deadline303. Rust's campaign commit
then incorrectly adds `campaign/1` to the existing call. Its genuine retained
approval still describes the contest, while validation now expects a campaign
authorization. The proof validator correctly rejects that mismatch.

The original `resident_campaigns.gd::commit` stores the campaign and its source
observations without modifying the militia call. `ResidentCampaigns.md` states
that original civilian leases retain their authority and deadlines. The repair
removes only the extra Rust mutation. It does not retrofit approvals, extend
service, transfer gear, enroll the observed follower, or relax validation.
Campaign command still requires independently pledged local members and fresh
named decisions for its own militia calls.

Diagnostic execution took 1,597.75s. The complete invalid native export is
diagnostic evidence only, at
`build/militia-authority-investigation/reproduction/first-invalid-day280.json`.
The small `result.json` beside it retains the before/after calls and parents.
The exact-source diagnostic executable SHA-256 is
`1caacb79c723a495f94475df00956572baef7e5799fe7104455ac29187fd7a7a`.

The transaction regression reconstructs the opening observations retained in
the existing Godot campaign fixture. Its declared harness is not a historical
checkpoint or natural-world outcome. It exercises actual proposal/claim/commit,
preserves the entire militia ledger, checks original approval and new campaign
proofs, checks that the follower has not pledged, round-trips the result, and
rejects altered call/actor/target/world/day/labor proofs. The unchanged complete
Godot day90-to120 fixture remains a separate source compatibility test.
The correction requires its own integrated gate, pinned release and complete
original day100-to365 acceptance before 501 or 498 can be closed.

#### Completed opening and mature reference annuals

The independent original day0-to365 planning treatment completed using the
unchanged `bd7a5eb6...` / `f9b99fef...` engine: 1,395 living residents and 151
sites, from 1,401 living residents. Advance 7,691.93s, fresh validation 10.57s,
inspection 4.01s, peak 501,212KiB RSS. Its 135,209,037-byte whole export SHA-256 is
`b248b823addea15dbb38b3c86c014a8040e35b6aa8ede652dd29ead9511ea9ba`.
Input hash was unchanged; the controller completed and is inactive. Evidence is
in `build/household-planning-traces-worktree/build/planning-trace-tests/original-annual/`.

The independent unchanged-policy mature reference also completed all 265 days
from the original day100 input, ending at day365 with 1,408 living residents and 96
sites. Advance 5,302.36s and fresh validation 16.87s. Its 125,203,552-byte export
SHA-256 is `8f24b3f7098e732e8447e88f0b2dca8f29c278406b7f36bfb0a78e5f9d54a3aa`;
input unchanged, controller inactive. Evidence is in the sibling
`original-mature-off/` directory. These are distinct declared starting points,
not interchangeable baseline trajectories. Neither passing annual repairs the
failed mature planning treatment or establishes improved survival. Timings
under concurrent work are not a matched performance claim.

Targeted gate: `cargo test --locked --test campaign_source_authority --test
campaign_continuation_reference --test conflict_reference -j1 --
--test-threads=1`: **5 cases across 3 targets passed**, zero failed or ignored,
82.37s including a fresh dependency/core build. Artifact directory:
`build/militia-source-authority-worktree/build/militia-source-authority-tests/`.
This does not stand in for the pending integrated and original-horizon gates.


#### First invalid campaign-ending clock (card501)

The corrected militia-authority source68cbc4a passes517cases across71targets
(582.73s) and its pinned normal release, then executes all265actual days of the
original1401-person day100 input. Final day365 validation refuses a durable event;
advance4136.36s, peak504212KiB RSS. It is a failed acceptance run, not an accepted
annual. Its day300 checkpoint independently validates (9.11s), SHA-256
`5b87d3dbd1223edc798e531f27d7a362df802d3e6e7baa46f1ce26a67003345b`.

An exact-source Rust native-owner diagnostic resumes that valid300 checkpoint
and executes every actual resident/job until the first history-invalid day331;
day330 remains valid. This31day diagnostic takes590.49s. It is additional cause
analysis, not a replacement for the required original265day acceptance. The
complete107MiB diagnostic owner and23KiB extracted event are retained under
`build/militia-authority-investigation/history-reproduction/`. They are invalid
evidence, not checkpoints to load as valid worlds.

Event170196 is `campaign_ended` for campaign/1 after Cora Foxdale dies. It retains
the actual campaign-start day280 decision as cause. Its timestamp is
2470901760000, equal to331 times86400 twice. The Godot history API accepts clock
seconds, while Rust `history::record` accepts a simulation day and converts it
internally. Campaign reconciliation had copied the Godot caller's conversion
into this different Rust API. The correction passes331 as a day exactly once;
it changes no campaign eligibility, ending reason, leader state, decision,
authority lease, resources, counters or validator. Strict future timestamps
continue to refuse. The Rust history API now documents this boundary explicitly.

Two new regression cases exercise the existing source fixture's actual campaign
reconciliation and a current-campaign no-op. The ending case declares five input
observations: dead leader, moved leader, abandoned station, missing station and
expiry. Each checks the exact clock, retained named opening cause, unchanged
people/militia/labor/decisions, strict future-date refusal, cold history validation,
complete native-owner roundtrip and idempotence. These are declared transactions,
not claims of simulated deaths, migration or full-year outcomes.

Targeted validation:7cases across4targets, zero failed/ignored,98.08s including
a fresh build. This includes the two new clock cases, two authority-proof cases,
one complete Godot campaign90-to120 comparison, and two existing conflict source
fixtures. Artifacts: `build/campaign-clock-tests/`. A balanced direct-call audit
records126 Rust history call boundaries. Five other seconds-valued callers in
bandit plans/scouting are tracked separately on card502. Their later isolated
correction and actual transaction regressions are documented in
[History clock boundaries](HistoryClockBoundaries.md); the campaign-only source
and its pinned acceptance run remain unchanged.
Own integrated gate, pinned normal release and original full100-to365 rerun
remain required. Main and the installed executable remain unchanged.

#### Completed corrected original mature annual

The campaign-only correction `c9c8c93` now completes its own integrated gate:
519 cases across 72 targets, zero failed or ignored, 815.07s. Its normal release
build takes 578.39s. The 108-input core source fingerprint is
`420b7224aea06bd7276dcb659e90a0fde603bb2c8ee764a1b3b426cf92e61a95`;
pinned engine SHA-256:
`22d1de3273df1c86eeeed5e654607e04b23f9ffd544e6bfe78479d503ef88258`.

It imports the unchanged original 1,401-person day 100 input and executes all
265 actual days through 365, including every resident, job and retained history.
Advance takes 4,295.89s, fresh validation 12.00s, final inspection 4.11s, peak
504,044KiB RSS. The controller is completed and inactive; its requested horizon,
265 frontier/finish jobs, full counters and all exit statuses were checked.
The 125,583,061-byte complete native export has SHA-256
`b9e5deaf76e3b0c9e0b469fcfa9effb3688108015a621c894e1194c00a422fea`.
Independent streaming checks confirm the engine and original input hashes.
The separate owner-aware Rust review reads and hashes the entire saved world,
and agrees with fresh CLI inspection: day365, 1,397 living residents, 149 sites.

New checkpoints 200 and 300 exactly match the previously validated planning
references, respectively `4df1403f...` and `5b87d3db...`. Actual retained event
170196 ends campaign/1 at **28,598,400 seconds = day 331**, after Cora Foxdale dies.
It retains the original day 280 campaign-start decision as cause:
`decision/quiet_valley:level2/atlas/3d12e0d9e905/seed/42/campaign/campaign_start/person/founder/160/0/280`.
The whole saved world passes unchanged strict authority and history checks.
The earlier failed300 run and invalid331 diagnostic are still preserved as
failed evidence; neither was silently repaired or accepted as a checkpoint.
This completes the isolated card 501 blocker acceptance and supplies card 498's
previously missing original mature horizon. It supersedes the earlier pending
status statements, without changing those historical failures.

The final full-year outcome review retains the policy's limitations:

| Starting point / mode | Living at365 | Recorded people | Births after day0 | Dead records | Sites | Contributed farm food | Spent farm tool uses |
|---|---:|---:|---:|---:|---:|---:|---:|
| Original day 100 / planning disabled |1,408|1,410|9|2|96|102,935|1,415|
| Same original day 100 / planning enabled, scoped501 repairs |1,397|1,410|9|13|149|176,912|2,335|
| Original day0 / planning enabled |1,395|1,409|8|14|151|195,313|2,502|

The two mature runs use the same unchanged input and full 265-day horizon; the
planning source additionally includes the documented militia/clock corrections.
This is an honest policy/source outcome comparison, not a same-binary causal
isolation or matched speed claim. The opening run has a different starting
point and cannot substitute for either mature treatment. Both mature runs have
nine births; their eleven-resident final difference corresponds to the net
death-count difference. Twelve people die only in the mature planning run, one
only in its disabled reference, and Neri Greymere dies in both. This is not a
claim that every death has the same cause. The six earlier named recovery
failures remain present. More total farm food does **not** establish improved
survival, guaranteed future foraging, consent or a reason to force a choice.

Read-only reports and full-year comparisons are under
`build/original-annual-review/`, including `review_annual.rs`, the pinned reader,
`reference-result.json`, all three owner reports, `full-year-comparison.json`
and timings. The reader first reproduces the known day200 population 1,394 and
farm contribution 94,024 from the identical 4DF checkpoint. Its build identity
is the separately recorded combined 009540bb reader source; it neither executes
rules nor substitutes for the writer's fresh validation. Native replay frames
retain day0/100/110/120/130/200/300/365 populations, rather than projecting older
counts from current residents or serializing the borrowed execution value.

A further read-only recheck streams all thirteen complete baseline/treatment
exports in the earlier eight-case release matrix, confirming their stored
hashes, five preserved byte matches and saved job/counter comparisons. It also
rehashes both original full-population partial-native continuations to the same
`adee2476...` digest. The execution capture's original intermediate status is
`execution_completed_comparison_pending`; the separate later acceptance record
is completed, with both fresh validations and full-byte equality. These are
rechecked artifacts, not additional simulated cases. The 514-case negative-audit
and current 519-case integrated results, actual normal-seed conserved harvests,
strict refusal/retention tests and original full-owner parity remain the other
parts of card 498's scoped acceptance.

The accepted planning/clock source is now available on main and in the
[placed Rust engine](PlanningAdoption.md). The optional recovery model on card 500
must independently complete its frozen original mature265day and opening365day
experiments; the final negative planning outcomes above are their
reference evidence, not a reason to redefine or shorten those experiments.
