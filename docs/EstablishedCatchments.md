# Physical catchments for established opening settlements

Rust card **426** reconciles established-world food support with the physical
catchments already used by resident-founded settlements. A reliable support score
still limits reproduction; stored food alone does not guarantee sustainable growth.
Marked towns also use actual named food work to maintain the existing finite buffer.

## Audit finding

Previously, established generation installed the finite version-2 support ledger
but kept the legacy atlas's forage rates (0–5). Even a rate of five supports only
four people after the existing buffer, while opening settlements contain at least
four residents. Without a year of recorded farming/import evidence, the ordinary
reproduction support gate could therefore refuse growth despite ample stored food
and free beds. Resident-founded towns instead carried actual catchment ecology.

A first whole-year trial corrected habitat alone and still lost all 42 residents.
Tracing its food decisions showed another mismatch: established towns planned refill
work but gathered only the immediate meal, leaving no reserve afterward. They lacked
the existing resident-town buffer flag. Marked catchments now use that established
buffer behavior too, with actual labor/output caps, finite stock and ordinary refusal.
The failed habitat-only trial is retained under `build/established-audit/habitat-only/`.

This was an initialization mismatch, not justification to bypass survival checks.
No previous harvests, imports, meals or parent choices should be fabricated to make
the score higher. Genuine shortages still prevent unsupported growth.

## Generate or explicitly upgrade

New Rust CLI worlds using `--initialization=established --food-support=catchment`
now select `habitat_v1` automatically:

```sh
cargo run -- generate --seed=42 --scope=region --width=8 --height=8 \
  --width-km=512 --biome=forest --initialization=established \
  --output=build/established-opening.json
cargo run -- advance --input=build/established-opening.json --days=365 \
  --output=build/established-year.json
```

Select `--established-catchments=legacy` to retain the previous opening physical
baseline. The choice is separate from `--food-support=legacy`, which selects the
older support model itself. `habitat_v1` requires an established atlas and catchment
support; invalid combinations and unknown modes fail before output publication.
Settler generation keeps its existing resident-founded catchment behavior.

The low-level `geography::generate` API retains its legacy default for source-backed
comparisons. Pass `established-catchments: habitat_v1` explicitly to that API. The
Rust CLI chooses the new default for new established worlds, just as it already
selects the newer action-budget policy for newly generated worlds.

Old unmarked exports keep their saved behavior on ordinary loading/advancement.
Upgrade a separate completed-day copy explicitly:

```sh
cargo run -- advance --input=build/old-established.json --days=30 \
  --enable-food-support --output=build/upgraded-established.json
cargo run -- validate --input=build/upgraded-established.json
```

This also repairs a version-2 support world that never received physical catchments.
The flag is idempotent, accepts no value or `=true`, rejects `=false`, and rejects
partial-day upgrades. It does not alter the input file. Finish the saved day before
requesting the upgrade. Existing legacy ledger conversions retain the earlier
explicit food-policy activation boundary; existing version-2 flow records are kept.

## Physical baseline and conservation

For each settlement, the existing ecology function derives:

- Habitat productivity from the atlas's biome data.
- Accessible area within the ten-kilometer catchment, bounded by sector area.
- Future wild-food renewal from that finite area/productivity.
- Capacity equal to the larger of the captured existing forage stock or twenty
  renewal days.

Initial food reserve, forage stock, population, coins, tools, labor and historical
ledgers remain unchanged. Increased capacity is room for future ecological renewal,
not a deposit of free food. Renewal, gathering, transport, spoilage, ordinary worker
choices and daily ledger conservation continue through their existing code paths.
No farm/import history is inserted to manufacture year-round support.

`regional_graph.established_catchments` records version 1, actual activation day,
origin (`new_world` or `explicit_upgrade`) and the captured stock floor for each
opening settlement. New worlds capture their generated opening stock exactly;
upgrades capture current stock within the prior physical capacity. This prevents
an upgrade from deleting valid existing material in a small catchment.

Atlas validation still regenerates the opening geography and checks all site
identities/resources. Marked settlements must match the exact physical ecology,
renewal rate, capacity, resident food-buffer flag and opening-site roster. Unmarked established worlds retain
the old fixed-baseline checks. Unsupported marker fields/versions, future dates,
missing/extra sites, altered habitat and inflated capacities fail validation.
The marker must have active finite support; declared generation settings cannot
silently lose their saved baseline.

During the audit, explicit conversion from an older food model also exposed a
mutable JSON lookup that created an empty `frontier` registry in established worlds.
Activation now accesses existing patches without creating that unrelated domain.
This preserves established-world ownership and validation during conversion.

## Observed behavior and checks

`tests/established_catchments.rs` covers exact ecology, unchanged stocks/people/history,
idempotent explicit migration with existing flow records, legacy-model conversion,
partial/settler rejection, malformed/missing/inflated baselines, labor-bounded pantry refilling/refusal, ordinary parent-led
births in sufficient habitat and exact saved-job continuation including magical
inheritance. A separate small-area world retains shortage-based refusal and creates
no wild food when physical renewal is zero. CLI checks cover new defaults, explicit
legacy selection, rejected options/flags, source preservation and real checkpoint
upgrade refusal. Source-backed opening and continuation fixtures remain unchanged.

The short reproduction case uses explicitly shortened gestation/support rules to
exercise delivery, without inserting pregnancies or bypassing parent consent,
actual meals, sustainable capacity or housing. Whole-year observations use the normal
family rules. Results, source/build provenance, limitations and commit evidence are
recorded on card 426 and in generated `build/established-audit/` artifacts.

A matched seed-42 forest-region observation (8×8 sectors, 512 km wide, 365 days,
normal family rules and unchanged decision weights) started both worlds with the
same 42 named people and food stocks. The legacy opening baseline ended with zero
living residents, zero births and 42 deaths. The physical catchment plus resident
buffer ended with 51 living residents, nine births and zero deaths. Both persisted
year-end worlds passed standalone validation. These are results for one seeded
scenario, not a general survival guarantee or a performance benchmark. The runs
used the same pinned debug executable while tests ran concurrently.

The integrated `cargo test --all-targets` gate passed 210 tests across 32 nonempty
targets (89.66 seconds summed test execution). Focused coverage includes eight
established-catchment cases and the CLI boundary suite. Full logs, executable hash,
matched exports and a machine-readable summary are under the ignored
`build/established-audit/` directory; the gate log is
`build/established-catchments-final.log`. Generated evidence is local and is not
included in Git.

This does not guarantee population growth or survival. Small habitats, labor shortage,
food spoilage, lost deliveries, hostile acts and inadequate housing can still prevent
it. No new crop species, habitat expansion, farming institution or trading partner
appears automatically. More detailed ecology and established production provenance
remain broader simulation work. Python/Godot presentation is unchanged.
