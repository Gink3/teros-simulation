//! Indexed retained-event ancestry. Recorded links are evidence, not inferred causes.
use crate::{
    codec, history,
    util::{canonical, i, s, whole},
    Result,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

struct Reader<'a> {
    archive: Option<&'a Value>,
    recent: BTreeMap<i64, &'a Value>,
    now: i64,
    sequence: i64,
    cache: Option<(usize, Vec<Value>)>,
    decoded: BTreeSet<usize>,
    decode_calls: usize,
    tail_checked: bool,
}
impl<'a> Reader<'a> {
    fn new(history: &'a Value, now: i64) -> Result<Self> {
        if !history.is_object() || !whole(&history["sequence"], 0, i64::MAX) {
            return Err("Event inspection: invalid history header".into());
        }
        let sequence = i(&history["sequence"]);
        let mut recent = BTreeMap::new();
        let rows = history["events"]
            .as_array()
            .ok_or("Event inspection: events must be an array")?;
        for row in rows {
            if !history::valid_event(row, now, sequence)
                || recent.insert(i(&row["id"]), row).is_some()
            {
                return Err("Event inspection: invalid or duplicate recent event".into());
            }
        }
        let archive = history.get("chronicle").filter(|v| !v.is_null());
        if let Some(a) = archive {
            if !a.is_object() || a["version"] != 1 {
                return Err("Event inspection: unsupported chronicle version/shape".into());
            }
            if !a["blocks"].is_array()
                || !a["tail"].is_array()
                || !a["index"].is_object()
                || !whole(&a["count"], 0, sequence)
                || a["index"].as_object().unwrap().len() != i(&a["count"]) as usize
                || !whole(&a["first_sequence"], 1, sequence.saturating_add(1))
                || !whole(&a["started_at"], 0, now)
                || a["through_sequence"] != history["sequence"]
                || a["tail"].as_array().unwrap().len() >= 64
                || !whole(&a["tail_bytes"], 0, codec::MAX_BLOCK_BYTES as i64)
            {
                return Err("Event inspection: invalid chronicle header/index shape".into());
            }
        }
        Ok(Self {
            archive,
            recent,
            now,
            sequence,
            cache: None,
            decoded: BTreeSet::new(),
            decode_calls: 0,
            tail_checked: false,
        })
    }
    fn check_rows(&self, rows: &[Value], position: usize) -> Result<()> {
        let index = &self.archive.unwrap()["index"];
        let mut seen = BTreeSet::new();
        for row in rows {
            let id = i(&row["id"]);
            if !history::valid_event(row, self.now, self.sequence)
                || !seen.insert(id)
                || !whole(&index[id.to_string()], position as i64, position as i64)
            {
                return Err(
                    "Event inspection: invalid, duplicate or misindexed selected archive event"
                        .into(),
                );
            }
        }
        Ok(())
    }
    fn archived(&mut self, id: i64) -> Result<Option<(Value, String)>> {
        let Some(a) = self.archive else {
            return Ok(None);
        };
        let Some(value) = a["index"].get(id.to_string()) else {
            return Ok(None);
        };
        let blocks = a["blocks"].as_array().unwrap();
        if !whole(value, 0, blocks.len() as i64) {
            return Err("Event inspection: archive index exceeds blocks".into());
        }
        let position = i(value) as usize;
        let row = if position == blocks.len() {
            let rows = a["tail"].as_array().unwrap();
            if !self.tail_checked {
                self.check_rows(rows, position)?;
                if rows.iter().map(|v| codec::text(v).len()).sum::<usize>()
                    != i(&a["tail_bytes"]) as usize
                {
                    return Err("Event inspection: tail byte count mismatch".into());
                }
                self.tail_checked = true;
            }
            rows.iter().find(|row| i(&row["id"]) == id)
        } else {
            if self.cache.as_ref().map(|v| v.0) != Some(position) {
                let rows = codec::decode(&blocks[position], 64)?;
                self.check_rows(&rows, position)?;
                self.decoded.insert(position);
                self.decode_calls += 1;
                self.cache = Some((position, rows));
            }
            self.cache
                .as_ref()
                .unwrap()
                .1
                .iter()
                .find(|row| i(&row["id"]) == id)
        };
        let row = row.ok_or("Event inspection: index points to a missing event")?;
        Ok(Some((
            row.clone(),
            if position == blocks.len() {
                "chronicle.tail".into()
            } else {
                format!("chronicle.blocks/{position}")
            },
        )))
    }
    fn get(&mut self, id: i64) -> Result<Option<Value>> {
        let recent = self.recent.get(&id).copied();
        let archived = self.archived(id)?;
        if let Some((row, origin)) = archived {
            let mut sources = vec![origin];
            if let Some(recent) = recent {
                fn body(v: &Value) -> Value {
                    let mut v = canonical(v);
                    v["data"]
                        .as_object_mut()
                        .unwrap()
                        .remove("archive_evidence");
                    v
                }
                if body(&row) != body(recent) {
                    return Err(format!(
                        "Event inspection: conflicting captures of event {id}"
                    ));
                }
                sources.push("setting_history.events".into());
            }
            return Ok(Some(json!({"event":canonical(&row),"sources":sources})));
        }
        if let Some(row) = recent {
            if self
                .archive
                .is_some_and(|a| id >= i(&a["first_sequence"]) && crate::chronicle::major(row))
            {
                return Err("Event inspection: major recent event missing durable index".into());
            }
            return Ok(Some(
                json!({"event":canonical(row),"sources":["setting_history.events"]}),
            ));
        }
        Ok(None)
    }
    fn coverage(&self) -> Value {
        let total = self
            .archive
            .map_or(0, |a| a["blocks"].as_array().unwrap().len());
        json!({"history_available":true,"archive_available":self.archive.is_some(),"sequence":self.sequence,
            "recent_rows_checked":self.recent.len(),"archive_blocks_total":total,"decoded_blocks":self.decoded,
            "block_decode_calls":self.decode_calls,"unvisited_archive_blocks":total-self.decoded.len(),"tail_checked":self.tail_checked,
            "scope":"Validates recent event shapes, archive header and only selected indexed blocks/tail. Unvisited blocks, orphan unindexed rows, full causal integrity and world invariants require validate. At most one decoded block is cached; selected ancestor records are retained for the report."})
    }
}
fn history_id(reference: &str) -> Result<i64> {
    reference
        .strip_prefix("history/")
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("Event inspection: malformed history cause {reference}"))
}
/// Follow explicit history parents iteratively without an arbitrary depth cutoff.
/// Decision leaves link to the separate captured-decision inspector.
pub fn report(world: &Value, id: i64) -> Result<Value> {
    if id <= 0 {
        return Err("Event inspection requires a positive event ID".into());
    }
    if world["kind"] != "teros_setting_export"
        || !whole(&world["regional_graph"]["simulation_day"], 0, 1_000_000)
    {
        return Err("Event inspection requires a setting export with a valid completed day".into());
    }
    let errors = crate::scheduler::cursor_errors(world);
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let completed = &world["regional_graph"]["simulation_day"];
    let observed = world["regional_graph"]
        .get("day_work")
        .map(|v| i(&v["day"]))
        .unwrap_or(i(completed));
    let Some(history) = world.get("setting_history") else {
        return Ok(
            json!({"kind":"teros_event_report","format_version":1,"event_id":id,"status":"history_unavailable","completed_day":completed,"observed_day":observed,"nodes":[],"edges":[],"coverage":{"history_available":false}}),
        );
    };
    let mut reader = Reader::new(history, observed * crate::DAY)?;
    let mut current = id;
    let mut seen = BTreeSet::new();
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut decision_refs = BTreeSet::new();
    let mut status = "found";
    let mut declared_missing_by = None;
    loop {
        if !seen.insert(current) {
            return Err("Event inspection: cyclic retained history causes".into());
        }
        let node_id = format!("history/{current}");
        let Some(capture) = reader.get(current)? else {
            if current == id {
                status = "not_retained";
            }
            nodes.push(json!({"id":node_id,"kind":"event","status":"not_retained","declared_unresolved_by":declared_missing_by,
                "reason":if current>reader.sequence{"outside recorded sequence"}else{"not in durable index or recent ring; unindexed blocks not searched"}}));
            break;
        };
        let event = &capture["event"];
        let cause = s(&event["cause"]).to_owned();
        // Attribution references are separate from the event's causal chain.
        if let Some(reference) = event["data"]["decision_id"]
            .as_str()
            .filter(|v| !v.is_empty())
        {
            decision_refs.insert(reference.to_owned());
            edges.push(json!({"from":node_id,"to":format!("decision/{reference}"),"kind":"recorded_decision_attribution"}));
        }
        for reference in crate::util::array(&event["data"]["parent_decision_ids"])
            .iter()
            .filter_map(Value::as_str)
            .filter(|v| !v.is_empty())
        {
            decision_refs.insert(reference.to_owned());
            edges.push(json!({"from":node_id,"to":format!("decision/{reference}"),"kind":"recorded_parent_decision_reference"}));
        }
        let unresolved = crate::util::array(&event["data"]["archive_evidence"]["unresolved"])
            .iter()
            .any(|r| r == &cause);
        nodes.push(json!({"id":node_id,"kind":"event","status":"retained","capture":capture}));
        if cause.starts_with("history/") {
            let parent = history_id(&cause)?;
            edges.push(json!({"from":node_id,"to":format!("history/{parent}"),"kind":"recorded_history_cause","reference":cause}));
            declared_missing_by = if unresolved { Some(current) } else { None };
            current = parent;
        } else if let Some(decision) = cause.strip_prefix("decision/") {
            if decision.is_empty() {
                return Err("Event inspection: empty decision cause".into());
            }
            let leaf = format!("decision/{decision}");
            decision_refs.insert(decision.to_owned());
            edges.push(json!({"from":node_id,"to":leaf,"kind":"recorded_decision_cause","reference":cause}));
            break;
        } else {
            let leaf = format!("declared_cause/{current}");
            nodes.push(json!({"id":leaf,"kind":if cause.is_empty(){"unspecified_cause"}else{"declared_process"},"value":cause}));
            edges.push(json!({"from":node_id,"to":leaf,"kind":"recorded_cause_text"}));
            break;
        }
    }
    for reference in decision_refs {
        nodes.push(json!({"id":format!("decision/{reference}"),"kind":"decision_reference","decision_id":reference,"status":"not_resolved_in_this_report","inspection_mode":"decision"}));
    }
    Ok(
        json!({"kind":"teros_event_report","format_version":1,"event_id":id,"status":status,"completed_day":completed,"observed_day":observed,
        "nodes":nodes,"edges":edges,"coverage":reader.coverage(),
        "interpretation":"Edges point from a recorded event to its recorded cause. This is retained ancestor evidence, not a reconstructed causal model or proof of causation. Captured attribution/effects are preserved; current residents are never substituted. Decision attribution/parent references are links, not causal claims, and can be inspected separately. Descendants and implicit references are not expanded."}),
    )
}
