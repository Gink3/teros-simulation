//! Read captured evidence without replaying choices or consulting current beliefs.
use crate::{
    codec, history,
    util::{canonical, i, s, whole},
    Result,
};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

fn object<'a>(v: &'a Value, label: &str) -> Result<&'a Map<String, Value>> {
    v.as_object()
        .ok_or_else(|| format!("Decision inspection: {label} must be an object"))
}
fn array<'a>(v: &'a Value, label: &str) -> Result<&'a Vec<Value>> {
    v.as_array()
        .ok_or_else(|| format!("Decision inspection: {label} must be an array"))
}
fn selected(v: &Value, fields: &[&str]) -> Value {
    Value::Object(
        fields
            .iter()
            .filter_map(|key| v.get(*key).map(|value| ((*key).to_owned(), value.clone())))
            .collect(),
    )
}
fn captured(v: &Value) -> Value {
    let authority: Map<String, Value> = v
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| {
            key.ends_with("_context")
                || ["authority", "public_contract", "mandate", "ballot"].contains(&key.as_str())
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    json!({"actor":selected(v,&["actor_id","actor_name","group_id","group_name","member_ids"]),
        "choice":selected(v,&["day","action","accepted","chosen","reason","options","choice_rule","roll","derived_from"]),
        "known_facts":selected(v,&["known","information","needs","frontier_needs","survival_priority","camp_recon","journey","route_plan","route_revision"]),
        "modifiers":selected(v,&["welfare_choice","value_salience"]),"authority_contexts":authority,
        "labor":{"recorded":v.get("labor").is_some(),"value":v.get("labor")},
        "scope":"Only saved fields. Missing names, alternatives, profile modifiers and authority are unknown; current character state is never substituted. Acceptance is an intention, not proof of completed effects."})
}
struct Scan<'a> {
    id: &'a str,
    now: i64,
    sequence: i64,
    variants: Vec<Value>,
    events: BTreeMap<i64, Value>,
    scanned: usize,
}
impl Scan<'_> {
    fn decision(&mut self, v: &Value, source: Value) -> Result<()> {
        if v["id"] != self.id
            || !whole(&v["day"], 0, self.now / crate::DAY)
            || !v["action"].is_string()
            || s(&v["action"]).is_empty()
            || !v["accepted"].is_boolean()
        {
            return Err("Decision inspection: invalid matching decision record".into());
        }
        for field in [
            "actor_id",
            "actor_name",
            "group_id",
            "group_name",
            "chosen",
            "reason",
        ] {
            if v.get(field).is_some_and(|value| !value.is_string()) {
                return Err(format!("Decision inspection: invalid captured {field}"));
            }
        }
        if v.get("options").is_some_and(|value| !value.is_object()) {
            return Err("Decision inspection: captured options must be an object".into());
        }
        let value = canonical(v);
        for variant in &mut self.variants {
            if variant["record"] == value {
                let sources = variant["sources"].as_array_mut().unwrap();
                if !sources.contains(&source) {
                    sources.push(source);
                }
                return Ok(());
            }
        }
        self.variants
            .push(json!({"record":value,"captured":captured(&value),"sources":[source]}));
        Ok(())
    }
    fn nested(&mut self, v: &Value, source: &Value) -> Result<bool> {
        let mut found = false;
        if let Some(map) = v.as_object() {
            if v["id"] == self.id && (map.contains_key("accepted") || map.contains_key("actor_id"))
            {
                self.decision(v, source.clone())?;
                found = true;
            }
            for value in map.values() {
                found |= self.nested(value, source)?;
            }
        } else if let Some(rows) = v.as_array() {
            for value in rows {
                found |= self.nested(value, source)?;
            }
        }
        Ok(found)
    }
    fn event(&mut self, row: &Value, origin: &str) -> Result<()> {
        if !history::valid_event(row, self.now, self.sequence) {
            return Err(format!("Decision inspection: invalid event in {origin}"));
        }
        self.scanned += 1;
        let id = i(&row["id"]);
        let source = json!({"container":origin,"event_id":id});
        let embedded = self.nested(&row["data"], &source)?;
        let mut links = Vec::new();
        if row["data"]["action_id"] == self.id {
            links.push("action_id");
        }
        if row["data"]["decision_id"] == self.id {
            links.push("decision_id");
        }
        if s(&row["cause"]).strip_prefix("decision/") == Some(self.id) {
            links.push("decision_cause");
        }
        if crate::util::array(&row["data"]["parent_decision_ids"])
            .iter()
            .any(|v| v == self.id)
        {
            links.push("parent_decision_reference");
        }
        if embedded {
            links.push("embedded_decision");
        }
        if links.is_empty() {
            return Ok(());
        }
        let canonical = canonical(row);
        if let Some(existing) = self.events.get_mut(&id) {
            fn body(v: &Value) -> Value {
                let mut v = v.clone();
                v["data"]
                    .as_object_mut()
                    .unwrap()
                    .remove("archive_evidence");
                v
            }
            if body(&existing["event"]) != body(&canonical) {
                return Err(format!(
                    "Decision inspection: conflicting captures of event {id}"
                ));
            }
            // Chronicle records enrich the same event with retention evidence.
            if existing["event"]["data"].get("archive_evidence").is_none()
                && canonical["data"].get("archive_evidence").is_some()
            {
                existing["event"] = canonical;
            }
            let sources = existing["sources"].as_array_mut().unwrap();
            if !sources.contains(&source) {
                sources.push(source);
            }
            for link in links {
                let relations = existing["links"].as_array_mut().unwrap();
                let link = json!(link);
                if !relations.contains(&link) {
                    relations.push(link);
                }
            }
        } else {
            self.events.insert(
                id,
                json!({"event":canonical,"sources":[source],"links":links}),
            );
        }
        Ok(())
    }
}

/// Scan archive blocks individually. No initialization, RNG, decision allocation,
/// world mutation, or reconstruction of missing historical facts occurs.
pub fn report(world: &Value, id: &str) -> Result<Value> {
    if id.is_empty() {
        return Err("Decision inspection requires a nonempty decision ID".into());
    }
    if world["kind"] != "teros_setting_export" {
        return Err("Decision inspection requires a teros_setting_export".into());
    }
    object(&world["regional_graph"], "regional_graph")?;
    let completed = &world["regional_graph"]["simulation_day"];
    if !whole(completed, 0, 1_000_000) {
        return Err("Decision inspection: invalid completed day".into());
    }
    let errors = crate::scheduler::cursor_errors(world);
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let observed = world["regional_graph"]
        .get("day_work")
        .map(|v| i(&v["day"]))
        .unwrap_or(i(completed));
    let now = observed * crate::DAY;
    let mut scan = Scan {
        id,
        now,
        sequence: 0,
        variants: Vec::new(),
        events: BTreeMap::new(),
        scanned: 0,
    };
    let mut registry_available = false;
    if let Some(state) = world.get("society") {
        object(state, "society")?;
        if state.get("version").is_some() && state["version"] != 1 {
            return Err("Decision inspection: unsupported society version".into());
        }
        if let Some(records) = state.get("decisions") {
            registry_available = true;
            if let Some(v) = object(records, "society.decisions")?.get(id) {
                scan.decision(v, json!({"container":"society.decisions","key":id}))?;
            }
        }
    }
    let mut history_available = false;
    let mut archive_available = false;
    let mut block_count = 0;
    if let Some(h) = world.get("setting_history") {
        history_available = true;
        object(h, "setting_history")?;
        if !whole(&h["sequence"], 0, i64::MAX) {
            return Err("Decision inspection: invalid history sequence".into());
        }
        scan.sequence = i(&h["sequence"]);
        if let Some(a) = h.get("chronicle").filter(|v| !v.is_null()) {
            object(a, "chronicle")?;
            if a["version"] != 1 {
                return Err("Decision inspection: unsupported chronicle version".into());
            }
            archive_available = true;
            let mut seen = BTreeSet::new();
            for (n, block) in array(&a["blocks"], "chronicle.blocks")?.iter().enumerate() {
                block_count += 1;
                for row in codec::decode(block, 64)? {
                    if !seen.insert(i(&row["id"])) {
                        return Err("Decision inspection: duplicate archived event".into());
                    }
                    scan.event(&row, &format!("chronicle.blocks/{n}"))?;
                }
            }
            for row in array(&a["tail"], "chronicle.tail")? {
                if !seen.insert(i(&row["id"])) {
                    return Err("Decision inspection: duplicate archived event".into());
                }
                scan.event(row, "chronicle.tail")?;
            }
        }
        let mut seen = BTreeSet::new();
        for row in array(&h["events"], "setting_history.events")? {
            if !seen.insert(i(&row["id"])) {
                return Err("Decision inspection: duplicate recent event".into());
            }
            scan.event(row, "setting_history.events")?;
        }
    }
    let status = match scan.variants.len() {
        0 => "not_retained",
        1 => "found",
        _ => "conflicting_captures",
    };
    Ok(
        json!({"kind":"teros_decision_report","format_version":1,"decision_id":id,
        "completed_day":completed,"observed_day":observed,"status":status,"variants":scan.variants,
        "related_events":scan.events.into_values().collect::<Vec<_>>(),
        "coverage":{"registry_available":registry_available,"history_available":history_available,"archive_available":archive_available,"decoded_blocks":block_count,"scanned_event_captures":scan.scanned,
        "retention":"Recent registry/ring and retained major/causal chronicle only. Absence does not prove no decision or effect occurred; pending domain records and the full causal graph are not searched.",
        "validation":"Covered record/event shapes, matching event consistency and every scanned compressed block checksum. Archive cursor/index, complete causal integrity and full world invariants require validate."},
        "interpretation":"Related events retain recorded outcomes, refusals and attribution. Embedded ancestor proofs alone do not establish that this decision caused or completed an event. Conflicting decision captures remain separate; no capture is preferred or recomputed from current characters."}),
    )
}
