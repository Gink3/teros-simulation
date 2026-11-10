# Geography port inventory

Reference: Teros source working tree based on `409f9b3f013dbd744aa221779f1a6a3431d8b981`. Target boundary is the engine-independent setting export and simulation contract.

## Status

| Source module | Status | Notes |
|---|---|---|
| `setting_names.gd` | Ported | Identity based character, settlement, faction names, theme selection, collision suffixing, and SHA-256 roll implemented in `src/geography/names.rs`. |
| `regional_world.gd` | Ported | Regional cells, f32 noise-compatible terrain/climate samples, priority-flood receiver order, runoff, lake bodies, river channels, seams, chunk contracts and deterministic reconstruction validation are implemented in `regional_world.rs`. Four Godot reference plans compare field for field. |
| `planet_climate.gd` | Ported | Settings, climate errors, latitude, thermal bias, and biome thresholds are in `climate.rs`. |
| `regional_graph.gd` | Generation ported; validation partial | Opening settlements, factions, resource sites, forage stocks and terrain-aware roads are implemented in `regional_graph.rs`; a Godot opening graph fixture checks generated fields. Validation checks stable generated site identity plus saved road/site structure, while the original exhaustive versioned runtime receipts validator is not yet fully reproduced. |
| `regional_wildlife.gd` | Behavior ported; validation partial | Opening cohorts, weather, seasonal movement, multi-day journeys, movement history and population conservation are implemented in `wildlife.rs`; exact Godot checkpoint and weather fixtures are included. Input validation covers atlas binding, populations, travel and movement receipts; exhaustive source checks for every option score and action-specific constraint remain incomplete. |
| `overworld_plan.gd`, `geography.gd` | Outside export boundary | These build playable local tile geography; the export tool consumes the regional atlas instead. |
| `ecology.gd` | Outside current macro export boundary | Local ecosystem patch simulation is part of playable terrain materialization, not the regional export contract. |

`generate` creates the regional export envelope, with the source-compatible empty graph for settler initialization and generated regional graph for established initialization. Validation treats a saved resident-founded frontier as a dynamic graph even when its descriptive `initialization` field contains scenario prose, and uses `generation_settings.initialization` when available. Wildlife state is initialized at day 0 and advanced at the finish stage. Local terrain modules (`overworld_plan.gd`, `geography.gd`) and local ecosystem simulation (`ecology.gd`) are outside the macro export boundary.

## Determinism note

The geography roll takes the first four SHA-256 bytes of `seed/geography/v1/{identity}/{salt}`, interprets them as a big-endian integer, masks to 31 bits, then takes modulo `count`. Godot's `FastNoiseLite` default is OpenSimplex2S with FBm and five octaves; the Rust port sets these defaults explicitly and recalculates octave normalization. Water heap priorities preserve the source's f32 priority and index tie ordering. Source fixtures cover forest, desert, planet and legacy regional plans, plus opening graph and wildlife checkpoints.
