//! Read-only support coverage, not food access, eligibility or a meal forecast.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs::File, io::{self, Write}, time::Instant};
use teros_simulation::{native_document::NativeDocument, util::s};

const CLASSES: [&str; 6] = ["current_full", "current_partial", "current_zero", "stale", "missing", "invalid_observation"];

fn support(row: &Value, day: i64) -> &'static str {
    if row.is_null() { return "missing"; }
    let (Some(recorded), Some(received), Some(score)) =
        (row["day"].as_i64(), row["received"].as_f64(), row["score"].as_i64())
        else { return "invalid_observation"; };
    if recorded < 0 || recorded > day || !received.is_finite()
        || !(0.0..=1.0).contains(&received)
        || score != (received * 100.0).round() as i64
        || s(&row["cause"]).is_empty() || s(&row["location"]).is_empty()
    { return "invalid_observation"; }
    if recorded != day { "stale" }
    else if received == 1.0 { "current_full" }
    else if received == 0.0 { "current_zero" }
    else { "current_partial" }
}

fn aid_scope(status: &str) -> &'static str {
    match status {
        "searching" | "camped" => "frontier_status_in_scope_other_checks_not_evaluated",
        "established" | "dissolved" => "outside_frontier_aid_scope",
        _ => "unconfirmed_household_status",
    }
}

fn empty_counts() -> BTreeMap<&'static str, usize> {
    CLASSES.into_iter().map(|key| (key, 0)).collect()
}

fn observe(world: &Value) -> Result<Value, String> {
    let state = &world["society"];
    let graph = &world["regional_graph"];
    let day = graph["simulation_day"].as_i64().filter(|n| *n >= 0).ok_or("Invalid current day")?;
    if s(&state["world"]).is_empty() || state["world"] != graph["world"] {
        return Err("World identity mismatch".into());
    }
    let people = state["people"].as_object().ok_or("Missing named resident registry")?;
    let mut households: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut totals = empty_counts();
    let mut by_scope: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    let mut living = 0usize;
    for (id, person) in people {
        let alive = person["alive"].as_bool().ok_or("Missing resident life state")?;
        if !alive { continue; }
        if person["id"] != id.as_str() || s(&person["name"]).is_empty() {
            return Err(format!("Missing or foreign named resident {id}"));
        }
        let household = s(&person["household_id"]);
        let party = &state["frontier"]["parties"][household];
        let status = if !household.is_empty() && party["id"] == household {
            s(&party["status"])
        } else { "" };
        let scope = aid_scope(status);
        let food = &person["reproductive"]["food"];
        let class = support(food, day);
        *totals.get_mut(class).unwrap() += 1;
        *by_scope.entry(scope).or_insert_with(empty_counts).get_mut(class).unwrap() += 1;
        households.entry(household.into()).or_default().push(json!({
            "id":id, "name":person["name"], "current_location":person["location"],
            "support_class":class, "recorded_support":food,
        }));
        living += 1;
    }
    let rows: Vec<_> = households.into_iter().map(|(id, members)| {
        let party = &state["frontier"]["parties"][&id];
        let matched = !id.is_empty() && party["id"] == id;
        let status = if matched { s(&party["status"]) } else { "" };
        let mut counts = empty_counts();
        for member in &members { *counts.get_mut(s(&member["support_class"])).unwrap() += 1; }
        json!({"household_id":if id.is_empty(){Value::Null}else{json!(id)},
            "name":state["groups"][&id]["name"],
            "recorded_party_status":if matched{party["status"].clone()}else{Value::Null},
            "frontier_aid_scope":aid_scope(status), "living_members":members.len(),
            "support_counts":counts, "members":members})
    }).collect();
    assert_eq!(totals.values().sum::<usize>(), living);
    Ok(json!({"day":day,"recorded_residents":people.len(),"living_residents":living,
        "household_groups":rows.len(),"support_counts":totals,"support_by_frontier_aid_scope":by_scope,
        "households":rows,
        "limits":"Every living named registry resident appears once by recorded household; missing household remains explicit. Support is the recorded accumulated fraction for its dated observer, not individual physical food, a withdrawal right, an executed action, tonight's meal or future survival. Stale/missing/uninterpretable observations are never current zero. Current location never replaces the retained observer location/cause. Frontier status alone does not prove aid eligibility: adult speaker, physical roster, travel, fatigue, labor, location, consent, stock, book and execution-boundary checks remain required. Established households are outside the current frontier-only aid policy. No private stock total, neighbor knowledge, action preview, RNG, mutation, new policy or simulation."}))
}

struct DigestWriter { hash: Sha256, bytes: u64 }
impl Write for DigestWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.hash.update(bytes); self.bytes += bytes.len() as u64; Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}
fn owner_digest(owner: &NativeDocument) -> Result<Value, String> {
    let mut writer = DigestWriter { hash: Sha256::new(), bytes: 0 };
    serde_json::to_writer(&mut writer, owner).map_err(|e| e.to_string())?;
    Ok(json!({"sha256":format!("{:x}",writer.hash.finalize()),"bytes":writer.bytes}))
}
fn report(path: &str) -> Result<Value, String> {
    let started = Instant::now();
    let (mut owner, input) = NativeDocument::read_hashed(File::open(path).map_err(|e| e.to_string())?)?;
    let before = owner_digest(&owner)?;
    let data = owner.with_world(|world| observe(world))??;
    let after = owner_digest(&owner)?;
    if before != after { return Err("Read-only observation changed complete owned document".into()); }
    Ok(json!({"kind":"teros_food_access_coverage","format_version":1,
        "tool_source_sha256":format!("{:x}",Sha256::digest(include_bytes!("food_access_coverage.rs"))),
        "analysis_build":teros_simulation::capabilities::report()["build"],
        "input":path,"input_sha256":input.sha256,"input_bytes":input.bytes,
        "whole_owner_before":before,"whole_owner_after":after,
        "report":data,"read_observe_digest_seconds":started.elapsed().as_secs_f64(),
        "validation":"Diagnostic only; use the pinned CLI semantic validator independently. Serialization covers the complete native owner, including older census rows. No world output is written."}))
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let result = if args.len() == 2 { report(&args[1]) }
        else { Err("Usage: food_access_coverage WHOLE_WORLD.json".into()) };
    match result {
        Ok(value) => { let mut out = io::BufWriter::new(io::stdout().lock());
            serde_json::to_writer_pretty(&mut out, &value).unwrap(); writeln!(out).unwrap(); },
        Err(error) => { eprintln!("FOOD_ACCESS_COVERAGE_ERROR {error}"); std::process::exit(1); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Value {
        json!({"society":{"world":"w","reproduction":{"version":1},"people":{
            "a":{"id":"a","name":"Alder","alive":true,"household_id":"h","location":"town"},
            "b":{"id":"b","name":"Birch","alive":true,"household_id":"h","location":"town"},
            "c":{"id":"c","name":"Cedar","alive":true,"household_id":"other","location":"away"},
            "d":{"id":"d","name":"Dead","alive":false,"household_id":"h","location":"town"}},
            "frontier":{"parties":{"h":{"id":"h","status":"established"},"other":{"id":"other","status":"camped"}}}},
            "regional_graph":{"world":"w","simulation_day":10}})
    }
    #[test]
    fn public_meal_accumulation_is_dated_fraction_not_individual_food() {
        let mut world = fixture();
        teros_simulation::residents::reproduction::meal(&mut world["society"],"town",10,1,2,"meal/one");
        assert_eq!(support(&world["society"]["people"]["a"]["reproductive"]["food"],10),"current_partial");
        teros_simulation::residents::reproduction::meal(&mut world["society"],"town",10,1,2,"meal/two");
        let food = world["society"]["people"]["a"]["reproductive"]["food"].clone();
        assert_eq!(support(&food,10),"current_full");
        assert_eq!(support(&food,11),"stale");
        world["society"]["people"]["a"]["location"] = json!("away");
        let before = world.clone(); let output = observe(&world).unwrap(); assert_eq!(world,before);
        let a = &output["households"][0]["members"][0];
        assert_eq!(a["recorded_support"]["location"],"town"); assert_eq!(a["current_location"],"away");
    }
    #[test]
    fn all_living_people_once_and_established_status_is_not_frontier_eligibility() {
        let mut world = fixture(); world["society"]["people"]["c"].as_object_mut().unwrap().remove("household_id");
        let before = world.clone(); let output = observe(&world).unwrap(); assert_eq!(world,before);
        assert_eq!(output["living_residents"],3); assert_eq!(output["recorded_residents"],4);
        assert_eq!(output["support_counts"]["missing"],3);
        assert_eq!(output["support_by_frontier_aid_scope"]["outside_frontier_aid_scope"]["missing"],2);
        assert_eq!(output["support_by_frontier_aid_scope"]["unconfirmed_household_status"]["missing"],1);
        let ids: Vec<_> = output["households"].as_array().unwrap().iter().flat_map(|h|h["members"].as_array().unwrap()).map(|p|s(&p["id"])).collect();
        assert_eq!(ids.len(),3); assert!(ids.contains(&"a") && ids.contains(&"b") && ids.contains(&"c") && !ids.contains(&"d"));
    }
    #[test]
    fn future_malformed_and_stale_zero_are_never_current_zero() {
        let row=json!({"day":10,"received":0,"score":0,"cause":"meal","location":"town"});
        assert_eq!(support(&row,10),"current_zero"); assert_eq!(support(&row,11),"stale");
        assert_eq!(support(&row,9),"invalid_observation");
        for (key,value) in [("day",json!("10")),("received",json!(-1)),("received",json!(1.1)),("score",json!(100)),("cause",json!("")),("location",Value::Null)] {
            let mut changed=row.clone(); changed[key]=value; assert_eq!(support(&changed,10),"invalid_observation");
        }
        assert_eq!(support(&Value::Null,10),"missing");
        let nearly=json!({"day":10,"received":0.999,"score":100,"cause":"meal","location":"town"});
        assert_eq!(support(&nearly,10),"current_partial");
    }
    #[test]
    fn foreign_world_or_named_identity_is_rejected() {
        let mut world=fixture(); world["society"]["world"]=json!("foreign"); assert!(observe(&world).is_err());
        let mut world=fixture(); world["society"]["people"]["a"]["id"]=json!("other"); assert!(observe(&world).is_err());
    }
}
