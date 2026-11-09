//! Political conflict, named militia, and bandit reconnaissance/planning.
//!
//! These operations use the shared society, graph, history and labor records;
//! no second authority or population ledger is created here.
pub mod bandit_plans;
pub mod bandit_scouting;
pub mod campaigns;
pub mod clashes;
pub mod day;
pub mod militia;

use serde_json::Value;

pub fn initialize(world: &mut Value, day: i64) -> Result<(), String> {
    campaigns::initialize(world, day)?;
    militia::initialize(world, day)?;
    clashes::initialize(world, day)?;
    bandit_plans::initialize(world, day)?;
    bandit_scouting::initialize(world, day)?;
    Ok(())
}

/// Execute only conflict-owned work at its assigned day stage.
pub fn run_stage(world: &mut Value, stage: &str, day: i64) -> Result<(), String> {
    match stage {
        "open" => initialize(world, day - 1),
        "scout_dispatch" => dispatch_scouts(world, day),
        "reform_campaigns" => campaigns::run_stage(world, day),
        "reform_clashes" => clashes::run_stage(world, day),
        "reform_militia" => militia::run_stage(world, day),
        _ => Ok(()),
    }
}

pub fn validate(world: &Value) -> Vec<String> {
    let mut out = Vec::new();
    out.extend(campaigns::validate(world));
    out.extend(militia::validate(world));
    out.extend(clashes::validate(world));
    out.extend(bandit_plans::validate(world));
    out.extend(bandit_scouting::validate(world));
    out
}

pub fn dispatch_scouts(world: &mut Value, day: i64) -> Result<(), String> {
    bandit_scouting::dispatch(world, day)
}
pub fn group_begin(world: &mut Value, group_id: &str, day: i64) -> Result<(), String> {
    bandit_scouting::prepare_food(world, group_id, day)?;
    bandit_plans::advance(world, group_id, day)
}
pub fn after_raid(
    world: &mut Value,
    group_id: &str,
    target_id: &str,
    day: i64,
    result: &Value,
) -> Result<(), String> {
    bandit_plans::after_raid(world, group_id, target_id, day, result)
}
pub fn group_finish(world: &mut Value, group_id: &str, day: i64) -> Result<(), String> {
    bandit_plans::finish(world, group_id, day)
}
pub fn groups_finish(world: &mut Value, day: i64) -> Result<(), String> {
    bandit_scouting::complete_returns(world, day)
}
