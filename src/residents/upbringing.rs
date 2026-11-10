//! Explicit childhood unknowns and durable first exposure, independent of genes.
use super::{
    learned_values::{self as learned, Learned, Review},
    politics, social_learning, value_salience,
};
use crate::{
    util::{array, i, whole},
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    version: i64,
    enabled_day: i64,
    origin: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Introduction {
    day: i64,
    receipt: i64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    version: i64,
    enrolled_day: i64,
    born_day: i64,
    origin: String,
    introductions: BTreeMap<String, Introduction>,
}

pub fn enabled(state: &Value) -> bool {
    state["politics"].get("upbringing").is_some()
}
pub fn enrolled(person: &Value) -> bool {
    person["politics"].get("upbringing").is_some()
}

/// Existing beliefs are never reset by an imported-world upgrade.
pub fn enable(world: &mut Value) -> Result<()> {
    if world["regional_graph"].get("day_work").is_some() {
        return Err("Enable upbringing only at a completed-day boundary".into());
    }
    if !learned::enabled(&world["society"]) {
        return Err("Enable learned values before enabling upbringing".into());
    }
    let day = i(&world["regional_graph"]["simulation_day"]);
    let bad = politics::errors(&world["society"], day);
    if !bad.is_empty() {
        return Err(bad.join("; "));
    }
    if enabled(&world["society"]) {
        return Ok(());
    }
    // Prevalidated dependencies share the same completed-day boundary.
    social_learning::enable(world)?;
    value_salience::enable(world)?;
    world["society"]["politics"]["upbringing"] = serde_json::to_value(Policy {
        version: 1,
        enabled_day: day,
        origin: "explicit unknown-at-birth learning; prior resident beliefs retained".into(),
    })
    .unwrap();
    Ok(())
}
fn entry(person: &mut Value, day: i64, origin: &str) {
    person["politics"]["upbringing"] = serde_json::to_value(Entry {
        version: 1,
        enrolled_day: day,
        born_day: i(&person["born_day"]),
        origin: origin.into(),
        introductions: BTreeMap::new(),
    })
    .unwrap();
}
/// Called only while initializing a new person's learned record.
pub(crate) fn newborn(state: &mut Value, id: &str, day: i64) -> bool {
    if enabled(state) && state["people"][id]["born_day"] == day {
        entry(&mut state["people"][id], day, "birth");
        true
    } else {
        false
    }
}
/// New-world initial conditions, not an imported child's invented history.
pub fn initialize_opening_children(world: &mut Value) -> Result<()> {
    if !enabled(&world["society"])
        || world["regional_graph"]["simulation_day"] != 0
        || world["society"]["politics"]["upbringing"]["enabled_day"] != 0
        || i(&world["setting_history"]["sequence"]) != 0
    {
        return Err(
            "Declare opening childhood only in a new day-zero world without history".into(),
        );
    }
    let people = world["society"]["people"]
        .as_object()
        .ok_or("Missing residents")?;
    let ids: Vec<_> = people
        .iter()
        .filter(|(_, p)| {
            !enrolled(p) && (0..16 * 365).contains(&0_i64.saturating_sub(i(&p["born_day"])))
        })
        .map(|(id, _)| id.clone())
        .collect();
    for id in &ids {
        let p = &people[id];
        if !p["politics"]["learned"]["latest_review"].is_null()
            || p["politics"]["learned"]["since_day"] != 0
        {
            return Err("Opening childhood cannot erase previous learning".into());
        }
    }
    for id in ids {
        let p = &mut world["society"]["people"][&id];
        p["politics"]["learned"]["axes"] = json!({});
        entry(p, 0, "declared_opening_child");
    }
    Ok(())
}

/// Only real unknown-to-known conversations call this after obtaining a receipt.
pub(crate) fn introduced(world: &mut Value, id: &str, axis: &str, day: i64, receipt: i64) {
    if enrolled(&world["society"]["people"][id]) {
        world["society"]["people"][id]["politics"]["upbringing"]["introductions"][axis] =
            json!({"day":day,"receipt":receipt});
    }
}

pub fn errors(state: &Value, day: i64) -> Vec<String> {
    let result = (|| -> Result<()> {
        let people = state["people"].as_object().ok_or("Missing residents")?;
        if !enabled(state) {
            if people.values().any(enrolled) {
                return Err("Childhood records have no upbringing policy".into());
            }
            return Ok(());
        }
        let policy: Policy =
            learned::decode(&state["politics"]["upbringing"], "upbringing policy")?;
        if policy.version != 1
            || !whole(&json!(policy.enabled_day), 0, day)
            || policy.origin.is_empty()
            || policy.origin.len() > 256
            || !learned::enabled(state)
            || !social_learning::enabled(state)
            || !value_salience::enabled(state)
            || ["learning", "social_learning", "value_salience"]
                .iter()
                .any(|p| i(&state["politics"][*p]["enabled_day"]) > policy.enabled_day)
        {
            return Err("Invalid upbringing policy or dependencies".into());
        }
        for (id, p) in people {
            if !enrolled(p) {
                if i(&p["born_day"]) > policy.enabled_day {
                    return Err(format!(
                        "Resident born after upbringing activation has no childhood record: {id}"
                    ));
                }
                continue;
            }
            let e: Entry = learned::decode(&p["politics"]["upbringing"], "childhood entry")?;
            let record: Learned = learned::decode(&p["politics"]["learned"], "childhood values")?;
            if e.version != 1
                || e.born_day != i(&p["born_day"])
                || e.enrolled_day < policy.enabled_day
                || e.enrolled_day > day
                || e.enrolled_day != record.since_day
                || e.enrolled_day < e.born_day
                || match e.origin.as_str() {
                    "birth" => e.enrolled_day != e.born_day,
                    "declared_opening_child" => {
                        e.enrolled_day != 0
                            || !(0..16 * 365).contains(&0_i64.saturating_sub(e.born_day))
                    }
                    _ => true,
                }
                || e.introductions.len() != record.axes.len()
                || e.introductions.iter().any(|(axis, proof)| {
                    !record.axes.contains_key(axis)
                        || !learned::AXES.contains(&axis.as_str())
                        || proof.receipt <= 0
                        || proof.day < e.enrolled_day
                        || proof.day > record.last_review_day
                        || proof.day.saturating_sub(e.born_day) < 5 * 365
                })
            {
                return Err(format!(
                    "Invalid childhood or first-exposure record for {id}"
                ));
            }
        }
        Ok(())
    })();
    result.err().into_iter().collect()
}

/// Bind permanent first encounters to the durable archive even after the latest
/// review changes. Each needed block is decoded once across all enrolled people.
pub fn world_errors(world: &Value) -> Vec<String> {
    if !enabled(&world["society"]) {
        return vec![];
    }
    let result = (|| -> Result<()> {
        let history = &world["setting_history"];
        let blocks = array(&history["chronicle"]["blocks"]);
        let mut requests = BTreeMap::<usize, Vec<(&str, String, i64, i64)>>::new();
        for (id, p) in world["society"]["people"]
            .as_object()
            .ok_or("Missing residents")?
        {
            if !enrolled(p) {
                continue;
            }
            let e: Entry = learned::decode(&p["politics"]["upbringing"], "childhood entry")?;
            for (axis, proof) in &e.introductions {
                let block = history["chronicle"]["index"][proof.receipt.to_string()]
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or("First exposure has no durable receipt")?;
                if block > blocks.len()
                    || proof.receipt <= 0
                    || proof.receipt > i(&history["sequence"])
                {
                    return Err("Invalid first-exposure history index".into());
                }
                requests.entry(block).or_default().push((
                    id,
                    axis.clone(),
                    proof.day,
                    proof.receipt,
                ));
            }
        }
        for (block, requests) in requests {
            let decoded;
            let rows = if block < blocks.len() {
                decoded = crate::codec::decode(&blocks[block], 64)?;
                decoded.as_slice()
            } else {
                array(&history["chronicle"]["tail"])
            };
            for (id, axis, day, receipt) in requests {
                if !whole(&json!(day), 0, 1_000_000) {
                    return Err("Invalid first-exposure day".into());
                }
                let axis = axis.as_str();
                let row = rows
                    .iter()
                    .find(|r| r["id"] == receipt)
                    .ok_or("Missing first-exposure event")?;
                let data = &row["data"];
                if row["domain"] != "welfare"
                    || row["kind"] != "political_conversation"
                    || row["subject"] != id
                    || row["at"] != day * crate::DAY
                    || data["source"]["proposal"]["topic"] != axis
                    || !data["source"]["proposal"]["learner_axis"].is_null()
                    || data["changes"][axis]["introduced"] != true
                    || data["decision"]["accepted"] != true
                    || data["source"]["teacher_decision"]["accepted"] != true
                {
                    return Err(format!(
                        "Childhood axis {axis} has no matching first exposure for {id}"
                    ));
                }
                let review: Review = learned::decode(
                    &json!({"decision":data["decision"],"observation":data["experience"],"changes":data["changes"],"max_change_bps":data["review_policy"]["max_change_bps"],"review_interval_days":data["review_policy"]["review_interval_days"],"previous_review_day":data["review_policy"]["previous_review_day"],"receipt":receipt,"source":data["source"]}),
                    "first-exposure review",
                )?;
                let change = review
                    .changes
                    .get(axis)
                    .ok_or("Missing first-exposure transition")?;
                let record = Learned {
                    version: 2,
                    since_day: i(
                        &world["society"]["people"][id]["politics"]["learned"]["since_day"]
                    ),
                    last_review_day: day,
                    axes: review
                        .changes
                        .iter()
                        .map(|(axis, c)| (axis.clone(), c.after.clone()))
                        .collect(),
                    latest_review: None,
                };
                social_learning::review_errors(&world["society"], id, &record, &review)?;
                if social_learning::expected_axis(
                    &review,
                    &change.before,
                    change.response,
                    change.introduced,
                )? != change.after
                {
                    return Err("Invalid first-exposure transition".into());
                }
            }
        }
        Ok(())
    })();
    result.err().into_iter().collect()
}
