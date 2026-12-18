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
    let new_residents = !world["society"]["people"].is_object();
    let new_store_food=residents::food_aid::stores::policy::preflight_initialization(world,new_residents)?;
    let new_food_requests=residents::food_aid::requests::policy::preflight_initialization(world,new_residents)?;
    let new_food_aid = residents::food_aid::policy::preflight_initialization(world,new_residents)?;
    let new_recovery = residents::recovery_planning::preflight_initialization(world, new_residents)?;
    let new_household_planning = residents::household_planning::preflight_initialization(world, new_residents)?;
    geography::initialize(world)?;
    residents::initialize(world)?;
    economy::initialize(world)?;
    if new_residents && world["generation_settings"]["frontier_farming"]==economy::frontier_farming::MODEL {economy::frontier_farming::enable(world)?;}
    if new_residents && world["generation_settings"]["founding_communities"]==residents::cofounding::policy::MODEL {
        residents::cofounding::policy::enable(world)?;
    }
    if new_residents && geography::living(&world["regional_plan"]) { crate::government::food_stores::rounds::preferences(world); }
    if new_household_planning { residents::household_planning::initialize_generated(world)?; }
    if new_recovery { residents::recovery_planning::initialize_generated(world)?; }
    if new_food_aid { residents::food_aid::policy::initialize_generated(world)?; }
    if new_store_food{residents::food_aid::stores::policy::initialize_generated(world)?;}
    if new_food_requests{residents::food_aid::requests::policy::initialize_generated(world)?;}
    Ok(())
}
fn validate_state(world: &Value, day: i64) -> Vec<String> {
    let mut errors = economy::frontier_farming::errors(world);
    {
        let _scope = crate::validation_profile::scope("residents.validate");
        errors.extend(residents::validate(world));
    }
    {
        let _scope = crate::validation_profile::scope("embodiment.errors");
        errors.extend(crate::embodiment::errors(world));
    }
    {
        let _scope = crate::validation_profile::scope("households.validate");
        errors.extend(crate::households::validate(world));
    }
    {
        let _scope = crate::validation_profile::scope("government.validate");
        errors.extend(crate::government::validate_at(&world["society"],&world["regional_graph"],day));
    }
    {
        let _scope = crate::validation_profile::scope("households.handover.errors");
        errors.extend(crate::households::handover::errors(world));
    }
    {
        let _scope = crate::validation_profile::scope("households.seizure.errors");
        errors.extend(crate::households::seizure::errors(world));
    }
    {
        let _scope = crate::validation_profile::scope("economy.validate");
        errors.extend(economy::validate(world));
    }
    {
        let _scope = crate::validation_profile::scope("conflict.validate");
        errors.extend(conflict::validate(world));
    }
    if world["setting_history"].is_object() {
        {
            let _scope = crate::validation_profile::scope("history.validate");
            errors.extend(history::validate(
                &world["setting_history"],
                day * crate::DAY,
            ));
        }
        {
            let _scope = crate::validation_profile::scope("replay.binding_errors");
            errors.extend(crate::replay::binding_errors(
                &world["setting_history"],
                crate::util::s(&world["regional_graph"]["world"]),
                &world["regional_plan"],
            ));
        }
    }
    errors
}
// These replay readers need the real completed/pending clocks. Never call
// them from validate_state's temporarily advanced observed-day calendar.
pub(crate) fn validate_food_ledgers(world:&Value)->Vec<String>{
    let mut errors=crate::government::food_grants::errors(world);
    errors.extend(geography::husbandry::errors(world));
    errors.extend(residents::works::errors(world));
    errors.extend(crate::government::food_notices::errors(world));
    errors.extend(crate::government::food_stores::errors(world));
    errors.extend(residents::food_aid::stores::errors(world));errors
}
pub fn validate(world: &Value) -> Vec<String> {
    let _scope = crate::validation_profile::scope("scheduler.validate");
    let mut errors = Vec::new();
    if world["kind"] != "teros_setting_export" {
        errors.push("Input must be a Teros setting export".into());
    }
    {
        let _scope = crate::validation_profile::scope("geography.validate");
        errors.extend(geography::validate(world));
    }
    errors.extend(residents::recovery_planning::errors(world));
    errors.extend(residents::food_aid::policy::errors(world));
    errors.extend(residents::food_aid::requests::policy::errors(world));
    errors.extend(validate_state(
        world,
        i(&world["regional_graph"]["simulation_day"]),
    ));
    errors.extend(validate_food_ledgers(world));
    errors.extend(crate::infestations::errors(world));
    errors.extend(crate::industry::errors(world));
    errors.extend(crate::campaign::errors(world));
    errors.extend(crate::projection::persistence::errors(world));
    errors.extend(crate::resident_races::errors(world));
    errors
}
/// Validate an atomic job boundary without copying the entire resident registry.
/// State receipts may be dated on the in-progress day; wildlife remains at the
/// last completed day until the final job. The original calendar is restored.
pub fn validate_checkpoint(world: &mut Value) -> Vec<String> {
    let _scope = crate::validation_profile::scope("scheduler.validate_checkpoint");
    if world["regional_graph"].get("day_work").is_none() {
        return validate(world);
    }
    let mut errors = {
        let _scope = crate::validation_profile::scope("scheduler.cursor_errors");
        cursor_errors(world)
    };
    if !errors.is_empty() {
        return errors;
    }
    if world["kind"] != "teros_setting_export" {
        errors.push("Input must be a Teros setting export".into());
    }
    {
        let _scope = crate::validation_profile::scope("geography.regional_world.validate");
        errors.extend(geography::regional_world::validate(&world["regional_plan"]));
    }
    let previous = world["regional_graph"]["simulation_day"].clone();
    let completed = i(&previous);
    let observed = i(&world["regional_graph"]["day_work"]["day"]);
    world["regional_graph"]["simulation_day"] = json!(observed);
    let established = world["society"].get("frontier").is_none()
        && world["generation_settings"]
            .get("initialization")
            .and_then(Value::as_str)
            .or_else(|| world.get("initialization").and_then(Value::as_str))
            != Some("settlers");
    {
        let _scope = crate::validation_profile::scope("geography.regional_graph.validate");
        errors.extend(geography::regional_graph::validate(
            &world["regional_graph"],
            &world["regional_plan"],
            established,
        ));
    }
    errors.extend(validate_state(world, observed));
    world["regional_graph"]["simulation_day"] = previous;
    // Recovery replay checks the real saved completed/pending clocks. The
    // temporary observed-day calendar above is only for ordinary state receipts.
    errors.extend(residents::recovery_planning::errors(world));
    errors.extend(residents::food_aid::policy::errors(world));
    errors.extend(residents::food_aid::requests::policy::errors(world));
    errors.extend(validate_food_ledgers(world));
    errors.extend(crate::infestations::errors(world));
    errors.extend(crate::industry::errors(world));
    errors.extend(crate::campaign::errors(world));
    if world.get("regional_wildlife").is_some() {
        let _scope = crate::validation_profile::scope("geography.wildlife.errors");
        errors.extend(geography::wildlife::checkpoint_errors(
            &world["regional_wildlife"],
            &world["regional_plan"],
            completed,
            world["regional_graph"].get("day_work").is_some(),
        ));
    }
    errors
}
pub fn cursor_errors(world: &Value) -> Vec<String> {
    let graph = &world["regional_graph"];
    let Some(w) = graph.get("day_work") else {
        return Vec::new();
    };
    let day = i(&graph["simulation_day"]) + 1;
    let phase = i(&w["stage"]);
    let index = i(&w["index"]);
    let sites = crate::util::array(&w["settlements"]);
    if !w.is_object()
        || !crate::util::whole(&w["version"], 1, 17)
        || i(&w["day"]) != day
        || i(&graph["action_day"]) != day
        || !crate::util::whole(&w["stage"], 1, 26)
        || !w["settlements"].is_array()
        || !w["causes"].is_object()
        || !w["traffic"].is_object()
        || w["traffic"].as_object().map_or(0, |m| m.len()) != 3
        || index < 0
        || index > 0.max(sites.len() as i64 - 1)
    {
        return vec!["Invalid durable regional cursor".into()];
    }
    // Atlas worlds can freeze more than the legacy256 settlements. Derive the
    // bound from the same verified structural policy used by graph validation;
    // malformed/missing/inflated policies must not grant a larger cursor budget.
    let limit = match crate::capacity::limits(graph) {
        Ok(limits) => limits.sites,
        Err(error) => return vec![format!("Invalid durable regional capacity: {error}")],
    };
    if sites.len() > limit {
        return vec!["Invalid durable regional cursor".into()];
    }
    let repeated = [7, 15].contains(&phase) || (phase == 25 && day % 30 == 0);
    if !repeated && index != 0 {
        return vec!["Regional entity cursor is outside a repeated stage".into()];
    }
    if phase < 7 && (!sites.is_empty() || !crate::util::keys(&w["causes"]).is_empty()) {
        return vec!["Premature regional settlement roster".into()];
    }
    let mut previous = "";
    for id in sites {
        let id = crate::util::s(id);
        if id.is_empty()
            || (!previous.is_empty() && id <= previous)
            || !crate::util::array(&graph["sites"])
                .iter()
                .any(|s| s["kind"] == "settlement" && crate::util::s(&s["id"]) == id)
        {
            return vec!["Invalid frozen settlement roster".into()];
        }
        previous = id;
    }
    let expected = if phase == 7 {
        index as usize
    } else if phase > 7 {
        sites.len()
    } else {
        0
    };
    if crate::util::keys(&w["causes"]).len() != expected {
        return vec!["Regional food causes disagree with source cursor".into()];
    }
    if phase >= 7
        && crate::util::array(&graph["sites"]).iter().any(|s| {
            s["kind"] == "settlement"
                && !sites.contains(&s["id"])
                && (phase <= 20 || i(&s["founding_day"]) != day)
        })
    {
        return vec!["Incomplete frozen settlement roster".into()];
    }
    for id in sites.iter().take(expected) {
        let cause = &w["causes"][crate::util::s(id)];
        if !cause
            .as_str()
            .is_some_and(|s| !s.is_empty() && s.len() <= 512)
        {
            return vec!["Invalid durable food cause".into()];
        }
    }
    let mut receipts = std::collections::BTreeSet::new();
    for key in ["commerce", "scout", "all"] {
        let flows = &w["traffic"][key];
        if !flows.is_object() || crate::util::keys(flows).len() > 4096 {
            return vec!["Invalid durable traffic ledger".into()];
        }
        let allowed = match key {
            "commerce" => [13, 14].contains(&phase) || (phase == 12 && i(&w["version"]) >= 12),
            "scout" => [14, 15, 16].contains(&phase),
            _ => phase >= 17,
        };
        if !allowed && !flows.as_object().unwrap().is_empty() {
            return vec!["Durable traffic precedes its source phase".into()];
        }
        for (pair, flow) in flows.as_object().unwrap() {
            if pair.is_empty() || pair.len() > 512 || flow.as_object().map_or(0, |m| m.len()) != 2 {
                return vec!["Invalid durable road flow key or shape".into()];
            }
            if !crate::util::whole(&flow["population"], 0, 100_000_000)
                || !flow["receipts"].is_array()
            {
                return vec!["Invalid durable road flow".into()];
            }
            for r in crate::util::array(&flow["receipts"]) {
                let id = crate::util::s(r);
                if !id
                    .strip_prefix("history/")
                    .and_then(|s| s.parse::<i64>().ok())
                    .is_some_and(|id| id > 0)
                    || !receipts.insert(id)
                {
                    return vec!["Duplicate or invalid durable traffic receipt".into()];
                }
            }
        }
    }
    let known = [
        "version",
        "day",
        "stage",
        "index",
        "settlements",
        "causes",
        "traffic",
        "association_work",
        "leadership_work",
        "contest_work",
        "militia_work",
        "tool_work",
        "campaign_work",
        "admission_work",
        "clash_work",
        "handover_work",
        "caravan_work",
        "survival_work",
        "seizure_work",
    ];
    if w.as_object()
        .unwrap()
        .keys()
        .filter(|k| k.ends_with("_work"))
        .count()
        > 1
    {
        return vec!["Overlapping durable domain jobs".into()];
    }
    for (key, minimum, required_stage, max_phase, max_version) in [
        ("association_work", 1, 22, 5, 1),
        ("leadership_work", 2, 2, 4, 1),
        ("contest_work", 3, 2, 3, 1),
        ("militia_work", 4, 2, 7, 2),
        ("tool_work", 5, 4, -1, 1),
        ("campaign_work", 6, 2, 4, 1),
        ("admission_work", 7, 4, -1, 1),
        ("clash_work", 8, 2, 1, 1),
        ("handover_work", 10, 2, 1, 1),
        ("caravan_work", 12, 12, -1, 1),
        ("survival_work", 15, 1, -1, 1),
        ("seizure_work", 16, 2, 1, 1),
    ] {
        if let Some(cursor) = w.get(key) {
            if i(&w["version"]) < minimum
                || phase != required_stage
                || !crate::util::whole(&cursor["version"], 1, max_version)
                || (max_phase >= 0 && !crate::util::whole(&cursor["phase"], 0, max_phase))
                || (cursor.get("serial").is_some()
                    && !crate::util::whole(&cursor["serial"], 1, 100_000_000))
            {
                return vec![format!("Invalid {key} phase or version")];
            }
        } else if (key == "caravan_work" || key == "survival_work")
            && i(&w["version"]) >= minimum
            && phase == required_stage
        {
            return vec![format!("Missing captured {key} roster")];
        }
    }
    for (k, v) in w.as_object().unwrap() {
        if !known.contains(&k.as_str()) {
            return vec![format!("Unknown regional cursor field {k}")];
        }
        if k.ends_with("_work") {
            if !v.is_object() {
                return vec![format!("Invalid {k} model")];
            }
            if let Some(index) = v.get("index") {
                let maximum = v
                    .get("roster")
                    .or_else(|| v.get("households"))
                    .and_then(Value::as_array)
                    .map_or(100_000, |a| a.len());
                if !crate::util::whole(index, 0, maximum as i64) {
                    return vec![format!("Invalid {k} entity index")];
                }
            }
        }
    }
    Vec::new()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Domain {
    Residents,
    Economy,
    Geography,
    Conflict,
    Environment,
    Households,
    Government,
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
    if stage == "institutions" {
        return vec![(Government, stage)];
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
            (Households, "reform_office_handover"),
            (Households, "reform_office_seizure"),
            (Conflict, "reform_militia"),
            (Government, "reform_institution_reforms"),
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
fn empty_work(day: i64) -> Value {
    json!({"version":17,"day":day,"stage":0,"index":0,"settlements":[],"causes":{},"traffic":{"commerce":{},"scout":{},"all":{}}})
}
fn operation_enabled(step: &str, version: i64) -> bool {
    let minimum = match step {
        "reform_leadership" => 2,
        "reform_contestation" => 3,
        "reform_militia" => 4,
        "reform_campaigns" => 6,
        "reform_clashes" => 8,
        "reform_office_handover" => 10,
        "reform_office_seizure" => 16,
        _ => 1,
    };
    version >= minimum
}
fn incremental(domain: Domain, step: &str) -> bool {
    match domain {
        Domain::Residents => {
            ["reform_leadership", "reform_contestation", "associations"].contains(&step)
        }
        Domain::Conflict => {
            ["reform_campaigns", "reform_clashes", "reform_militia"].contains(&step)
        }
        Domain::Households => [
            "crop_work",
            "reform_office_handover",
            "reform_office_seizure",
        ]
        .contains(&step),
        Domain::Economy => [
            "resident_departures",
            "caravan_travel",
            "subsistence",
            "settlement_loss",
            "monthly_ledgers",
        ]
        .contains(&step),
        _ => false,
    }
}
fn job(
    world: &mut Value,
    domain: Domain,
    step: &str,
    day: i64,
    version: i64,
    food_index: Option<&economy::food_rosters::FoodResidentIndex>,
    association_index: Option<&residents::association_rosters::AssociationResidentIndex>,
) -> Result<bool> {
    if incremental(domain, step) {
        return match domain {
            Domain::Residents if step == "associations" => {
                residents::organizations::process_job_with_index(world, step, day, association_index)
            }
            Domain::Residents => residents::process_job(world, step, day),
            Domain::Conflict => conflict::process_job(world, step, day),
            Domain::Economy => economy::process_job_with_food_index(world, step, day, food_index),
            Domain::Households => {
                if step == "crop_work" {
                    if version >= 7
                        && !crate::households::jobs::process_job(world, "admissions", day)?
                    {
                        return Ok(false);
                    }
                    if version >= 5
                        && !crate::households::jobs::process_job(world, "toolwork", day)?
                    {
                        return Ok(false);
                    }
                    Ok(true)
                } else {
                    crate::households::jobs::process_job(world, step, day)
                }
            }
            _ => unreachable!(),
        };
    }
    match domain {
        Domain::Residents => residents::run_stage(world, step, day)?,
        Domain::Economy => economy::run_stage(world, step, day)?,
        Domain::Conflict => {
            conflict::run_stage(world, step, day)?;
            if step == "open" && world["society"].as_object().is_some_and(|s| !s.is_empty()) {
                world["regional_graph"]["named_registry"] = json!(1);
            }
        }
        Domain::Geography => geography::run_stage(world, step, day)?,
        Domain::Government => crate::government::run_stage(world, step, day)?,
        Domain::Households => crate::households::run_stage(world, step, day)?,
        Domain::Environment => crate::environment::run_stage(world, step, day)?,
    }
    Ok(true)
}
fn finish_resident_traffic(world: &mut Value) {
    let source = world["regional_graph"]["day_work"]["traffic"]["commerce"].take();
    world["regional_graph"]["day_work"]["traffic"]["commerce"] = json!({});
    if let Value::Object(flows) = source {
        for (key, mut flow) in flows {
            let target = &mut world["regional_graph"]["day_work"]["traffic"]["scout"];
            if !target[&key].is_object() {
                target[&key] = flow;
                continue;
            }
            target[&key]["population"] =
                json!(i(&target[&key]["population"]) + i(&flow["population"]));
            if let Value::Array(receipts) = flow["receipts"].take() {
                target[&key]["receipts"]
                    .as_array_mut()
                    .map(|a| a.extend(receipts));
            }
        }
    }
}
/// Execute one source-compatible regional job. A sample is returned only when a
/// complete day commits; intermediate cursors remain durable in day_work.
pub fn process_job(world: &mut Value) -> Result<Option<Value>> {
    process_job_with_indices(world, None, None)
}

fn process_job_with_indices(
    world: &mut Value,
    food_index: Option<&economy::food_rosters::FoodResidentIndex>,
    association_index: Option<&residents::association_rosters::AssociationResidentIndex>,
) -> Result<Option<Value>> {
    residents::food_aid::ensure_execution_available(world)?;
    crate::government::food_stores::storage::preflight(world)?;
    let store_errors=residents::food_aid::stores::policy::capability_errors(world);if !store_errors.is_empty(){return Err(store_errors.join("; "));}
    let recovery_errors = residents::recovery_planning::capability_errors(world);
    if !recovery_errors.is_empty() { return Err(recovery_errors.join("; ")); }
    let planning_errors = residents::household_planning::capability_errors(world);
    if !planning_errors.is_empty() { return Err(planning_errors.join("; ")); }
    residents::cofounding::registry::ensure_execution_available(world)?;
    let farming_errors=economy::frontier_farming::capability_errors(world);
    if !farming_errors.is_empty(){return Err(farming_errors.join("; "));}
    let day = i(&world["regional_graph"]["simulation_day"]) + 1;
    if world["regional_graph"].get("day_work").is_none() {
        crate::actions::refresh_resident_budget(world);
        world["regional_graph"]["day_work"] = empty_work(day);
        world.as_object_mut().map(|m| m.remove("rust_execution"));
        if i(&world["regional_graph"]["action_day"]) != day {
            world["regional_graph"]["action_day"] = json!(day);
            world["regional_graph"]["committed_actions"] = json!({});
        }
    }
    let version = i(&world["regional_graph"]["day_work"]["version"]);
    let phase = i(&world["regional_graph"]["day_work"]["stage"]);
    if !(1..=17).contains(&version)
        || i(&world["regional_graph"]["day_work"]["day"]) != day
        || phase < 0
        || phase >= STAGES.len() as i64
    {
        return Err("Invalid regional job cursor".into());
    }
    let stage = STAGES[phase as usize];
    for (domain, step) in stage_operations(stage) {
        if !operation_enabled(step, version) {
            continue;
        }
        let runtime = crate::util::ensure_object(&mut world["rust_execution"]);
        runtime.insert("version".into(), json!(1));
        runtime.insert("day".into(), json!(day));
        runtime.insert("stage".into(), json!(phase));
        let done = job(
            world,
            domain,
            step,
            day,
            version,
            if stage == "subsistence" { food_index } else { None },
            if stage == "associations" { association_index } else { None },
        )
            .map_err(|error| format!("Day {day}, stage {stage} ({domain:?}/{step}): {error}"))?;
        if let Some(error) = world["rust_execution"].get("error").and_then(Value::as_str) {
            return Err(format!("Day {day}, stage {stage}: {error}"));
        }
        if step == "caravan_travel" {
            crate::embodiment::synchronize_deaths(world);
        }
        if !done {
            return Ok(None);
        }
    }
    crate::embodiment::synchronize_deaths(world);
    if stage == "open" {
        crate::infestations::patrol(world, day)?;
        crate::campaign::frontier::expeditions(world, day)?;
        crate::industry::advance(world, day)?;
    }
    if stage == "caravan_dispatch" {
        let mut settlements = crate::util::array(&world["regional_graph"]["sites"])
            .iter()
            .filter(|s| s["kind"] == "settlement")
            .map(|s| s["id"].clone())
            .collect::<Vec<_>>();
        settlements.sort_by(|a, b| crate::util::s(a).cmp(crate::util::s(b)));
        world["regional_graph"]["day_work"]["settlements"] = json!(settlements);
    }
    if stage == "resident_travel" {
        finish_resident_traffic(world);
    }
    if stage == "scout_dispatch" && version >= 12 {
        economy::commerce::prepare_caravan_roster(world);
    }
    if stage == "finish" {
        world["regional_graph"]["simulation_day"] = json!(day);
        world["regional_graph"]
            .as_object_mut()
            .map(|m| m.remove("day_work"));
        world.as_object_mut().map(|m| m.remove("rust_execution"));
        crate::infestations::advance(world,day)?;
        crate::resident_races::sync(world)?;
        crate::campaign::daily(world,day)?;
        crate::projection::persistence::sync(world)?;
        let sample = history::sample(world, day);
        if let Some(error) = world["rust_execution"].get("error").and_then(Value::as_str) {
            return Err(error.to_owned());
        }
        return Ok(Some(sample));
    }
    let index = i(&world["regional_graph"]["day_work"]["index"]);
    let repeated = ["subsistence", "settlement_loss"].contains(&stage)
        || (stage == "monthly_ledgers" && day % 30 == 0);
    let count =
        crate::util::array(&world["regional_graph"]["day_work"]["settlements"]).len() as i64;
    if repeated && index + 1 < count {
        world["regional_graph"]["day_work"]["index"] = json!(index + 1);
    } else {
        world["regional_graph"]["day_work"]["index"] = json!(0);
        world["regional_graph"]["day_work"]["stage"] = json!(phase + 1);
    }
    if geography::living(&world["regional_plan"]) {
        use crate::government::food_stores::rounds;
        if stage=="open" {
            rounds::collect(world).map_err(|e|format!("Public food collection failed on day {day}: {e:?}"))?;
        } else if stage=="subsistence" && index+1>=count {
            rounds::after_meals(world,day).map_err(|e|format!("Public food council failed on day {day}: {e:?}"))?;
            if geography::agrarian(&world["regional_plan"]) { geography::husbandry::advance(world,day)?; }
        }
    }
    if stage == "frontier" && residents::food_aid::stores::policy::enabled(world) {
        // Still inside the same atomic job. Never rerun subsistence for new sites.
        residents::food_aid::stores::policy::advance(world, day)?;
    }
    Ok(None)
}
// Most jobs only move the outer cursor. Keep the exact JSON values for
// resumed subjobs without allocating a map and field names for every step.
#[derive(PartialEq)]
struct Progress {
    outer: [Value; 3],
    inner: Vec<(String, [Value; 4])>,
}

fn progress_stamp(world: &Value) -> Progress {
    let w = &world["regional_graph"]["day_work"];
    let mut inner = Vec::new();
    if let Some(fields) = w.as_object() {
        for (k, v) in fields {
            if k.ends_with("_work") {
                inner.push((k.clone(), ["serial", "phase", "index", "member"].map(|key| v[key].clone())));
            }
        }
    }
    Progress {
        outer: ["stage", "index", "day"].map(|key| w[key].clone()),
        inner,
    }
}
pub type StageProfile = std::collections::BTreeMap<&'static str, (u64, f64)>;
pub fn process_day(world: &mut Value) -> Result<Value> {
    process_day_measured(world, None)
}
pub fn process_day_profiled(world: &mut Value, profile: &mut StageProfile) -> Result<Value> {
    process_day_measured(world, Some(profile))
}
fn process_day_measured(
    world: &mut Value,
    mut profile: Option<&mut StageProfile>,
) -> Result<Value> {
    let mut food_index = None;
    let mut association_index = None;
    let mut before = progress_stamp(world);
    loop {
        let stage = STAGES
            .get(i(&world["regional_graph"]["day_work"]["stage"]) as usize)
            .copied()
            .unwrap_or("open");
        let started = profile.as_ref().map(|_| std::time::Instant::now());
        // This &mut world invocation has no external callbacks between jobs.
        // The food index is restricted to its address-stable phase; drop it
        // before any later stage can move residents or create identities. A resumed call
        // starts with a new context, including when starting midway through food.
        if stage == "subsistence" {
            food_index.get_or_insert_with(economy::food_rosters::FoodResidentIndex::default);
        } else {
            food_index = None;
        }
        // Association jobs edit claims and memberships, never resident addresses
        // or identities. Rebuild after every public/day/resume boundary.
        if stage == "associations" {
            association_index.get_or_insert_with(
                residents::association_rosters::AssociationResidentIndex::default,
            );
        } else {
            association_index = None;
        }
        let result = process_job_with_indices(world, food_index.as_ref(), association_index.as_ref())?;
        if let Some(profile) = profile.as_mut() {
            let row = profile.entry(stage).or_default();
            row.0 += 1;
            row.1 += started.unwrap().elapsed().as_secs_f64();
        }
        if let Some(sample) = result {
            return Ok(sample);
        }
        let after = progress_stamp(world);
        if before == after {
            return Err("Regional job did not advance its durable cursor".into());
        }
        before = after;
    }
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

/// Only the scheduler can mutate the world during a sequence. Inspection
/// between days borrows it immutably and runs outside the replay cache.
pub struct DaySequence<'a> {
    world: &'a mut Value,
    book: Option<crate::government::food_stores::Book>,
    failed: bool,
}

impl<'a> DaySequence<'a> {
    pub fn new(world: &'a mut Value) -> Self {
        Self { world, book: None, failed: false }
    }

    pub fn step(&mut self, profile: Option<&mut StageProfile>) -> Result<Value> {
        if self.failed {
            return Err("Cannot continue a failed day".into());
        }
        self.failed = true;
        let sample = crate::government::food_stores::sequence::step(self.world, &mut self.book, profile)?;
        self.failed = false;
        Ok(sample)
    }

    /// Current bounded receipt ring for observers between completed days.
    pub fn recent_events(&self) -> &[Value] {
        crate::util::array(&self.world["setting_history"]["events"])
    }

    pub fn checkpoint(&mut self) -> &Value {
        refresh_export_metadata(self.world);
        self.world
    }
}

pub fn refresh_export_metadata(world: &mut Value) {
    world["simulated_through_day"] = world["regional_graph"]["simulation_day"].clone();
    if world.get("regional_wildlife").is_some() {
        world["regional_wildlife_version"] = json!(1);
    }
}
