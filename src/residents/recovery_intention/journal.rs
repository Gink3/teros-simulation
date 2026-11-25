//! Publication and cold replay of recovery intentions. The explicit experimental
//! policy owns the current journal. Publication never overwrites the work receipt
//! or infers old intentions during load.
use super::{Book, Change, Intention, Status, Transition};
use crate::{residents::{recovery_review::{Review, MODEL}}, util::{array, i, s}};
use serde::{Deserialize, Serialize};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub format_version: i64,
    pub world: String,
    pub previous_event: i64,
    pub plan: Intention,
    pub transition: Option<Transition>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Head {
    pub intention: String,
    pub event: i64,
    pub revision: i64,
    pub status: Status,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Journal {
    pub format_version: i64,
    pub book: Book,
    /// One latest receipt per household, including a terminal one. Complete
    /// chains live in the archive, not in an ever-growing current-state map.
    pub heads: BTreeMap<String, Head>,
}

fn failure(reason: &str) -> String { format!("recovery_journal:{reason}") }
fn canonical<T: Serialize + DeserializeOwned>(record: &T) -> Result<T, String> {
    let raw = serde_json::to_value(record).map_err(|_| failure("serialization_failed"))?;
    serde_json::from_value(crate::util::canonical(&raw)).map_err(|_| failure("canonical_shape_changed"))
}
fn kind(change: Change) -> &'static str {
    match change {
        Change::Reviewed => "recovery_intention_reviewed",
        Change::Revised => "recovery_intention_revised",
        Change::Abandoned => "recovery_intention_abandoned",
        Change::Completed => "recovery_intention_completed",
    }
}
fn known_kind(k: &str) -> bool {
    k == "recovery_intention_opened" || [Change::Reviewed, Change::Revised,
        Change::Abandoned, Change::Completed].iter().any(|c| kind(*c) == k)
}

pub fn marked(row: &Value) -> bool { row["data"].get("recovery_planning").is_some() }

fn decode(row: &Value) -> Result<Envelope, String> {
    if row["data"]["recovery_planning"] != MODEL || row["domain"] != "household" {
        return Err(failure("invalid_marker_or_domain"));
    }
    let e: Envelope = serde_json::from_value(row["data"]["recovery_event"].clone())
        .map_err(|_| failure("invalid_shape"))?;
    e.plan.check().map_err(|_| failure("invalid_plan"))?;
    let d = e.transition.as_ref().map_or(&e.plan.origin.decision, |t| &t.decision);
    if e.format_version != 1 || e.world != e.plan.origin.world || e.previous_event < 0
        || e.previous_event >= i(&row["id"]) || row["subject"] != e.plan.origin.household
        || row["at"] != e.plan.last_day * crate::DAY || row["data"]["action_id"] != d["id"]
        || row["data"]["decision_id"] != d["id"]
        || row["cause"] != format!("decision/{}", s(&d["id"]))
        || row["data"]["attribution"]["actor_id"] != d["actor_id"]
        || row["data"]["attribution"]["actor_name"] != d["actor_name"]
        || row["data"]["attribution"]["group_id"] != e.plan.origin.household
    { return Err(failure("event_binding_changed")); }
    match &e.transition {
        None if e.previous_event == 0 && e.plan.revision == 0
            && e.plan.status == Status::Active && row["kind"] == "recovery_intention_opened"
            && i(&row["id"]) > i(&e.plan.origin.receipt["id"]) => {}
        Some(t) if e.previous_event > 0 && e.plan.latest_transition.as_ref() == Some(t)
            && row["kind"] == kind(t.change) => {}
        _ => return Err(failure("event_kind_or_parent_changed")),
    }
    Ok(e)
}

/// Old unmarked event meanings are unchanged; only this new marker/kind family
/// opts into the new schema. Checking an event does not replay a whole world.
pub fn event_valid(row: &Value) -> bool {
    if !marked(row) && !known_kind(s(&row["kind"])) { return true; }
    let _scope = crate::validation_profile::scope("recovery.journal.event");
    decode(row).is_ok()
}

/// Read just the indexed block/tail of an already durable parent. The entire
/// archive is never decoded to publish the next current event.
fn parent(history: &Value, id: i64) -> Result<Value, String> {
    let _scope = crate::profiling::scope("recovery.journal.parent");
    let index = history["chronicle"]["index"][id.to_string()].as_u64()
        .and_then(|n| usize::try_from(n).ok()).ok_or_else(|| failure("parent_not_durable"))?;
    let blocks = array(&history["chronicle"]["blocks"]);
    let rows = if index < blocks.len() { crate::codec::decode(&blocks[index], 64)? }
        else if index == blocks.len() { array(&history["chronicle"]["tail"]).to_vec() }
        else { return Err(failure("invalid_parent_index")); };
    let mut found = rows.into_iter().filter(|r| r["id"] == id);
    let row = found.next().ok_or_else(|| failure("missing_parent"))?;
    if found.next().is_some() || !event_valid(&row) { return Err(failure("invalid_parent")); }
    Ok(row)
}

impl Journal {
    pub fn new(world: &str) -> Self {
        Self { format_version: 1, book: Book::new(world), heads: BTreeMap::new() }
    }

    pub fn check(&self) -> Result<(), String> {
        self.book.check().map_err(|_| failure("invalid_book"))?;
        if self.format_version != 1 || self.heads.len() != self.book.last_opened.len() {
            return Err(failure("invalid_heads"));
        }
        for (household, head) in &self.heads {
            if head.event <= 0 || head.revision < 0 || head.intention.is_empty()
                || !self.book.last_opened.contains_key(household)
            { return Err(failure("invalid_head")); }
            match self.book.active.get(household) {
                Some(p) if head.intention == p.id && head.revision == p.revision
                    && head.status == Status::Active => {}
                None if head.status != Status::Active => {}
                _ => return Err(failure("head_plan_mismatch")),
            }
        }
        Ok(())
    }

    /// Explicit load/inspection gate. Comparing the persisted cursor also
    /// detects deletion of an entire chain that an event-only reader cannot
    /// distinguish from an older world which never had recovery intentions.
    pub fn check_against_history(&self, world: &Value) -> Result<(), String> {
        self.frame(world)?;
        if replay(world)? != *self { return Err(failure("current_journal_history_mismatch")); }
        Ok(())
    }

    fn frame(&self, world: &Value) -> Result<(), String> {
        self.check()?;
        if world["society"]["world"] != self.book.world
            || world["regional_graph"]["world"] != self.book.world
            || world["setting_history"]["world"] != self.book.world
            || world["rust_execution"].get("error").is_some()
        { return Err(failure("foreign_or_failed_world")); }
        Ok(())
    }

    fn verify_head(&self, world: &Value, household: &str) -> Result<(), String> {
        if let Some(h) = self.heads.get(household) {
            let e = decode(&parent(&world["setting_history"], h.event)?)?;
            if e.world != self.book.world || e.plan.id != h.intention || e.plan.revision != h.revision
                || e.plan.status != h.status || e.plan.origin.household != household
                || self.book.last_opened.get(household) != Some(&e.plan.origin.day)
                || (h.status == Status::Active && self.book.active.get(household) != Some(&e.plan))
            { return Err(failure("published_head_mismatch")); }
        }
        Ok(())
    }

    pub fn publish_open(&mut self, world: &mut Value, action: &str, day: i64) -> Result<i64, String> {
        let _scope = crate::profiling::scope("recovery.journal.open");
        self.frame(world)?;
        let p = canonical(&super::open(world, action, day).map_err(|e| failure(&format!("open_{e:?}")))?)?;
        self.verify_head(world, &p.origin.household)?;
        // Preflight insertion using only the household being changed. No book
        // or world clone is needed to establish these immutable conditions.
        if self.book.active.contains_key(&p.origin.household)
            || self.book.last_opened.get(&p.origin.household).is_some_and(|d| *d >= p.origin.day)
        { return Err(failure("opening_already_recorded")); }
        let e = Envelope { format_version: 1, world: self.book.world.clone(), previous_event: 0,
            plan: p.clone(), transition: None };
        let id = publish(world, &e)?;
        self.book.insert(p.clone()).map_err(|_| failure("post_publication_book_error"))?;
        self.heads.insert(p.origin.household.clone(), Head { intention: p.id, event: id, revision: 0, status: Status::Active });
        Ok(id)
    }

    pub fn publish_review(&mut self, world: &mut Value, household: &str, review: &Review,
        decision: &Value, expected_revision: i64) -> Result<i64, String>
    {
        let _scope = crate::profiling::scope("recovery.journal.review");
        self.frame(world)?; self.verify_head(world, household)?;
        let current = self.book.active.get(household).ok_or_else(|| failure("no_active_intention"))?;
        let (next, t) = current.reconsider(world, review, decision, expected_revision)
            .map_err(|e| failure(&format!("review_{e:?}")))?;
        self.publish_link(world, next, t)
    }

    pub fn publish_completion(&mut self, world: &mut Value, household: &str,
        decision: &Value, expected_revision: i64) -> Result<i64, String>
    {
        let _scope = crate::profiling::scope("recovery.journal.complete");
        self.frame(world)?; self.verify_head(world, household)?;
        let current = self.book.active.get(household).ok_or_else(|| failure("no_active_intention"))?;
        let (next, t) = current.complete(world, decision, expected_revision)
            .map_err(|e| failure(&format!("completion_{e:?}")))?;
        self.publish_link(world, next, t)
    }

    fn publish_link(&mut self, world: &mut Value, next: Intention, t: Transition) -> Result<i64, String> {
        let h = next.origin.household.clone();
        let e = canonical(&Envelope { format_version: 1, world: self.book.world.clone(),
            previous_event: self.heads[&h].event, plan: next, transition: Some(t) })?;
        let id = publish(world, &e)?;
        self.book.apply(&e.plan, e.transition.as_ref().unwrap()).map_err(|_| failure("post_publication_book_error"))?;
        self.heads.insert(h, Head { intention: e.plan.id, event: id, revision: e.plan.revision, status: e.plan.status });
        Ok(id)
    }
}

fn publish(world: &mut Value, e: &Envelope) -> Result<i64, String> {
    let d = e.transition.as_ref().map_or(&e.plan.origin.decision, |t| &t.decision);
    if !crate::util::same(&world["society"]["decisions"][s(&d["id"])], d) { return Err(failure("decision_changed")); }
    let event_kind = e.transition.as_ref().map_or("recovery_intention_opened", |t| kind(t.change));
    let chunk = world["society"]["frontier"]["parties"][&e.plan.origin.household]["chunk"].clone();
    let sequence = world["setting_history"]["sequence"].as_i64()
        .filter(|n| (0..9_000_000_000_000_000).contains(n)).ok_or_else(|| failure("invalid_sequence"))?;
    let mut prospective = json!({"id":sequence+1,"at":e.plan.last_day*crate::DAY,"domain":"household",
        "kind":event_kind,"subject":e.plan.origin.household,"cause":format!("decision/{}",s(&d["id"])),
        "location":chunk,"data":{"action_id":d["id"],"decision_id":d["id"],
            "attribution":{"actor_id":d["actor_id"],"actor_name":d["actor_name"],"group_id":e.plan.origin.household},
            "recovery_planning":MODEL,"recovery_event":e}});
    if d.get("recovery_review").is_some() { prospective["data"]["recovery_choice"] = json!(MODEL); }
    if !crate::history::valid_event(&prospective, e.plan.last_day*crate::DAY, sequence+1) {
        return Err(failure("invalid_publication"));
    }
    if world["setting_history"].get("recovery_model").is_some_and(|v| v != MODEL) {
        return Err(failure("unsupported_history_model"));
    }
    world["setting_history"]["recovery_model"] = json!(MODEL);
    // An annotation of the real choice, not another action. In particular this
    // must NOT replace committed_actions[decision] with the journal receipt.
    let id = crate::history::record(world, "household", event_kind, &e.plan.origin.household,
        json!({"action_id":d["id"],"recovery_planning":MODEL,"recovery_event":e}),
        e.plan.last_day, &format!("decision/{}", s(&d["id"])), chunk);
    if id <= 0 || world["rust_execution"].get("error").is_some() {
        // Follow the existing history failure channel: the journal is unchanged
        // and the failed world is not a valid checkpoint. No rollback claim.
        return Err(failure("history_publication_failed"));
    }
    Ok(id)
}

// Called only after replay's strict history validation, while that same history
// remains immutably borrowed. Compact index ranges establish a bounded traversal;
// they are not a substitute for validating the archive or its named evidence.
fn ordered_blocks(history: &Value) -> Option<Vec<usize>> {
    let archive = &history["chronicle"];
    let blocks = archive["blocks"].as_array()?;
    let index = archive["index"].as_object()?;
    let mut ranges = vec![None::<(i64, i64)>; blocks.len() + 1];
    for (id, position) in index {
        let id = id.parse::<i64>().ok()?;
        let position = usize::try_from(position.as_u64()?).ok()?;
        let range = ranges.get_mut(position)?;
        *range = Some(match *range {
            Some((first, last)) => (first.min(id), last.max(id)),
            None => (id, id),
        });
    }
    let mut order: Vec<_> = ranges.into_iter().enumerate()
        .filter_map(|(position, range)| range.map(|(first, last)| (first, last, position)))
        .collect();
    order.sort_unstable_by_key(|range| range.0);
    // Valid archives can interleave IDs across blocks. Preserve their accepted
    // meaning with the reference collector rather than rejecting or reordering.
    if order.windows(2).any(|pair| pair[0].1 >= pair[1].0) { return None; }
    Some(order.into_iter().map(|range| range.2).collect())
}

pub(crate) fn visit_replay_rows(history: &Value, mut visit: impl FnMut(&Value) -> Result<(), String>) -> Result<(), String> {
    visit_selected_rows(history, false, &mut visit)
}

/// Same accepted traversal/precedence, but blocks independently proved to have
/// no aid markers need no second decode. Requires complete history validation
/// in this same immutable borrow; lack of proof always uses the full visitor.
pub(crate) fn visit_aid_replay_rows(history: &Value, mut visit: impl FnMut(&Value) -> Result<(), String>) -> Result<(), String> {
    visit_selected_rows(history, true, &mut visit)
}

fn visit_selected_rows(history: &Value, aid_only: bool, mut visit: impl FnMut(&Value) -> Result<(), String>) -> Result<(), String> {
    let Some(order) = ordered_blocks(history) else {
        for row in crate::chronicle::rows(history)? { visit(&row)?; }
        return Ok(());
    };
    let archive = &history["chronicle"];
    let request_context=crate::residents::food_aid::requests::policy::proof_context(history);
    let aid_context=request_context.as_ref().or_else(||history.get("food_aid_model"));
    let blocks = array(&archive["blocks"]);
    let mut recent = array(&history["events"]).iter().peekable();
    for position in order {
        let absent = if aid_only {
            blocks.get(position).and_then(|block| crate::validation_reuse::event_candidate(
                block, history.get("recovery_model").map(|_| crate::residents::recovery_review::MODEL),
                aid_context))
                .and_then(|key| crate::validation_reuse::aid_free_events(&key))
        } else { None };
        if let Some(headers) = absent {
            // Even an aid-tagged recent duplicate must remain shadowed by its
            // archived ordinary row. Exact IDs also preserve gaps/interleaving
            // with recent-only receipts; a min/max range is insufficient.
            for header in headers.iter() {
                while recent.peek().is_some_and(|next| i(&next["id"]) < header.id) {
                    visit(recent.next().unwrap())?;
                }
                if recent.peek().is_some_and(|next| i(&next["id"]) == header.id) { recent.next(); }
            }
            crate::profiling::counts(||[("food_aid.replay.skipped_blocks",1),
                ("food_aid.replay.skipped_rows",headers.len() as u64)]);
            continue;
        }
        let mut rows = if position == blocks.len() { array(&archive["tail"]).to_vec() }
            else { crate::codec::decode(&blocks[position], 64)? };
        rows.sort_unstable_by_key(|row| i(&row["id"]));
        for row in rows {
            let id = i(&row["id"]);
            while recent.peek().is_some_and(|next| i(&next["id"]) < id) {
                visit(recent.next().unwrap())?;
            }
            // The ordinary collector gives the archived version precedence.
            if recent.peek().is_some_and(|next| i(&next["id"]) == id) { recent.next(); }
            visit(&row)?;
        }
    }
    for row in recent { visit(row)?; }
    Ok(())
}

/// Explicit cold reader, never a load-time upgrade or hot choice operation.
/// Retained source facts are attribution/consistency witnesses, not permission.
pub fn replay(world: &Value) -> Result<Journal, String> {
    let _scope = crate::profiling::scope("recovery.journal.replay");
    let st = &world["society"]; let h = &world["setting_history"];
    let mut journal = Journal::new(s(&st["world"]));
    journal.frame(world)?;
    let graph = &world["regional_graph"];
    let mut day = graph["simulation_day"].as_i64().filter(|d| (0..=1_000_000).contains(d))
        .ok_or_else(|| failure("invalid_clock"))?;
    if let Some(work) = graph.get("day_work") {
        let next = work["day"].as_i64().filter(|d| *d == day+1 && *d <= 1_000_000)
            .ok_or_else(|| failure("invalid_clock"))?;
        if !crate::util::whole(&work["stage"],0,26) || !crate::util::whole(&work["version"],1,17) {
            return Err(failure("invalid_clock"));
        }
        day = next;
    }
    let errors = crate::history::validate(h, day * crate::DAY);
    if !errors.is_empty() { return Err(failure(&format!("invalid_history:{errors:?}"))); }
    visit_replay_rows(h, |row| {
        if let Some(e) = crate::residents::recovery_planning::trace::tree_error(&row["data"], Some(st)) {
            return Err(e);
        }
        if !marked(row) && !known_kind(s(&row["kind"])) { return Ok(()); }
        let e = decode(&row)?;
        let household = &e.plan.origin.household;
        let author = &st["people"][&e.plan.origin.author_id];
        if e.world != journal.book.world || author["id"] != e.plan.origin.author_id
            || author["name"] != e.plan.origin.author_name
        { return Err(failure("foreign_origin")); }
        if let Some(t) = &e.transition {
            if t.review.check_in_world(st, &t.decision).is_err() { return Err(failure("foreign_review")); }
            let head = journal.heads.get(household).ok_or_else(|| failure("missing_opening"))?;
            if head.event != e.previous_event || head.intention != e.plan.id {
                return Err(failure("broken_parent_link"));
            }
            journal.book.apply(&e.plan, t).map_err(|_| failure("broken_revision_link"))?;
        } else {
            journal.book.insert(e.plan.clone()).map_err(|_| failure("duplicate_or_overlapping_opening"))?;
        }
        journal.heads.insert(household.clone(), Head { intention: e.plan.id, event: i(&row["id"]),
            revision: e.plan.revision, status: e.plan.status });
        Ok(())
    })?;
    journal.check()?;
    Ok(journal)
}
