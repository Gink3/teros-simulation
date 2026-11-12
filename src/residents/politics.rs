//! Personally observed welfare, bounded preference drift, and decision modifiers.
use super::{integer, strv};
use serde_json::{json, Value};
pub(crate) const AXES: [&str; 6] = [
    "authority",
    "participation",
    "heredity",
    "redistribution",
    "communal_ownership",
    "local_autonomy",
];
const ASSESSMENTS: [&str; 5] = [
    "leader_approval",
    "legitimacy",
    "fear",
    "trust",
    "mobilization",
];
fn profiles() -> Value {
    json!({"traditional":{"preferences":{"authority":75,"participation":30,"heredity":85,"redistribution":35,"communal_ownership":25,"local_autonomy":60},"needs":{"food":60,"shelter":40},"food_response":{"redistribution":1}},"civic":{"preferences":{"authority":35,"participation":85,"heredity":10,"redistribution":45,"communal_ownership":30,"local_autonomy":65},"needs":{"food":50,"shelter":50},"food_response":{"redistribution":1}},"cooperative":{"preferences":{"authority":30,"participation":85,"heredity":10,"redistribution":80,"communal_ownership":70,"local_autonomy":70},"needs":{"food":70,"shelter":30},"food_response":{"redistribution":2}},"communal":{"preferences":{"authority":35,"participation":75,"heredity":10,"redistribution":90,"communal_ownership":95,"local_autonomy":55},"needs":{"food":75,"shelter":25},"food_response":{"redistribution":2}},"personal_rule":{"preferences":{"authority":90,"participation":15,"heredity":25,"redistribution":25,"communal_ownership":15,"local_autonomy":25},"needs":{"food":40,"shelter":60},"food_response":{}}})
}
fn ideologies() -> Value {
    json!({"monarchist":{"authority":75,"participation":30,"heredity":85,"redistribution":35,"communal_ownership":25,"local_autonomy":60},"republican":{"authority":35,"participation":85,"heredity":10,"redistribution":45,"communal_ownership":30,"local_autonomy":65},"socialist":{"authority":30,"participation":85,"heredity":10,"redistribution":80,"communal_ownership":70,"local_autonomy":70},"communist":{"authority":35,"participation":75,"heredity":10,"redistribution":90,"communal_ownership":95,"local_autonomy":55},"autocratic":{"authority":90,"participation":15,"heredity":25,"redistribution":25,"communal_ownership":15,"local_autonomy":25}})
}
pub fn initialize(state: &mut Value, day: i64) {
    if state.get("politics").is_some() {
        return;
    }
    state["politics"] = json!({"version":1,"started_day":day,"last_day":day,"profiles":profiles(),"ideologies":ideologies(),"origin":"declared opening preferences; no prior experiences inferred"});
    let ids: Vec<_> = state["people"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect();
    for id in ids {
        new_person(
            state,
            &id,
            integer(&state["people"][&id]["born_day"], day).max(day),
        );
    }
}
pub fn new_person(state: &mut Value, id: &str, day: i64) {
    if state.get("politics").is_none() || state["people"][id].get("politics").is_some() {
        return;
    }
    let seed = integer(&state["seed"], 0);
    let profiles: Vec<_> = state["politics"]["profiles"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect();
    if profiles.is_empty() {
        return;
    }
    let profile = &profiles[crate::geography::roll(seed, id, "political_profile", profiles.len())];
    let needs = state["politics"]["profiles"][profile]["needs"].clone();
    let mut assessments = serde_json::Map::new();
    for k in ASSESSMENTS {
        assessments.insert(k.into(), Value::Null);
    }
    state["people"][id]["politics"] = json!({"profile":profile,"overrides":{},"experience":{},"observations":{},"grievances":{},"components":{"food":null,"shelter":null},"need_weights":needs,"satisfaction":null,"assessments":assessments,"since_day":day,"last_day":day,"last_belief_day":day});
    super::learned_values::new_person(state, id, day);
}
pub fn preferences(state: &Value, id: &str) -> Value {
    let mut out = legacy_preferences(state, id);
    if super::learned_values::enabled(state) {
        for axis in AXES {
            if let Some(position) = super::learned_values::position(state, id, axis) {
                out[axis] = json!((position + 50) / 100);
            } else {
                out[axis] = Value::Null;
            }
        }
    }
    out
}
/// A platform needs explicit positions; missing beliefs are not zero-valued policies.
pub fn complete_program(program: &Value) -> bool {
    AXES.iter().all(|axis| crate::util::whole(&program[*axis],0,100))
}
pub(crate) fn legacy_preferences(state: &Value, id: &str) -> Value {
    let p = &state["people"][id]["politics"];
    let base = &state["politics"]["profiles"][strv(&p["profile"])]["preferences"];
    let mut out = json!({});
    for axis in AXES {
        out[axis] = json!((integer(&p["overrides"][axis], integer(&base[axis], 0))
            + integer(&p["experience"][axis], 0))
        .clamp(0, 100));
    }
    out
}
pub fn affinities(state: &Value, id: &str) -> Value {
    let values = preferences(state, id);
    let mut result = json!({});
    for (name, ideal) in state["politics"]["ideologies"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
    {
        if super::value_salience::enabled(state) {
            result[name] = json!(super::value_salience::fit(state, id, ideal));
            continue;
        }
        let distance: i64 = AXES
            .iter()
            .map(|a| (integer(&values[a], 0) - integer(&ideal[a], 0)).abs())
            .sum();
        result[name] = json!(100 - distance / AXES.len() as i64);
    }
    result
}
pub fn meal(
    state: &mut Value,
    location: &str,
    day: i64,
    quantity: i64,
    population: i64,
    cause: &str,
) {
    meal_with_roster(state, location, day, quantity, population, cause, None)
}

pub(super) fn meal_with_roster(
    state: &mut Value,
    location: &str,
    day: i64,
    quantity: i64,
    population: i64,
    cause: &str,
    physical: Option<&[String]>,
) {
    let _profile_scope = crate::profiling::scope("politics.meal");
    if population <= 0 {
        return;
    }
    let meal_members = super::reproduction::meal_and_members_with_roster(
        state, location, day, quantity, population, cause, physical,
    );
    if state.get("politics").is_none() {
        return;
    }
    let ids: Vec<_> = meal_members
        .unwrap_or_else(|| {
            physical.map_or_else(
                || super::members_in_state(state, location),
                |roster| super::workers::members_from_physical_roster(state, location, roster),
            )
        })
        .into_iter()
        .filter(|id| state["people"][id]["politics"].is_object())
        .collect();
    for id in ids {
        let old = if integer(
            &state["people"][&id]["politics"]["observations"]["food"]["day"],
            -1,
        ) == day
        {
            state["people"][&id]["politics"]["observations"]["food"]["received"]
                .as_f64()
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let received =
            ((old + quantity as f64 / population as f64).min(1.0) * 1e12).round() / 1e12;
        state["people"][&id]["politics"]["observations"]["food"] = json!({"day":day,"received":received,"score":(received*100.0).round()as i64,"cause":cause,"location":location,"allocation":"equal shared meal"});
    }
}

pub fn choice(state: &Value, id: &str, category: &str, base: i64) -> Value {
    let p = &state["people"][id]["politics"];
    if base <= 0 || !p.is_object() {
        return json!({"base":base,"modifier":0,"effective":base});
    }
    let modifier = if category == "migration" && !p["satisfaction"].is_null() {
        (100 - integer(&p["satisfaction"], 0)) / 10
    } else if category == "work" && !p["components"]["food"].is_null() {
        (100 - integer(&p["components"]["food"], 0)) / 5
    } else {
        0
    };
    json!({"base":base,"modifier":modifier,"effective":(base+modifier).max(0),"experience_day":p.get("last_day").cloned().unwrap_or(Value::Null),"components":p.get("components").cloned().unwrap_or(json!({}))})
}
fn shelter(world: &Value, p: &Value, day: i64) -> Value {
    let loc = strv(&p["location"]);
    let group = world["regional_graph"]["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|g| strv(&g["id"]) == loc);
    if let Some(g) = group {
        if strv(&g["status"]) != "settled" {
            return json!({"day":day,"score":0,"cause":"travel without completed shelter","location":loc});
        }
    }
    let address = group.map(|g| strv(&g["location"])).unwrap_or(loc);
    if let Some(site) = world["regional_graph"]["sites"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|s| strv(&s["id"]) == address && strv(&s["kind"]) == "settlement")
    {
        let coverage = (integer(&site["housing_capacity"], 0) * 100
            / integer(&site["population"], 1).max(1))
        .min(100);
        json!({"day":day,"score":coverage.min(integer(&site["condition"],0)),"cause":"observed housing capacity and structure condition","location":address})
    } else {
        json!({"day":day,"score":0,"cause":"no completed shelter at present residence","location":address})
    }
}
pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    if integer(&world["regional_graph"]["simulation_day"], -1) != day - 1
        || !world["society"]["politics"].is_object()
        || integer(&world["society"]["politics"]["last_day"], -1) >= day
    {
        return Ok(());
    }
    let mut ids: Vec<String> = world["society"]["people"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect();
    ids.sort();
    for id in ids {
        if world["society"]["people"][&id]["alive"] != true
            || !world["society"]["people"][&id]["politics"].is_object()
        {
            continue;
        }
        let person_name = world["society"]["people"][&id]["name"].clone();
        let person_location = world["society"]["people"][&id]["location"].clone();
        let political = world["society"]["people"][&id]["politics"].clone();
        let food = if integer(&political["observations"]["food"]["day"], -1) == day {
            integer(&political["observations"]["food"]["score"], 0)
        } else {
            -1
        };
        let shelter_observation = shelter(world, &json!({"location":person_location}), day);
        let need_weights =
            world["society"]["politics"]["profiles"][strv(&political["profile"])]["needs"].clone();
        let mut total = 0;
        let mut weight = 0;
        for (name, score, observation) in [
            ("food", food, &political["observations"]["food"]),
            (
                "shelter",
                integer(&shelter_observation["score"], 0),
                &shelter_observation,
            ),
        ] {
            world["society"]["people"][&id]["politics"]["components"][name] =
                if score < 0 { Value::Null } else { json!(score) };
            if score < 0 {
                continue;
            }
            let w = integer(&need_weights[name], 0);
            total += score * w;
            weight += w;
            if score < 50 {
                let old = &political["grievances"][name];
                world["society"]["people"][&id]["politics"]["grievances"][name] = json!({"component":name,"score":score,"since_day":if old.is_object(){old["since_day"].clone()}else{json!(day)},"last_day":day,"cause":observation["cause"],"location":observation["location"],"person_id":id,"person_name":person_name,"responsible":null});
            } else if let Some(g) =
                world["society"]["people"][&id]["politics"]["grievances"].as_object_mut()
            {
                g.remove(name);
            }
        }
        world["society"]["people"][&id]["politics"]["observations"]["shelter"] =
            shelter_observation;
        world["society"]["people"][&id]["politics"]["need_weights"] = need_weights.clone();
        world["society"]["people"][&id]["politics"]["satisfaction"] = if weight > 0 {
            json!(total / weight)
        } else {
            Value::Null
        };
        world["society"]["people"][&id]["politics"]["last_day"] = json!(day);
        if super::learned_values::enabled(&world["society"]) {
            super::learned_values::review(world, &id, day)?;
            continue;
        }
        if day - integer(&political["last_belief_day"], day) < 7 {
            continue;
        }
        world["society"]["people"][&id]["politics"]["last_belief_day"] = json!(day);
        if !(0..50).contains(&food) {
            continue;
        }
        let response = world["society"]["politics"]["profiles"][strv(&political["profile"])]
            ["food_response"]
            .clone();
        let mut changes = serde_json::Map::new();
        for (axis, delta) in response.as_object().into_iter().flat_map(|m| m.iter()) {
            let before = integer(&political["experience"][axis], 0);
            let after = (before + integer(delta, 0)).clamp(-20, 20);
            if before == after {
                continue;
            }
            world["society"]["people"][&id]["politics"]["experience"][axis] = json!(after);
            changes.insert(axis.clone(), json!({"from":before,"to":after}));
        }
        if !changes.is_empty() {
            let cause = strv(&political["observations"]["food"]["cause"]);
            crate::history::record(
                world,
                "welfare",
                "opinion_changed",
                &id,
                json!({"person_id":id,"person_name":person_name,"changes":changes,"experience":political["observations"]["food"],"process":"authored bounded response to personally experienced underfeeding"}),
                day,
                &cause,
                json!([]),
            );
        }
    }
    super::social_learning::advance(world,day)?;
    world["society"]["politics"]["last_day"] = json!(day);
    Ok(())
}
pub fn snapshot(state: &Value) -> Value {
    let mut out = json!({"known":0,"unknown":0,"low":0,"mean":null,"locations":{}});
    let mut total = 0;
    for p in state["people"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        if p["alive"] != true {
            continue;
        }
        let place = strv(&p["location"]);
        if !out["locations"][place].is_object() {
            out["locations"][place] = json!({"known":0,"unknown":0,"low":0,"mean":null,"total":0})
        }
        let v = &p["politics"]["satisfaction"];
        if v.is_null() {
            out["unknown"] = json!(integer(&out["unknown"], 0) + 1);
            out["locations"][place]["unknown"] =
                json!(integer(&out["locations"][place]["unknown"], 0) + 1)
        } else {
            let n = integer(v, 0);
            total += n;
            out["known"] = json!(integer(&out["known"], 0) + 1);
            out["locations"][place]["known"] =
                json!(integer(&out["locations"][place]["known"], 0) + 1);
            out["locations"][place]["total"] =
                json!(integer(&out["locations"][place]["total"], 0) + n);
            if n < 50 {
                out["low"] = json!(integer(&out["low"], 0) + 1);
                out["locations"][place]["low"] =
                    json!(integer(&out["locations"][place]["low"], 0) + 1)
            }
        }
    }
    let known = integer(&out["known"], 0);
    if known > 0 {
        out["mean"] = json!(total / known)
    }
    for (_, v) in out["locations"].as_object_mut().unwrap() {
        let n = integer(&v["known"], 0);
        if n > 0 {
            v["mean"] = json!(integer(&v["total"], 0) / n)
        }
        v.as_object_mut().unwrap().remove("total");
    }
    out
}
pub fn snapshot_errors(value: &Value) -> Vec<String> {
    if !value.is_object()
        || value.as_object().map_or(0, |o| o.len()) != 5
        || !value["locations"].is_object()
        || value["locations"].as_object().map_or(4097, |o| o.len()) > 4096
    {
        return vec!["Invalid welfare snapshot".into()];
    }
    let mut known = 0;
    let mut unknown = 0;
    let mut low = 0;
    let mut rows = vec![value];
    rows.extend(value["locations"].as_object().unwrap().values());
    for row in rows {
        if !row.is_object()
            || !["known", "unknown", "low", "mean"]
                .iter()
                .all(|key| row.get(*key).is_some())
            || !crate::util::whole(&row["known"], 0, 100_000)
            || !crate::util::whole(&row["unknown"], 0, 100_000)
            || !crate::util::whole(&row["low"], 0, integer(&row["known"], -1))
            || (row["mean"].is_null() != (integer(&row["known"], -1) == 0))
            || (!row["mean"].is_null() && !crate::util::whole(&row["mean"], 0, 100))
        {
            return vec!["Invalid welfare counts".into()];
        }
    }
    for row in value["locations"].as_object().unwrap().values() {
        known += integer(&row["known"], 0);
        unknown += integer(&row["unknown"], 0);
        low += integer(&row["low"], 0);
    }
    if known != integer(&value["known"], -1)
        || unknown != integer(&value["unknown"], -1)
        || low != integer(&value["low"], -1)
    {
        return vec!["Welfare snapshot duplicates residents".into()];
    }
    vec![]
}

fn vector(value: &Value, keys: &[&str], partial: bool, low: i64, high: i64) -> bool {
    let Some(map) = value.as_object() else {
        return false;
    };
    if !partial && map.len() != keys.len() {
        return false;
    }
    map.iter()
        .all(|(key, value)| keys.contains(&key.as_str()) && crate::util::whole(value, low, high))
}

pub fn errors(state: &Value, day: i64) -> Vec<String> {
    if state.get("politics").is_none() {
        if state["people"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .any(|person| person.get("politics").is_some())
        {
            return vec!["Resident preferences have no shared profiles".into()];
        }
        return vec![];
    }
    let p = &state["politics"];
    if !p.is_object()
        || ![
            "version",
            "started_day",
            "last_day",
            "profiles",
            "ideologies",
            "origin",
        ]
        .iter()
        .all(|key| p.get(*key).is_some())
        || integer(&p["version"], 0) != 1
        || !p["profiles"].is_object()
        || p["profiles"]
            .as_object()
            .map_or(true, |m| m.is_empty() || m.len() > 32)
        || !p["ideologies"].is_object()
        || p["ideologies"]
            .as_object()
            .map_or(true, |m| m.is_empty() || m.len() > 32)
        || !crate::util::whole(&p["started_day"], 0, day)
        || !crate::util::whole(&p["last_day"], integer(&p["started_day"], 0), day)
    {
        return vec!["Invalid resident politics state".into()];
    }
    for profile in p["profiles"].as_object().unwrap().values() {
        if !profile.is_object()
            || !["preferences", "needs", "food_response"]
                .iter()
                .all(|key| profile.get(*key).is_some())
            || !vector(&profile["preferences"], &AXES, false, 0, 100)
            || !vector(&profile["needs"], &["food", "shelter"], false, 1, 100)
            || !vector(&profile["food_response"], &AXES, true, -2, 2)
        {
            return vec!["Invalid shared political profile".into()];
        }
    }
    if p["ideologies"]
        .as_object()
        .unwrap()
        .values()
        .any(|v| !vector(v, &AXES, false, 0, 100))
    {
        return vec!["Invalid ideology affinity profile".into()];
    }
    for (id, person) in state["people"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
    {
        let x = person.get("politics").unwrap_or(&Value::Null);
        if !x.is_object()
            || ![
                "profile",
                "overrides",
                "experience",
                "observations",
                "grievances",
                "components",
                "need_weights",
                "satisfaction",
                "assessments",
                "since_day",
                "last_day",
                "last_belief_day",
            ]
            .iter()
            .all(|key| x.get(*key).is_some())
            || p["profiles"].get(strv(&x["profile"])).is_none()
            || !vector(&x["overrides"], &AXES, true, 0, 100)
            || !vector(&x["experience"], &AXES, true, -20, 20)
            || !vector(&x["need_weights"], &["food", "shelter"], false, 1, 100)
            || !x["observations"].is_object()
            || x["observations"].as_object().map_or(3, |m| m.len()) > 2
            || !x["grievances"].is_object()
            || x["grievances"].as_object().map_or(3, |m| m.len()) > 2
            || !x["components"].is_object()
            || x["components"].as_object().map_or(0, |m| m.len()) != 2
            || !x["assessments"].is_object()
            || x["assessments"].as_object().map_or(0, |m| m.len()) != ASSESSMENTS.len()
        {
            return vec![format!("Invalid resident politics record {id}")];
        }
        for key in ["since_day", "last_day", "last_belief_day"] {
            if !crate::util::whole(&x[key], integer(&p["started_day"], 0), day) {
                return vec![format!("Invalid resident welfare date {id}")];
            }
        }
        if integer(&x["last_day"], -1) < integer(&x["since_day"], 0)
            || integer(&x["last_belief_day"], -1) < integer(&x["since_day"], 0)
            || integer(&x["last_belief_day"], -1) > integer(&x["last_day"], -1)
        {
            return vec![format!("Inconsistent resident welfare dates {id}")];
        }
        let mut total = 0;
        let mut weight = 0;
        for component in ["food", "shelter"] {
            let score = &x["components"][component];
            if !score.is_null() {
                if !crate::util::whole(score, 0, 100) {
                    return vec![format!("Invalid satisfaction component {id}")];
                }
                let need = integer(&x["need_weights"][component], 0);
                total += integer(score, 0) * need;
                weight += need;
            }
        }
        let satisfaction = if weight > 0 {
            json!(total / weight)
        } else {
            Value::Null
        };
        if (!x["satisfaction"].is_null() && !crate::util::whole(&x["satisfaction"], 0, 100))
            || !crate::util::same(&x["satisfaction"], &satisfaction)
        {
            return vec![format!(
                "Satisfaction does not match its component weights {id}"
            )];
        }
        for key in ASSESSMENTS {
            if !x["assessments"]
                .get(key)
                .is_some_and(|v| v.is_null() || crate::util::whole(v, 0, 100))
            {
                return vec![format!("Invalid separate political assessment {id}")];
            }
        }
        for (key, observation) in x["observations"].as_object().unwrap() {
            if !["food", "shelter"].contains(&key.as_str())
                || !observation.is_object()
                || !["day", "score", "cause", "location"]
                    .iter()
                    .all(|field| observation.get(*field).is_some())
                || !crate::util::whole(&observation["day"], 0, day)
                || !crate::util::whole(&observation["score"], 0, 100)
                || !observation["cause"].is_string()
                || !observation["location"].is_string()
            {
                return vec![format!("Invalid personal experience {id}")];
            }
            if key == "food"
                && (!observation["received"]
                    .as_f64()
                    .is_some_and(|n| n.is_finite() && (0.0..=1.0).contains(&n))
                    || integer(&observation["score"], -1)
                        != (observation["received"].as_f64().unwrap_or(-1.0) * 100.0).round()
                            as i64
                    || observation["allocation"] != "equal shared meal")
            {
                return vec![format!("Invalid experienced meal {id}")];
            }
        }
        for (key, grievance) in x["grievances"].as_object().unwrap() {
            if !["food", "shelter"].contains(&key.as_str())
                || !grievance.is_object()
                || ![
                    "component",
                    "score",
                    "since_day",
                    "last_day",
                    "cause",
                    "location",
                    "person_id",
                    "person_name",
                    "responsible",
                ]
                .iter()
                .all(|field| grievance.get(*field).is_some())
                || grievance["component"] != key.as_str()
                || grievance["person_id"] != id.as_str()
                || grievance["person_name"] != person["name"]
                || !grievance["cause"].is_string()
                || !grievance["location"].is_string()
                || !grievance["responsible"].is_null()
                || !crate::util::whole(&grievance["score"], 0, 49)
                || !crate::util::whole(
                    &grievance["since_day"],
                    integer(&x["since_day"], 0),
                    integer(&x["last_day"], day),
                )
                || !crate::util::whole(
                    &grievance["last_day"],
                    integer(&grievance["since_day"], 0),
                    integer(&x["last_day"], day),
                )
            {
                return vec![format!("Invalid attributed grievance {id}")];
            }
        }
    }
    super::learned_values::errors(state, day)
}
