//! Resident-authorized shared founding with explicit V4 policy execution.
//!
//! A signed agreement grants no housing, food, property or settlement membership.
//! The frontier caller must first record and reserve each household's named
//! consent action. Shared construction and founding are separate transactions.
use crate::util::{array, i, s};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
pub mod registry;
pub mod camp;
pub mod construction;
pub mod foundation;
pub mod daily;
pub mod policy;
mod parsed_pass;
mod proposal_json;
mod string_arrays;

const TERMS: &str = "cofounding_shelter_consent_v1";
pub const CAMP_TERMS: &str = "cofounding_owned_camp_v2";
pub const BUILD_TERMS: &str = "cofounding_owned_shelters_v3";
pub const FOUND_TERMS: &str = "cofounding_community_v4";
const ADULT_DAYS: i64 = 18 * 365;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Household {
    pub members: Vec<String>,
    pub adults: Vec<String>,
    pub reserved_births: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    pub id: String,
    pub issued_day: i64,
    pub seed: i64,
    pub proposer: String,
    pub arrival_group: String,
    pub chunk: [i64; 2],
    pub households: BTreeMap<String, Household>,
    pub terms: String,
    pub planned_places: i64,
    pub structures: i64,
    pub timber: i64,
    pub person_days: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vote {
    pub person_id: String,
    pub person_name: String,
    pub counter: i64,
    pub accept_weight: i64,
    pub decline_weight: i64,
    pub draw: i64,
    pub accepts: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Response {
    pub day: i64,
    pub decision: Value,
    pub work: Value,
    pub votes: Vec<Vote>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Agreement {
    pub proposal: Proposal,
    pub responses: BTreeMap<String, Response>,
}

fn fail<T>(reason: &str) -> Result<T, String> {
    Err(format!("cofounding:{reason}"))
}

fn local_household(state: &Value, id: &str, day: i64) -> Result<Household, String> {
    let p = &state["frontier"]["parties"][id];
    if p["id"] != id || p["status"] != "searching"
        || p["travel"].as_object().map_or(true, |v| !v.is_empty())
        || i(&p["project"]["reserved_timber"]) != 0
        || i(&p["project"]["labor"]) != 0
        || !s(&p["project"]["site_id"]).is_empty()
        || state["admissions"]["pending"].get(id).is_some()
    {
        return fail("household_unavailable");
    }
    let roster = p["household_members"].as_array().ok_or("cofounding:invalid_roster")?;
    let mut members = BTreeSet::new();
    let mut adults = Vec::new();
    let mut reserved_births: i64 = 0;
    for member in roster {
        let pid = member.as_str().filter(|id| !id.is_empty()).ok_or("cofounding:invalid_roster")?;
        if !members.insert(pid.to_owned()) { return fail("duplicate_member"); }
        let person = &state["people"][pid];
        if person["id"] != pid || person["household_id"] != id {
            return fail("invalid_member_authority");
        }
        if person["alive"] != true { continue; }
        if person["location"] != id { return fail("household_separated"); }
        let born = person["born_day"].as_i64().ok_or("cofounding:invalid_birth_day")?;
        if born > day { return fail("invalid_birth_day"); }
        if day.saturating_sub(born) >= ADULT_DAYS { adults.push(pid.to_owned()); }
        let count = i(&person["reproductive"]["pregnancy"]["count"]);
        if !(0..=3).contains(&count) { return fail("invalid_birth_reservation"); }
        reserved_births = reserved_births.checked_add(count).ok_or("cofounding:capacity_overflow")?;
    }
    let members: Vec<String> = members.into_iter()
        .filter(|id| state["people"][id]["alive"] == true).collect();
    adults.sort();
    if members.is_empty() || adults.is_empty() { return fail("no_current_adults"); }
    Ok(Household { members, adults, reserved_births })
}

impl Proposal {
    pub fn valid(&self) -> bool {
        if self.id.is_empty() || self.issued_day < 0 || self.arrival_group.is_empty()
            || self.chunk.iter().any(|n| *n < 0) || ![TERMS,CAMP_TERMS,BUILD_TERMS,FOUND_TERMS].contains(&self.terms.as_str())
            || self.households.len() < 2 || !self.households.contains_key(&self.proposer)
        { return false; }
        let mut people = BTreeSet::new();
        let mut places: i64 = 0;
        for (id, household) in &self.households {
            let sorted = |ids: &[String]| !ids.is_empty() && ids.iter().all(|id| !id.is_empty())
                && ids.windows(2).all(|pair| pair[0] < pair[1]);
            if id.is_empty() || !sorted(&household.members) || !sorted(&household.adults)
                || household.reserved_births < 0
                || household.reserved_births > household.members.len() as i64 * 3
                || household.adults.iter().any(|id| household.members.binary_search(id).is_err())
                || household.members.iter().any(|id| !people.insert(id))
            { return false; }
            let Some(total) = places.checked_add(household.members.len() as i64)
                .and_then(|n| n.checked_add(household.reserved_births)) else { return false; };
            places = total;
        }
        let Some(structures) = places.checked_add(3).map(|n| n / 4) else { return false; };
        places == self.planned_places && structures == self.structures
            && structures.checked_mul(4) == Some(self.timber)
            && structures.checked_mul(8) == Some(self.person_days)
    }

    /// Snapshot only an explicitly selected set of locally observed co-arrivals.
    /// This does not solicit votes, reserve resources or scan distant households.
    pub fn local(
        state: &Value, graph: &Value, id: &str, proposer: &str,
        participants: &[String], day: i64,
    ) -> Result<Self, String> {
        if id.is_empty() || day < 0 { return fail("invalid_identity"); }
        let unique: BTreeSet<_> = participants.iter().cloned().collect();
        if unique.len() != participants.len() || unique.len() < 2 || !unique.contains(proposer) {
            return fail("invalid_participants");
        }
        let p = &state["frontier"]["parties"][proposer];
        let coords = p["chunk"].as_array().filter(|a| a.len() == 2)
            .ok_or("cofounding:invalid_chunk")?;
        let chunk = [coords[0].as_i64().ok_or("cofounding:invalid_chunk")?,
            coords[1].as_i64().ok_or("cofounding:invalid_chunk")?];
        if chunk.iter().any(|n| *n < 0) { return fail("invalid_chunk"); }
        let group = s(&p["arrival_group"]);
        if group.is_empty() { return fail("no_local_relationship"); }
        // A greenfield pact cannot appropriate an existing settlement or ruin.
        if array(&graph["sites"]).iter().any(|site| site["kind"] == "settlement"
            && site["chunk"] == p["chunk"]) { return fail("occupied_site"); }
        let neighborhood = state["frontier"]["founding_spacing"] == "local_claims_v1";
        let nearby = |other: &Value| {
            let dx = i(&other[0]).saturating_sub(chunk[0]).saturating_abs();
            let dy = i(&other[1]).saturating_sub(chunk[1]).saturating_abs();
            dx <= i64::from(neighborhood) && dy <= i64::from(neighborhood)
        };
        if array(&graph["sites"]).iter().any(|site| site["kind"] == "settlement"
            && i(&site["population"]) > 0
            && !["abandoned", "ruined"].contains(&s(&site["status"]))
            && nearby(&site["chunk"]))
            || state["frontier"]["parties"].as_object().is_some_and(|parties|
                parties.values().any(|peer| peer["status"] == "camped" && nearby(&peer["chunk"])))
        { return fail("competing_claim"); }
        let key = format!("{},{}", chunk[0], chunk[1]);
        let mut households = BTreeMap::new();
        let mut people = BTreeSet::new();
        let mut planned_places: i64 = 0;
        for household in unique {
            let peer = &state["frontier"]["parties"][&household];
            if peer["chunk"] != p["chunk"] || peer["arrival_group"] != group {
                return fail("no_local_relationship");
            }
            let known = &peer["known"][&key];
            if known["viable"] != true || known["water"] != true
                || !known["observed_day"].as_i64().is_some_and(|n| n >= 0 && n <= day && day - n <= 7)
            { return fail("site_unobserved"); }
            let roster = local_household(state, &household, day)?;
            if roster.members.iter().any(|id| !people.insert(id.clone())) {
                return fail("overlapping_households");
            }
            planned_places = planned_places.checked_add(roster.members.len() as i64)
                .and_then(|n| n.checked_add(roster.reserved_births))
                .ok_or("cofounding:capacity_overflow")?;
            households.insert(household, roster);
        }
        let structures = planned_places.checked_add(3).ok_or("cofounding:capacity_overflow")? / 4;
        Ok(Self { id: id.into(), issued_day: day, seed: i(&state["seed"]), proposer: proposer.into(),
            arrival_group: group.into(), chunk, households, terms: TERMS.into(), planned_places,
            structures, timber: structures.checked_mul(4).ok_or("cofounding:capacity_overflow")?,
            person_days: structures.checked_mul(8).ok_or("cofounding:capacity_overflow")? })
    }

    pub fn current(&self, state: &Value, graph: &Value, day: i64) -> bool {
        if day < self.issued_day || !self.valid() { return false; }
        let ids: Vec<_> = self.households.keys().cloned().collect();
        Self::local(state, graph, &self.id, &self.proposer, &ids, day)
            .is_ok_and(|mut current| { current.issued_day = self.issued_day; current.terms = self.terms.clone(); current == *self })
    }
}

impl Agreement {
    /// Independent persisted-evidence checks; this does not trust a cached status.
    pub fn valid(&self) -> bool {
        self.valid_with(&proposal_json::Expected::new(&self.proposal))
    }
    fn valid_with(&self, expected: &proposal_json::Expected<'_>) -> bool {
        if !self.proposal.valid() { return false; }
        let mut actions = BTreeSet::new();
        for (household, response) in &self.responses {
            let Some(roster) = self.proposal.households.get(household) else { return false; };
            let action = s(&response.decision["id"]);
            if action.is_empty() || !actions.insert(action) || response.day < self.proposal.issued_day
                || !decision_matches(&response.decision, action, household, &roster.adults, response.day)
                || !expected.matches(&self.proposal, &response.decision["cofounding_context"]["proposal"])
                || response.decision["cofounding_context"]["counters"].as_object()
                    .map_or(true, |m| m.len() != roster.adults.len())
                || response.work["kind"] != "cofounding_consent"
                || response.work["location"] != *household
                || !string_arrays::strings_equal(&response.work["workers"], &roster.adults)
                || response.votes.len() != roster.adults.len()
            { return false; }
            for (person, vote) in roster.adults.iter().zip(&response.votes) {
                let Some(total) = vote.accept_weight.checked_add(vote.decline_weight) else { return false; };
                let Ok(range) = usize::try_from(total.max(1)) else { return false; };
                if &vote.person_id != person || vote.person_name.is_empty()
                    || vote.counter < 0 || vote.counter == i64::MAX
                    || vote.accept_weight < 0 || vote.decline_weight < 0
                    || response.decision["cofounding_context"]["counters"][person] != vote.counter
                    || (response.decision["actor_id"] == *person
                        && response.decision["actor_name"] != vote.person_name)
                    || vote.draw != crate::geography::roll(self.proposal.seed, person,
                        &format!("{}/{action}/consent/{}", self.proposal.id, vote.counter), range) as i64
                    || vote.accepts != (vote.accept_weight > 0 && vote.draw < vote.accept_weight)
                { return false; }
            }
        }
        true
    }

    pub fn new(proposal: Proposal) -> Self {
        Self { proposal, responses: BTreeMap::new() }
    }

    /// Consent must follow an already recorded, labor-reserved local action.
    /// Every precondition is checked before any person's counter changes.
    pub fn respond(&mut self, state: &mut Value, graph: &Value, household: &str,
        action: &str, day: i64) -> Result<bool, String>
    {
        if !self.valid() { return fail("invalid_agreement"); }
        if self.responses.contains_key(household) { return fail("already_responded"); }
        if !self.proposal.current(state, graph, day) { return fail("stale_proposal"); }
        let roster = self.proposal.households.get(household).ok_or("cofounding:not_invited")?;
        let decision = &state["decisions"][action];
        let labor = &state["labor"];
        if i(&graph["simulation_day"]) != day - 1
            || !decision_matches(decision, action, household, &roster.adults, day)
            || decision["actor_name"] != state["people"][s(&decision["actor_id"])]["name"]
            || decision["cofounding_context"]["proposal"] != serde_json::json!(self.proposal)
            || decision["cofounding_context"]["counters"].as_object().map_or(true, |m| m.len() != roster.adults.len())
            || labor["day"] != day || labor["actions"][action]["kind"] != "cofounding_consent"
            || labor["actions"][action]["location"] != household
            || labor["actions"][action]["workers"] != serde_json::json!(roster.adults)
            || roster.adults.iter().any(|id| labor["claims"][id] != action)
        { return fail("missing_named_work_decision"); }
        let mut votes = Vec::new();
        for id in &roster.adults {
            let person = &state["people"][id];
            let counter = person["decision_counter"].as_i64()
                .filter(|n| *n >= 0 && *n < i64::MAX).ok_or("cofounding:invalid_counter")?;
            if decision["cofounding_context"]["counters"][id] != counter { return fail("counter_changed"); }
            let name = person["name"].as_str().filter(|n| !n.is_empty()).ok_or("cofounding:unnamed_voter")?;
            let accept_weight = i(person["weights"].get("settlement_join")
                .unwrap_or(&person["weights"]["settle"])).max(0);
            let decline_weight = person["weights"].get("wait").map(i).unwrap_or(10).max(0);
            let total = accept_weight.checked_add(decline_weight).ok_or("cofounding:weight_overflow")?.max(1);
            let range = usize::try_from(total).map_err(|_| "cofounding:weight_overflow")?;
            let draw = crate::geography::roll(self.proposal.seed, id,
                &format!("{}/{action}/consent/{counter}", self.proposal.id), range) as i64;
            votes.push(Vote { person_id:id.clone(), person_name:name.into(), counter,
                accept_weight, decline_weight, draw, accepts:accept_weight > 0 && draw < accept_weight });
        }
        let accepts = votes.iter().all(|vote| vote.accepts);
        let mut compact = decision.clone();
        let work = labor["actions"][action].clone();
        if let Some(fields) = compact.as_object_mut() { fields.remove("known"); }
        for vote in &votes {
            state["people"][&vote.person_id]["decision_counter"] = serde_json::json!(vote.counter + 1);
        }
        self.responses.insert(household.into(), Response { day, decision:compact, work, votes });
        Ok(accepts)
    }

    pub fn consent_complete(&self) -> bool {
        self.consent_complete_with(&proposal_json::Expected::new(&self.proposal))
    }
    fn consent_complete_with(&self, expected: &proposal_json::Expected<'_>) -> bool {
        self.valid_with(expected) && self.responses.len() == self.proposal.households.len()
            && self.proposal.households.keys().all(|id| self.responses.get(id)
                .is_some_and(|r| !r.votes.is_empty() && r.votes.iter().all(|vote| vote.accepts)))
    }
}

fn decision_matches(decision: &Value, action: &str, household: &str, adults: &[String], day: i64) -> bool {
    decision["id"] == action && decision["day"] == day && decision["accepted"] == true
        && decision["action"] == "cofounding_consent" && decision["chosen"] == "cofounding_consent"
        && decision["group_id"] == household && string_arrays::strings_equal(&decision["member_ids"], adults)
        && adults.iter().any(|id| decision["actor_id"] == *id)
}
