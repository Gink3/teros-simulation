//! Current-stock diagnostic, never an access certificate or checkpoint validator.
use serde_json::{json, Value};
use sha2::Digest;
use std::{collections::{BTreeMap, BTreeSet}, fs::File};
use teros_simulation::{native_document::NativeDocument, util::s};

fn quantity(value: &Value, field: &str) -> Result<i64, String> {
    value.as_i64().filter(|n| *n >= 0).ok_or_else(|| format!("Missing/negative/noninteger {field}"))
}
/// Observe the existing resource-selection rule; never quote work or a meal.
fn wild_food_rule(world: &Value, household: &str) -> Value {
    let state = &world["society"]; let graph = &world["regional_graph"];
    let party = &state["frontier"]["parties"][household];
    let unknown = |reason: &str| json!({"state":"unconfirmed","reason":reason});
    if party["id"] != household { return unknown("missing_or_foreign_party"); }
    if !["searching", "camped"].contains(&s(&party["status"])) {
        return json!({"state":"not_applicable","reason":"not_an_active_frontier_party"});
    }
    let Some(chunk) = party["chunk"].as_array().filter(|v| v.len() == 2) else {
        return unknown("invalid_chunk");
    };
    let (Some(x), Some(y)) = (chunk[0].as_i64().filter(|n| *n >= 0), chunk[1].as_i64().filter(|n| *n >= 0)) else {
        return unknown("invalid_chunk");
    };
    let key = format!("{x},{y}");
    let patch = &state["frontier"]["patches"][&key];
    let site = teros_simulation::residents::ruins::site_index(graph, &party["chunk"])
        .map(|n| &graph["sites"][n]);
    let (source, stock, recorded_day) = if let Some(site) = site {
        if s(&site["id"]).is_empty() || quantity(&site["forage_stock"], "site forage").is_err() {
            return unknown("invalid_selected_site_forage");
        }
        (s(&site["id"]).to_owned(), site["forage_stock"].clone(), site["forage_last_day"].clone())
    } else {
        if quantity(&patch["food"], "patch food").is_err() { return unknown("missing_or_invalid_patch_food"); }
        (format!("habitat/{key}"), patch["food"].clone(), patch["last_day"].clone())
    };
    let amount = teros_simulation::residents::ruins::food_available(state, graph, party, patch);
    json!({"state":"rule_observed","rule":"existing ruins::food_available",
        "source":source,"recorded_source_stock":stock,"source_recorded_day":recorded_day,
        "wild_food_withdrawable_under_recorded_rule":amount,
        "scope":"Recorded wild-food resource permission only. No regrowth, withdrawal, crew, action offer, travel completion or meal is executed/certified; recheck actual action rights and stock at commit. Site food_reserve and other co-located sites are never added."})
}
/// Full source-selected crew, never a smaller replacement for blocked workers.
fn forage_labor(world: &Value, household: &str) -> Value {
    let state=&world["society"]; let graph=&world["regional_graph"];
    let party=&state["frontier"]["parties"][household];
    let unknown=|reason: &str| json!({"state":"unconfirmed","reason":reason});
    if party["id"] != household { return unknown("missing_or_foreign_party"); }
    if !["searching","camped"].contains(&s(&party["status"])) {
        return json!({"state":"not_applicable","reason":"not_an_active_frontier_party"});
    }
    let Some(day)=graph["simulation_day"].as_i64().filter(|n| *n>=0) else { return unknown("invalid_day"); };
    let Some(roster)=party["household_members"].as_array() else { return unknown("missing_roster"); };
    let mut seen=BTreeSet::new();
    for row in roster {
        let Some(id)=row.as_str().filter(|s| !s.is_empty()) else { return unknown("invalid_roster"); };
        let person=&state["people"][id];
        if !seen.insert(id) || person["id"]!=id || person["household_id"]!=household || !person["alive"].is_boolean() {
            return unknown("invalid_roster_person");
        }
    }
    let members=teros_simulation::residents::members_in_state(state,household);
    let mut crew=Vec::new();
    for id in &members {
        let person=&state["people"][id];
        let Some(born)=person["born_day"].as_i64() else { return unknown("invalid_birth_day"); };
        let Some(age)=day.checked_sub(born).filter(|n| *n>=0) else { return unknown("invalid_age"); };
        let skill=match person["skills"].get("foraging") {
            Some(v)=>match quantity(v,"foraging skill") { Ok(n)=>n,Err(_)=>return unknown("invalid_skill") },
            None=>0,
        };
        if age>=16*365 && skill>=1 { crew.push(id.clone()); }
    }
    let unavailable:Vec<_>=crew.iter().filter(|id| !teros_simulation::residents::worker_available_in_state(
        state,id,household,day,"frontier_forage")).cloned().collect();
    let mut reasons=Vec::new();
    if crew.is_empty() { reasons.push("no_skilled_adult_crew"); }
    if !unavailable.is_empty() { reasons.push("complete_selected_crew_unavailable"); }
    match party["travel"].as_object() {
        Some(v)if v.is_empty()=>{},Some(_)=>reasons.push("travel_in_progress"),None=>reasons.push("unknown_travel"),
    }
    match quantity(&party["fatigue"],"fatigue") {
        Ok(n)if n<6=>{},Ok(6)=>reasons.push("mandatory_rest"),_=>reasons.push("invalid_fatigue"),
    }
    if state["labor"].get("day").is_some_and(|v|v.as_i64().map_or(true,|n|n>day)) {
        reasons.push("invalid_or_future_labor_clock");
    }
    json!({"state":"observed","day":day,"physical_member_ids":members,"selected_forage_crew":crew,
        "unavailable_selected_workers":unavailable,"blocking_reasons":reasons,
        "recorded_crew_conditions_met":reasons.is_empty(),
        "scope":"Current recorded-day labor only, using members_in_state and worker_available_in_state. No smaller substitute crew, future-day reset, resource permission, action offer, work reservation or meal certificate."})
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
            "current_wild_food_rule":wild_food_rule(world, &id),
            "current_forage_labor":forage_labor(world, &id),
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

    fn wild_fixture() -> Value {
        let mut w = fixture();
        w["regional_graph"]["sites"] = json!([]);
        w["society"]["frontier"]["survival"] = json!({"version":2,"wild_food_access":"common"});
        w["society"]["frontier"]["parties"]["h"]["id"] = json!("h");
        w["society"]["frontier"]["parties"]["h"]["status"] = json!("camped");
        w["society"]["frontier"]["parties"]["h"]["chunk"] = json!([1,1]);
        w["society"]["frontier"]["patches"]["1,1"] = json!({"food":30,"last_day":10});
        w
    }
    fn town() -> Value {
        json!({"id":"town","kind":"settlement","name":"Oak","chunk":[1,1],
            "status":"stable","population":3,"forage_stock":7,"food_reserve":9999,
            "wild_food_access":"common","forage_last_day":10})
    }
    #[test]
    fn common_forage_matches_actual_withdrawal_without_crediting_the_granary() {
        let mut w=wild_fixture();w["regional_graph"]["sites"]=json!([town()]);
        let before=w.clone();let quote=wild_food_rule(&w,"h");
        assert_eq!(quote["wild_food_withdrawable_under_recorded_rule"],7);assert_eq!(w,before);
        let mut state=w["society"].clone();let mut graph=w["regional_graph"].clone();
        let taken=teros_simulation::residents::ruins::take_food(&mut state,&mut graph,"h",10000);
        assert_eq!(taken["quantity"],7);assert_eq!(graph["sites"][0]["food_reserve"],9999);
        assert_eq!(state["frontier"]["patches"]["1,1"]["food"],30);
    }
    #[test]
    fn private_first_site_blocks_patch_and_later_common_site_without_a_stale_permission() {
        let mut w=wild_fixture();let mut first=town();first["wild_food_access"]=json!("private");
        let mut second=town();second["id"]=json!("second");second["forage_stock"]=json!(9000);
        w["regional_graph"]["sites"]=json!([first,second]);
        assert_eq!(wild_food_rule(&w,"h")["wild_food_withdrawable_under_recorded_rule"],0);
        w["regional_graph"]["sites"][0]["wild_food_access"]=json!("common");
        assert_eq!(wild_food_rule(&w,"h")["wild_food_withdrawable_under_recorded_rule"],7);
        w["regional_graph"]["sites"][0]["wild_food_access"]=json!("private");
        assert_eq!(wild_food_rule(&w,"h")["wild_food_withdrawable_under_recorded_rule"],0);
    }
    #[test]
    fn claimed_ruin_access_changes_when_an_owner_or_foreign_claim_returns() {
        let mut w=wild_fixture();let mut site=town();
        site["status"]=json!("ruined");site["population"]=json!(0);
        site["wild_food_access"]=json!("private");site["frontier_claim"]=json!("h");
        site["founder_ids"]=json!(["owner"]);
        w["society"]["people"]["owner"]=json!({"alive":false,"location":"elsewhere"});
        w["regional_graph"]["sites"]=json!([site]);w["regional_graph"]["groups"]=json!([]);
        assert_eq!(wild_food_rule(&w,"h")["wild_food_withdrawable_under_recorded_rule"],7);
        w["society"]["people"]["owner"]["alive"]=json!(true);
        assert_eq!(wild_food_rule(&w,"h")["wild_food_withdrawable_under_recorded_rule"],0);
        w["society"]["people"]["owner"]["alive"]=json!(false);
        w["regional_graph"]["sites"][0]["frontier_claim"]=json!("other");
        assert_eq!(wild_food_rule(&w,"h")["wild_food_withdrawable_under_recorded_rule"],0);
    }
    #[test]
    fn unclaimed_habitat_quote_matches_actual_withdrawal_and_preserves_source_date() {
        let w=wild_fixture();let quote=wild_food_rule(&w,"h");
        assert_eq!(quote["source"],"habitat/1,1");assert_eq!(quote["source_recorded_day"],10);
        assert_eq!(quote["wild_food_withdrawable_under_recorded_rule"],30);
        let mut state=w["society"].clone();let mut graph=w["regional_graph"].clone();
        let result=teros_simulation::residents::ruins::take_food(&mut state,&mut graph,"h",40);
        assert_eq!(result["quantity"],30);assert_eq!(state["frontier"]["patches"]["1,1"]["food"],0);
    }
    #[test]
    fn invalid_or_inactive_sources_never_become_zero_food_certificates() {
        let mut w=wild_fixture();w["society"]["frontier"]["patches"]=json!({});
        assert_eq!(wild_food_rule(&w,"h")["state"],"unconfirmed");
        w["society"]["frontier"]["parties"]["h"]["chunk"]=json!([-1,1]);
        assert_eq!(wild_food_rule(&w,"h")["reason"],"invalid_chunk");
        w["society"]["frontier"]["parties"]["h"]["status"]=json!("established");
        assert_eq!(wild_food_rule(&w,"h")["state"],"not_applicable");
        assert!(wild_food_rule(&w,"h")["wild_food_withdrawable_under_recorded_rule"].is_null());
    }

    fn labor_fixture() -> Value {
        let mut w=wild_fixture();
        w["society"]["frontier"]["parties"]["h"]["household_members"]=json!(["a","b","c","d"]);
        w["society"]["frontier"]["parties"]["h"]["travel"]=json!({});
        w["society"]["frontier"]["parties"]["h"]["fatigue"]=json!(0);
        for id in ["a","b","c","d"] {
            w["society"]["people"][id]["id"]=json!(id);
            w["society"]["people"][id]["skills"]=json!({"foraging":1});
        }
        w["society"]["people"]["b"]["location"]=json!("h");w
    }
    #[test]
    fn labor_excludes_children_dead_and_physically_absent_members() {
        let mut w=labor_fixture();let r=forage_labor(&w,"h");
        assert_eq!(r["selected_forage_crew"],json!(["a","b"]));
        assert_eq!(r["physical_member_ids"],json!(["a","b","c"]));
        assert_eq!(r["recorded_crew_conditions_met"],true);
        w["society"]["people"]["b"]["location"]=json!("town");
        assert_eq!(forage_labor(&w,"h")["selected_forage_crew"],json!(["a"]));
    }
    #[test]
    fn one_claimed_worker_blocks_the_complete_crew_without_silently_shrinking_it() {
        let mut w=labor_fixture();w["society"]["labor"]=json!({"day":10,"claims":{"a":{"action_id":"other"}}});
        let before=w.clone();let r=forage_labor(&w,"h");
        assert_eq!(r["selected_forage_crew"],json!(["a","b"]));
        assert_eq!(r["unavailable_selected_workers"],json!(["a"]));
        assert_eq!(r["recorded_crew_conditions_met"],false);assert_eq!(w,before);
        w["society"]["labor"]["day"]=json!(9);
        assert_eq!(forage_labor(&w,"h")["recorded_crew_conditions_met"],true);
        w["society"]["labor"]["day"]=json!(11);
        assert_eq!(forage_labor(&w,"h")["recorded_crew_conditions_met"],false);
    }
    #[test]
    fn held_service_travel_and_required_rest_remain_independent_blockers() {
        let mut w=labor_fixture();w["society"]["militia"]=json!({"assignments":{"b":"lease"},"records":{"lease":{"status":"enlisted"}}});
        assert_eq!(forage_labor(&w,"h")["unavailable_selected_workers"],json!(["b"]));
        w["society"]["militia"]=Value::Null;
        w["society"]["frontier"]["parties"]["h"]["travel"]=json!({"remaining":1});
        assert_eq!(forage_labor(&w,"h")["blocking_reasons"],json!(["travel_in_progress"]));
        w["society"]["frontier"]["parties"]["h"]["travel"]=json!({});
        w["society"]["frontier"]["parties"]["h"]["fatigue"]=json!(6);
        assert_eq!(forage_labor(&w,"h")["blocking_reasons"],json!(["mandatory_rest"]));
    }
    #[test]
    fn duplicate_rosters_and_invalid_skill_do_not_certify_a_crew() {
        let mut w=labor_fixture();w["society"]["frontier"]["parties"]["h"]["household_members"]=json!(["a","a"]);
        assert_eq!(forage_labor(&w,"h")["state"],"unconfirmed");
        let mut w=labor_fixture();w["society"]["people"]["a"]["skills"]["foraging"]=json!(-1);
        assert_eq!(forage_labor(&w,"h")["reason"],"invalid_skill");
    }
}
