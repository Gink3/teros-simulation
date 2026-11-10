# Resident value importance in political evaluation

Rust card **421**, continuing the unfinished political-preference work on **371**.
This adds an explicitly enabled evaluator to the [learned-values model](PoliticalLearning.md).
People can disagree strongly about a subject they consider unimportant. Conviction
still controls learning resistance; it does not secretly increase political support.

## Activation and compatibility

```sh
cargo run -- generate --seed=42 --scope=region --biome=forest \
  --width=16 --height=16 --settler-parties=4 --values-model=learned_v2 \
  --enable-social-learning --enable-value-salience --output=build/salient-opening.json
cargo run -- advance --input=build/salient-opening.json --days=30 \
  --output=build/salient-month.json
cargo run -- validate --input=build/salient-month.json
```

To upgrade an existing completed-day world into a separate file:

```sh
cargo run -- advance --input=build/old-world.json --days=30 \
  --enable-learned-values --enable-value-salience --output=build/salient-copy.json
```

Social learning is optional and independent. Salience requires learned values;
`--enable-value-salience` and `--enable-value-salience=true` mean the same thing.
False flags and partial-day upgrades fail before output publication. Activation is
idempotent, records the actual day and changes no people, past decisions or history.
The saved policy is `society.politics.value_salience`, version 1, with its six-axis
registry and declared origin. Malformed policies and orphan policies without
learned values fail validation.

Worlds without this policy retain their previous scoring, including learned_v2
worlds created before this feature. Existing native source fixtures remain unchanged.
Build a fresh release executable before selecting it in the Python workbench.
No Python/Godot display or consumer changes are included here.

## Score and actual decision effects

Evaluation compares the current learned six governance positions against a political
program. It uses the resident's importance, not the program author's importance.
For comparable axes:

```text
weighted_distance = sum(abs(position_bps - program_points * 100) * importance_bps)
total_importance = sum(importance_bps)
fit = 100 - floor(weighted_distance / (100 * total_importance))
```

Positions and importance remain fixed point until the final integer 0–100 score.
Zero-importance axes contribute neither disagreement nor agreement. If nothing is
comparable and important, fit is **50**, a neutral evaluation rather than perfect
agreement. Unknown subjects are not zero-valued opposition. Persisted worlds must
still satisfy the ordinary learned-values and political-program validators.

Example: a resident agrees completely with a program on authority and disagrees
completely on the other five governance axes. With equal importance, fit is 17.
If only authority matters, fit is 100. If no subject matters, fit is 50. Affinity is
not membership, consent, loyalty, legitimacy or a mandate.

Both `politics::affinities` and `organizations::fit` use this evaluator when enabled.
Existing organization endorsement/exit, coordinator elections, institutional ballots,
reform and contest callers therefore receive importance-weighted program fit.
The ordinary action weights, fear, knowledge, eligibility, labor, funds, independent
participation and vote draws still apply. This feature does not itself appoint a
ruler, form a faction, create a rebellion or change a person's values.

Only the existing six-axis political programs are evaluated. The other thirteen
learned subjects remain available to the learning model but are not invented as
additional policy fields or voting criteria. Extending concrete policy options and
their decision hooks remains future work.

## Saved inputs and continuation

Political proposals built through the shared organization/government base capture
the active policy and the resident's fixed-point positions/importance, including
zero-importance entries. The [upbringing extension](Upbringing.md) captures
unknown subjects as explicit nulls. Changing a captured input invalidates a pending transaction,
even if the rounded program-fit score happens to stay the same. Conviction is not
captured as a scoring input because it governs learning instead.

Named decisions copy this snapshot into `decision.value_salience`. Validation checks
snapshot shape, dates and ranges, and recomputes captured association/civic fit
where present. Retained civic ballots are checked from their own decision proofs,
including after rolling diagnostic eviction. Historical validation uses captured
values rather than today's preferences. Existing leases and history rules still
bind the enclosing actions. This is not a new universal cryptographic verification
system for every historical political context.

Full-day and saved atomic-job execution use the same evaluator. No extra RNG draws
are introduced by calculating a score. Opted-in political choices can differ because
their actual input weights differ; feature-off source continuation stays unchanged.

## Validation

`tests/value_salience.rs` covers explicit/idempotent activation, unchanged people and
history, orphan/malformed policies, invalid importance, ranking reversals, neutral
indifference, fixed-point affinity, an actual invitation/endorsement transaction,
stale inputs, captured explanation checks and full/resumed world equivalence with
social learning enabled. CLI boundary cases share the extension activation harness
with social learning, including rejected upgrades and source-file preservation.
The integrated Rust gate retains the source-backed month/year/campaign fixtures.
Results, limitations and commit evidence are recorded on card 421.
