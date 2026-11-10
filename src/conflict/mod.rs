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
        "reform_campaigns" | "reform_clashes" | "reform_militia" => {
            while !process_job(world, stage, day)? {}
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Advance one durable source work item for the requested civic microstage.
/// `false` means the stored cursor has more work; `true` means complete.
pub fn process_job(world: &mut Value, step: &str, day: i64) -> Result<bool, String> {
    match step {
        "reform_campaigns" => campaigns::process_job(world, day),
        "reform_clashes" => clashes::process_job(world, day),
        "reform_militia" => militia::process_job(world, day),
        _ => Err(format!("Unknown conflict work stage {step}")),
    }
}

pub fn validate(world: &Value) -> Vec<String> {
    let mut out = Vec::new();
    out.extend(campaigns::validate(world));
    out.extend(militia::validate(world));
    out.extend(clashes::validate(world));
    out.extend(bandit_plans::validate(world));
    out.extend(bandit_scouting::validate(world));
    out.extend(validate_day_work(&world["regional_graph"]));
    out
}

fn validate_day_work(graph: &Value) -> Vec<String> {
    let day = &graph["day_work"];
    for (key, max_phase, max_version, forbidden) in [
        (
            "campaign_work",
            4,
            1,
            &[
                "leadership_work",
                "contest_work",
                "handover_work",
                "seizure_work",
                "militia_work",
            ][..],
        ),
        (
            "clash_work",
            1,
            1,
            &[
                "leadership_work",
                "contest_work",
                "campaign_work",
                "handover_work",
                "seizure_work",
                "militia_work",
            ][..],
        ),
        (
            "militia_work",
            7,
            2,
            &["leadership_work", "contest_work"][..],
        ),
    ] {
        if day.get(key).is_none() {
            continue;
        }
        let work = &day[key];
        let common = work.is_object()
            && crate::util::whole(&day["version"], 4, 17)
            && crate::util::i(&day["stage"]) == 2
            && crate::util::whole(&work["version"], 1, max_version)
            && crate::util::whole(&work["serial"], 1, 100_000_000)
            && crate::util::whole(&work["phase"], 0, max_phase)
            && crate::util::whole(
                &work["index"],
                0,
                crate::util::array(&work["roster"]).len() as i64,
            )
            && crate::util::whole(&work["member"], 0, 100_000)
            && work["roster"].is_array()
            && crate::util::array(&work["roster"]).len() <= 256
            && crate::util::array(&work["roster"])
                .iter()
                .all(Value::is_string)
            && forbidden.iter().all(|k| day.get(*k).is_none());
        let militia_extra = key != "militia_work"
            || work["step"]
                .as_i64()
                .map_or(false, |v| (0..=1).contains(&v));
        let expected_fields = if key == "militia_work" { 7 } else { 6 };
        if !common || !militia_extra || work.as_object().map_or(0, |m| m.len()) != expected_fields {
            return vec![format!(
                "Invalid {} cursor",
                match key {
                    "campaign_work" => "continuing campaign",
                    "clash_work" => "armed clash",
                    _ => "militia",
                }
            )];
        }
        let phase = crate::util::i(&work["phase"]);
        let member = crate::util::i(&work["member"]);
        let step = crate::util::i(&work["step"]);
        if key == "campaign_work"
            && (phase != 1 && phase != 3 && member != 0
                || phase == 4 && !crate::util::array(&work["roster"]).is_empty())
            || key == "clash_work"
                && (phase == 0 && member != 0
                    || crate::util::i(&work["index"]) as usize
                        == crate::util::array(&work["roster"]).len()
                        && member != 0)
            || key == "militia_work"
                && (phase != 4 && phase != 5 && member != 0
                    || phase != 3 && step != 0
                    || phase == 3 && step > 1)
        {
            return vec![format!(
                "Invalid {} work position",
                match key {
                    "campaign_work" => "campaign",
                    "clash_work" => "clash",
                    _ => "militia",
                }
            )];
        }
    }
    Vec::new()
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
