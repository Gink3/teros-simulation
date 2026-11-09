//! Finite economy, food, mobility, and conflict systems.
//!
//! The persisted world remains serde_json data at the boundary so imported
//! Teros fields survive initialization and partial simulation.

use serde_json::{json, Value};

pub mod commerce;
pub mod connections;
pub mod farming;
pub mod food_support;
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

/// Initialize economy ledgers without inferring any historical production.
pub fn initialize(world: &mut Value) -> Result<(), String> {
    if !world.is_object() {
        return Err("world export must be an object".into());
    }
    let day = world
        .pointer("/regional_graph/simulation_day")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    commerce::prepare_mobile_survival_roster(world, day + 1);
    let food_policy_enabled =
        crate::util::s(&world["generation_settings"]["food_support"]) == "catchment";
    let plan = world.get("regional_plan").cloned().unwrap_or(Value::Null);
    let society = world
        .get_mut("society")
        .ok_or("world export has no society")?;
    obj(society);
    if society.get("food_support").is_none() && food_policy_enabled {
        let rules: Value = serde_json::from_str(FOOD_RULES).expect("static food rules");
        society["food_support"] = json!({"version":2,"started_day":day,"rules":rules,"sites":{},"origin":"finite food support begins here; no past production or imports inferred"});
    }
    if society.get("commerce").is_some() {
        commerce::initialize_travel(society, &plan, day);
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
        assert!(run_stage(&mut world, "resource_renewal", 1)
            .unwrap_err()
            .contains("incomplete"));
        assert_eq!(world, before);
    }

    #[test]
    fn rejects_negative_wallet_and_stock() {
        let world = json!({"regional_graph":{"sites":[{"id":"s","kind":"settlement","food_reserve":-1}]},"society":{"commerce":{"wallets":{"h":{"coins":-2,"opening":1,"received":0,"spent":0}},"orders":{}},"food_support":{"version":2,"sites":{}}}});
        let errors = validate(&world);
        assert!(errors.iter().any(|e| e.contains("Wallet h")));
        assert!(errors.iter().any(|e| e.contains("food_reserve")));
    }
}

/// Apply economy-owned daily stages. Stages are deliberately explicit; a
/// stage with no implemented port yet remains a documented partial port.
pub fn run_stage(world: &mut Value, stage: &str, day: i64) -> Result<(), String> {
    match stage {
        "open" => initialize(world),
        "crop_growth" => {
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
            commerce::prepare_mobile_survival(world, day)?;
            journeys::dispatch(world, day)
        }
        "resident_travel" => journeys::advance(world, day),
        "connections" => connections::advance(world, day),
        "scout_dispatch" => scouting::dispatch(world, day),
        "scout_travel" => scouting::advance(world, day),
        "ruin_weathering" | "roads" | "resource_renewal" | "monthly_ledgers" => {
            let assigned = match stage {
                "resident_departures" | "resident_travel" => {
                    "resident journeys and mobile survival"
                }
                "caravan_dispatch" | "caravan_travel" => "regional commerce",
                "subsistence" => "settlement and mobile group food actions",
                "connections" | "roads" => "settlement connections and road lifecycle",
                "scout_dispatch" | "scout_travel" => "regional and bandit scouting",
                "settlement_loss" | "group_life" | "ruin_weathering" => "regional lifecycle",
                "resource_renewal" => "finite resource renewal",
                "monthly_ledgers" => "food and regional history ledgers",
                _ => "economy domain",
            };
            let _ = day;
            Err(format!(
                "Economy stage '{stage}' is assigned to {assigned} but its Rust port is incomplete"
            ))
        }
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
    errors.extend(farming::validate(society, graph));
    errors.extend(commerce::validate(society, graph));
    errors
}
