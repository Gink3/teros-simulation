//! Actual acquaintance records and voluntary association registry.
use super::{integer, strv};
use serde_json::{json, Value};
const CONTACT_LIMIT: usize = 16;
const AXES: [&str; 6] = [
    "authority",
    "participation",
    "heredity",
    "redistribution",
    "communal_ownership",
    "local_autonomy",
];
pub fn initialize(state: &mut Value, day: i64) {
    let created = state.get("organizations").is_none();
    if created {
        state["organizations"] = json!({"version":1,"started_day":day,"last_day":day,"sequence":0,"contacts":{},"invitations":{},"movements":{},"origin":"no opening political associations"});
    }
    initialize_leadership(state, day);
    if created {
        let people: Vec<_> = state["people"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.keys().cloned())
            .collect();
        let seed = integer(&state["seed"], 0);
        for id in people {
            let w = &mut state["people"][&id]["weights"];
            w["organize"] = json!(10 + crate::geography::roll(seed, &id, "organize", 21));
            w["associate"] = json!(60 + crate::geography::roll(seed, &id, "associate", 31));
            w["political_exit"] = json!(30);
            w["contribute"] = json!(20);
        }
    }
}
pub fn initialize_leadership(state: &mut Value, day: i64) {
    if state.get("organizations").is_none() || state.get("association_leadership").is_some() {
        return;
    }
    state["association_leadership"] = json!({"version":1,"started_day":day,"last_day":day,"sequence":0,"elections":{},"origin":"no earlier coordinator elections inferred"});
    if let Some(movements) = state["organizations"]["movements"].as_object_mut() {
        for m in movements.values_mut() {
            m["coordinator_terms"] = json!([]);
            if !strv(&m["coordinator_id"]).is_empty() {
                m["coordinator_terms"] = json!([{"person_id":m["founder_id"],"started_day":m["founded_day"],"ended_day":-1,"kind":"founding","selection":{}}]);
            }
        }
    }
}
pub fn met(state: &mut Value, a: &str, b: &str, day: i64, location: &str, method: &str) {
    if a == b || state.get("organizations").is_none() {
        return;
    }
    for (person, other) in [(a, b), (b, a)] {
        if !state["organizations"]["contacts"][person].is_object() {
            state["organizations"]["contacts"][person] = json!({})
        }
        state["organizations"]["contacts"][person][other] =
            json!({"day":day,"location":location,"method":method});
        while state["organizations"]["contacts"][person]
            .as_object()
            .unwrap()
            .len()
            > CONTACT_LIMIT
        {
            let victim = state["organizations"]["contacts"][person]
                .as_object()
                .unwrap()
                .iter()
                .min_by_key(|(id, row)| (integer(&row["day"], 0), id.to_string()))
                .map(|(id, _)| id.clone())
                .unwrap();
            state["organizations"]["contacts"][person]
                .as_object_mut()
                .unwrap()
                .remove(&victim);
        }
    }
}
pub fn opening_contacts(state: &mut Value, ids: &[String], day: i64, location: &str) {
    if state.get("organizations").is_none() || ids.len() < 2 {
        return;
    }
    let mut sorted = ids.to_vec();
    sorted.sort();
    for i in 0..sorted.len() {
        met(
            state,
            &sorted[i],
            &sorted[(i + 1) % sorted.len()],
            day,
            location,
            "declared opening co-residence",
        );
    }
}
pub fn memberships(state: &Value, person: &str) -> Vec<String> {
    let mut out = vec![];
    for m in state["organizations"]["movements"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
    {
        if strv(&m.1["status"]) == "active"
            && m.1["members"]
                .as_array()
                .is_some_and(|a| a.iter().any(|p| strv(p) == person))
        {
            out.push(m.0.clone())
        }
    }
    out.sort();
    out
}
pub fn fit(state: &Value, person: &str, program: &Value) -> i64 {
    let p = &state["people"][person]["politics"];
    let base = &state["politics"]["profiles"][strv(&p["profile"])]["preferences"];
    let mut d = 0;
    for a in AXES {
        d += (integer(&p["overrides"][a], integer(&base[a], 0)) + integer(&p["experience"][a], 0)
            - integer(&program[a], 0))
        .abs()
    }
    100 - d / AXES.len() as i64
}
pub fn choice(person: &Value, proposal: &Value, base: i64) -> i64 {
    if base <= 0 {
        return 0;
    }
    if strv(&proposal["kind"]) == "association_endorse" {
        let fear = &person["politics"]["assessments"]["fear"];
        return base * integer(&proposal["program_fit"], 0) / 100
            * if fear.is_null() {
                100
            } else {
                100 - integer(fear, 0)
            }
            / 100;
    }
    base
}
