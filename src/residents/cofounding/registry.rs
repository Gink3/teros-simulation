//! Exclusive household commitments and retained named agreement transitions.
//! No generation policy or scheduler activation is provided by this draft API.
use super::{Agreement, Proposal, ADULT_DAYS};
use crate::util::{array, i, s};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndReason { Withdrawal, Cancelled, Stale }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status { Pending, Consented, Refused, Withdrawn, Cancelled, Stale, Founded }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub day: i64,
    pub decision: Value,
    pub work: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ending {
    pub reason: EndReason,
    pub evidence: Evidence,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub agreement: Agreement,
    pub opening: Evidence,
    pub ending: Option<Ending>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub camp: Option<super::camp::Camp>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub foundation: Option<super::foundation::Foundation>,
}

impl Entry {
    pub fn status(&self) -> Status {
        if self.foundation.is_some(){return Status::Founded;}
        if let Some(ending) = &self.ending {
            return match ending.reason {
                EndReason::Withdrawal => Status::Withdrawn,
                EndReason::Cancelled => Status::Cancelled,
                EndReason::Stale => Status::Stale,
            };
        }
        if self.agreement.responses.values().any(|r| r.votes.iter().any(|v| !v.accepts)) {
            Status::Refused
        } else if self.agreement.consent_complete() {
            Status::Consented
        } else {
            Status::Pending
        }
    }

    fn open(&self) -> bool { matches!(self.status(), Status::Pending | Status::Consented) }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registry {
    pub version: u32,
    pub world: String,
    pub seed: i64,
    pub started_day: i64,
    pub records: BTreeMap<String, Entry>,
    /// Strictly checked address index of accepted, still-open commitments.
    /// Unanswered invitations never reserve another household.
    pub commitments: BTreeMap<String, String>,
}

fn fail<T>(reason: &str) -> Result<T, String> { Err(format!("cofounding_registry:{reason}")) }

fn compact(mut decision: Value) -> Value {
    if let Some(fields) = decision.as_object_mut() { fields.remove("known"); }
    decision
}

pub(super) fn proof_valid(proof: &Evidence, proposal: &Proposal, kind: &str) -> bool {
    proof_valid_with(proof,proposal,kind,&super::proposal_json::Expected::new(proposal))
}
pub(super) fn proof_valid_with(proof: &Evidence, proposal: &Proposal, kind: &str,
    expected: &super::proposal_json::Expected<'_>) -> bool {
    let decision = &proof.decision;
    let action = s(&decision["id"]);
    let household = s(&decision["group_id"]);
    let Some(roster) = proposal.households.get(household) else { return false; };
    let workers = array(&decision["member_ids"]);
    let mut seen = BTreeSet::new();
    proof.day >= proposal.issued_day && !action.is_empty()
        && decision["day"] == proof.day && decision["accepted"] == true
        && decision["action"] == kind && decision["chosen"] == kind
        && !s(&decision["actor_name"]).is_empty()
        && expected.matches(proposal, &decision["cofounding_context"]["proposal"])
        && proof.work["kind"] == kind && proof.work["location"] == household
        && proof.work["workers"] == decision["member_ids"]
        && !workers.is_empty() && workers.iter().all(|id|
            id.as_str().is_some_and(|id| roster.adults.iter().any(|adult| adult == id))
                && seen.insert(s(id)))
        && workers.iter().any(|id| *id == decision["actor_id"])
}

pub(super) fn current_proof(state: &Value, graph: &Value, proposal: &Proposal,
    kind: &str, action: &str, day: i64) -> Result<Evidence, String>
{
    let decision = &state["decisions"][action];
    let labor = &state["labor"];
    let proof = Evidence { day, decision:compact(decision.clone()), work:labor["actions"][action].clone() };
    if i(&graph["simulation_day"]) != day - 1 || decision["id"] != action
        || !proof_valid(&proof, proposal, kind) || labor["day"] != day
        || decision["actor_name"] != state["people"][s(&decision["actor_id"])]["name"]
        || array(&decision["member_ids"]).iter().any(|id| {
            let person = &state["people"][s(id)];
            person["alive"] != true || person["location"] != decision["group_id"]
                || person["household_id"] != decision["group_id"]
                || day.saturating_sub(i(&person["born_day"])) < ADULT_DAYS
                || labor["claims"][s(id)] != action
        })
    { return fail("missing_named_work_decision"); }
    Ok(proof)
}

impl Registry {
    pub fn new(world: &str, seed: i64, started_day: i64) -> Result<Self, String> {
        if world.is_empty() || started_day < 0 { return fail("invalid_start_day"); }
        Ok(Self { version:1, world:world.into(), seed, started_day, records:BTreeMap::new(), commitments:BTreeMap::new() })
    }

    pub(super) fn matches(&self, state: &Value, graph: &Value) -> bool {
        state["world"] == self.world && graph["world"] == self.world && i(&state["seed"]) == self.seed
    }

    fn derive_commitments(&self) -> Result<BTreeMap<String,String>, String> {
        let mut result = BTreeMap::new();
        for (id, entry) in &self.records {
            if !entry.open() { continue; }
            for (household, response) in &entry.agreement.responses {
                if response.votes.iter().all(|v| v.accepts)
                    && result.insert(household.clone(),id.clone()).is_some()
                { return fail("competing_commitments"); }
            }
        }
        Ok(result)
    }

    /// Validate history against a caller-supplied world-day boundary, not a
    /// persisted validity flag. Stale proposals can remain recorded, but cannot
    /// execute more consent or construction without current authority.
    pub fn valid(&self, through_day: i64) -> bool {
        if self.version != 1 || self.world.is_empty() || self.started_day < 0 || self.started_day > through_day { return false; }
        let mut actions = BTreeSet::new();
        let mut workdays = BTreeSet::new();
        let mut ballots: BTreeMap<&str,Vec<(i64,i64)>> = BTreeMap::new();
        for (id, entry) in &self.records {
            let proposal = &entry.agreement.proposal;
            let expected = super::proposal_json::Expected::new(proposal);
            if id != &proposal.id || proposal.seed != self.seed || !entry.agreement.valid_with(&expected) || proposal.issued_day < self.started_day
                || proposal.issued_day > through_day || entry.opening.day != proposal.issued_day
                || !proof_valid_with(&entry.opening, proposal, "cofounding_propose", &expected)
                || (entry.opening.decision["cofounding_context"].get("invitation_choice").is_some()
                    && !super::policy::invitation_valid(&entry.opening.decision,proposal))
                || entry.opening.decision["group_id"] != proposal.proposer
                || !actions.insert(s(&entry.opening.decision["id"]))
                || array(&entry.opening.work["workers"]).iter()
                    .any(|person| !workdays.insert((s(person),entry.opening.day)))
            { return false; }
            let mut last_day = entry.opening.day;
            for response in entry.agreement.responses.values() {
                if response.day > through_day || !actions.insert(s(&response.decision["id"])) { return false; }
                if array(&response.work["workers"]).iter()
                    .any(|person| !workdays.insert((s(person),response.day))) { return false; }
                for vote in &response.votes {
                    ballots.entry(&vote.person_id).or_default().push((response.day,vote.counter));
                }
                last_day = last_day.max(response.day);
            }
            if let Some(camp) = &entry.camp {
                if !camp.valid_with(entry,through_day,&expected) || camp.started.day < last_day { return false; }
                for proof in camp.proofs() {
                    if !actions.insert(s(&proof.decision["id"]))
                        || array(&proof.work["workers"]).iter()
                            .any(|person| !workdays.insert((s(person),proof.day)))
                    { return false; }
                    last_day=last_day.max(proof.day);
                }
            }
            if let Some(foundation)=&entry.foundation {
                if entry.ending.is_some() || !foundation.valid_with(entry,through_day,&expected)
                    || foundation.evidence.day<last_day || !actions.insert(s(&foundation.evidence.decision["id"]))
                    || array(&foundation.evidence.work["workers"]).iter().any(|person|
                        !workdays.insert((s(person),foundation.evidence.day))) {return false;}
            }
            if let Some(ending) = &entry.ending {
                if entry.agreement.responses.values().any(|r| r.votes.iter().any(|v| !v.accepts)) { return false; }
                let proof = &ending.evidence;
                let household = s(&proof.decision["group_id"]);
                let kind = match ending.reason {
                    EndReason::Withdrawal => "cofounding_withdraw",
                    EndReason::Cancelled => "cofounding_cancel",
                    EndReason::Stale => "cofounding_reconsider",
                };
                if proof.day < last_day || proof.day > through_day
                    || !proof_valid_with(proof,proposal,kind,&expected) || !actions.insert(s(&proof.decision["id"]))
                    || array(&proof.work["workers"]).iter()
                        .any(|person| !workdays.insert((s(person),proof.day)))
                    || (ending.reason == EndReason::Cancelled && household != proposal.proposer)
                    || (ending.reason == EndReason::Withdrawal
                        && !entry.agreement.responses.get(household).is_some_and(|r| r.votes.iter().all(|v| v.accepts)))
                { return false; }
            }
        }
        for votes in ballots.values_mut() {
            votes.sort_unstable();
            if votes.windows(2).any(|pair| pair[0].1 >= pair[1].1) { return false; }
        }
        self.derive_commitments().is_ok_and(|derived| derived == self.commitments)
    }

    pub fn register(&mut self, state: &Value, graph: &Value, proposal: Proposal,
        action: &str, day: i64) -> Result<(), String>
    {
        if !self.matches(state,graph) || !self.valid(day) { return fail("invalid_registry"); }
        if self.records.contains_key(&proposal.id) { return fail("duplicate_proposal"); }
        if !proposal.current(state,graph,day) || proposal.issued_day != day
            || day < self.started_day { return fail("stale_proposal"); }
        if proposal.households.keys().any(|id| self.commitments.contains_key(id)) {
            return fail("household_committed");
        }
        let opening = current_proof(state,graph,&proposal,"cofounding_propose",action,day)?;
        if opening.decision["group_id"] != proposal.proposer { return fail("not_proposer"); }
        if opening.decision["cofounding_context"].get("invitation_choice").is_some() {
            let counter=opening.decision["cofounding_context"]["invitation_choice"]["counter"].as_i64();
            if !super::policy::invitation_valid(&opening.decision,&proposal)
                || counter.and_then(|n|n.checked_add(1)) != state["people"][s(&opening.decision["actor_id"])]["decision_counter"].as_i64() {
                return fail("invalid_invitation_decision");
            }
        }
        if self.action_used(action) { return fail("action_replayed"); }
        self.records.insert(proposal.id.clone(),Entry { agreement:Agreement::new(proposal), opening, ending:None, camp:None, foundation:None });
        Ok(())
    }

    pub(super) fn action_used(&self, action: &str) -> bool {
        self.records.values().any(|entry| entry.opening.decision["id"] == action
            || entry.agreement.responses.values().any(|r| r.decision["id"] == action)
            || entry.ending.as_ref().is_some_and(|end| end.evidence.decision["id"] == action)
            || entry.camp.as_ref().is_some_and(|camp| camp.proofs().iter().any(|p| p.decision["id"] == action))
            || entry.foundation.as_ref().is_some_and(|f| f.evidence.decision["id"] == action))
    }

    pub fn respond(&mut self, state: &mut Value, graph: &Value, id: &str,
        household: &str, action: &str, day: i64) -> Result<bool, String>
    {
        if !self.matches(state,graph) || !self.valid(day) { return fail("invalid_registry"); }
        if self.action_used(action) { return fail("action_replayed"); }
        if self.commitments.get(household).is_some_and(|old| old != id) { return fail("household_committed"); }
        let entry = self.records.get_mut(id).ok_or("cofounding_registry:missing_proposal")?;
        if !entry.open() { return fail("closed_proposal"); }
        let accepted = entry.agreement.respond(state,graph,household,action,day)?;
        // Consent refusal closes this invitation and releases all earlier
        // commitments as a consequence of that actual named ballot.
        if !accepted {
            self.commitments.retain(|_, proposal| proposal != id);
        } else {
            self.commitments.insert(household.into(),id.into());
        }
        Ok(accepted)
    }

    pub fn end(&mut self, state: &Value, graph: &Value, id: &str,
        reason: EndReason, action: &str, day: i64) -> Result<(), String>
    {
        if !self.matches(state,graph) || !self.valid(day) { return fail("invalid_registry"); }
        if self.action_used(action) { return fail("action_replayed"); }
        let entry = self.records.get(id).ok_or("cofounding_registry:missing_proposal")?;
        if !entry.open() { return fail("closed_proposal"); }
        if entry.camp.is_some() { return fail("active_camp_requires_property_release"); }
        let kind = match reason {
            EndReason::Withdrawal => "cofounding_withdraw",
            EndReason::Cancelled => "cofounding_cancel",
            EndReason::Stale => "cofounding_reconsider",
        };
        let proof = current_proof(state,graph,&entry.agreement.proposal,kind,action,day)?;
        let household = s(&proof.decision["group_id"]);
        if (reason == EndReason::Cancelled && household != entry.agreement.proposal.proposer)
            || (reason == EndReason::Withdrawal && !entry.agreement.responses.get(household)
                .is_some_and(|r| r.votes.iter().all(|v| v.accepts)))
            || (reason == EndReason::Stale && entry.agreement.proposal.current(state,graph,day))
        { return fail("ending_not_authorized"); }
        self.records.get_mut(id).unwrap().ending = Some(Ending { reason, evidence:proof });
        self.commitments.retain(|_, proposal| proposal != id);
        Ok(())
    }
}

const STORAGE: &str = "cofounding_drafts";

/// Install empty draft storage at a completed boundary. This is deliberately
/// not a policy activation: draft storage alone offers no co-founding actions.
pub fn initialize_drafts(world: &mut Value) -> Result<(), String> {
    let graph = &world["regional_graph"];
    let state = &world["society"];
    let day = i(&graph["simulation_day"]);
    if graph.get("day_work").is_some() { return fail("partial_day_initialization"); }
    if state["frontier"][STORAGE].is_object() {
        load(state,graph,day)?;
        return Ok(());
    }
    if state["frontier"].get(STORAGE).is_some() { return fail("invalid_registry"); }
    if !state["frontier"]["parties"].is_object() || state["world"] != graph["world"] {
        return fail("missing_households");
    }
    let book = Registry::new(s(&graph["world"]),i(&state["seed"]),day)?;
    store(world,serde_json::to_value(book).map_err(|e| e.to_string())?);
    Ok(())
}

fn decode(state: &Value) -> Result<Registry, String> {
    let _scope = crate::profiling::scope("cofounding.registry.decode");
    Registry::deserialize(&state["frontier"][STORAGE])
        .map_err(|e| format!("cofounding_registry:invalid_storage:{e}"))
}
fn validate_current(book: &Registry, state: &Value, graph: &Value, through_day: i64) -> Result<(), String> {
    crate::profiling::counts(|| [("cofounding.registry.records_examined", book.records.len() as u64)]);
    let _scope = crate::profiling::scope("cofounding.registry.validate");
    if !book.matches(state,graph) || !book.valid(through_day) { return fail("invalid_registry"); }
    let mut resource_errors=super::camp::resource_errors(state,book);
    resource_errors.extend(super::foundation::world_errors(state,graph,book));
    if !resource_errors.is_empty(){return Err(resource_errors.join("; "));}
    Ok(())
}
pub fn load(state: &Value, graph: &Value, through_day: i64) -> Result<Registry, String> {
    let _profile_scope = crate::profiling::scope("cofounding.registry.load");
    // Public transactions/reference callers always decode actual current JSON.
    let book = decode(state)?;
    validate_current(&book,state,graph,through_day)?;
    Ok(book)
}

pub(crate) use super::parsed_pass::Pass as ParsedPass;
enum ReadBook { Owned(Registry), Shared(std::rc::Rc<Registry>) }
impl ReadBook {
    fn book(&self) -> &Registry { match self { Self::Owned(book)=>book, Self::Shared(book)=>book } }
}
/// Only readonly query code uses this callback. Data reuse ends with the closed
/// frontier pass; every current validation still executes before each callback.
pub(crate) fn with_read<T>(state: &Value, graph: &Value, through_day: i64,
    read: impl FnOnce(&Registry) -> Result<T,String>) -> Result<T,String>
{
    let book = {
        let _scope = crate::profiling::scope("cofounding.registry.load");
        let book = if let Some(book) = super::parsed_pass::get(state,graph) {
            crate::profiling::counts(|| [("cofounding.registry.scoped_hits",1),
                ("cofounding.registry.scoped_reused_records",book.records.len() as u64)]);
            ReadBook::Shared(book)
        } else {
            let decoded = decode(state)?;
            match super::parsed_pass::remember(state,graph,decoded) {
                Ok(book)=>{crate::profiling::counts(|| [("cofounding.registry.scoped_stores",1)]);ReadBook::Shared(book)},
                Err(book)=>ReadBook::Owned(book),
            }
        };
        validate_current(book.book(),state,graph,through_day)?;
        book
    };
    // Preserve nearest caller/profile boundaries: the load scope has ended.
    read(book.book())
}
fn store(world: &mut Value, value: Value) {
    world["society"]["frontier"][STORAGE] = value;
    super::parsed_pass::invalidate();
}

pub fn errors(world: &Value) -> Vec<String> {
    if world["society"]["frontier"].get(STORAGE).is_none() { return vec![]; }
    let graph = &world["regional_graph"];
    let through = i(&graph["simulation_day"]).saturating_add(i64::from(graph.get("day_work").is_some()));
    load(&world["society"],graph,through).err().into_iter().collect()
}

/// Only explicit supported policy/capabilities activate execution. Standalone
/// draft storage must not silently fall through to legacy household execution.
pub fn ensure_execution_available(world: &Value) -> Result<(), String> {
    if super::policy::enabled(&world["society"]) || world["generation_settings"]["founding_communities"]==super::policy::MODEL {
        let bad=super::policy::errors(world);
        return if bad.is_empty(){Ok(())}else{Err(bad.join("; "))};
    }
    if world["society"]["frontier"].get(STORAGE).is_some() {
        return fail("draft_execution_not_implemented");
    }
    Ok(())
}

pub(super) fn ready(world: &Value, day: i64) -> Result<Registry, String> {
    if !world["setting_history"].is_object() || i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return fail("missing_execution_context");
    }
    load(&world["society"],&world["regional_graph"],day)
}

pub(super) fn publish(world: &mut Value, book: Registry, id: &str, action: &str,
    kind: &str, day: i64, detail: Value) -> Result<Value, String>
{
    let entry = &book.records[id];
    let chunk = json!(entry.agreement.proposal.chunk);
    let subject = s(&world["society"]["decisions"][action]["group_id"]).to_owned();
    let mut effect = json!({"action_id":action,"proposal_id":id,"detail":detail});
    store(world,serde_json::to_value(&book).map_err(|e| e.to_string())?);
    // Use the normal owner-aware history path. Never serialize the borrowed
    // execution world as a complete NativeDocument.
    let receipt = crate::history::record(world,"action",kind,&subject,effect.clone(),day,
        &format!("decision/{action}"),chunk);
    if receipt == 0 { return fail("history_publication_failed"); }
    effect["history_id"] = json!(receipt);
    Ok(effect)
}

pub fn register_draft(world: &mut Value, proposal: Proposal,
    action: &str, day: i64) -> Result<Value, String>
{
    let mut book = ready(world,day)?;
    let id = proposal.id.clone();
    book.register(&world["society"],&world["regional_graph"],proposal,action,day)?;
    let detail = json!({"proposal":book.records[&id].agreement.proposal,
        "opening":book.records[&id].opening});
    publish(world,book,&id,action,"cofounding_proposed",day,detail)
}

pub fn respond_draft(world: &mut Value, id: &str, household: &str,
    action: &str, day: i64) -> Result<Value, String>
{
    let mut book = ready(world,day)?;
    let graph = world["regional_graph"].take();
    let result = book.respond(&mut world["society"],&graph,id,household,action,day);
    world["regional_graph"] = graph;
    let accepted = result?;
    let detail = json!({"accepted":accepted,"response":book.records[id].agreement.responses[household],
        "consent_complete":book.records[id].agreement.consent_complete()});
    publish(world,book,id,action,if accepted {"cofounding_consent"} else {"cofounding_refused"},day,detail)
}

pub fn end_draft(world: &mut Value, id: &str, reason: EndReason,
    action: &str, day: i64) -> Result<Value, String>
{
    let mut book = ready(world,day)?;
    book.end(&world["society"],&world["regional_graph"],id,reason,action,day)?;
    let detail = json!({"ending":book.records[id].ending});
    publish(world,book,id,action,"cofounding_ended",day,detail)
}
