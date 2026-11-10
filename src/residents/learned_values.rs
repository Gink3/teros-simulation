//! Optional, actor-led political learning. Legacy profiles remain migration input,
//! never a permanent tether on learned positions. Unknown axes are not inferred.
use crate::{
    actions, history,
    util::{i, s, whole},
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const AXES: [&str; 19] = [
    "authority",
    "participation",
    "heredity",
    "redistribution",
    "communal_ownership",
    "local_autonomy",
    "knowledge",
    "wealth",
    "force",
    "peace",
    "kinship",
    "tradition",
    "craftsmanship",
    "stewardship",
    "solidarity",
    "personal_liberty",
    "outsider_openness",
    "ancestry_equal_rights",
    "arcane_openness",
];
const DENOMINATOR: i64 = 100_000_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Policy {
    pub(crate) version: i64,
    pub(crate) enabled_day: i64,
    pub(crate) review_interval_days: i64,
    pub(crate) max_change_bps: i64,
    pub(crate) axes: Vec<String>,
    pub(crate) origin: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Axis {
    pub(crate) position: i64,
    pub(crate) importance: i64,
    pub(crate) conviction: i64,
    pub(crate) remainder: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Change {
    pub(crate) before: Axis,
    pub(crate) after: Axis,
    pub(crate) response: i64,
    #[serde(default, skip_serializing_if = "not_introduced")]
    pub(crate) introduced: bool,
}
fn not_introduced(value: &bool) -> bool {
    !*value
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Review {
    pub(crate) decision: Value,
    pub(crate) observation: Value,
    pub(crate) changes: BTreeMap<String, Change>,
    pub(crate) max_change_bps: i64,
    pub(crate) review_interval_days: i64,
    pub(crate) previous_review_day: i64,
    pub(crate) receipt: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) source: Option<Value>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Learned {
    pub(crate) version: i64,
    pub(crate) since_day: i64,
    pub(crate) last_review_day: i64,
    pub(crate) axes: BTreeMap<String, Axis>,
    pub(crate) latest_review: Option<Review>,
}
pub(crate) fn decode<T: serde::de::DeserializeOwned>(value: &Value, what: &str) -> Result<T> {
    serde_json::from_value(value.clone()).map_err(|e| format!("Invalid {what}: {e}"))
}
pub fn enabled(state: &Value) -> bool {
    state["politics"].get("learning").is_some()
}

/// Explicit conversion at the current completed day, without inventing new beliefs
/// or previous teaching. Existing effective six-axis preferences are preserved.
pub fn enable(world: &mut Value) -> Result<()> {
    if world["regional_graph"].get("day_work").is_some() {
        return Err("Enable learned values only at a completed-day boundary".into());
    }
    let day = i(&world["regional_graph"]["simulation_day"]);
    let state = &world["society"];
    if !state["politics"].is_object() || !state["people"].is_object() {
        return Err("Initialize resident politics before enabling learned values".into());
    }
    let errors = super::politics::errors(state, day);
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    if enabled(state) {
        return Ok(());
    }
    let policy = Policy {
        version: 2,
        enabled_day: day,
        review_interval_days: 7,
        max_change_bps: 200,
        axes: AXES.iter().map(|a| a.to_string()).collect(),
        origin:
            "explicit current-day conversion; unknown values and past learning are not inferred"
                .into(),
    };
    let ids: Vec<_> = state["people"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    // Prepare before mutating: malformed legacy records cannot half-upgrade a world.
    let mut records = Vec::with_capacity(ids.len());
    for id in ids {
        records.push((id.clone(), initial(state, &id, day)?));
    }
    world["society"]["politics"]["learning"] = serde_json::to_value(policy).unwrap();
    for (id, record) in records {
        world["society"]["people"][&id]["politics"]["learned"] =
            serde_json::to_value(record).unwrap();
    }
    Ok(())
}
fn initial(state: &Value, id: &str, day: i64) -> Result<Learned> {
    let prefs = super::politics::legacy_preferences(state, id);
    let mut axes = BTreeMap::new();
    for (key, value) in prefs
        .as_object()
        .ok_or("Invalid initial preference vector")?
    {
        if !whole(value, 0, 100) {
            return Err("Invalid initial preference value".into());
        }
        axes.insert(
            key.clone(),
            Axis {
                position: i(value) * 100,
                importance: 5000,
                conviction: 5000,
                remainder: 0,
            },
        );
    }
    Ok(Learned {
        version: 2,
        since_day: day,
        last_review_day: day,
        axes,
        latest_review: None,
    })
}
/// Legacy births retain declared profiles. Opted-in upbringing starts a newborn
/// with unknown values; actual exposure supplies its later known axes.
pub fn new_person(state: &mut Value, id: &str, day: i64) {
    if enabled(state) && state["people"][id]["politics"].get("learned").is_none() {
        if let Ok(mut record) = initial(state, id, day) {
            if super::upbringing::newborn(state, id, day) {
                record.axes.clear();
            }
            state["people"][id]["politics"]["learned"] = serde_json::to_value(record).unwrap();
        }
    }
}
pub fn position(state: &Value, id: &str, axis: &str) -> Option<i64> {
    state["people"][id]["politics"]["learned"]["axes"][axis]["position"].as_i64()
}
/// Display/API values in hundredths of a point, with nulls for unobserved axes.
pub fn values(state: &Value, id: &str) -> Value {
    let mut out = json!({});
    for axis in AXES {
        out[axis] = position(state, id, axis).map_or(Value::Null, |v| json!(v));
    }
    out
}
pub(crate) fn axis_valid(axis: &Axis) -> bool {
    (0..=10_000).contains(&axis.position)
        && (0..=10_000).contains(&axis.importance)
        && (0..=10_000).contains(&axis.conviction)
        && (-DENOMINATOR + 1..DENOMINATOR).contains(&axis.remainder)
}
pub(crate) fn evolve(before: &Axis, response: i64, cap: i64) -> Axis {
    // Even maximum conviction leaves 5% receptivity. Importance zero is genuine
    // indifference; this policy does not secretly teach someone to care.
    let receptivity = 10_000 - before.conviction * 95 / 100;
    let numerator = response * before.importance * receptivity + before.remainder;
    let delta = (numerator / DENOMINATOR).clamp(-cap, cap);
    let mut result = before.clone();
    result.position = (before.position + delta).clamp(0, 10_000);
    result.remainder = if result.position == 0 || result.position == 10_000 {
        0
    } else {
        numerator % DENOMINATOR
    };
    result
}
fn identity(world: &str, person: &str, day: i64) -> String {
    format!("{world}/reconsider/{person}/{day}")
}
fn choose(seed: i64, id: &str, weight: i64, wait: i64) -> bool {
    weight > 0
        && crate::geography::roll(
            seed,
            id,
            "political_reconsideration",
            (weight + wait).max(1) as usize,
        ) < weight as usize
}
/// A brief personal review is not an extra economic workday. It spends an action
/// lease and its own stable random draw, not someone else's work/migration choice.
pub fn review(world: &mut Value, person_id: &str, day: i64) -> Result<()> {
    if !enabled(&world["society"]) {
        return Ok(());
    }
    if !whole(&json!(day), 1, 1_000_000) || i(&world["regional_graph"]["simulation_day"]) != day - 1
    {
        return Err("Reconsideration requires the active next day".into());
    }
    let person = &world["society"]["people"][person_id];
    let interval = world["society"]["politics"]["learning"]["review_interval_days"]
        .as_i64()
        .ok_or("Invalid learning review interval")?;
    let last_review = person["politics"]["learned"]["last_review_day"]
        .as_i64()
        .ok_or("Missing learned review date")?;
    if !(1..=365).contains(&interval) || !(0..=day).contains(&last_review) {
        return Err("Invalid active political review dates".into());
    }
    if person["alive"] != true
        || day - i(&person["born_day"]) < 16 * 365
        || day - last_review < interval
    {
        return Ok(());
    }
    let observation = person["politics"]["observations"]["food"].clone();
    if i(&observation["day"]) != day
        || !whole(&observation["score"], 0, 49)
        || s(&observation["cause"]).is_empty()
    {
        return Ok(());
    }
    let policy: Policy = decode(&world["society"]["politics"]["learning"], "learning policy")?;
    let mut learned: Learned = decode(&person["politics"]["learned"], "learned values")?;
    if policy.version != 2
        || !(1..=365).contains(&policy.review_interval_days)
        || !(1..=200).contains(&policy.max_change_bps)
        || learned.last_review_day < 0
        || learned.last_review_day > day
        || learned.axes.values().any(|a| !axis_valid(a))
    {
        return Err("Invalid active political learning state".into());
    }
    let response = world["society"]["politics"]["profiles"][s(&person["politics"]["profile"])]
        ["food_response"]
        .clone();
    if response.as_object().map_or(true, |m| m.is_empty()) {
        return Ok(());
    }
    if response
        .as_object()
        .unwrap()
        .iter()
        .any(|(a, v)| !AXES.contains(&a.as_str()) || !whole(v, -2, 2))
    {
        return Err("Invalid authored reconsideration response".into());
    }
    if !response
        .as_object()
        .unwrap()
        .keys()
        .any(|axis| learned.axes.contains_key(axis))
    {
        return Ok(());
    }
    let weight = person["weights"]
        .get("reconsider")
        .unwrap_or(&json!(100))
        .as_i64()
        .ok_or("Invalid reconsideration weight")?;
    let wait = person["weights"]
        .get("wait")
        .map_or(Some(0), Value::as_i64)
        .ok_or("Invalid reconsideration wait weight")?;
    if !(0..=1_000_000).contains(&weight) || !(0..=1_000_000).contains(&wait) {
        return Err("Invalid reconsideration weights".into());
    }
    let action_id = identity(s(&world["regional_graph"]["world"]), person_id, day);
    if action_id.len() > 256 {
        return Err("Reconsideration action identity exceeds 256 bytes".into());
    }
    let accepted = choose(i(&world["society"]["seed"]), &action_id, weight, wait);
    let decision = json!({"id":action_id,"day":day,"action":"political_reconsideration","accepted":accepted,
        "actor_id":person_id,"actor_name":person["name"],"group_id":person["location"],"group_name":super::entity_name(&world["society"],s(&person["location"])),
        "member_ids":[person_id],"options":{"reconsider":weight,"wait":wait},"chosen":if accepted{"political_reconsideration"}else{"wait"},
        "reason":"weighted personal reconsideration of observed underfeeding","seed":world["society"]["seed"]});
    match actions::claim_action(&mut world["regional_graph"], &action_id, day) {
        Ok(()) => (),
        Err(e) if actions::is_refusal(&e) => return Ok(()),
        Err(e) => return Err(e),
    }
    let mut changes = BTreeMap::new();
    if accepted {
        for (axis, response) in response.as_object().unwrap() {
            if let Some(before) = learned.axes.get(axis) {
                let before = before.clone();
                let response = i(response) * 100;
                let after = evolve(&before, response, policy.max_change_bps);
                changes.insert(
                    axis.clone(),
                    Change {
                        before,
                        after: after.clone(),
                        response,
                        introduced: false,
                    },
                );
                learned.axes.insert(axis.clone(), after);
            }
        }
    }
    let previous_review_day = learned.last_review_day;
    learned.last_review_day = day;
    let mut proof = Review {
        decision: decision.clone(),
        observation: observation.clone(),
        changes,
        max_change_bps: policy.max_change_bps,
        review_interval_days: policy.review_interval_days,
        previous_review_day,
        receipt: 0,
        source: None,
    };
    let limit = actions::receipt_limit(&world["regional_graph"]);
    super::remember_decision_with_limit(&mut world["society"], &decision, limit);
    let receipt = history::record(
        world,
        "welfare",
        "political_reconsideration",
        person_id,
        json!({"action_id":action_id,"decision":decision,"experience":observation,"changes":proof.changes,
            "review_policy":{"max_change_bps":proof.max_change_bps,"review_interval_days":proof.review_interval_days,"previous_review_day":proof.previous_review_day},
            "process":"chosen bounded-rate learning without a lifetime profile tether"}),
        day,
        s(&observation["cause"]),
        json!([]),
    );
    if receipt <= 0 {
        return Err("Could not persist reconsideration history".into());
    }
    proof.receipt = receipt;
    learned.latest_review = Some(proof);
    world["society"]["people"][person_id]["politics"]["learned"] =
        serde_json::to_value(learned).unwrap();
    actions::complete_action(&mut world["regional_graph"], &action_id, receipt);
    Ok(())
}

pub fn errors(state: &Value, day: i64) -> Vec<String> {
    if !enabled(state) {
        let mut errors = if state["people"]
            .as_object()
            .into_iter()
            .flat_map(|p| p.values())
            .any(|p| p["politics"].get("learned").is_some())
        {
            vec!["Learned values have no shared learning policy".into()]
        } else {
            vec![]
        };
        errors.extend(super::social_learning::errors(state, day));
        errors.extend(super::value_salience::errors(state, day));
        errors.extend(super::upbringing::errors(state, day));
        errors.extend(super::cultures::errors(state, day));
        return errors;
    }
    let result = (|| -> Result<()> {
        let policy: Policy = decode(&state["politics"]["learning"], "learning policy")?;
        if policy.version != 2
            || policy.enabled_day < 0
            || policy.enabled_day > day
            || !(1..=365).contains(&policy.review_interval_days)
            || !(1..=200).contains(&policy.max_change_bps)
            || policy.axes != AXES
            || policy.origin.is_empty()
            || policy.origin.len() > 256
        {
            return Err("Invalid political learning policy".into());
        }
        for (id, person) in state["people"].as_object().ok_or("Missing residents")? {
            let record: Learned = decode(
                &person["politics"]["learned"],
                &format!("learned values for {id}"),
            )?;
            if record.version != 2
                || record.since_day < policy.enabled_day.max(i(&person["born_day"]))
                || record.since_day > day
                || record.last_review_day < record.since_day
                || record.last_review_day > day
                || (!super::upbringing::enrolled(person)
                    && !super::politics::AXES
                        .iter()
                        .all(|a| record.axes.contains_key(*a)))
                || record
                    .axes
                    .iter()
                    .any(|(a, v)| !AXES.contains(&a.as_str()) || !axis_valid(v))
            {
                return Err(format!("Invalid learned ideological axes for {id}"));
            }
            for key in ["reconsider", "wait"] {
                if person["weights"]
                    .get(key)
                    .is_some_and(|v| !whole(v, 0, 1_000_000))
                {
                    return Err(format!("Invalid political choice weight for {id}"));
                }
            }
            if let Some(ref review) = record.latest_review {
                let d = &review.decision;
                let expected_id = identity(s(&state["world"]), id, record.last_review_day);
                let observed = &review.observation;
                if review.source.is_some() {
                    super::social_learning::review_errors(state, id, &record, &review)?;
                } else {
                    if review.receipt <= 0
                        || review.previous_review_day < record.since_day
                        || !(1..=365).contains(&review.review_interval_days)
                        || record.last_review_day - review.previous_review_day
                            < review.review_interval_days
                        || !(1..=200).contains(&review.max_change_bps)
                        || d["id"] != expected_id
                        || d["actor_id"] != *id
                        || d["actor_name"] != person["name"]
                        || d["day"] != record.last_review_day
                        || d["action"] != "political_reconsideration"
                        || !d["accepted"].is_boolean()
                        || d["seed"] != state["seed"]
                        || record
                            .last_review_day
                            .saturating_sub(i(&person["born_day"]))
                            < 16 * 365
                        || s(&d["group_name"]).is_empty()
                        || s(&d["reason"]).is_empty()
                        || !whole(&d["options"]["reconsider"], 0, 1_000_000)
                        || !whole(&d["options"]["wait"], 0, 1_000_000)
                        || d["accepted"]
                            != choose(
                                i(&state["seed"]),
                                &expected_id,
                                i(&d["options"]["reconsider"]),
                                i(&d["options"]["wait"]),
                            )
                        || d["chosen"]
                            != if d["accepted"] == true {
                                "political_reconsideration"
                            } else {
                                "wait"
                            }
                        || d["member_ids"] != json!([id])
                        || s(&d["group_id"]).is_empty()
                        || s(&observed["location"]).is_empty()
                        || !whole(
                            &observed["day"],
                            record.last_review_day,
                            record.last_review_day,
                        )
                        || !whole(&observed["score"], 0, 49)
                        || s(&observed["cause"]).is_empty()
                        || observed["allocation"] != "equal shared meal"
                        || !observed["received"]
                            .as_f64()
                            .is_some_and(|v| v.is_finite() && (0.0..0.5).contains(&v))
                        || i(&observed["score"])
                            != (observed["received"].as_f64().unwrap_or(-1.0) * 100.0).round()
                                as i64
                    {
                        return Err(format!(
                            "Invalid retained political reconsideration for {id}"
                        ));
                    }
                }
                if d["accepted"] != true && !review.changes.is_empty() {
                    return Err(format!("Refused reconsideration changed values for {id}"));
                }
                for (axis, change) in &review.changes {
                    let current = record
                        .axes
                        .get(axis)
                        .ok_or("Review refers to an unknown value")?;
                    if !axis_valid(&change.before)
                        || !axis_valid(&change.after)
                        || !(-200..=200).contains(&change.response)
                        || if review.source.is_some() {
                            super::social_learning::expected_axis(
                                review,
                                &change.before,
                                change.response,
                                change.introduced,
                            )? != change.after
                        } else {
                            change.introduced
                                || evolve(&change.before, change.response, review.max_change_bps)
                                    != change.after
                        }
                        || current.position != change.after.position
                        || current.remainder != change.after.remainder
                    {
                        return Err(format!(
                            "Political learning does not match its evidence for {id}"
                        ));
                    }
                }
            } else if record.last_review_day != record.since_day {
                return Err(format!("Political review date has no decision for {id}"));
            }
        }
        Ok(())
    })();
    let mut errors: Vec<_> = result.err().into_iter().collect();
    errors.extend(super::social_learning::errors(state, day));
    errors.extend(super::value_salience::errors(state, day));
    errors.extend(super::upbringing::errors(state, day));
    errors.extend(super::cultures::errors(state, day));
    errors
}

/// Bind retained choices to durable history, decoding each needed 64-event block
/// only once. The rolling diagnostic ring is not proof of lifetime history.
pub fn world_errors(world: &Value) -> Vec<String> {
    let state = &world["society"];
    if !enabled(state) {
        return vec![];
    }
    let result = (|| -> Result<()> {
        let history = &world["setting_history"];
        let mut requests = BTreeMap::<usize, Vec<(&str, &Value)>>::new();
        let blocks = crate::util::array(&history["chronicle"]["blocks"]);
        for (id, person) in state["people"].as_object().ok_or("Missing residents")? {
            let proof = &person["politics"]["learned"]["latest_review"];
            if proof.is_null() {
                continue;
            }
            let receipt = proof["receipt"].as_i64().ok_or("Invalid review receipt")?;
            let raw_block = history["chronicle"]["index"][receipt.to_string()]
                .as_u64()
                .ok_or("Political review has no durable history receipt")?;
            let block = usize::try_from(raw_block)
                .map_err(|_| "Political review history index exceeds platform bounds")?;
            if block > blocks.len() || receipt <= 0 || receipt > i(&history["sequence"]) {
                return Err("Invalid political review history binding".into());
            }
            requests.entry(block).or_default().push((id, proof));
        }
        for (index, requests) in requests {
            let decoded;
            let rows = if index < blocks.len() {
                decoded = crate::codec::decode(&blocks[index], 64)?;
                decoded.as_slice()
            } else {
                crate::util::array(&history["chronicle"]["tail"])
            };
            for (id, proof) in requests {
                let row = rows
                    .iter()
                    .find(|r| r["id"] == proof["receipt"])
                    .ok_or("Missing political review receipt")?;
                if row["subject"] != id
                    || row["domain"] != "welfare"
                    || row["kind"]
                        != if proof["source"].is_null() {
                            "political_reconsideration"
                        } else {
                            "political_conversation"
                        }
                    || row["at"] != i(&proof["decision"]["day"]) * crate::DAY
                    || !crate::util::same(&row["data"]["decision"], &proof["decision"])
                    || !crate::util::same(&row["data"]["changes"], &proof["changes"])
                    || !crate::util::same(&row["data"]["experience"], &proof["observation"])
                    || !crate::util::same(&row["data"]["source"], &proof["source"])
                    || row["data"]["review_policy"]["max_change_bps"] != proof["max_change_bps"]
                    || row["data"]["review_policy"]["review_interval_days"]
                        != proof["review_interval_days"]
                    || row["data"]["review_policy"]["previous_review_day"]
                        != proof["previous_review_day"]
                {
                    return Err(format!(
                        "Political review differs from durable receipt for {id}"
                    ));
                }
                if world["regional_graph"]["action_day"] == proof["decision"]["day"]
                    && world["regional_graph"]["committed_actions"][s(&proof["decision"]["id"])]
                        != proof["receipt"]
                {
                    return Err(format!(
                        "Political action lease differs from receipt for {id}"
                    ));
                }
            }
        }
        Ok(())
    })();
    result.err().into_iter().collect()
}
