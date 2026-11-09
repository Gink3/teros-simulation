use crate::util::i;
use crate::{conflict, economy, geography, history, residents, Result};
use serde_json::{json, Value};
pub const STAGES: [&str; 27] = [
    "open",
    "resident_departures",
    "reform_review",
    "crop_growth",
    "crop_work",
    "food_orders",
    "caravan_dispatch",
    "subsistence",
    "household_departures",
    "shelter",
    "connections",
    "scout_dispatch",
    "caravan_travel",
    "scout_travel",
    "resident_travel",
    "settlement_loss",
    "group_life",
    "ruin_weathering",
    "roads",
    "resource_renewal",
    "frontier",
    "welfare",
    "associations",
    "institutions",
    "reproduction",
    "monthly_ledgers",
    "finish",
];
pub fn initialize(world: &mut Value) -> Result<()> {
    geography::initialize(world)?;
    residents::initialize(world)?;
    economy::initialize(world)?;
    Ok(())
}
pub fn validate(world: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    if world["kind"] != "teros_setting_export" {
        errors.push("Input must be a Teros setting export".into());
    }
    errors.extend(geography::validate(world));
    errors.extend(residents::validate(world));
    errors.extend(crate::households::validate(world));
    errors.extend(economy::validate(world));
    errors.extend(conflict::validate(world));
    if world["setting_history"].is_object() {
        errors.extend(history::validate(
            &world["setting_history"],
            i(&world["regional_graph"]["simulation_day"]) * crate::DAY,
        ));
        errors.extend(crate::replay::binding_errors(
            &world["setting_history"],
            crate::util::s(&world["regional_graph"]["world"]),
            &world["regional_plan"],
        ));
    }
    errors
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Domain {
    Residents,
    Economy,
    Geography,
    Conflict,
    Environment,
    Households,
}
pub fn stage_operations(stage: &'static str) -> Vec<(Domain, &'static str)> {
    use Domain::*;
    if ["resource_renewal", "roads", "ruin_weathering"].contains(&stage) {
        return vec![(Environment, stage)];
    }
    if stage == "open" {
        return vec![
            (Conflict, stage),
            (Residents, stage),
            (Economy, stage),
            (Geography, stage),
        ];
    }
    if stage == "crop_work" {
        return vec![(Households, stage), (Economy, stage)];
    }
    if stage == "reform_review" {
        vec![
            (Residents, "reform_leadership"),
            (Residents, "reform_contestation"),
            (Conflict, "reform_campaigns"),
            (Conflict, "reform_clashes"),
            (Residents, "reform_office_handover"),
            (Residents, "reform_office_seizure"),
            (Conflict, "reform_militia"),
            (Residents, "reform_institution_reforms"),
        ]
    } else {
        vec![
            (Residents, stage),
            (Economy, stage),
            (Conflict, stage),
            (Geography, stage),
        ]
    }
}
pub fn process_day(world: &mut Value) -> Result<Value> {
    let day = i(&world["regional_graph"]["simulation_day"]) + 1;
    if world["regional_graph"].get("day_work").is_none() {
        world["regional_graph"]["day_work"] = json!({"version":17,"day":day,"stage":0,"index":0,"settlements":[],"causes":{},"traffic":{"commerce":{},"scout":{},"all":{}}});
        if i(&world["regional_graph"]["action_day"]) != day {
            world["regional_graph"]["action_day"] = json!(day);
            world["regional_graph"]["committed_actions"] = json!({});
        }
    }
    let cursor = world["rust_execution"].get("stage").map(i).unwrap_or(0);
    if cursor < 0 || cursor >= STAGES.len() as i64 {
        return Err("Invalid Rust stage cursor".into());
    }
    let operation_cursor = world["rust_execution"].get("operation").map(i).unwrap_or(0);
    for (index, stage) in STAGES.iter().enumerate().skip(cursor as usize) {
        world["regional_graph"]["day_work"]["stage"] = json!(index);
        let operations = stage_operations(stage);
        let start = if index == cursor as usize {
            operation_cursor
        } else {
            0
        };
        if start < 0 || start >= operations.len() as i64 {
            return Err("Invalid Rust operation cursor".into());
        }
        for (op, (domain, step)) in operations.into_iter().enumerate().skip(start as usize) {
            let runtime = crate::util::ensure_object(&mut world["rust_execution"]);
            runtime.insert("version".into(), json!(1));
            runtime.insert("day".into(), json!(day));
            runtime.insert("stage".into(), json!(index));
            runtime.insert("operation".into(), json!(op));
            match domain {
                Domain::Residents => residents::run_stage(world, step, day)?,
                Domain::Economy => economy::run_stage(world, step, day)?,
                Domain::Geography => geography::run_stage(world, step, day)?,
                Domain::Conflict => conflict::run_stage(world, step, day)?,
                Domain::Households => crate::households::run_stage(world, step, day)?,
                Domain::Environment => crate::environment::run_stage(world, step, day)?,
            }
            if let Some(error) = world["rust_execution"].get("error").and_then(Value::as_str) {
                return Err(error.into());
            }
        }
    }
    world["regional_graph"]["simulation_day"] = json!(day);
    world["regional_graph"]
        .as_object_mut()
        .map(|m| m.remove("day_work"));
    world
        .as_object_mut()
        .ok_or("World must be an object")?
        .remove("rust_execution");
    let sample = history::sample(world, day);
    if let Some(error) = world["rust_execution"].get("error").and_then(Value::as_str) {
        return Err(error.into());
    }
    Ok(sample)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn political_jobs_retain_original_cross_domain_order() {
        assert_eq!(
            stage_operations("reform_review")
                .iter()
                .map(|(_, s)| *s)
                .collect::<Vec<_>>(),
            vec![
                "reform_leadership",
                "reform_contestation",
                "reform_campaigns",
                "reform_clashes",
                "reform_office_handover",
                "reform_office_seizure",
                "reform_militia",
                "reform_institution_reforms"
            ]
        );
    }
}
