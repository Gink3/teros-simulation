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
(1 case, 1.12 seconds). The full current all-target gate is running; this is not
release acceptance. Failed attempts and the frozen complete source manifest remain
available in the ignored evidence directory.

Release acceptance remains pending. It requires the complete all-target gate,
matched full controls, the original 1,401-resident active month, complete mature
and opening saved-year validation/publication/reload comparisons, and preserved
invalid-history refusal. Smaller fixtures do not establish long-run performance.
The separate food-sharing annual trials remain unchanged and mandatory for their
own feature acceptance. Reference Teros/Python/Godot sources remain unchanged.
