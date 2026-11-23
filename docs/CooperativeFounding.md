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
