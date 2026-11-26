# Collective private-food contributions

`government::food_stores::collective` lets shared-settlement owners discuss and
fund a finite public contribution. Each living adult owner makes a separate
weighted decision. This is an explicit Rust API; autonomous civic selection and
the complete request-to-frontier-meal policy remain on Teros card #513.

## Owners and public terms

`Owners::observe(world, site)` joins actual founding receipts, the cofounding
registry and later household admissions to current living households. Every
originally contributing family must remain represented. It checks the complete
ownership-deed prefix, original admission participants and weighted consent,
current household membership, physical presence, home and settlement population.
The charter must preserve `private_household` ownership. A missing or away
family, unknown estate or unsupported ownership transfer refuses the operation.
Civic office alone never supplies private title.

`draft(world, site, quantity, retained_meals, expires)` returns public terms
without spending labor, moving food, reserving stock or granting knowledge. Its
ID depends on world, municipality, site, quantity, buffer, dates and required
household/member/voter IDs. Private balances and opaque proof payloads must not
salt public IDs or personal random choices. Expiry cannot extend beyond the
observed municipal term. Current private food must cover the proposed quantity
and retained meals for every dependent.

## Paid, independent ballots

`prepare_vote(world, proposal, actor)` observes saved `public_food_give` and
`public_food_keep` weights, the world seed and the personal counter. Living
owners aged 18 or older can consent. Missing preferences are not consent; old
admission votes are not a new gift authorization. Preparation has no side effects.

`cast(world, intent)` rechecks those facts and spends actual resident work,
action capacity and a counter. The first paid ballot publishes the proposal.
Later owners spend their own work reading that publication and voting. Votes
can accumulate across days. A later paid keep vote withdraws only that actor's
prior give vote. An input-declared consent map cannot replace these receipts.
A ballot transfers no food.

`inspect(world, proposal_id)` reports publication, latest named consents,
recorded unanimity, expiry and closing receipt/quantity. Recorded unanimity is
historical information. Current ownership, authority, work, meal and stocks
must still permit an actual withdrawal.

## A physical contribution

`deposits::prepare(world, proposal_id, actor)` requires every latest required
ballot to be give, unchanged owner/adult roster and authority, an unexpired
proposal, the real current-day meal, reconciled private accounts and sufficient
food after the dependent buffer. It checks the actual public account, shared
storage activation and donor work. The final giver independently chooses give
or keep using current weights and their counter.

`deposits::commit(world, intent)` repeats current checks. A give moves exactly
the proposed quantity from private `food_reserve` to the public pool, updates
period `ledger_transferred` and lifetime `public_food_given`, and closes the
proposal. A final keep spends work and closes it without moving food. A closed
proposal cannot be spent or voted on again. Neither choice changes coins,
recipient nutrition or reproductive food support. Public spoilage and shared
capacity continue through ordinary jobs; monthly accounting does not reset the
lifetime contribution marker.

Collecting the pool still requires a separately approved
[allowance](MunicipalFoodGrants.md), actual
[addressed knowledge](MunicipalFoodNotices.md) and an independent
[receiving decision](MunicipalFoodDelivery.md). Ordinary later meals provide
nutrition.

## Persistence and verification

The first ballot declares `municipal_collective_food_v1` beneath the public-food
history header with world, time and first-event anchors. Its shared-storage
contract is mandatory. Older readers reject the extension. Worlds without its
declaration retain their existing behavior.

Paid decisions and effects bind source receipts, work, location, attribution
and complete transition commitments. Replay derives agendas, latest consents
and closing state from durable history. It joins original title/authority
evidence, the real world seed, actual earlier paid ballots and actual meal
evidence, then reconciles stocks and lifetime debits. Matching rewritten source
and effect checksums cannot substitute a foreign seed or unpaid consent.
Unexpected errors after mutation poison execution rather than continuing.

Use `NativeDocument::with_world` for native execution. Save, clone and export
the complete owner, never its borrowed execution Value. Compare complete
ordinary/native state, history and counters through partial work, cold reload
and later days. `NativeDocument::read` canonicalizes integral float values;
wire-byte comparisons must apply the same load boundary to both worlds.
Preserve and explain raw differences rather than changing rules to hide them.

Portable fixtures are losslessly compressed whole original worlds: the
cooperative day-120 export and the 1,401-resident cofounding annual day-100
checkpoint. Do not trim actors, rewrite stocks or move people to force a
positive result. Original annual controls establish compatibility separately;
they do not accept an automatically enabled civic policy.
