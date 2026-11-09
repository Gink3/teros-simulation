//! Personally observed welfare, bounded preference drift, and decision modifiers.
use super::{integer, strv};
use serde_json::{json, Value};
const AXES: [&str; 6] = [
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
}
pub fn preferences(state: &Value, id: &str) -> Value {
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
    if population <= 0 {
        return;
    }
    super::reproduction::meal(state, location, day, quantity, population, cause);
    if state.get("politics").is_none() {
        return;
    }
    let ids: Vec<_> = state["people"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
        .filter_map(|(id, p)| {
            (p["alive"] == true && strv(&p["location"]) == location && p["politics"].is_object())
                .then_some(id.clone())
        })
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
        let received = ((old + quantity as f64 / population as f64).min(1.0) * 1e12).round() / 1e12;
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
        for (axis, delta) in response.as_object().into_iter().flat_map(|m| m.iter()) {
            let before = integer(&political["experience"][axis], 0);
            let after = (before + integer(delta, 0)).clamp(-20, 20);
            if before == after {
                continue;
            }
            world["society"]["people"][&id]["politics"]["experience"][axis] = json!(after);
            crate::history::record(
                world,
                "welfare",
                "opinion_changed",
                &id,
                json!({"person_id":id,"person_name":person_name,"changes":{axis:{"from":before,"to":after}},"experience":political["observations"]["food"],"process":"authored bounded response to personally experienced underfeeding"}),
                day,
                "food_observation",
                json!([]),
            );
        }
    }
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
pub fn errors(state: &Value, day: i64) -> Vec<String> {
    if state.get("politics").is_none() {
        return vec![];
    }
    let p = &state["politics"];
    if integer(&p["version"], 0) != 1
        || !p["profiles"].is_object()
        || !p["ideologies"].is_object()
        || !crate::util::whole(&p["started_day"], 0, day)
        || !crate::util::whole(&p["last_day"], integer(&p["started_day"], 0), day)
    {
        return vec!["Invalid resident politics state".into()];
    }
    for (id, person) in state["people"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
    {
        if person.get("politics").is_none() {
            continue;
        }
        let x = &person["politics"];
        if p["profiles"].get(strv(&x["profile"])).is_none()
            || !x["overrides"].is_object()
            || !x["experience"].is_object()
            || !x["components"].is_object()
            || !x["grievances"].is_object()
            || !crate::util::whole(&x["since_day"], -10000, day)
            || !crate::util::whole(&x["last_day"], -10000, day)
            || !crate::util::whole(&x["last_belief_day"], -10000, day)
        {
            return vec![format!("Invalid resident politics record {id}")];
        }
        for a in AXES {
            if let Some(v) = x["overrides"].get(a) {
                if !crate::util::whole(v, 0, 100) {
                    return vec![format!("Invalid political override {id}")];
                }
            }
            if let Some(v) = x["experience"].get(a) {
                if !crate::util::whole(v, -20, 20) {
                    return vec![format!("Invalid political experience {id}")];
                }
            }
        }
        if !x["satisfaction"].is_null() && !crate::util::whole(&x["satisfaction"], 0, 100) {
            return vec![format!("Invalid welfare score {id}")];
        }
    }
    vec![]
}
