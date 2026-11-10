//! Voluntary, local transmission of ideological values. Conversations are brief
//! social activity, not a second economic/research workday or remote mind-reading.
use super::learned_values::{self as learned, Axis, Change, Learned, Policy, Review};
use crate::{
    actions, history,
    util::{array, i, s, whole},
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Participation {
    action_id: String,
    partner: String,
    role: String,
    receipt: i64,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    version: i64,
    enabled_day: i64,
    last_day: i64,
    activity_day: i64,
    participants: BTreeMap<String, Participation>,
    origin: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Person {
    id: String,
    name: String,
    born_day: i64,
    address: String,
    weight: i64,
    wait: i64,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Relationship {
    kind: String,
    evidence: Value,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Venue {
    kind: String,
    address: String,
    place: String,
    reference: Value,
    site: Option<Value>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    kind: String,
    action_id: String,
    world: String,
    seed: i64,
    day: i64,
    enabled_day: i64,
    place: String,
    relationship: Relationship,
    teacher_venue: Venue,
    learner_venue: Venue,
    teacher: Person,
    learner: Person,
    topic: String,
    topic_weights: BTreeMap<String, i64>,
    teacher_axis: Axis,
    learner_axis: Option<Axis>,
    previous_review_day: i64,
    max_change_bps: i64,
    review_interval_days: i64,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    proposal: Proposal,
    teacher_decision: Value,
}

pub fn enabled(state: &Value) -> bool {
    state["politics"].get("social_learning").is_some()
}
pub fn enable(world: &mut Value) -> Result<()> {
    if world["regional_graph"].get("day_work").is_some() {
        return Err("Enable social learning only at a completed-day boundary".into());
    }
    if !learned::enabled(&world["society"]) {
        return Err("Enable learned values before enabling social learning".into());
    }
    let day = i(&world["regional_graph"]["simulation_day"]);
    let bad = super::politics::errors(&world["society"], day);
    if !bad.is_empty() {
        return Err(bad.join("; "));
    }
    if enabled(&world["society"]) {
        return Ok(());
    }
    world["society"]["politics"]["social_learning"] = serde_json::to_value(State {
        version: 1,
        enabled_day: day,
        last_day: day,
        activity_day: day,
        participants: BTreeMap::new(),
        origin: "explicit local conversations; no earlier teaching or cultural beliefs inferred"
            .into(),
    })
    .unwrap();
    Ok(())
}
fn policy(state: &Value, day: i64) -> Result<()> {
    let row = &state["politics"]["social_learning"];
    if !enabled(state)
        || row["version"] != 1
        || !whole(&row["enabled_day"], 0, day)
        || !whole(&row["last_day"], i(&row["enabled_day"]), day)
        || !whole(&row["activity_day"], i(&row["last_day"]), day)
        || !row["participants"].is_object()
        || !learned::enabled(state)
    {
        return Err("Invalid active social-learning policy".into());
    }
    Ok(())
}
fn used(state: &Value, id: &str, day: i64) -> bool {
    let row = &state["politics"]["social_learning"];
    row["activity_day"] == day && row["participants"].get(id).is_some()
}
type Places = BTreeMap<String, Option<Venue>>;
fn places(graph: &Value) -> Places {
    let sites: BTreeMap<_, _> = array(&graph["sites"])
        .iter()
        .filter_map(|r| {
            r["id"]
                .as_str()
                .map(|id| (id, json!({"id":id,"kind":r["kind"]})))
        })
        .collect();
    let mut rows: Places = sites
        .iter()
        .map(|(id, site)| {
            (
                id.to_string(),
                Some(Venue {
                    kind: "site".into(),
                    address: id.to_string(),
                    place: id.to_string(),
                    reference: site.clone(),
                    site: None,
                }),
            )
        })
        .collect();
    for group in array(&graph["groups"]) {
        let id = s(&group["id"]);
        let address = s(&group["location"]);
        let venue = if ["traveling", "moving", "dissolved"].contains(&s(&group["status"])) {
            None
        } else {
            Some(Venue {
                kind: if sites.contains_key(address) {
                    "group_site"
                } else {
                    "group_cohort"
                }
                .into(),
                address: id.into(),
                place: if sites.contains_key(address) {
                    address
                } else {
                    id
                }
                .into(),
                reference: json!({"id":id,"status":group["status"],"location":address}),
                site: sites.get(address).cloned(),
            })
        };
        rows.insert(id.into(), venue);
    }
    rows
}
fn place(state: &Value, index: &Places, id: &str) -> Option<String> {
    let person = &state["people"][id];
    if person["alive"] != true {
        return None;
    }
    let address = s(&person["location"]);
    if address.is_empty() {
        return None;
    }
    if let Some(party) = state["frontier"]["parties"].get(address) {
        if party["status"] == "dissolved"
            || !party["travel"].as_object().is_some_and(|t| t.is_empty())
        {
            return None;
        }
        return Some(address.into());
    }
    index
        .get(address)
        .and_then(Option::as_ref)
        .map(|venue| venue.place.clone())
}
fn venue(state: &Value, index: &Places, id: &str) -> Option<Venue> {
    let place = place(state, index, id)?;
    let address = s(&state["people"][id]["location"]);
    if let Some(party) = state["frontier"]["parties"].get(address) {
        Some(Venue {
            kind: "household".into(),
            address: address.into(),
            place,
            reference: json!({"id":party["id"],"status":party["status"],"travel":party["travel"]}),
            site: None,
        })
    } else {
        index.get(address).cloned().flatten()
    }
}
fn venue_valid(v: &Venue, person: &Person, place: &str) -> bool {
    if v.address != person.address
        || v.place != place
        || v.address.is_empty()
        || v.reference["id"] != v.address
    {
        return false;
    }
    let site_valid = |site: &Value| {
        site["id"] == place && ["settlement", "resource", "ruin"].contains(&s(&site["kind"]))
    };
    match v.kind.as_str() {
        "household" => {
            v.place == v.address
                && ["searching", "camped", "established"].contains(&s(&v.reference["status"]))
                && v.reference["travel"]
                    .as_object()
                    .is_some_and(|t| t.is_empty())
                && v.site.is_none()
        }
        "site" => v.place == v.address && site_valid(&v.reference) && v.site.is_none(),
        "group_site" | "group_cohort" => {
            let present = !s(&v.reference["status"]).is_empty()
                && !["traveling", "moving", "dissolved"].contains(&s(&v.reference["status"]));
            present
                && if v.kind == "group_site" {
                    v.reference["location"] == v.place && v.site.as_ref().is_some_and(site_valid)
                } else {
                    v.place == v.address && v.site.is_none()
                }
        }
        _ => false,
    }
}
fn relationship(state: &Value, teacher: &str, learner: &str, day: i64) -> Option<Relationship> {
    if array(&state["people"][learner]["caregiver_ids"])
        .iter()
        .any(|v| v == teacher)
    {
        return Some(Relationship {
            kind: "caregiver".into(),
            evidence: json!({"caregiver_id":teacher,"learner_id":learner}),
        });
    }
    let contact = &state["organizations"]["contacts"][learner][teacher];
    if whole(&contact["day"], 0, day)
        && !s(&contact["method"]).is_empty()
        && !s(&contact["location"]).is_empty()
    {
        return Some(Relationship {
            kind: "known_contact".into(),
            evidence: contact.clone(),
        });
    }
    None
}
fn person(state: &Value, id: &str, role: &str, default: i64) -> Result<Person> {
    let p = &state["people"][id];
    let weight = p["weights"]
        .get(role)
        .map_or(Some(default), Value::as_i64)
        .ok_or("Invalid social-learning choice weight")?;
    let wait = p["weights"]
        .get("wait")
        .map_or(Some(0), Value::as_i64)
        .ok_or("Invalid social-learning wait weight")?;
    let row = Person {
        id: id.into(),
        name: s(&p["name"]).into(),
        born_day: p["born_day"]
            .as_i64()
            .ok_or("Invalid social-learning birth date")?,
        address: s(&p["location"]).into(),
        weight,
        wait,
    };
    if row.name.is_empty()
        || row.address.is_empty()
        || !(0..=1_000_000).contains(&weight)
        || !(0..=1_000_000).contains(&wait)
    {
        return Err("Invalid social-learning participant".into());
    }
    Ok(row)
}
fn identity(world: &str, teacher: &str, learner: &str, day: i64) -> String {
    format!("{world}/social/{learner}/{teacher}/{day}")
}
fn topic(seed: i64, id: &str, weights: &BTreeMap<String, i64>) -> Option<String> {
    let total: i64 = weights.values().sum();
    if total <= 0 {
        return None;
    }
    let mut draw = crate::geography::roll(seed, id, "social_topic", total as usize) as i64;
    for (axis, weight) in weights {
        if draw < *weight {
            return Some(axis.clone());
        }
        draw -= weight;
    }
    None
}
fn decision(p: &Proposal, teacher: bool) -> Value {
    let person = if teacher { &p.teacher } else { &p.learner };
    let id = if teacher {
        format!("{}/offer", p.action_id)
    } else {
        p.action_id.clone()
    };
    let action = if teacher {
        "offer_values"
    } else {
        "listen_values"
    };
    let accepted = person.weight > 0
        && crate::geography::roll(
            p.seed,
            &id,
            "social_participation",
            (person.weight + person.wait).max(1) as usize,
        ) < person.weight as usize;
    json!({"id":id,"day":p.day,"action":action,"accepted":accepted,"actor_id":person.id,"actor_name":person.name,
        "group_id":person.address,"group_name":p.place,"member_ids":[person.id],"options":{(action):person.weight,"wait":person.wait},
        "chosen":if accepted{action}else{"wait"},"topic":p.topic,"reason":"independent willingness to discuss one local value"})
}
fn introduction() -> Axis {
    Axis {
        position: 5000,
        importance: 5000,
        conviction: 5000,
        remainder: 0,
    }
}
fn change(p: &Proposal) -> Change {
    let before = p.learner_axis.clone().unwrap_or_else(introduction);
    let response =
        (p.teacher_axis.position - before.position).clamp(-p.max_change_bps, p.max_change_bps);
    let mut after = learned::evolve(&before, response, p.max_change_bps);
    if after.position == p.teacher_axis.position {
        after.remainder = 0;
    }
    Change {
        before,
        after,
        response,
        introduced: p.learner_axis.is_none(),
    }
}

/// A transaction snapshot, not knowledge granted to a character. Private learner
/// values do not affect topic choice or the speaker's willingness.
pub fn propose(world: &Value, teacher: &str, learner: &str, day: i64) -> Result<Value> {
    propose_with_places(
        world,
        teacher,
        learner,
        day,
        &places(&world["regional_graph"]),
    )
}
fn propose_with_places(
    world: &Value,
    teacher: &str,
    learner: &str,
    day: i64,
    index: &Places,
) -> Result<Value> {
    let state = &world["society"];
    if !enabled(state) {
        return Ok(json!({}));
    }
    if !whole(&json!(day), 1, 1_000_000) || i(&world["regional_graph"]["simulation_day"]) != day - 1
    {
        return Err("Social learning requires the active next day".into());
    }
    policy(state, day)?;
    if teacher == learner || used(state, teacher, day) || used(state, learner, day) {
        return Ok(json!({}));
    }
    let teacher_place = place(state, index, teacher);
    let learner_place = place(state, index, learner);
    if teacher_place.is_none() || teacher_place != learner_place {
        return Ok(json!({}));
    }
    let Some(relation) = relationship(state, teacher, learner, day) else {
        return Ok(json!({}));
    };
    let teacher = person(state, teacher, "teach_values", 25)?;
    let learner = person(state, learner, "learn_values", 50)?;
    if day.saturating_sub(teacher.born_day) < 16 * 365
        || day.saturating_sub(learner.born_day) < 5 * 365
    {
        return Ok(json!({}));
    }
    let policy: Policy =
        learned::decode(&state["politics"]["learning"], "political-learning policy")?;
    let record: Learned = learned::decode(
        &state["people"][&learner.id]["politics"]["learned"],
        "learner values",
    )?;
    if policy.version != 2
        || record.version != 2
        || !(1..=365).contains(&policy.review_interval_days)
        || !(1..=200).contains(&policy.max_change_bps)
        || record.since_day < 0
        || record.since_day > day
        || record.last_review_day < record.since_day
        || record.last_review_day > day
        || record.axes.values().any(|a| !learned::axis_valid(a))
    {
        return Err("Invalid social-learning cadence or learner values".into());
    }
    if day - record.last_review_day < policy.review_interval_days {
        return Ok(json!({}));
    }
    let teacher_values: Learned = learned::decode(
        &state["people"][&teacher.id]["politics"]["learned"],
        "teacher values",
    )?;
    if teacher_values.version != 2
        || teacher_values.since_day < 0
        || teacher_values.last_review_day < teacher_values.since_day
        || teacher_values.last_review_day > day
        || teacher_values
            .axes
            .iter()
            .any(|(k, v)| !learned::AXES.contains(&k.as_str()) || !learned::axis_valid(v))
    {
        return Err("Invalid teacher values".into());
    }
    let weights: BTreeMap<_, _> = teacher_values
        .axes
        .iter()
        .filter(|(_, a)| a.importance > 0)
        .map(|(id, a)| (id.clone(), a.importance))
        .collect();
    let world_id = s(&world["regional_graph"]["world"]);
    let aid = identity(world_id, &teacher.id, &learner.id, day);
    if aid.len() > 250 {
        return Err("Social-learning identity exceeds action limits".into());
    }
    let Some(selected) = topic(i(&state["seed"]), &aid, &weights) else {
        return Ok(json!({}));
    };
    Ok(serde_json::to_value(Proposal {
        kind: "political_conversation".into(),
        action_id: aid,
        world: world_id.into(),
        seed: i(&state["seed"]),
        day,
        enabled_day: i(&state["politics"]["social_learning"]["enabled_day"]),
        place: teacher_place.unwrap(),
        relationship: relation,
        teacher_venue: venue(state, index, &teacher.id).ok_or("Missing teacher venue")?,
        learner_venue: venue(state, index, &learner.id).ok_or("Missing learner venue")?,
        teacher,
        learner,
        topic: selected.clone(),
        topic_weights: weights,
        teacher_axis: teacher_values.axes[&selected].clone(),
        learner_axis: record.axes.get(&selected).cloned(),
        previous_review_day: record.last_review_day,
        max_change_bps: policy.max_change_bps,
        review_interval_days: policy.review_interval_days,
    })
    .unwrap())
}
pub fn commit(world: &mut Value, proposal: &Value) -> Result<Value> {
    commit_with_places(world, proposal, &places(&world["regional_graph"]))
}
fn commit_with_places(world: &mut Value, proposal: &Value, index: &Places) -> Result<Value> {
    let p: Proposal = learned::decode(proposal, "conversation proposal")?;
    let fresh = propose_with_places(world, &p.teacher.id, &p.learner.id, p.day, index)?;
    if !crate::util::same(&fresh, proposal) {
        return Ok(json!({"committed":false,"reason":"stale_inputs"}));
    }
    let offer = decision(&p, true);
    let listen = decision(&p, false);
    let accepted = offer["accepted"] == true && listen["accepted"] == true;
    let mut record: Learned = learned::decode(
        &world["society"]["people"][&p.learner.id]["politics"]["learned"],
        "learner values",
    )?;
    let mut changes = BTreeMap::new();
    if accepted {
        changes.insert(p.topic.clone(), change(&p));
    }
    match actions::claim_action(&mut world["regional_graph"], &p.action_id, p.day) {
        Ok(()) => (),
        Err(e) if actions::is_refusal(&e) => return Ok(json!({"committed":false,"reason":e})),
        Err(e) => return Err(e),
    }
    let source = serde_json::to_value(Evidence {
        proposal: p.clone(),
        teacher_decision: offer.clone(),
    })
    .unwrap();
    let observation = json!({"day":p.day,"location":p.place,"cause":"actual local conversation choices","teacher_id":p.teacher.id,"topic":p.topic,"disclosed":offer["accepted"]==true,"received":accepted});
    let mut review = Review {
        decision: listen.clone(),
        observation: observation.clone(),
        changes,
        max_change_bps: p.max_change_bps,
        review_interval_days: p.review_interval_days,
        previous_review_day: p.previous_review_day,
        receipt: 0,
        source: Some(source.clone()),
    };
    let limit = actions::receipt_limit(&world["regional_graph"]);
    super::remember_decision_with_limit(&mut world["society"], &offer, limit);
    super::remember_decision_with_limit(&mut world["society"], &listen, limit);
    let receipt = history::record(
        world,
        "welfare",
        "political_conversation",
        &p.learner.id,
        json!({"action_id":p.action_id,"decision":listen,"source":source,"experience":observation,"changes":review.changes,
            "review_policy":{"max_change_bps":p.max_change_bps,"review_interval_days":p.review_interval_days,"previous_review_day":p.previous_review_day},
            "process":"voluntary local value transmission; no extra economic workday"}),
        p.day,
        "resident conversation choices",
        json!([]),
    );
    if receipt <= 0 {
        return Err("Could not persist social-learning history".into());
    }
    review.receipt = receipt;
    for (axis, change) in &review.changes {
        record.axes.insert(axis.clone(), change.after.clone());
        if change.introduced {
            super::upbringing::introduced(world, &p.learner.id, axis, p.day, receipt);
        }
    }
    record.last_review_day = p.day;
    record.latest_review = Some(review);
    world["society"]["people"][&p.learner.id]["politics"]["learned"] =
        serde_json::to_value(record).unwrap();
    let activity = &mut world["society"]["politics"]["social_learning"];
    if activity["activity_day"] != p.day {
        activity["activity_day"] = json!(p.day);
        activity["participants"] = json!({});
    }
    for (id, partner, role) in [
        (&p.teacher.id, &p.learner.id, "teacher"),
        (&p.learner.id, &p.teacher.id, "learner"),
    ] {
        activity["participants"][id] = serde_json::to_value(Participation {
            action_id: p.action_id.clone(),
            partner: partner.clone(),
            role: role.into(),
            receipt,
        })
        .unwrap();
    }
    actions::complete_action(&mut world["regional_graph"], &p.action_id, receipt);
    Ok(json!({"committed":true,"accepted":accepted,"receipt":receipt,"topic":p.topic}))
}

pub fn advance(world: &mut Value, day: i64) -> Result<()> {
    if !enabled(&world["society"]) {
        return Ok(());
    }
    if !whole(&json!(day), 1, 1_000_000) || i(&world["regional_graph"]["simulation_day"]) != day - 1
    {
        return Err("Social learning requires the active next day".into());
    }
    policy(&world["society"], day)?;
    if i(&world["society"]["politics"]["social_learning"]["last_day"]) >= day {
        return Ok(());
    }
    if world["society"]["politics"]["social_learning"]["activity_day"] != day {
        world["society"]["politics"]["social_learning"]["activity_day"] = json!(day);
        world["society"]["politics"]["social_learning"]["participants"] = json!({});
    }
    let index = places(&world["regional_graph"]);
    let mut learners: Vec<_> = world["society"]["people"]
        .as_object()
        .ok_or("Missing residents")?
        .iter()
        .filter(|(_, p)| p["alive"] == true && day.saturating_sub(i(&p["born_day"])) >= 5 * 365)
        .map(|(id, p)| {
            (
                (day.saturating_sub(i(&p["born_day"])) >= 16 * 365) as u8,
                id.clone(),
            )
        })
        .collect();
    learners.sort();
    for (_, learner) in learners {
        let state = &world["society"];
        if used(state, &learner, day) {
            continue;
        }
        let last = i(&state["people"][&learner]["politics"]["learned"]["last_review_day"]);
        if !(0..=day).contains(&last) {
            return Err("Invalid social-learning review date".into());
        }
        if day - last < i(&state["politics"]["learning"]["review_interval_days"]) {
            continue;
        }
        let mut known = BTreeSet::new();
        known.extend(
            array(&state["people"][&learner]["caregiver_ids"])
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned),
        );
        known.extend(
            state["organizations"]["contacts"][&learner]
                .as_object()
                .into_iter()
                .flat_map(|r| r.keys().cloned()),
        );
        let learner_place = place(state, &index, &learner);
        if learner_place.is_none() {
            continue;
        }
        let candidates: Vec<_> = known
            .into_iter()
            .filter(|teacher| {
                teacher != &learner
                    && !used(state, teacher, day)
                    && day.saturating_sub(i(&state["people"][teacher]["born_day"])) >= 16 * 365
                    && place(state, &index, teacher) == learner_place
                    && relationship(state, teacher, &learner, day).is_some()
                    && state["people"][teacher]["politics"]["learned"]["axes"]
                        .as_object()
                        .is_some_and(|axes| axes.values().any(|axis| i(&axis["importance"]) > 0))
            })
            .collect();
        if candidates.is_empty() {
            continue;
        }
        // Selection does not inspect the learner's private opinions or prefer a
        // race/faction. Only actual local opportunities are considered.
        let key = format!(
            "{}/social-opportunity/{learner}/{day}",
            s(&world["regional_graph"]["world"])
        );
        let selected = crate::geography::roll(
            i(&world["society"]["seed"]),
            &key,
            "teacher",
            candidates.len(),
        );
        let proposal = propose_with_places(world, &candidates[selected], &learner, day, &index)?;
        if proposal["kind"] == "political_conversation" {
            commit_with_places(world, &proposal, &index)?;
        }
    }
    world["society"]["politics"]["social_learning"]["last_day"] = json!(day);
    Ok(())
}

pub(crate) fn expected_axis(
    review: &Review,
    before: &Axis,
    response: i64,
    introduced: bool,
) -> Result<Axis> {
    let evidence: Evidence = learned::decode(
        review
            .source
            .as_ref()
            .ok_or("Missing social-learning source")?,
        "social-learning source",
    )?;
    let expected = change(&evidence.proposal);
    if *before != expected.before
        || response != expected.response
        || introduced != expected.introduced
    {
        return Err("Social-learning input differs from disclosed value".into());
    }
    Ok(expected.after)
}
pub(crate) fn review_errors(
    state: &Value,
    id: &str,
    record: &Learned,
    review: &Review,
) -> Result<()> {
    let evidence: Evidence = learned::decode(
        review
            .source
            .as_ref()
            .ok_or("Missing social-learning source")?,
        "social-learning source",
    )?;
    let p = &evidence.proposal;
    let day = record.last_review_day;
    if p.kind != "political_conversation"
        || p.world != s(&state["world"])
        || p.seed != i(&state["seed"])
        || p.action_id != identity(&p.world, &p.teacher.id, &p.learner.id, p.day)
        || p.action_id.len() > 250
        || p.day != day
        || p.day < p.enabled_day
        || p.enabled_day < 0
        || p.learner.id != id
        || p.teacher.id == id
        || p.learner.name != s(&state["people"][id]["name"])
        || p.teacher.name != s(&state["people"][&p.teacher.id]["name"])
        || p.learner.born_day != i(&state["people"][id]["born_day"])
        || p.teacher.born_day != i(&state["people"][&p.teacher.id]["born_day"])
        || day.saturating_sub(p.learner.born_day) < 5 * 365
        || day.saturating_sub(p.teacher.born_day) < 16 * 365
        || p.teacher.address.is_empty()
        || p.learner.address.is_empty()
        || p.place.is_empty()
        || !venue_valid(&p.teacher_venue, &p.teacher, &p.place)
        || !venue_valid(&p.learner_venue, &p.learner, &p.place)
        || p.previous_review_day != review.previous_review_day
        || p.previous_review_day < record.since_day
        || p.previous_review_day > day
        || day - p.previous_review_day < p.review_interval_days
        || p.review_interval_days != review.review_interval_days
        || !(1..=365).contains(&p.review_interval_days)
        || p.max_change_bps != review.max_change_bps
        || !(1..=200).contains(&p.max_change_bps)
        || review.receipt <= 0
        || !learned::axis_valid(&p.teacher_axis)
        || p.learner_axis
            .as_ref()
            .is_some_and(|a| !learned::axis_valid(a))
        || p.topic_weights.is_empty()
        || p.topic_weights.len() > learned::AXES.len()
        || p.topic_weights
            .iter()
            .any(|(id, w)| !learned::AXES.contains(&id.as_str()) || !(1..=10000).contains(w))
        || p.topic_weights.get(&p.topic) != Some(&p.teacher_axis.importance)
        || topic(p.seed, &p.action_id, &p.topic_weights).as_deref() != Some(p.topic.as_str())
    {
        return Err(format!(
            "Invalid retained social-learning opportunity for {id}"
        ));
    }
    for person in [&p.teacher, &p.learner] {
        if !(0..=1_000_000).contains(&person.weight)
            || !(0..=1_000_000).contains(&person.wait)
            || person.name.is_empty()
        {
            return Err("Invalid retained social-learning choice weights".into());
        }
        let current = &state["people"][&person.id];
        if current["alive"] == false
            && whole(&current["died_day"], 0, day)
            && day > i(&current["died_day"])
        {
            return Err("A social-learning participant had already died".into());
        }
    }
    if !crate::util::same(&review.decision, &decision(p, false))
        || !crate::util::same(&evidence.teacher_decision, &decision(p, true))
    {
        return Err("Social-learning consent does not match its deterministic choices".into());
    }
    match p.relationship.kind.as_str() {
        "caregiver"
            if p.relationship.evidence["caregiver_id"] == p.teacher.id
                && p.relationship.evidence["learner_id"] == id =>
        {
            ()
        }
        "known_contact"
            if whole(&p.relationship.evidence["day"], 0, day)
                && !s(&p.relationship.evidence["method"]).is_empty()
                && !s(&p.relationship.evidence["location"]).is_empty() =>
        {
            ()
        }
        _ => return Err("Social-learning relationship has no retained evidence".into()),
    }
    let accepted =
        evidence.teacher_decision["accepted"] == true && review.decision["accepted"] == true;
    let observation = json!({"day":day,"location":p.place,"cause":"actual local conversation choices","teacher_id":p.teacher.id,"topic":p.topic,"disclosed":evidence.teacher_decision["accepted"]==true,"received":accepted});
    if !crate::util::same(&review.observation, &observation) {
        return Err("Social learning has no matching received conversation".into());
    }
    if accepted {
        if review.changes.len() != 1 || !review.changes.contains_key(&p.topic) {
            return Err("Consented conversation has no exact topic transition".into());
        }
    } else {
        if !review.changes.is_empty() {
            return Err("Refused conversation changed values".into());
        }
        match (&p.learner_axis, record.axes.get(&p.topic)) {
            (Some(before), Some(after))
                if before.position == after.position && before.remainder == after.remainder =>
            {
                ()
            }
            (None, None) => (),
            _ => return Err("Refused conversation changed a known or unknown value".into()),
        }
    }
    Ok(())
}

pub fn errors(state: &Value, day: i64) -> Vec<String> {
    if !enabled(state) {
        return vec![];
    }
    let result = (|| -> Result<()> {
        let row: State = learned::decode(
            &state["politics"]["social_learning"],
            "social-learning state",
        )?;
        policy(state, day)?;
        if row.origin.is_empty()
            || row.origin.len() > 256
            || row.participants.len() > state["people"].as_object().map_or(0, |p| p.len())
        {
            return Err("Invalid social-learning activity state".into());
        }
        for (id, person) in state["people"].as_object().ok_or("Missing residents")? {
            for key in ["teach_values", "learn_values"] {
                if person["weights"]
                    .get(key)
                    .is_some_and(|v| !whole(v, 0, 1_000_000))
                {
                    return Err(format!("Invalid social-learning weight for {id}"));
                }
            }
        }
        for (id, participation) in &row.participants {
            if state["people"].get(id).is_none()
                || participation.partner == *id
                || participation.receipt <= 0
            {
                return Err("Invalid social-learning participation".into());
            }
            let partner = row
                .participants
                .get(&participation.partner)
                .ok_or("Social-learning partner has no activity record")?;
            if partner.partner != *id
                || partner.action_id != participation.action_id
                || partner.receipt != participation.receipt
                || partner.role == participation.role
            {
                return Err("Social-learning participants disagree".into());
            }
            let (teacher, learner) = match participation.role.as_str() {
                "teacher" => {
                    if partner.role != "learner" {
                        return Err("Invalid social-learning partner role".into());
                    }
                    continue;
                }
                "learner" if partner.role == "teacher" => (&participation.partner, id),
                _ => return Err("Invalid social-learning role".into()),
            };
            let review: Review = learned::decode(
                &state["people"][learner]["politics"]["learned"]["latest_review"],
                "activity's retained review",
            )?;
            let proof: Evidence = learned::decode(
                review
                    .source
                    .as_ref()
                    .ok_or("Social activity has no source")?,
                "activity source",
            )?;
            if proof.proposal.teacher.id != *teacher
                || proof.proposal.learner.id != *learner
                || proof.proposal.day != row.activity_day
                || proof.proposal.action_id != participation.action_id
                || review.receipt != participation.receipt
            {
                return Err("Social-learning activity differs from retained review".into());
            }
        }
        Ok(())
    })();
    result.err().into_iter().collect()
}
