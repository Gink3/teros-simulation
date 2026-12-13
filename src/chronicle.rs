//! Major receipts retain available causal events and signed personal decisions.
use crate::{
    codec,
    util::{array, canonical, i, s, whole},
    Result,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
pub fn empty(first: i64, at: i64) -> Value {
    json!({"version":1,"first_sequence":first,"started_at":at,"through_sequence":first-1,"count":0,"index":{},"blocks":[],"tail":[],"tail_bytes":0})
}
pub fn major(row: &Value) -> bool {
    if row["data"]["municipal_food_stores"]==crate::government::food_stores::MODEL{return true;}
    if row["data"]["household_food_requests"] == crate::residents::food_aid::requests::book::MODEL {return true;}
    if row["data"]["settlement_food_delivery"]==crate::residents::food_aid::stores::MODEL{return true;}
    if row["data"]["food_aid_attempt"] == crate::residents::food_aid::MODEL {return true;}
    if row["data"]["household_food_aid"] == crate::residents::food_aid::MODEL {return true;}
    if row["data"]["recovery_choice"] == crate::residents::recovery_review::MODEL {
        return true;
    }
    if row["data"]["recovery_planning"] == crate::residents::recovery_review::MODEL {
        return true;
    }
    // Only newly emitted records carry this marker. Older experimental ring
    // entries must not retroactively acquire a mandatory archive index.
    if row["data"]["household_planning"] == crate::residents::household_planning::MODEL {
        return true;
    }
    let domain = s(&row["domain"]);
    let kind = s(&row["kind"]);
    match domain {
        "animal_husbandry" | "government" | "control" | "conflict" | "population" => true,
        "scouting" => ["camp_scout_departed", "camp_report_returned"].contains(&kind),
        "welfare" => ["political_reconsideration", "political_conversation"].contains(&kind),
        "ruin" => !["salvage_spoilage", "weathering"].contains(&kind),
        "industry" => ["tool_timber", "tool_repair"].contains(&kind),
        "development" => ["shelter_completed", "works_completed", "works_ruined", "works_repaired"].contains(&kind),
        "household" | "migration" => ![
            "residence_review",
            "departure_refused",
            "dependent_care_unresolved",
        ]
        .contains(&kind),
        "commerce" => kind != "residence_review",
        "farming" => ["farm_sow", "farm_harvest", "crop_matured", "crop_spoiled", "frontier_fields_adopted"].contains(&kind),
        "action" => ["cofounding_proposed", "cofounding_consent", "cofounding_refused", "cofounding_ended",
            "cofounding_camp_established", "cofounding_timber_supplied", "cofounding_camp_released",
            "cofounding_shelter_completed", "cofounding_shelter_work", "cofounding_settlement_founded"].contains(&kind),
        "politics" => [
            "association_founded",
            "membership_joined",
            "membership_left",
            "membership_ended_by_death",
            "coordinator_election_opened",
            "coordinator_elected",
            "coordinator_election_closed",
        ]
        .contains(&kind),
        "frontier" => [
            "camp_established",
            "settlement_founded",
            "ruin_camp_established",
            "ruin_refounded",
            "camp_abandoned",
            "departed",
            "admission_requested",
            "admission_dissent",
            "admission_withdrawn",
            "household_admitted",
        ]
        .contains(&kind),
        "settlement" => [
            "founded",
            "abandoned",
            "ruined",
            "refounded",
            "famine_death",
            "birth",
            "migration",
            "migration_cohort",
            "arrival",
            "phase_changed",
            "status_changed",
            "lifecycle_transition",
            "food_balance",
            "raid_loss",
        ]
        .contains(&kind),
        "group" => [
            "border_departure",
            "border_encounter",
            "border_day",
            "border_return",
            "border_death",
            "formed",
            "departed",
            "arrived",
            "settled",
            "dissolved",
            "starved",
            "starvation",
            "birth",
            "community_reformed",
        ]
        .contains(&kind),
        "road" => [
            "built",
            "constructed",
            "construction",
            "upgraded",
            "closed",
            "opened",
        ]
        .contains(&kind),
        "connection" => {
            kind == "connection_build" && row["data"]["effects"]["project"]["status"] == "complete"
        }
        _ => false,
    }
}
pub fn decision_proof(d: &Value, at: i64) -> bool {
    d.is_object()
        && !s(&d["id"]).is_empty()
        && !s(&d["actor_id"]).is_empty()
        && !s(&d["actor_name"]).is_empty()
        && !s(&d["action"]).is_empty()
        && d["accepted"].is_boolean()
        && whole(&d["day"], 0, at / crate::DAY)
}
fn proof_ids(value: &Value, refs: &mut BTreeSet<String>, present: &mut BTreeSet<String>, at: i64) {
    if let Some(map) = value.as_object() {
        if decision_proof(value, at) {
            present.insert(s(&value["id"]).into());
        }
        for (key, v) in map {
            if key == "decision_id" && v.is_string() {
                refs.insert(s(v).into());
            }
            proof_ids(v, refs, present, at);
        }
    } else if let Some(rows) = value.as_array() {
        for row in rows {
            proof_ids(row, refs, present, at);
        }
    }
}
pub fn upgrade(history: &mut Value, at: i64, society: &Value) -> Result<()> {
    if history["chronicle"].is_object() {
        return Ok(());
    }
    let old = array(&history["events"]).to_vec();
    let mut cursor = i(&history["sequence"]);
    let mut first = cursor + 1;
    let mut started = at;
    for row in old.iter().rev() {
        if i(&row["id"]) != cursor {
            break;
        }
        first = cursor;
        started = i(&row["at"]);
        cursor -= 1;
    }
    history["chronicle"] = empty(first, started);
    for row in &old {
        if major(row) {
            retain(history, row, society)?;
        }
    }
    history["chronicle"]["through_sequence"] = history["sequence"].clone();
    Ok(())
}
fn retained_rows(history: &Value, event: &Value, society: &Value) -> Vec<Value> {
    // Most standalone receipts need no ring lookups. Build only the
    // indices needed by this closure, retaining ring order for siblings
    // and the last occurrence for duplicate event or decision IDs.
    let events = array(&history["events"]);
    let mut pool = None;
    let mut actions = None;
    let mut recorded = None;
    let is_proof = |row: &Value| {
        row["domain"] == "decision" && decision_proof(&row["data"]["decision"], i(&row["at"]))
    };
    let mut pending = vec![event];
    // Borrow source rows until their one canonical owned copy is produced.
    let mut rows = BTreeMap::new();
    let mut missing = BTreeMap::new();
    let mut expanded = BTreeSet::new();
    while let Some(row) = pending.pop() {
        let id = i(&row["id"]);
        if history["chronicle"]["index"].get(id.to_string()).is_some() || rows.contains_key(&id) {
            continue;
        }
        let action = s(&row["data"]["action_id"]);
        if !action.is_empty() && expanded.insert(action) {
            if expanded.len() == 1 {
                // One action only needs a scan, no table of unrelated siblings.
                pending.extend(events.iter().filter(|r| {
                    s(&r["data"]["action_id"]) == action && !is_proof(r)
                }));
            } else {
                let index = actions.get_or_insert_with(|| {
                    let mut by_action: HashMap<&str, Vec<&Value>> = HashMap::new();
                    for sibling in events {
                        let key = s(&sibling["data"]["action_id"]);
                        if !key.is_empty() && !is_proof(sibling) {
                            by_action.entry(key).or_default().push(sibling);
                        }
                    }
                    by_action
                });
                if let Some(siblings) = index.get(action) {
                    pending.extend(siblings.iter().copied());
                }
            }
        }
        let cause = s(&row["cause"]);
        if let Some(raw) = cause.strip_prefix("history/") {
            if let Ok(parent) = raw.parse::<i64>() {
                if history["chronicle"]["index"]
                    .get(parent.to_string())
                    .is_none()
                {
                    let index = pool.get_or_insert_with(|| {
                        events.iter().map(|r| (i(&r["id"]), r)).collect::<HashMap<_, _>>()
                    });
                    if let Some(ancestor) = index.get(&parent) {
                        pending.push(*ancestor);
                    } else {
                        missing.insert(id, cause.to_owned());
                    }
                }
            }
        }
        rows.insert(id, row);
    }
    drop(pool);
    drop(actions);
    let mut retained = Vec::with_capacity(rows.len());
    for (id, row) in rows {
        let mut row = canonical(row);
        let mut refs = BTreeSet::new();
        let mut present = BTreeSet::new();
        let at = i(&row["at"]);
        proof_ids(&row["data"], &mut refs, &mut present, at);
        if let Some(reference) = s(&row["cause"]).strip_prefix("decision/") {
            refs.insert(reference.into());
        }
        let action = s(&row["data"]["action_id"]);
        if society["decisions"].get(action).is_some() {
            refs.insert(action.into());
        }
        let mut proofs = serde_json::Map::new();
        let mut unresolved = BTreeSet::new();
        for reference in refs {
            if present.contains(&reference) {
                continue;
            }
            let index = recorded.get_or_insert_with(|| {
                events.iter().filter(|r| is_proof(r))
                    .map(|r| &r["data"]["decision"])
                    .map(|p| (s(&p["id"]), p))
                    .collect::<HashMap<_, _>>()
            });
            let proof = index
                .get(reference.as_str())
                .copied()
                .filter(|p| decision_proof(p, at))
                .or_else(|| {
                    society["decisions"]
                        .get(&reference)
                        .filter(|p| decision_proof(p, at))
                });
            if let Some(proof) = proof {
                proofs.insert(reference, canonical(proof));
            } else {
                unresolved.insert(format!("decision/{reference}"));
            }
        }
        if let Some(cause) = missing.get(&id) {
            unresolved.insert(cause.clone());
        }
        let role = if major(&row) { "major" } else { "cause" };
        let mut evidence = json!({"role":role,"unresolved":unresolved});
        evidence["decisions"] = Value::Object(proofs);
        row["data"]["archive_evidence"] = evidence;
        retained.push(row);
    }
    retained
}
fn retain(history: &mut Value, event: &Value, society: &Value) -> Result<()> {
    // Finish reading borrowed event IDs before mutating the archive. This keeps
    // indices operation-scoped without cloning the diagnostic ring.
    for row in retained_rows(history, event, society) {
        let id = i(&row["id"]);
        let archive = &mut history["chronicle"];
        archive["index"][id.to_string()] = json!(array(&archive["blocks"]).len());
        archive["count"] = json!(i(&archive["count"]) + 1);
        archive["tail_bytes"] = json!(i(&archive["tail_bytes"]) + codec::text_len(&row) as i64);
        archive["tail"]
            .as_array_mut()
            .ok_or("Invalid chronicle tail")?
            .push(row);
        if array(&archive["tail"]).len() >= 64 || i(&archive["tail_bytes"]) >= 262144 {
            let block = codec::pack(array(&archive["tail"]))?;
            archive["blocks"]
                .as_array_mut()
                .ok_or("Invalid chronicle blocks")?
                .push(block);
            archive["tail"] = json!([]);
            archive["tail_bytes"] = json!(0);
        }
    }
    Ok(())
}
pub fn append(history: &mut Value, row: &Value, society: &Value) -> Result<()> {
    let _profile_scope = crate::profiling::scope("history.archive");
    if major(row) {
        retain(history, row, society)?;
    }
    history["chronicle"]["through_sequence"] = row["id"].clone();
    Ok(())
}
mod receipts;
pub(crate) use receipts::ReceiptIndex;

pub fn rows(history: &Value) -> Result<Vec<Value>> {
    receipts::owned_rows(history)
}

pub fn validate(history: &Value, now: i64) -> Vec<String> {
    validate_inner(history, now, None)
}

// Civic readers need actual proof values in addition to validation. Hand
// off the checked blocks so these readers never decompress a block twice.
fn validate_inner(history: &Value, now: i64, mut decoded: Option<&mut Vec<Vec<Value>>>) -> Vec<String> {
    if !crate::residents::food_aid::requests::policy::declaration_valid(history,now){return vec!["Invalid food request history declaration".into()];}
    if !crate::government::food_grants::declaration_valid(history,now){return vec!["Invalid municipal food grant declaration".into()];}
    let request_context=crate::residents::food_aid::requests::policy::proof_context(history);
    let aid_context=request_context.as_ref().or_else(||history.get("food_aid_model"));
    let grant_context=crate::government::food_grants::proof_context(history).map(|grants|json!({"aid_present":aid_context.is_some(),"aid":aid_context,"food_grants":grants}));
    let aid_context=grant_context.as_ref().or(aid_context);
    if !crate::government::food_notices::declaration_valid(history,now){return vec!["Invalid municipal food notice declaration".into()];}
    let notice_context=crate::government::food_notices::proof_context(history).map(|notices|json!({"prior_present":aid_context.is_some(),"prior":aid_context,"food_notices":notices}));
    let aid_context=notice_context.as_ref().or(aid_context);
    let recovery = history.get("recovery_model");
    if recovery.is_some_and(|v| v != crate::residents::recovery_review::MODEL) {
        return vec!["Unsupported recovery history model".into()];
    }
    let context = recovery.map(|_| crate::residents::recovery_review::MODEL);
    let a = &history["chronicle"];
    if a.is_null() {
        return vec![];
    }
    let bad = || vec!["Invalid durable chronicle index/cursor".into()];
    if !a.is_object()
        || a.as_object().unwrap().len() != 9
        || a["version"] != 1
        || !whole(&a["first_sequence"], 1, i(&history["sequence"]) + 1)
        || !whole(&a["started_at"], 0, now)
        || !whole(
            &a["through_sequence"],
            i(&a["first_sequence"]) - 1,
            i(&history["sequence"]),
        )
        || a["through_sequence"] != history["sequence"]
        || !whole(&a["count"], 0, i(&history["sequence"]))
        || !a["index"].is_object()
        || a["index"].as_object().unwrap().len() != i(&a["count"]) as usize
        || !a["blocks"].is_array()
        || !a["tail"].is_array()
        || array(&a["tail"]).len() >= 64
        || !whole(&a["tail_bytes"], 0, codec::MAX_BLOCK_BYTES as i64)
    {
        return bad();
    }
    let mut seen = BTreeSet::new();
    let mut tail_bytes = 0;
    for block_index in 0..=array(&a["blocks"]).len() {
        let candidate = if block_index < array(&a["blocks"]).len() {
            crate::validation_reuse::event_candidate(&a["blocks"][block_index], context, aid_context)
        } else {
            None
        };
        if let Some(headers) = candidate.as_ref().and_then(crate::validation_reuse::events) {
            crate::validation_reuse::reused_block();
            for row in headers.iter() {
                crate::validation_reuse::reused_row();
                if !whole(&json!(row.id), 1, i(&history["sequence"]))
                    || !whole(&json!(row.at), 0, now)
                    || !seen.insert(row.id)
                    || !whole(
                        &a["index"][row.id.to_string()],
                        block_index as i64,
                        block_index as i64,
                    )
                {
                    return vec!["Invalid, duplicate or misindexed durable event".into()];
                }
            }
            // Cached headers prove structure, but are never a substitute
            // for checking and reading the payload for civic replay.
            if let Some(out) = decoded.as_deref_mut() {
                match codec::decode(&a["blocks"][block_index], 64) {
                    Ok(rows) => out.push(rows),
                    Err(e) => return vec![e],
                }
            }
            continue;
        }
        let mut headers = candidate.map(|_| Vec::new());
        let entries = if block_index == array(&a["blocks"]).len() {
            std::borrow::Cow::Borrowed(array(&a["tail"]))
        } else {
            match codec::decode(&a["blocks"][block_index], 64) {
                Ok(rows) => std::borrow::Cow::Owned(rows),
                Err(e) => return vec![e],
            }
        };
        let aid_free = entries.iter().all(|row| row["data"].get("household_food_aid").is_none()
            &&!crate::residents::food_aid::requests::book::is_response_attempt(row));
        for row in entries.iter() {
            if !crate::residents::food_aid::offers::event_declared(row,history)||!crate::residents::food_aid::requests::policy::event_declared(row,history)||!crate::government::food_grants::event_declared(row,history)||!crate::government::food_notices::event_declared(row,history)||!crate::government::food_stores::event_declared(row,history)||!crate::residents::food_aid::stores::event_declared(row,history) {
                return vec!["Household aid event without history declaration".into()];
            }
            if (crate::residents::recovery_intention::journal::marked(row)
                || crate::residents::recovery_planning::trace::marked(row)) && recovery.is_none()
            { return vec!["Recovery event without history declaration".into()]; }
            let id = i(&row["id"]);
            if !crate::history::valid_event(row, now, i(&history["sequence"]))
                || !seen.insert(id)
                || !whole(
                    &a["index"][id.to_string()],
                    block_index as i64,
                    block_index as i64,
                )
            {
                return vec!["Invalid, duplicate or misindexed durable event".into()];
            }
            let evidence = &row["data"]["archive_evidence"];
            if !evidence.is_object()
                || evidence.as_object().unwrap().len() != 3
                || !["major", "cause"].contains(&s(&evidence["role"]))
                || !evidence["decisions"].is_object()
                || !evidence["unresolved"].is_array()
            {
                return vec!["Missing archive evidence declaration".into()];
            }
            for (key, decision) in evidence["decisions"].as_object().unwrap() {
                if !decision_proof(decision, i(&row["at"])) || s(&decision["id"]) != key {
                    return vec!["Invalid archived personal decision".into()];
                }
            }
            if array(&evidence["unresolved"])
                .iter()
                .any(|r| !r.is_string() || s(r).len() > 256)
            {
                return vec!["Invalid unresolved historical reference".into()];
            }
            if let Some(rows) = headers.as_mut() {
                match (
                    crate::validation_reuse::integer(&row["id"]),
                    crate::validation_reuse::integer(&row["at"]),
                ) {
                    (Some(id), Some(at)) => {
                        rows.push(crate::validation_reuse::EventHeader { id, at })
                    }
                    _ => headers = None,
                }
            }
            if block_index == array(&a["blocks"]).len() {
                tail_bytes += codec::text_len(row) as i64;
            }
        }
        if let (Some(out), std::borrow::Cow::Owned(rows)) = (decoded.as_deref_mut(), entries) {
            out.push(rows);
        }
        if let (Some(key), Some(rows)) = (candidate, headers) {
            if aid_free { crate::validation_reuse::admit_aid_free_events(key, rows); }
            else { crate::validation_reuse::admit_events(key, rows); }
        }
    }
    if tail_bytes != i(&a["tail_bytes"]) || seen.len() != i(&a["count"]) as usize {
        return vec!["Chronicle count or tail size mismatch".into()];
    }
    for row in array(&history["events"]) {
        if i(&row["id"]) >= i(&a["first_sequence"]) && major(row) && !seen.contains(&i(&row["id"]))
        {
            return vec!["Major receipt missing from the durable index".into()];
        }
    }
    vec![]
}

#[test]
fn causal_closure_follows_siblings_parents_and_proofs_in_ring_order() {
    let proof = json!({"id":"p","actor_id":"worker","actor_name":"A","action":"keep","accepted":true,"day":0});
    let history = json!({"chronicle":empty(1, 0), "events":[
        {"id":1,"data":{"action_id":"b"}},
        {"id":2,"data":{"action_id":"b"},"cause":"history/0"},
        {"id":3,"data":{"action_id":"a"},"cause":"history/2"},
        {"id":4,"domain":"decision","at":0,"data":{"action_id":"a","decision":proof}},
        {"id":5,"data":{"action_id":"unrelated"}}
    ]});
    let event = json!({"id":6,"domain":"animal_husbandry","at":0,"data":{"action_id":"a","decision_id":"p"}});
    let rows = retained_rows(&history, &event, &Value::Null);
    assert_eq!(rows.iter().map(|r| i(&r["id"])).collect::<Vec<_>>(), [1, 2, 3, 6]);
    assert_eq!(rows[1]["data"]["archive_evidence"]["unresolved"], json!(["history/0"]));
    let evidence = &rows[3]["data"]["archive_evidence"];
    assert_eq!(evidence["role"], "major");
    assert_eq!(evidence["decisions"]["p"], proof);
}
