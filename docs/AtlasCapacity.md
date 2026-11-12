# Atlas-scaled settlement capacity

The old regional graph and sustainable-food validator each imposed a fixed
256-site limit. A normal 10,000-resident, 30-day run reached its final day but
could not publish a validated world because resident founding exceeded these
prototype limits. This was a failed scale check, not a successful benchmark.

New CLI worlds default to `generate --world-capacity=atlas_v1`. Graph version 19
requires an `entity_capacity` version-1 policy recording the atlas dimensions,
activation day and existing resource anchors. The graph permits one settlement
per atlas sector, in addition to those resource anchors. Resource IDs, resource
types and locations must remain consistent with the saved anchors. Duplicate
settlement locations and invented policy fields are rejected. The road bound is
derived from the number of site pairs, with the legacy minimum of 512; existing
road identity and endpoint validation still applies.

Sustainable-food ledgers are bounded by the actual graph settlement IDs. An
orphan ledger fails validation even if matching society metadata was fabricated.
This capacity policy changes storage validation; it grants no stocks, workers,
tools, food, buildings or resident decisions.

For a valid existing world at a completed-day boundary:

```sh
target/release/teros-simulation advance --input=build/world.json \
  --days=30 --enable-atlas-capacity --output=build/world-day30.json
```

The input remains unchanged. Upgrade activation preserves existing people,
stocks, finite resources and history. It rejects partial-day checkpoints;
finish that day before requesting the upgrade. Saved graph versions 1–18 retain
their original bounds. `generate --world-capacity=legacy` explicitly keeps graph
18 for compatibility work. The library geography generator also retains legacy
capacity until its caller explicitly activates the policy. Old executors reject
graph 19 rather than silently interpreting it as a legacy world.

This is not a claim of unlimited scale. Atlas generation has its own sector
budget, and faction, group, toolwork and historical-snapshot registries retain
their existing limits. Capacity tests exercise real resident founding beyond
256 settlements, census binding, malformed-policy rejection, JSON roundtrips
and partial-day continuation. Large-population release evidence belongs in
[ResidentScaling.md](ResidentScaling.md); focused tests do not establish
long-horizon performance or population survival.

Verification of this increment: `cargo test --all-targets` passed 241 cases
across 43 targets in 454.22 seconds; the release build passed in 389.44 seconds.
The CLI test also compares upgraded and legacy one-day results in full after
removing the two capacity metadata fields. The original 10,000-resident,
30-day case now succeeds with explicit capacity activation. The saved world
independently validates and retains all10,000 residents,693 settlements and693
food ledgers. The input is unchanged. It took962.109 seconds end to end with
peak RSS1,425,908 KiB under concurrent load. This proves this case's capacity
repair, not an unlimited or long-horizon performance claim. Its pinned release source
fingerprint is `7692b866bbf647fee24f340607d1559848a25149a88b055993870aa009772fae`.
Run artifacts live under ignored `build/scaling-current/capacity-*` paths.
The saved normal-scale day30 world also reloads and advances to a validated
day31 output in56.24s, with peak RSS1,457,592 KiB. The separate >256-settlement
fixture verifies equality between uninterrupted and serialized partial-day
continuation; the day31 scale run alone does not establish that equality.

Follow-up437 found that the original partial-day fixture's fixed57-job pause
could occur during crop work, before the frozen settlement roster existed. It
therefore did not establish food-stage checkpoint support beyond256 settlements.
The durable cursor still imposed that old ceiling: the actual10,000-resident
world rejected `step --jobs=3049` at the day31 food opening, before publishing a
checkpoint. A regression paused at the actual stage reproduces the same failure.

Durable cursor validation now derives its roster bound from the verified atlas
capacity policy. Legacy worlds retain256. Missing, malformed or inflated policy
cannot grant additional capacity. Sorted unique actual settlement identities,
complete frozen rosters, stage/index bounds and food-cause requirements still
apply; resource sites cannot stand in for frozen settlements. Capacity upgrades
remain restricted to completed-day worlds and are not applied during resume.

The updated fixture reaches the real food-stage opening with more than256
resident-built settlements, validates after the first food job, serializes/reloads
and compares continuation with uninterrupted execution. Corruption checks cover
policy, legacy bounds, duplicate/invented/resource/omitted roster entries,
premature stages, invalid indices, malformed shapes and missing/malformed causes.
Both accepted and rejected checkpoint validation preserve the original state and
calendar. Native release evidence and exact-case commands are recorded in
[ResidentScaling.md](ResidentScaling.md); this repair changes checkpoint
acceptance, without changing decisions, stock, labor, receipts or world formats.

Release acceptance for437: the actual10,000-resident world publishes/reloads its
693-settlement food opening and first-food-job checkpoint. The resumed day31
world has the exact uninterrupted state after the existing whole-number JSON
normalization: eight food observations are encoded as`1` rather than`1.0`, making
the file16 bytes smaller. All other values match, and104 compressed block pairs
independently pass integrity checks with identical encodings. This is semantic
state equality, not a claim of resumed-file SHA equality. The new uninterrupted
day31 file still matches the established SHA byte for byte. Legacy one-job files
also remain byte-identical. Native acceptance includes28 executions (11 expected
accepts/17 rejects), with unchanged inputs and explicit policy/roster/cause
corruption checks. The full Rust gate passes273 cases/45 targets in278.07s;
release build passes in365.08s under the running civic quarter.
