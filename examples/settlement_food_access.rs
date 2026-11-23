//! Current-stock diagnostic, never an access certificate or checkpoint validator.
use serde_json::{json, Value};
use sha2::Digest;
use std::{collections::BTreeMap, fs::File};
use teros_simulation::{native_document::NativeDocument, util::s};

fn quantity(value: &Value, field: &str) -> Result<i64, String> {
    value.as_i64().filter(|n| *n >= 0).ok_or_else(|| format!("Missing/negative/noninteger {field}"))
}
fn inspect(world: &Value) -> Result<Value, String> {
    let state = &world["society"];
    let graph = &world["regional_graph"];
    let day = quantity(&graph["simulation_day"], "simulation day")?;
    let people = state["people"].as_object().ok_or("Missing named resident registry")?;
    let sites = graph["sites"].as_array().ok_or("Missing sites")?;
    let groups = graph["groups"].as_array().ok_or("Missing mobile groups")?;
    let mut households: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut unassigned = Vec::new();
    let mut living = 0usize;
    for (id, person) in people {
        if person["alive"] != true { continue; }
        let name = person["name"].as_str().filter(|n| !n.is_empty()).ok_or("Unnamed living resident")?;
        let born = person["born_day"].as_i64().ok_or("Missing resident birth day")?;
        let age = day.checked_sub(born).filter(|n| *n >= 0).ok_or("Invalid resident age")?;
        let member = json!({"id":id,"name":name,"location":person["location"],
            "adult_by_age":age >= 16 * 365,"born_day":born,
            "recorded_labor":{"day":state["labor"]["day"],"claim":state["labor"]["claims"].get(id).cloned().unwrap_or(Value::Null)}});
        living += 1;
        let household = s(&person["household_id"]);
        if household.is_empty() { unassigned.push(member); }
        else { households.entry(household.to_owned()).or_default().push(member); }
    }
    let mut household_rows = Vec::new();
    for (id, members) in households {
        let mut locations: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for person in &members {
            locations.entry(s(&person["location"]).to_owned()).or_default().push(person.clone());
        }
        let party = state["frontier"]["parties"].get(&id);
        let party_observation = if let Some(party) = party {
            let food = quantity(&party["food"], "frontier party food")?;
            let need = i64::try_from(members.len()).map_err(|_| "Resident count overflow")?;
            json!({"recorded_food":food,"status":party["status"],"chunk":party["chunk"],
                "settlement_id":party["settlement_id"],"fatigue":party["fatigue"],
                "underfed_days":party["hunger"],"travel":party["travel"],
                "one_unit_per_living_member":need,
                "stock_gap_before_any_future_acquisition":need.saturating_sub(food).max(0),
                "access":"unconfirmed: household membership and physical stock alone do not establish current withdrawal rights, common location or an executable meal"})
        } else { Value::Null };
        household_rows.push(json!({"household":id,"name":state["groups"][&id]["name"],
            "living_members":members,"physical_locations":locations,"frontier_party":party_observation,
            "work_eligibility":"not evaluated: adult age is not available labor; travel, fatigue, current claims, rights and actual offered crews must be rechecked by the action"}));
    }
    let mut accounts = Vec::new();
    for site in sites {
        if let Some(food) = site.get("food_reserve") {
            accounts.push(json!({"account_kind":"site_reserve","id":site["id"],"name":site["name"],
                "recorded_food":quantity(food,"site reserve")?,"population":site["population"],
                "status":site["status"],"owner_household":site["owner_household"],
                "access":"unconfirmed; not credited to any household","forage_stock":site["forage_stock"],
                "forage_note":"potential habitat stock, not carried or reserved food"}));
        }
    }
    for group in groups {
        if let Some(food) = group.get("provisions") {
            accounts.push(json!({"account_kind":"group_provisions","id":group["id"],
                "name":state["groups"][s(&group["id"])]["name"],"recorded_food":quantity(food,"group provisions")?,
                "status":group["status"],"location":group["location"],"destination":group["destination"],
                "population":group["population"],"provision_batches":group["provision_batches"],
                "access":"unconfirmed; cargo and provision batches are partitions of this balance, not extra food"}));
        }
    }
    let mut orders = Vec::new();
    if let Some(map) = state["commerce"]["orders"].as_object() {
        for (id, order) in map {
            if order["status"] == "open" {
                orders.push(json!({"id":id,"site":order["site"],"buyer":order["buyer"],
                    "issuer_id":order["issuer_id"],"issuer_name":order["issuer_name"],
                    "quantity":order["quantity"],"remaining":order["remaining"],"delivered":order["delivered"],
                    "escrow":order["escrow"],"expires":order["expires"],
                    "access":"request only: neither fulfilled cargo nor food available for tonight; no arrival guarantee"}));
            }
        }
    }
    Ok(json!({"day":day,"living_residents":living,"households":household_rows,
        "living_without_household":unassigned,"separate_recorded_accounts":accounts,"open_food_orders":orders,
        "coverage":"All currently living registry residents and household partitions; all recorded site/mobile food accounts and open food orders. Stock observations, not access certificates, safe forecasts, historical death attribution, whole-checkpoint validation or a survival fix. No cross-account total, incoming credit, new crew, decision, mutation or simulation. Adult age does not certify work. Use the pinned CLI validator separately."}))
}
fn report(path: &str) -> Result<Value, String> {
    let (mut owner, stats) = NativeDocument::read_hashed(File::open(path).map_err(|e| e.to_string())?)?;
    let data = owner.with_world(|world| inspect(world))??;
    Ok(json!({"kind":"teros_settlement_food_access","format_version":1,"input":path,
        "input_sha256":stats.sha256,"input_bytes":stats.bytes,
        "reader_source_sha256":format!("{:x}",sha2::Sha256::digest(include_bytes!("settlement_food_access.rs"))),
        "analysis_build":teros_simulation::capabilities::report()["build"],"report":data}))
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let result = if args.len() == 2 { report(&args[1]) }
        else { Err("Usage: settlement_food_access WORLD.json".into()) };
    match result {
        Ok(value) => println!("{}", serde_json::to_string_pretty(&value).unwrap()),
        Err(error) => { eprintln!("{error}"); std::process::exit(1); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Value {
        json!({"regional_graph":{"simulation_day":10,"sites":[{"id":"town","name":"Oak","food_reserve":9999,"population":3}],"groups":[{"id":"caravan","provisions":50,"provision_batches":{"cargo":50},"destination":"town"}]},
            "society":{"people":{
                "a":{"alive":true,"name":"Alder","born_day":-8000,"household_id":"h","location":"h"},
                "b":{"alive":true,"name":"Birch","born_day":-9000,"household_id":"h","location":"town"},
                "c":{"alive":true,"name":"Cedar","born_day":-1000,"household_id":"h","location":"h"},
                "d":{"alive":false,"name":"Dead","born_day":-9000,"household_id":"h","location":"h"}},
                "frontier":{"parties":{"h":{"food":1,"fatigue":6,"hunger":2,"travel":{"remaining":3}}}},
                "commerce":{"orders":{"o":{"status":"open","quantity":1000,"escrow":3000},"closed":{"status":"fulfilled","quantity":1000}}}}})
    }
    #[test]
    fn outside_reserves_cargo_and_orders_never_reduce_household_stock_gap() {
        let world = fixture(); let before = world.clone(); let r = inspect(&world).unwrap();
        assert_eq!(r["living_residents"],3); assert_eq!(r["households"][0]["frontier_party"]["stock_gap_before_any_future_acquisition"],2);
        assert_eq!(r["separate_recorded_accounts"].as_array().unwrap().len(),2);
        assert_eq!(r["open_food_orders"].as_array().unwrap().len(),1);
        assert_eq!(world,before);
    }
    #[test]
    fn split_households_and_children_are_explicit_not_an_invented_work_crew() {
        let mut w = fixture(); w["society"]["labor"] = json!({"day":10,"claims":{"a":{"action":"already-worked"}}});
        let r = inspect(&w).unwrap(); let h = &r["households"][0];
        assert_eq!(h["physical_locations"]["town"][0]["name"],"Birch");
        assert_eq!(h["physical_locations"]["h"].as_array().unwrap().len(),2);
        assert_eq!(h["living_members"][2]["adult_by_age"],false);
        assert_eq!(h["frontier_party"]["travel"]["remaining"],3);
        assert_eq!(h["living_members"][0]["recorded_labor"]["claim"]["action"],"already-worked");
        assert!(h["work_eligibility"].as_str().unwrap().starts_with("not evaluated"));
    }
    #[test]
    fn missing_households_remain_visible_and_missing_accounts_are_not_zero_stock() {
        let mut w = fixture(); w["society"]["people"]["a"]["household_id"] = Value::Null;
        w["society"]["frontier"]["parties"] = json!({});
        let r = inspect(&w).unwrap(); assert_eq!(r["living_without_household"][0]["name"],"Alder");
        assert!(r["households"][0]["frontier_party"].is_null()); assert_eq!(r["living_residents"],3);
    }
    #[test]
    fn invalid_recorded_stocks_and_future_births_fail_without_mutation() {
        for field in [json!(-1),json!(1.5),Value::Null] {
            let mut w=fixture(); w["society"]["frontier"]["parties"]["h"]["food"]=field;
            let before=w.clone(); assert!(inspect(&w).is_err()); assert_eq!(w,before);
        }
        let mut w=fixture();w["society"]["people"]["a"]["born_day"]=json!(11);
        assert!(inspect(&w).is_err());
    }
}
