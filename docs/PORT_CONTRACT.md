# Parallel port contract

Reference source: /home/gink/proj/teros working tree (includes pending camp reconnaissance work). Preserve it; do not delete or edit its simulation source during the port. Target is an actual Rust core, with no Godot subprocess or GDScript execution fallback. Source reference is 409f9b3f plus explicit working-tree diffs; capture hashes in port inventory.

Use serde_json::Value as the initial persistence boundary so original fields are not silently dropped. Prefer owned domain records and indexed local work where it helps; do not JSON stringify/parse in inner loops. Determinism, named actors, labor/resource conservation and exact resume matter more than a superficial benchmark.

Root owns Cargo.toml, src/lib.rs, src/main.rs, src/util.rs, src/history.rs, orchestration, Python integration and top-level docs. Agents own only these folders:
- geography agent: src/geography/, src/conflict/, src/government/, associated tests/docs
- residents agent: src/residents/ and tests/residents*, docs/residents-port.md
- economy agent: src/economy/ and tests/economy*, docs/economy-port.md
- root: src/households/, src/environment.rs, history/replay, CLI, scheduler and integration.

Domain API:
```
use serde_json::Value;
pub fn initialize(world: &mut Value) -> Result<(), String>;
pub fn run_stage(world: &mut Value, stage: &str, day: i64) -> Result<(), String>;
pub fn validate(world: &Value) -> Vec<String>;
```
Every domain implements all three. run_stage does nothing only for stages genuinely owned by another domain. Document actual ownership; never silently ignore an unported assigned feature. Geography also exposes `pub fn generate(options: &Value) -> Result<Value,String>` returning a full export envelope with geography and empty graph; residents.initialize creates requested founders. Geography owns `pub fn roll(seed:i64,identity:&str,salt:&str,count:usize)->usize` and name methods under geography::names matching existing source.

Export fields match the historical Teros export in `tools/export_setting_world.gd`: regional_plan, regional_graph, society, setting_history, regional_wildlife, generation_settings, seed, profile_id, format_version, kind. No UI-specific dependencies.

Root util helpers planned: `i(&Value)->i64` accepts integral JSON floats, `s(&Value)->&str`, `b(&Value)->bool`, `array(&Value)->&[Value]`, `object(&Value)->Option<&serde_json::Map<String,Value>>`. Use serde_json::json! freely. Unknown/malformed inputs must return errors rather than panic.

History API: `crate::history::record(world:&mut Value, domain:&str, kind:&str, subject:&str, data:Value, day:i64, cause:&str, chunk:Value)->i64`. Root ensures event IDs, index/archive behavior and snapshots. Record only real decisions and their consequences. Do not fabricate migration, actors, stocks or generic approximate politics instead of porting specific rules.

Run rustfmt and meaningful unit/fixture tests. Do not commit while other agents edit; root integrates and commits completed changes. Keep an explicit function/module parity inventory with unported/partial behavior stated honestly. Report remaining work promptly; a reduced reimplementation is not a completed port.
