//! Declared opening adult backgrounds; never a recurring cultural correction.
use super::{
    learned_values::{self as learned, Axis, Learned},
    politics, upbringing,
};
use crate::{
    util::{i, s},
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Distribution {
    center: i64,
    spread: i64,
    uniform_bps: i64,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    name: String,
    weight: i64,
    position: BTreeMap<String, i64>,
    importance: BTreeMap<String, i64>,
    conviction: BTreeMap<String, i64>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Definitions {
    version: i64,
    id: String,
    axes: Vec<String>,
    blend: BTreeMap<String, i64>,
    defaults: BTreeMap<String, Distribution>,
    profiles: BTreeMap<String, Profile>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    version: i64,
    declared_day: i64,
    definitions: Definitions,
    definitions_sha256: String,
    founders: Vec<String>,
    origin: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Background {
    version: i64,
    declared_day: i64,
    household_key: String,
    origin_key: String,
    household_profile: String,
    origin_profile: String,
    origin: String,
}
const FIELDS: [&str; 3] = ["position", "importance", "conviction"];
pub fn builtin() -> Value {
    serde_json::from_str(include_str!("../../data/cultures/frontier_v1.json"))
        .expect("checked embedded culture catalog")
}
pub fn enabled(state: &Value) -> bool {
    state["politics"].get("cultures").is_some()
}
fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
fn definitions(raw: &Value) -> Result<Definitions> {
    let d: Definitions = learned::decode(raw, "culture definitions")?;
    if d.version != 1
        || !identifier(&d.id)
        || d.axes != learned::AXES
        || d.blend.len() != 3
        || d.defaults.len() != 3
        || d.profiles.is_empty()
        || d.profiles.len() > 64
        || ["household", "origin", "individual"]
            .iter()
            .any(|k| !d.blend.contains_key(*k))
        || d.blend.values().any(|w| !(0..=10000).contains(w))
        || d.blend.values().sum::<i64>() != 10000
        || FIELDS.iter().any(|f| !d.defaults.contains_key(*f))
    {
        return Err("Invalid culture registry, axes or blend".into());
    }
    for p in d.defaults.values() {
        if !(0..=10000).contains(&p.center)
            || !(0..=10000).contains(&p.spread)
            || !(1..=10000).contains(&p.uniform_bps)
        {
            return Err("Invalid culture distribution".into());
        }
    }
    for (id, p) in &d.profiles {
        if !identifier(id)
            || p.name.is_empty()
            || p.name.len() > 128
            || !(0..=10000).contains(&p.weight)
        {
            return Err("Invalid culture profile identity or weight".into());
        }
        for values in [&p.position, &p.importance, &p.conviction] {
            if values
                .iter()
                .any(|(k, v)| !learned::AXES.contains(&k.as_str()) || !(0..=10000).contains(v))
            {
                return Err("Invalid culture axis center".into());
            }
        }
    }
    if d.profiles.values().map(|p| p.weight).sum::<i64>() == 0 {
        return Err("Culture profile weights cannot all be zero".into());
    }
    Ok(d)
}
pub fn definition_errors(raw: &Value) -> Vec<String> {
    definitions(raw).err().into_iter().collect()
}
fn hash(d: &Definitions) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(d).unwrap()))
}
fn pick(d: &Definitions, seed: i64, key: &str, layer: &str) -> String {
    let total = d.profiles.values().map(|p| p.weight as usize).sum();
    let mut draw = crate::geography::roll(
        seed,
        key,
        &format!("cultures/v1/{}/{layer}/profile", d.id),
        total,
    );
    for (id, p) in &d.profiles {
        if draw < p.weight as usize {
            return id.clone();
        }
        draw -= p.weight as usize;
    }
    unreachable!("validated positive culture weights")
}
fn draw(seed: i64, key: &str, salt: &str, p: &Distribution, center: i64) -> i64 {
    if crate::geography::roll(seed, key, &format!("{salt}/mixture"), 10000) < p.uniform_bps as usize
    {
        return crate::geography::roll(seed, key, &format!("{salt}/uniform"), 10001) as i64;
    }
    let a = crate::geography::roll(seed, key, &format!("{salt}/triangular-a"), 10001) as i64;
    let b = crate::geography::roll(seed, key, &format!("{salt}/triangular-b"), 10001) as i64;
    (center + (a + b - 10000) * p.spread / 10000).clamp(0, 10000)
}
fn centers<'a>(p: &'a Profile, field: &str) -> &'a BTreeMap<String, i64> {
    match field {
        "position" => &p.position,
        "importance" => &p.importance,
        _ => &p.conviction,
    }
}
fn values(d: &Definitions, seed: i64, id: &str, b: &Background) -> BTreeMap<String, Axis> {
    let mut result = BTreeMap::new();
    for axis in learned::AXES {
        let mut fields = BTreeMap::new();
        for field in FIELDS {
            let distribution = &d.defaults[field];
            let mut total = 0;
            for (layer, key, profile) in [
                (
                    "household",
                    b.household_key.as_str(),
                    Some(b.household_profile.as_str()),
                ),
                (
                    "origin",
                    b.origin_key.as_str(),
                    Some(b.origin_profile.as_str()),
                ),
                ("individual", id, None),
            ] {
                let center = profile
                    .and_then(|p| centers(&d.profiles[p], field).get(axis))
                    .copied()
                    .unwrap_or(distribution.center);
                let salt = format!("cultures/v1/{}/{layer}/{axis}/{field}", d.id);
                total += draw(seed, key, &salt, distribution, center) * d.blend[layer];
            }
            fields.insert(field, total / 10000);
        }
        result.insert(
            axis.into(),
            Axis {
                position: fields["position"],
                importance: fields["importance"],
                conviction: fields["conviction"],
                remainder: 0,
            },
        );
    }
    result
}
fn background(state: &Value, id: &str, d: &Definitions) -> Background {
    let p = &state["people"][id];
    let household = if s(&p["household_id"]).is_empty() {
        id
    } else {
        s(&p["household_id"])
    };
    let arrival = s(&state["frontier"]["parties"][household]["arrival_group"]);
    let origin = if !arrival.is_empty() {
        arrival
    } else if !s(&p["origin"]).is_empty() {
        s(&p["origin"])
    } else {
        id
    };
    Background {
        version: 1,
        declared_day: 0,
        household_key: household.into(),
        origin_key: origin.into(),
        household_profile: pick(d, i(&state["seed"]), household, "household"),
        origin_profile: pick(d, i(&state["seed"]), origin, "origin"),
        origin: "declared opening background; no earlier lessons inferred".into(),
    }
}

/// New-world declaration only; all data and records are prepared before mutation.
pub fn initialize(world: &mut Value, raw: &Value) -> Result<()> {
    let d = definitions(raw)?;
    if world["regional_graph"]["simulation_day"] != 0
        || world["regional_graph"].get("day_work").is_some()
        || i(&world["setting_history"]["sequence"]) != 0
    {
        return Err(
            "Declare cultures only in a new completed day-zero world without history".into(),
        );
    }
    if !learned::enabled(&world["society"]) || !upbringing::enabled(&world["society"]) {
        return Err("Opening cultures require learned values and upbringing".into());
    }
    let bad = politics::errors(&world["society"], 0);
    if !bad.is_empty() {
        return Err(bad.join("; "));
    }
    if enabled(&world["society"]) {
        if world["society"]["politics"]["cultures"]["definitions_sha256"] != hash(&d) {
            return Err("Existing culture definitions cannot be silently replaced".into());
        }
        return Ok(());
    }
    let mut prepared = Vec::new();
    for (id, p) in world["society"]["people"]
        .as_object()
        .ok_or("Missing residents")?
    {
        if 0_i64.saturating_sub(i(&p["born_day"])) < 16 * 365 {
            continue;
        }
        let mut record: Learned =
            learned::decode(&p["politics"]["learned"], "opening adult values")?;
        if record.since_day != 0 || record.latest_review.is_some() || upbringing::enrolled(p) {
            return Err("Culture declaration cannot overwrite earlier learning".into());
        }
        let b = background(&world["society"], id, &d);
        record.axes = values(&d, i(&world["society"]["seed"]), id, &b);
        prepared.push((
            id.clone(),
            serde_json::to_value(record).unwrap(),
            serde_json::to_value(b).unwrap(),
        ));
    }
    world["society"]["politics"]["cultures"] = serde_json::to_value(Policy {
        version: 1,
        declared_day: 0,
        definitions_sha256: hash(&d),
        definitions: d,
        founders: prepared.iter().map(|(id, _, _)| id.clone()).collect(),
        origin: "declared adult initial conditions; later culture follows actual encounters".into(),
    })
    .unwrap();
    for (id, record, background) in prepared {
        world["society"]["people"][&id]["politics"]["learned"] = record;
        world["society"]["people"][&id]["politics"]["cultural_background"] = background;
    }
    Ok(())
}
/// Historical declaration for inspection; it never writes today's beliefs.
pub fn declared_values(state: &Value, id: &str) -> Result<Value> {
    let d = definitions(&state["politics"]["cultures"]["definitions"])?;
    if state["politics"]["cultures"]["definitions_sha256"] != hash(&d) {
        return Err("Declared culture definitions do not match their hash".into());
    }
    let b: Background = learned::decode(
        &state["people"][id]["politics"]["cultural_background"],
        "cultural background",
    )?;
    if !d.profiles.contains_key(&b.household_profile) || !d.profiles.contains_key(&b.origin_profile)
    {
        return Err("Unknown declared culture profile".into());
    }
    Ok(serde_json::to_value(values(&d, i(&state["seed"]), id, &b)).unwrap())
}
pub fn errors(state: &Value, day: i64) -> Vec<String> {
    let result = (|| -> Result<()> {
        let people = state["people"].as_object().ok_or("Missing residents")?;
        if !enabled(state) {
            if people
                .values()
                .any(|p| p["politics"].get("cultural_background").is_some())
            {
                return Err("Cultural backgrounds have no definitions".into());
            }
            return Ok(());
        }
        let p: Policy = learned::decode(&state["politics"]["cultures"], "culture policy")?;
        let d = definitions(&state["politics"]["cultures"]["definitions"])?;
        let founders: BTreeSet<_> = p.founders.iter().cloned().collect();
        if p.version != 1
            || p.declared_day != 0
            || day < 0
            || p.definitions_sha256 != hash(&d)
            || p.origin.is_empty()
            || p.origin.len() > 256
            || !learned::enabled(state)
            || !upbringing::enabled(state)
            || founders.len() != p.founders.len()
            || founders.len() > 100000
            || founders
                .iter()
                .any(|id| id.is_empty() || id.len() > 256 || !people.contains_key(id))
        {
            return Err("Invalid culture policy or provenance".into());
        }
        for (id, person) in people {
            let raw = &person["politics"]["cultural_background"];
            if !founders.contains(id) {
                if !raw.is_null() {
                    return Err("Undeclared cultural background".into());
                }
                continue;
            }
            let b: Background = learned::decode(raw, "declared cultural background")?;
            if b.version != 1
                || b.declared_day != 0
                || 0_i64.saturating_sub(i(&person["born_day"])) < 16 * 365
                || upbringing::enrolled(person)
                || b.household_key.is_empty()
                || b.household_key.len() > 256
                || b.origin_key.is_empty()
                || b.origin_key.len() > 256
                || b.origin.is_empty()
                || b.origin.len() > 256
                || b.household_profile != pick(&d, i(&state["seed"]), &b.household_key, "household")
                || b.origin_profile != pick(&d, i(&state["seed"]), &b.origin_key, "origin")
                || learned::AXES
                    .iter()
                    .any(|a| person["politics"]["learned"]["axes"].get(*a).is_none())
            {
                return Err(format!("Invalid opening culture background for {id}"));
            }
        }
        Ok(())
    })();
    result.err().into_iter().collect()
}
