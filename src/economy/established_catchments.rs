//! Explicit physical forage baselines for authored opening settlements.
use crate::{
    geography,
    util::{array, i, s, whole},
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Policy {
    version: i64,
    enabled_day: i64,
    stock_floors: BTreeMap<String, i64>,
    origin: String,
}
pub(crate) fn policy(graph: &Value, established: bool) -> Result<Option<Policy>> {
    let Some(raw) = graph.get("established_catchments") else {
        return Ok(None);
    };
    let p: Policy = serde_json::from_value(raw.clone())
        .map_err(|e| format!("Invalid established catchment policy: {e}"))?;
    if !established
        || p.version != 1
        || !whole(&json!(p.enabled_day), 0, i(&graph["simulation_day"]))
        || p.stock_floors.len() > 256
        || !["new_world", "explicit_upgrade"].contains(&p.origin.as_str())
        || (p.origin == "new_world" && p.enabled_day != 0)
        || p.stock_floors
            .iter()
            .any(|(id, n)| id.is_empty() || id.len() > 128 || !(0..=100_000_000).contains(n))
    {
        return Err("Invalid established catchment baseline".into());
    }
    Ok(Some(p))
}
pub(crate) fn validate_baseline(
    p: &Policy,
    base: &Value,
    site: &Value,
    plan: &Value,
) -> Result<()> {
    let floor = *p
        .stock_floors
        .get(s(&base["id"]))
        .ok_or("Opening settlement has no captured forage floor")?;
    let habitat = super::food_support::ecology(plan, i(&base["chunk"][0]), i(&base["chunk"][1]));
    if floor > i(&base["forage_capacity"])
        || (p.origin == "new_world" && floor != i(&base["forage_stock"]))
        || !crate::util::same(&site["food_ecology"], &habitat)
        || site["forage_rate"] != habitat["renewal_rate"]
        || site["resident_forage_buffer"] != true
        || i(&site["forage_capacity"]) != floor.max(i(&habitat["renewal_rate"]) * 20)
    {
        return Err(format!(
            "Opening settlement catchment differs from physical baseline: {}",
            s(&base["id"])
        ));
    }
    Ok(())
}
pub(crate) fn validate_roster(p: &Policy, base: &Value) -> Result<()> {
    let expected: BTreeSet<_> = array(&base["sites"])
        .iter()
        .filter(|s| s["kind"] == "settlement")
        .map(|s| s["id"].as_str().unwrap_or("").to_owned())
        .collect();
    if expected != p.stock_floors.keys().cloned().collect() {
        return Err("Established catchment roster differs from opening atlas".into());
    }
    Ok(())
}
fn prepare(graph: &Value, plan: &Value, base: &Value, day: i64, origin: &str) -> Result<Value> {
    let mut result = graph.clone();
    let mut floors = BTreeMap::new();
    for opening in array(&base["sites"])
        .iter()
        .filter(|p| p["kind"] == "settlement")
    {
        let site = array(&graph["sites"])
            .iter()
            .find(|s| s["id"] == opening["id"])
            .ok_or("Missing opening settlement")?;
        if !whole(&site["forage_stock"], 0, i(&opening["forage_capacity"])) {
            return Err("Opening forage stock is outside its pre-upgrade capacity".into());
        }
        floors.insert(s(&site["id"]).to_owned(), i(&site["forage_stock"]));
    }
    for site in result["sites"]
        .as_array_mut()
        .ok_or("Missing regional sites")?
    {
        if site["kind"] != "settlement" {
            continue;
        }
        let habitat =
            super::food_support::ecology(plan, i(&site["chunk"][0]), i(&site["chunk"][1]));
        site["forage_rate"] = habitat["renewal_rate"].clone();
        site["forage_capacity"] =
            json!(i(&site["forage_stock"]).max(i(&habitat["renewal_rate"]) * 20));
        site["food_ecology"] = habitat;
        site["resident_forage_buffer"] = json!(true);
    }
    result["established_catchments"] = serde_json::to_value(Policy {
        version: 1,
        enabled_day: day,
        stock_floors: floors,
        origin: origin.into(),
    })
    .unwrap();
    Ok(result)
}
/// Geography calls this only on a freshly built opening graph.
pub(crate) fn initialize_graph(graph: &mut Value, plan: &Value) -> Result<()> {
    if graph["simulation_day"] != 0 || graph.get("day_work").is_some() {
        return Err("Opening catchments require a new completed day-zero graph".into());
    }
    if graph.get("established_catchments").is_some() {
        return Err("Opening catchments are already initialized".into());
    }
    *graph = prepare(graph, plan, graph, 0, "new_world")?;
    Ok(())
}
/// Explicit completed-day conversion; material stocks and past flows stay intact.
pub fn enable(world: &mut Value) -> Result<()> {
    if world["regional_graph"].get("day_work").is_some() {
        return Err("Enable established catchments only at a completed-day boundary".into());
    }
    if world["society"].get("frontier").is_some() || s(&world["initialization"]) == "settlers" {
        return Err("Established catchments require an authored established atlas".into());
    }
    let plan = &world["regional_plan"];
    let mut bad = geography::regional_world::validate(plan);
    if !bad.is_empty() {
        return Err(bad.join("; "));
    }
    bad = geography::regional_graph::validate(&world["regional_graph"], plan, true);
    if !bad.is_empty() {
        return Err(bad.join("; "));
    }
    bad =
        super::food_support::validate_with_plan(&world["society"], &world["regional_graph"], plan);
    if !bad.is_empty() {
        return Err(bad.join("; "));
    }
    if policy(&world["regional_graph"], true)?.is_some() {
        let bad = errors(world);
        if !bad.is_empty() {
            return Err(bad.join("; "));
        }
        return Ok(());
    }
    let day = i(&world["regional_graph"]["simulation_day"]);
    let base = geography::regional_graph::build(plan);
    let mut graph = prepare(
        &world["regional_graph"],
        plan,
        &base,
        day,
        "explicit_upgrade",
    )?;
    if i(&world["society"]["food_support"]["version"]) != 2 {
        let atlas = world["regional_plan"].take();
        super::food_support::activate(&mut world["society"], &mut graph, &atlas, day);
        world["regional_plan"] = atlas;
    }
    world["regional_graph"] = graph;
    world["food_support_version"] = json!(2);
    Ok(())
}
pub fn errors(world: &Value) -> Vec<String> {
    let established =
        world["society"].get("frontier").is_none() && s(&world["initialization"]) != "settlers";
    let result = (|| -> Result<()> {
        let marked = policy(&world["regional_graph"], established)?.is_some();
        if world["generation_settings"]["established_catchments"] == "habitat_v1" && !marked {
            return Err("Generated established catchments lost their baseline".into());
        }
        if marked
            && (world["society"]["food_support"]["version"] != 2
                || world["food_support_version"] != 2)
        {
            return Err("Established catchments have no active finite food support".into());
        }
        Ok(())
    })();
    result.err().into_iter().collect()
}
