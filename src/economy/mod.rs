//! Finite economy, food, mobility, and conflict systems.
//!
//! The persisted world remains serde_json data at the boundary so imported
//! Teros fields survive initialization and partial simulation.

use serde_json::{json, Value};

pub mod commerce;
pub mod connections;
pub mod farming;
pub mod frontier_farming;
mod farming_rosters;
pub mod food_support;
pub(crate) mod food_rosters;
pub mod established_catchments;
pub mod journeys;
pub mod knowledge;
pub mod routes;
pub mod scouting;
pub mod travel;

const FOOD_RULES: &str = r#"{"food_per_worker_day":4,"radius_km":10,"area_per_rate_km2":40,"decay_bps":100,"cargo_decay_bps":200,"storage_days":90,"buffer_low_days":7,"buffer_high_days":14,"import_days":90,"labor_reserve_percent":15}"#;

fn parts(world: &Value) -> (&Value, &Value, &Value) {
    (
        &world["regional_plan"],
        &world["regional_graph"],
        &world["society"],
    )
}

fn obj(v: &mut Value) {
    if !v.is_object() {
        *v = json!({});
    }
}

fn history_number(value: f64) -> f64 {
    (value * 1_000_000_000_000.0).round() / 1_000_000_000_000.0
}

/// Initialize economy ledgers without inferring any historical production.
pub fn initialize(world: &mut Value) -> Result<(), String> {
    if !world.is_object() {
        return Err("world export must be an object".into());
    }
    let day = world
        .pointer("/regional_graph/simulation_day")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let food_policy_enabled =
        crate::util::s(&world["generation_settings"]["food_support"]) == "catchment";
    let needs_commerce_policy = world
        .get("society")
        .and_then(|state| state.get("commerce"))
        .and_then(Value::as_object)
        .map_or(false, |commerce| {
            !commerce.contains_key("travel_policy") || !commerce.contains_key("routing")
        });
    let plan =
        needs_commerce_policy.then(|| world.get("regional_plan").cloned().unwrap_or(Value::Null));
    let society = world
        .get_mut("society")
        .ok_or("world export has no society")?;
    obj(society);
    if society.get("food_support").is_none() && food_policy_enabled {
        let rules: Value = serde_json::from_str(FOOD_RULES).expect("static food rules");
        society["food_support"] = json!({"version":2,"started_day":day,"rules":rules,"sites":{},"origin":"finite food support begins here; no past production or imports inferred"});
    }
    if society.get("commerce").is_some() && needs_commerce_policy {
        commerce::initialize_travel(society, plan.as_ref().unwrap(), day);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_ledger_without_rewriting_existing_stocks() {
        let mut world = json!({"generation_settings":{"food_support":"catchment"},"regional_graph":{"simulation_day":17,"sites":[{"id":"s1","kind":"settlement","food_reserve":42,"forage_stock":9}]},"society":{"people":{},"sites":{}}});
        initialize(&mut world).unwrap();
        assert_eq!(world["society"]["food_support"]["version"], 2);
        assert_eq!(world["society"]["food_support"]["started_day"], 17);
        assert_eq!(world["society"]["food_support"]["sites"], json!({}));
        assert_eq!(world["regional_graph"]["sites"][0]["food_reserve"], 42);
        assert_eq!(world["regional_graph"]["sites"][0]["forage_stock"], 9);
        assert!(world["society"].get("commerce").is_none());
    }

    #[test]
    fn implemented_food_stage_is_safe_without_settlements() {
        let mut world = json!({"regional_plan":{},"regional_graph":{"simulation_day":0,"sites":[]},"society":{"food_support":{"version":2,"started_day":0,"rules":{},"sites":{}},"commerce":{"version":1,"wallets":{},"orders":{},"sequence":0,"opening_coins":0}}});
        let before = world.clone();
        assert!(run_stage(&mut world, "subsistence", 1).is_ok());
        assert!(run_stage(&mut world, "resource_renewal", 1).is_ok());
        assert_eq!(world, before);
    }

    #[test]
    fn rejects_negative_wallet_and_stock() {
        let world = json!({"regional_graph":{"sites":[{"id":"s","kind":"settlement","food_reserve":-1}]},"society":{"commerce":{"wallets":{"h":{"coins":-2,"opening":1,"received":0,"spent":0}},"orders":{}},"food_support":{"version":2,"sites":{}}}});
        let errors = validate(&world);
        assert!(errors.iter().any(|e| e.contains("Wallet h")));
        assert!(errors.iter().any(|e| e.contains("food_reserve")));
    }

    #[test]
    fn monthly_ledgers_record_balance_and_clear_action_window() {
        let mut world = json!({
            "kind":"teros_setting_export",
            "regional_plan":{"chunk_grid":[1,1],"cells":[],"climate":{"width_km":100}},
            "regional_graph":{"world":"w","seed":1,"simulation_day":29,"sites":[{
                "id":"s","kind":"settlement","chunk":[0,0],"population":2,
                "food_reserve":18,"ledger_opening_reserve":30,"ledger_harvested":4,
                "ledger_consumed":12,"ledger_spoiled":2,"ledger_transferred":1,
                "ledger_received":3,"food_action_window":["history/5"],
                "forage_ledger_period":0,"forage_ledger_opening":9,
                "forage_ledger_regrown":3,"forage_ledger_gathered":4,
                "forage_stock":8,"forage_capacity":20,"forage_rate":2
            }]},
            "society":{"people":{}},
            "setting_history":crate::history::empty("w")
        });
        record_food_ledgers(&mut world, 30).unwrap();
        assert_eq!(
            world["regional_graph"]["sites"][0]["food_action_window"],
            json!([])
        );
        let events = crate::util::array(&world["setting_history"]["events"]);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0]["kind"], "food_balance");
        assert_eq!(events[0]["data"]["period"], 0);
        assert_eq!(events[0]["data"]["action_receipts"], json!(["history/5"]));
        assert_eq!(events[1]["kind"], "forage_balance");
        assert_eq!(events[1]["cause"], format!("history/{}", events[0]["id"]));
    }
}

/// Apply economy-owned daily stages. Stages are deliberately explicit; a
/// stage with no implemented port yet remains a documented partial port.
pub fn run_stage(world: &mut Value, stage: &str, day: i64) -> Result<(), String> {
    match stage {
        "open" => {
            initialize(world)?;
            crate::government::food_stores::advance(world,day)?;
            if crate::util::i(&world["regional_graph"]["day_work"]["version"]) >= 15 {
                commerce::prepare_mobile_survival_roster(world, day);
            }
            Ok(())
        }
        "crop_growth" => {
            frontier_farming::grow(world,day)?;
            farming::grow(world, day);
            Ok(())
        }
        "crop_work" => farming::run_work_stage(world, day),
        "food_orders" => commerce::run_order_stage(world, day),
        "caravan_dispatch" => commerce::dispatch(world, day),
        "caravan_travel" => commerce::advance(world, day),
        "subsistence" => food_support::advance_settlements(world, day),
        "settlement_loss" => food_support::advance_settlement_loss(world, day),
        "group_life" => commerce::advance_mobile_groups(world, day),
        "resident_departures" => {
            commerce::prepare_mobile_survival_roster(world, day);
            while !commerce::process_mobile_survival_job(world, day)? {}
            Ok(())
        }
        "resident_travel" => {journeys::advance(world, day)?; crate::residents::neighborhoods::travel(world,day)},
        "connections" => connections::advance(world, day),
        "scout_dispatch" => scouting::dispatch(world, day),
        "scout_travel" => scouting::advance(world, day),
        "monthly_ledgers" => record_food_ledgers(world, day),
        // These stages are dispatched to root's environment domain.
        "ruin_weathering" | "roads" | "resource_renewal" => Ok(()),
        "household_departures"
        | "shelter"
        | "frontier"
        | "welfare"
        | "associations"
        | "institutions"
        | "reproduction"
        | "finish" => Ok(()),
        "reform_review" | "reform_campaigns" | "reform_clashes" | "reform_militia" => Ok(()),
        _ => Ok(()),
    }
}

/// Advance one source work item for resumable stages. The root scheduler owns
/// the shared cursor and repeats a stage until this function reports done.
pub fn process_job(world: &mut Value, step: &str, day: i64) -> Result<bool, String> {
    process_job_with_food_index(world, step, day, None)
}

pub(crate) fn process_job_with_food_index(
    world: &mut Value,
    step: &str,
    day: i64,
    food_index: Option<&food_rosters::FoodResidentIndex>,
) -> Result<bool, String> {
    match step {
        "resident_departures" => commerce::process_mobile_survival_job(world, day),
        "caravan_travel" => commerce::process_caravan_job(world, day),
        "subsistence" | "settlement_loss" | "monthly_ledgers" => {
            let index =
                crate::util::i(&world["regional_graph"]["day_work"]["index"]).max(0) as usize;
            let Some(id) = crate::util::array(&world["regional_graph"]["day_work"]["settlements"])
                .get(index)
                .map(crate::util::s)
                .filter(|id| !id.is_empty())
            else {
                return Ok(true);
            };
            let id = id.to_owned();
            match step {
                "subsistence" => match food_index {
                    Some(index) => {
                        food_support::advance_settlement_with_index(world, &id, day, index)?
                    }
                    None => food_support::advance_settlement(world, &id, day)?,
                },
                "settlement_loss" => food_support::advance_settlement_loss_for(world, &id, day)?,
                "monthly_ledgers" => record_food_ledgers_for(world, day, Some(&id))?,
                _ => unreachable!(),
            }
            Ok(true)
        }
        _ => Ok(true),
    }
}

/// Emit the source monthly food and forage balance receipts. Regional lifecycle
/// selects each settlement in turn; this Rust stage has no inner cursor, so it
/// applies the same operation to the captured roster in stable ID order.
fn record_food_ledgers(world: &mut Value, day: i64) -> Result<(), String> {
    record_food_ledgers_for(world, day, None)
}

fn record_food_ledgers_for(
    world: &mut Value,
    day: i64,
    selected: Option<&str>,
) -> Result<(), String> {
    if day.rem_euclid(30) != 0 {
        return Ok(());
    }
    let mut ids: Vec<String> = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .filter(|site| crate::util::s(&site["kind"]) == "settlement")
        .map(|site| crate::util::s(&site["id"]).to_owned())
        .collect();
    ids.sort();
    if let Some(selected) = selected {
        ids.retain(|id| id == selected);
    }
    let period = (day - 1).div_euclid(30);
    for id in ids {
        let Some(site) = crate::util::find(&world["regional_graph"]["sites"], &id).cloned() else {
            continue;
        };
        let climate = food_support::harvest(
            &site,
            day,
            crate::util::i(&world["regional_graph"]["seed"]),
            &world["regional_plan"],
        );
        let moisture = climate["moisture"].as_f64().unwrap_or(0.5);
        let elevation = climate["elevation"].as_f64().unwrap_or(0.5);
        let yield_factor =
            (0.55 + moisture * 0.9) * (1.1 - (elevation - 0.4).max(0.0) * 0.75).clamp(0.65, 1.1);
        let food_receipt = crate::history::record(
            world,
            "settlement",
            "food_balance",
            &id,
            json!({
                "period":period,
                "opening":site["ledger_opening_reserve"],
                "harvested":site["ledger_harvested"],
                "consumed":site["ledger_consumed"],
                "spoiled":site["ledger_spoiled"],
                "transferred":site["ledger_transferred"],
                "received":site.get("ledger_received").cloned().unwrap_or(json!(0)),
                "closing":site["food_reserve"],
                "population":site["population"],
                "regional_moisture":history_number(moisture),
                "regional_elevation":history_number(elevation),
                "agricultural_yield_factor":history_number(yield_factor),
                "action_receipts":site.get("food_action_window").cloned().unwrap_or(json!([]))
            }),
            day,
            &format!("regional_calendar/day/{day}"),
            site.get("chunk").cloned().unwrap_or(json!([])),
        );
        if let Some(row) = world["regional_graph"]["sites"]
            .as_array_mut()
            .and_then(|rows| rows.iter_mut().find(|row| crate::util::s(&row["id"]) == id))
        {
            row["food_action_window"] = json!([]);
        }
        crate::history::record(
            world,
            "ecology",
            "forage_balance",
            &id,
            json!({
                "period":site["forage_ledger_period"],
                "opening":site["forage_ledger_opening"],
                "regrown":site["forage_ledger_regrown"],
                "gathered":site["forage_ledger_gathered"],
                "closing":site["forage_stock"],
                "capacity":site["forage_capacity"],
                "habitat_rate":site["forage_rate"]
            }),
            day,
            &format!("history/{food_receipt}"),
            site.get("chunk").cloned().unwrap_or(json!([])),
        );
    }
    Ok(())
}

/// Return persisted economy invariants that are malformed or non-finite.
pub fn validate(world: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    let (_, graph, society) = parts(world);
    if let Some(food) = society.get("food_support") {
        if !food["version"]
            .as_i64()
            .is_some_and(|v| (1..=2).contains(&v))
        {
            errors.push("Invalid food support version".into());
        }
        if !food["sites"].is_object() {
            errors.push("Food support sites must be an object".into());
        }
    }
    if let Some(commerce) = society.get("commerce") {
        for key in ["wallets", "orders"] {
            if !commerce[key].is_object() {
                errors.push(format!("Commerce {key} must be an object"));
            }
        }
        if let Some(wallets) = commerce["wallets"].as_object() {
            for (id, wallet) in wallets {
                for key in ["coins", "opening", "received", "spent"] {
                    if wallet[key].as_i64().map_or(true, |n| n < 0) {
                        errors.push(format!("Wallet {id} has invalid {key}"));
                    }
                }
            }
        }
    }
    if let Some(sites) = graph["sites"].as_array() {
        for site in sites {
            if site.get("store_aid_given_food").is_some()&&world["society"]["food_aid"].get("store_food").is_none(){errors.push("Store aid counter without delivery declaration".into());}
            for key in [
                "food_reserve",
                "forage_stock",
                "forage_capacity",
                "forage_rate",
            ] {
                if site.get(key).is_some() && site[key].as_i64().map_or(true, |n| n < 0) {
                    errors.push(format!(
                        "Site {} has invalid {key}",
                        site["id"].as_str().unwrap_or("?")
                    ));
                }
            }
            if site["forage_stock"]
                .as_i64()
                .zip(site["forage_capacity"].as_i64())
                .is_some_and(|(a, b)| a > b)
            {
                errors.push(format!(
                    "Site {} forage stock exceeds capacity",
                    site["id"].as_str().unwrap_or("?")
                ));
            }
        }
    }
    errors.extend(food_support::validate_with_plan(
        society,
        graph,
        &world["regional_plan"],
    ));
    errors.extend(knowledge::validate(society, graph));
    errors.extend(connections::validate(society, graph));
    errors.extend(journeys::validate(society, graph));
    errors.extend(farming::validate(society, graph));
    errors.extend(commerce::validate(society, graph));
    errors.extend(established_catchments::errors(world));
    errors
}
