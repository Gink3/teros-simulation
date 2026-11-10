//! Source-compatible durable household and office work cursors.
use super::{admissions, handover, office::ids, seizure, toolwork};
use crate::util::{i, s};
use serde_json::{json, Value};
fn remove(world: &mut Value, key: &str) {
    world["regional_graph"]["day_work"]
        .as_object_mut()
        .map(|m| m.remove(key));
}
fn increment(world: &mut Value, key: &str, field: &str) {
    let work = &mut world["regional_graph"]["day_work"][key];
    work[field] = json!(i(&work[field]) + 1);
}
fn admission(world: &mut Value, day: i64) -> Result<bool, String> {
    if !world["society"]["admissions"].is_object()
        || i(&world["society"]["admissions"]["last_day"]) >= day
    {
        return Ok(true);
    }
    let key = "admission_work";
    if world["regional_graph"]["day_work"].get(key).is_none() {
        let roster = ids(&world["society"]["admissions"]["records"]);
        world["regional_graph"]["day_work"][key] =
            json!({"version":1,"serial":1,"index":0,"member":0,"roster":roster});
        return Ok(false);
    }
    increment(world, key, "serial");
    let w = &world["regional_graph"]["day_work"][key];
    let index = i(&w["index"]) as usize;
    let member = i(&w["member"]) as usize;
    let Some(id) = w["roster"]
        .as_array()
        .and_then(|a| a.get(index))
        .and_then(Value::as_str)
        .map(str::to_owned)
    else {
        world["society"]["admissions"]["last_day"] = json!(day);
        remove(world, key);
        return Ok(true);
    };
    if member == 0 {
        admissions::reconcile(world, &id, day);
        world["regional_graph"]["day_work"][key]["member"] = json!(1);
        return Ok(false);
    }
    let row = &world["society"]["admissions"]["records"][&id];
    let hosts = ids(&row["hosts"]);
    let n = member - 1;
    if row["status"] != "requested" || n >= hosts.len() {
        increment(world, key, "index");
        world["regional_graph"]["day_work"][key]["member"] = json!(0);
        return Ok(false);
    }
    let p = admissions::propose_response(
        &world["society"],
        &world["regional_graph"],
        &id,
        &hosts[n],
        day,
    );
    if p.as_object().is_some_and(|m| !m.is_empty()) {
        admissions::commit_response(world, &p)?;
    }
    increment(world, key, "member");
    Ok(false)
}
fn tools(world: &mut Value, day: i64) -> Result<bool, String> {
    if !world["society"]["toolwork"].is_object()
        || i(&world["society"]["toolwork"]["last_day"]) >= day
    {
        return Ok(true);
    }
    let key = "tool_work";
    if world["regional_graph"]["day_work"].get(key).is_none() {
        let owners = ids(&world["society"]["frontier"]["parties"]);
        world["regional_graph"]["day_work"][key] =
            json!({"version":1,"serial":1,"index":0,"households":owners});
        return Ok(false);
    }
    increment(world, key, "serial");
    let w = &world["regional_graph"]["day_work"][key];
    let index = i(&w["index"]) as usize;
    let Some(owner) = w["households"]
        .as_array()
        .and_then(|a| a.get(index))
        .and_then(Value::as_str)
        .map(str::to_owned)
    else {
        world["society"]["toolwork"]["last_day"] = json!(day);
        remove(world, key);
        return Ok(true);
    };
    let p = toolwork::propose(&world["society"], &world["regional_graph"], &owner, day);
    if p.as_object().is_some_and(|m| !m.is_empty()) {
        toolwork::commit(world, &p)?;
    }
    increment(world, key, "index");
    Ok(false)
}
fn handovers(world: &mut Value, day: i64) -> Result<bool, String> {
    if !world["society"]["handovers"].is_object()
        || world["society"]["institutions"]["autonomous"] != true
        || i(&world["society"]["handovers"]["last_day"]) >= day
    {
        return Ok(true);
    }
    let key = "handover_work";
    if world["regional_graph"]["day_work"].get(key).is_none() {
        let roster = ids(&world["society"]["clashes"]["records"]);
        world["regional_graph"]["day_work"][key] =
            json!({"version":1,"serial":1,"phase":0,"index":0,"roster":roster});
        return Ok(false);
    }
    increment(world, key, "serial");
    let w = &world["regional_graph"]["day_work"][key];
    let phase = i(&w["phase"]);
    let index = i(&w["index"]) as usize;
    let target = w["roster"]
        .as_array()
        .and_then(|a| a.get(index))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let Some(target) = target else {
        if phase == 1 {
            world["society"]["handovers"]["last_day"] = json!(day);
            remove(world, key);
            return Ok(true);
        }
        let roster = ids(&world["society"]["handovers"]["records"]);
        let w = &mut world["regional_graph"]["day_work"][key];
        w["phase"] = json!(1);
        w["index"] = json!(0);
        w["roster"] = json!(roster);
        return Ok(false);
    };
    let p = if phase == 0 {
        let command = handover::winner(&world["society"]["clashes"]["records"][&target]);
        let person =
            s(&world["society"]["institutions"]["polities"][s(&command["polity"])]["leader_id"])
                .to_owned();
        handover::propose(
            &world["society"],
            &world["regional_graph"],
            "office_yield",
            &person,
            &target,
            day,
        )
    } else {
        handover::reconcile(world, &target, day);
        let person = s(&world["society"]["handovers"]["records"][&target]["candidate"]).to_owned();
        handover::propose(
            &world["society"],
            &world["regional_graph"],
            "office_accept",
            &person,
            &target,
            day,
        )
    };
    if p.as_object().is_some_and(|m| !m.is_empty()) {
        handover::commit(world, &p)?;
    }
    increment(world, key, "index");
    Ok(false)
}
fn seizures(world: &mut Value, day: i64) -> Result<bool, String> {
    if !world["society"]["seizures"].is_object()
        || world["society"]["institutions"]["autonomous"] != true
        || i(&world["society"]["seizures"]["last_day"]) >= day
    {
        return Ok(true);
    }
    let key = "seizure_work";
    if world["regional_graph"]["day_work"].get(key).is_none() {
        let roster = ids(&world["society"]["clashes"]["records"]);
        world["society"]["seizures"]["active_day"] = json!(day);
        world["regional_graph"]["day_work"][key] =
            json!({"version":1,"serial":1,"phase":0,"index":0,"member":0,"roster":roster});
        return Ok(false);
    }
    increment(world, key, "serial");
    let w = &world["regional_graph"]["day_work"][key];
    let phase = i(&w["phase"]);
    let index = i(&w["index"]) as usize;
    let member = i(&w["member"]) as usize;
    let target = w["roster"]
        .as_array()
        .and_then(|a| a.get(index))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let Some(target) = target else {
        if phase == 1 {
            world["society"]["seizures"]["last_day"] = json!(day);
            world["society"]["seizures"]["active_day"] = json!(-1);
            remove(world, key);
            return Ok(true);
        }
        let roster = ids(&world["society"]["seizures"]["records"]);
        let w = &mut world["regional_graph"]["day_work"][key];
        w["phase"] = json!(1);
        w["index"] = json!(0);
        w["roster"] = json!(roster);
        return Ok(false);
    };
    if phase == 0 {
        let command = handover::winner(&world["society"]["clashes"]["records"][&target]);
        let p = seizure::propose(
            &world["society"],
            &world["regional_graph"],
            "office_seize",
            s(&command["leader"]),
            &target,
            day,
        );
        if p.as_object().is_some_and(|m| !m.is_empty()) {
            seizure::commit(world, &p)?;
        }
        increment(world, key, "index");
        return Ok(false);
    }
    let row = &world["society"]["seizures"]["records"][&target];
    if row["status"] != "open" {
        increment(world, key, "index");
        world["regional_graph"]["day_work"][key]["member"] = json!(0);
        return Ok(false);
    }
    let mut people = std::collections::BTreeMap::new();
    for (k, kind) in [("backers", "seizure_back"), ("resisters", "seizure_resist")] {
        for e in row[k].as_object().into_iter().flat_map(|m| m.values()) {
            people.insert(s(&e["lease"]["person_id"]).to_owned(), kind);
        }
    }
    if let Some((person, kind)) = people.iter().nth(member) {
        let p = seizure::propose(
            &world["society"],
            &world["regional_graph"],
            kind,
            person,
            &target,
            day,
        );
        if p.as_object().is_some_and(|m| !m.is_empty()) {
            seizure::commit(world, &p)?;
        }
        increment(world, key, "member");
        return Ok(false);
    }
    seizure::resolve(world, &target, day)?;
    increment(world, key, "index");
    world["regional_graph"]["day_work"][key]["member"] = json!(0);
    Ok(false)
}
pub fn process_job(world: &mut Value, step: &str, day: i64) -> Result<bool, String> {
    match step {
        "admissions" => admission(world, day),
        "toolwork" => tools(world, day),
        "reform_office_handover" => handovers(world, day),
        "reform_office_seizure" => seizures(world, day),
        _ => Ok(true),
    }
}
