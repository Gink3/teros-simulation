//! Receipt-backed recovery intention lifecycle. Constructors inspect real current
//! transaction boundaries and return bounded records; no scheduler hook, policy
//! activation, resource mutation or additional action/person-day occurs here.
use super::{food_context, household_planning, recovery_context, recovery_review::Review};
use crate::util::{array, i, s};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
pub mod journal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    WrongBoundary, MissingDecision, InvalidInvestment, MissingWork, MissingReceipt,
    InvalidPlan, StaleRevision, Inactive, Review, ChangedFacts, ArithmeticOverflow,
    MealUnproven, AlreadyActive,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    pub world: String,
    pub household: String,
    pub author_id: String,
    pub author_name: String,
    pub day: i64,
    pub decision: Value,
    pub work: Value,
    pub receipt: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status { Active, Abandoned, Completed }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intention {
    pub format_version: i64,
    pub id: String,
    pub origin: Origin,
    pub revision: i64,
    pub last_day: i64,
    pub status: Status,
    /// Conditional original window, never a promise that a later actor works.
    pub candidate_recovery_day: Option<i64>,
    pub latest_transition: Option<Transition>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change { Reviewed, Revised, Abandoned, Completed }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transition {
    pub intention: String,
    pub from_revision: i64,
    pub to_revision: i64,
    pub day: i64,
    pub actor_id: String,
    pub actor_name: String,
    pub change: Change,
    pub reasons: Vec<String>,
    pub decision: Value,
    pub review: Review,
    pub result: Option<MealResult>,
    pub receipt: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MealResult {
    pub day: i64,
    pub needed: i64,
    pub opening_food: i64,
    pub acquired_food: i64,
    pub consumed: i64,
    pub closing_food: i64,
    pub action_receipt: i64,
    pub allocations: BTreeMap<String, Value>,
}

/// Only active intentions belong in the current book. Terminal records and
/// their transitions must be published to durable history by the future adapter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    pub format_version: i64,
    pub world: String,
    pub active: BTreeMap<String, Intention>,
    /// One monotonic opening day per household; prevents replaying a retired
    /// opening without keeping every historical closed plan in current state.
    pub last_opened: BTreeMap<String, i64>,
}

impl Book {
    pub fn new(world: &str) -> Self {
        Self { format_version: 1, world: world.into(), active: BTreeMap::new(), last_opened: BTreeMap::new() }
    }

    pub fn check(&self) -> Result<(), Error> {
        if self.format_version != 1 || self.world.is_empty() { return Err(Error::InvalidPlan); }
        if self.last_opened.iter().any(|(h, d)| h.is_empty() || !(1..=1_000_000).contains(d)) {
            return Err(Error::InvalidPlan);
        }
        for (household, plan) in &self.active {
            plan.check()?;
            if household != &plan.origin.household || plan.origin.world != self.world || plan.status != Status::Active
                || self.last_opened.get(household) != Some(&plan.origin.day)
            {
                return Err(Error::InvalidPlan);
            }
        }
        Ok(())
    }

    pub fn insert(&mut self, plan: Intention) -> Result<(), Error> {
        self.check()?; plan.check()?;
        if plan.origin.world != self.world || plan.status != Status::Active || plan.revision != 0 {
            return Err(Error::InvalidPlan);
        }
        if self.active.contains_key(&plan.origin.household) { return Err(Error::AlreadyActive); }
        if self.last_opened.get(&plan.origin.household).is_some_and(|d| *d >= plan.origin.day) {
            return Err(Error::StaleRevision);
        }
        self.last_opened.insert(plan.origin.household.clone(), plan.origin.day);
        self.active.insert(plan.origin.household.clone(), plan);
        Ok(())
    }

    pub fn apply(&mut self, next: &Intention, transition: &Transition) -> Result<(), Error> {
        self.check()?;
        let current = self.active.get(&next.origin.household).ok_or(Error::StaleRevision)?;
        current.check_next(next, transition)?;
        if next.status == Status::Active { self.active.insert(next.origin.household.clone(), next.clone()); }
        else { self.active.remove(&next.origin.household); }
        Ok(())
    }
}

fn integer(v: &Value) -> Result<i64, Error> {
    food_context::integer(v).ok_or(Error::WrongBoundary)
}

fn boundary(world: &Value, day: i64) -> Result<(), Error> {
    let g = &world["regional_graph"];
    if day < 1 || day > 1_000_000 || integer(&g["simulation_day"])? != day - 1
        || integer(&g["day_work"]["day"])? != day || g["day_work"]["stage"] != 20
        || !(9..=17).contains(&integer(&g["day_work"]["version"])?)
        || world["society"]["world"] != g["world"] || s(&g["world"]).is_empty()
        || world["setting_history"]["world"] != g["world"]
    { return Err(Error::WrongBoundary); }
    Ok(())
}

/// A published effect must be joined to this day's actual action receipt index.
/// The ordinary ring is bounded and still holds these immediate current events;
/// opening is not a load-time reconstruction of old intentions.
fn receipt(world: &Value, action: &str, day: i64) -> Result<Value, Error> {
    let g = &world["regional_graph"];
    if integer(&g["action_day"])? != day { return Err(Error::MissingReceipt); }
    let id = integer(&g["committed_actions"][action])?;
    let event = array(&world["setting_history"]["events"]).iter()
        .find(|e| e["id"] == id).ok_or(Error::MissingReceipt)?;
    if id <= 0 || event["at"] != day * crate::DAY || event["data"]["action_id"] != action
        || event["cause"] != format!("decision/{action}")
        || !crate::history::valid_event(event, day * crate::DAY, i(&world["setting_history"]["sequence"]))
    { return Err(Error::MissingReceipt); }
    Ok(event.clone())
}

fn origin_valid(o: &Origin) -> bool {
    let d = &o.decision; let e = &o.receipt; let kind = s(&d["action"]);
    let effect = &e["data"]["effects"];
    let outcome = s(&effect["outcome"]);
    !o.world.is_empty() && !o.household.is_empty() && !o.author_id.is_empty() && !o.author_name.is_empty()
        && (1..=1_000_000).contains(&o.day)
        && d["id"] == format!("{}/frontier/{}/day/{}", o.world, o.household, o.day)
        && d["day"] == o.day && d["actor_id"] == o.author_id && d["actor_name"] == o.author_name
        && d["group_id"] == o.household && d["accepted"] == true && d["chosen"] == kind
        && household_planning::investment(kind)
        && d["food_planning"]["reviewed"][kind].get("retained_weight").is_some()
        && d["food_planning"]["forecast"].is_object()
        && household_planning::trace::decision_error(d).is_none()
        && o.work["kind"] == kind && o.work["location"] == o.household
        && o.work["workers"] == d["member_ids"] && !array(&d["member_ids"]).is_empty()
        && e["subject"] == o.household && e["data"]["action_id"] == d["id"]
        && e["data"]["decision_id"] == d["id"] && e["at"] == o.day * crate::DAY
        && e["data"]["attribution"]["actor_id"] == o.author_id
        && e["data"]["attribution"]["actor_name"] == o.author_name
        && e["data"]["attribution"]["group_id"] == o.household
        && crate::history::valid_event(e, o.day * crate::DAY, i(&e["id"]))
        && e["cause"] == format!("decision/{}", s(&d["id"]))
        && i(&e["id"]) > 0 && i(&effect["labor"]) == array(&d["member_ids"]).len() as i64
        && ((kind == "frontier_farm_sow" && e["domain"] == "farming" && e["kind"] == "farm_sow")
            || (kind != "frontier_farm_sow" && e["domain"] == "frontier" && e["kind"] == outcome))
        && ((kind == "cofounding_build" && ["cofounding_shelter_work", "cofounding_shelter_completed"].contains(&outcome))
            || (kind.starts_with("frontier_farm_") && outcome == kind))
}

/// Open only from actual selected budgeted work, its spent worker allocation,
/// and the published effect receipt. Refused or merely quoted work cannot open.
pub fn open(world: &Value, action: &str, day: i64) -> Result<Intention, Error> {
    boundary(world, day)?;
    let state = &world["society"];
    let d = &state["decisions"][action];
    if !d.is_object() || d["id"] != action { return Err(Error::MissingDecision); }
    let author = &state["people"][s(&d["actor_id"])];
    if author["id"] != d["actor_id"] || author["name"] != d["actor_name"] {
        return Err(Error::MissingDecision);
    }
    if d["food_planning"]["format_version"] != 1
        || d["food_planning"]["selection"]["seed"] != state["seed"]
        || integer(&author["decision_counter"])? != integer(&d["food_planning"]["selection"]["counter"])?
            .checked_add(1).ok_or(Error::ArithmeticOverflow)?
    { return Err(Error::MissingDecision); }
    let e = receipt(world, action, day)?;
    let work = &state["labor"]["actions"][action];
    if integer(&state["labor"]["day"])? != day || !work.is_object()
        || array(&work["workers"]).iter().any(|id| state["labor"]["claims"][s(id)] != action)
    { return Err(Error::MissingWork); }
    let origin = Origin { world: s(&state["world"]).into(), household: s(&d["group_id"]).into(),
        author_id: s(&d["actor_id"]).into(), author_name: s(&d["actor_name"]).into(),
        day, decision: d.clone(), work: work.clone(), receipt: e };
    if !origin_valid(&origin) { return Err(Error::InvalidInvestment); }
    let candidate = integer(&d["food_planning"]["forecast"]["recovery_day"])?;
    let plan = Intention { format_version: 1, id: format!("{action}/food-recovery"),
        origin, revision: 0, last_day: day, status: Status::Active,
        candidate_recovery_day: Some(candidate), latest_transition: None };
    plan.check()?;
    Ok(plan)
}

impl Intention {
    pub fn check(&self) -> Result<(), Error> {
        let o = &self.origin;
        let original_window = i(&o.decision["food_planning"]["forecast"]["recovery_day"]);
        if self.format_version != 1 || !origin_valid(o) || self.id != format!("{}/food-recovery", s(&o.decision["id"]))
            || self.revision < 0 || self.last_day < o.day || self.last_day > 1_000_000
            || self.candidate_recovery_day.map_or(self.last_day <= original_window,
                |d| d != original_window || d < o.day || d > o.day + 2)
        { return Err(Error::InvalidPlan); }
        match &self.latest_transition {
            None if self.revision == 0 && self.last_day == o.day && self.status == Status::Active => {}
            Some(t) if self.revision > 0 && transition_valid(self, t) => {}
            _ => return Err(Error::InvalidPlan),
        }
        Ok(())
    }

    /// Check adjacent retained revisions without consulting today's changing
    /// positions or food. Durable history integration must retain every link.
    pub fn check_next(&self, next: &Self, transition: &Transition) -> Result<(), Error> {
        self.check()?; next.check()?;
        if transition.decision.get("recovery_policy").is_some() {
            let expected=json!({"id":self.id,"revision":self.revision,"author_id":self.origin.author_id,
                "author_name":self.origin.author_name,"source_action":self.origin.decision["id"],
                "conditional_recovery_day":self.candidate_recovery_day});
            if transition.change!=Change::Completed && transition.decision["recovery_intention"]!=expected {
                return Err(Error::Review);
            }
        }
        if self.status != Status::Active || next.origin != self.origin || next.id != self.id
            || self.revision.checked_add(1) != Some(next.revision)
            || transition.from_revision != self.revision
            || next.latest_transition.as_ref() != Some(transition)
            || (self.candidate_recovery_day.is_none() && next.candidate_recovery_day.is_some())
        { return Err(Error::StaleRevision); }
        if transition.change == Change::Completed {
            let old = self.latest_transition.as_ref().ok_or(Error::Review)?;
            if next.last_day != self.last_day || old.review != transition.review
                || !crate::util::same(&old.decision, &transition.decision)
            { return Err(Error::Review); }
        } else if next.last_day <= self.last_day { return Err(Error::StaleRevision); }
        Ok(())
    }

    /// Review after the actual daily choice, before its ordinary action/meal.
    /// Return a new bounded current record and a transition for durable history.
    pub fn reconsider(&self, world: &Value, review: &Review, decision: &Value,
        expected_revision: i64) -> Result<(Self, Transition), Error>
    {
        self.check()?;
        if self.status != Status::Active { return Err(Error::Inactive); }
        if expected_revision != self.revision { return Err(Error::StaleRevision); }
        let day = review.observation.meal.day;
        boundary(world, day)?;
        if day <= self.last_day { return Err(Error::StaleRevision); }
        if review.observation.world != self.origin.world || review.observation.household != self.origin.household
            || review.check_in_world(&world["society"], decision).is_err()
            || integer(&world["society"]["people"][&review.observation.actor_id]["decision_counter"])?
                != review.counter.checked_add(1).ok_or(Error::ArithmeticOverflow)?
        { return Err(Error::Review); }
        recovery_context::recheck_decision(&world["society"], &world["regional_plan"],
            &world["regional_graph"], &review.observation, decision).map_err(|_| Error::ChangedFacts)?;
        let mut next = self.clone();
        next.revision = self.revision.checked_add(1).ok_or(Error::ArithmeticOverflow)?;
        next.last_day = day;
        let mut reasons = Vec::new();
        let old_members = self.latest_transition.as_ref().map(|t| json!(t.review.observation.current_members))
            .unwrap_or_else(|| self.origin.decision["food_planning"]["facts"]["current_members"].clone());
        if old_members != json!(review.observation.current_members) { reasons.push("roster_changed".into()); }
        if let Some(t) = &self.latest_transition {
            let old = &t.review;
            if old.observation.accessible_food != review.observation.accessible_food
                || old.observation.forage_source != review.observation.forage_source
                || old.observation.forage_crew != review.observation.forage_crew
                || old.observation.unavailable_foragers != review.observation.unavailable_foragers
                || old.observation.harvest_proposal != review.observation.harvest_proposal
            { reasons.push("resources_or_work_changed".into()); }
        }
        if self.candidate_recovery_day.is_some_and(|d| day > d) {
            reasons.push("conditional_window_missed".into()); next.candidate_recovery_day = None;
        }
        let exit = ["travel", "explore", "abandon", "enter_settlement", "build", "help_build", "cofounding_found", "cofounding_withdraw",
            "cofounding_cancel", "cofounding_reconsider"].contains(&s(&decision["chosen"]));
        let change = if exit { next.status = Status::Abandoned; reasons.push("actor_changed_intention".into()); Change::Abandoned }
            else if !reasons.is_empty() { Change::Revised } else { Change::Reviewed };
        if reasons.is_empty() { reasons.push("fresh_named_reconsideration".into()); }
        let transition = Transition { intention: self.id.clone(), from_revision: self.revision,
            to_revision: next.revision, day, actor_id: review.observation.actor_id.clone(),
            actor_name: review.observation.actor_name.clone(), change, reasons, decision: decision.clone(),
            review: review.clone(), result: None, receipt: None };
        next.latest_transition = Some(transition.clone());
        self.check_next(&next, &transition)?;
        Ok((next, transition))
    }

    /// Completion needs the actual published food/rest action and the ordinary
    /// meal allocations. A projected full meal or a date alone never completes.
    pub fn complete(&self, world: &Value, decision: &Value, expected_revision: i64)
        -> Result<(Self, Transition), Error>
    {
        self.check()?;
        if self.status != Status::Active { return Err(Error::Inactive); }
        if expected_revision != self.revision { return Err(Error::StaleRevision); }
        let review = &self.latest_transition.as_ref().ok_or(Error::Review)?.review;
        let o = &review.observation; let day = o.meal.day;
        boundary(world, day)?;
        if review.check_in_world(&world["society"], decision).is_err()
            || world["society"]["decisions"][s(&decision["id"])] != *decision
        { return Err(Error::Review); }
        let kind = s(&decision["chosen"]);
        if !["forage", "frontier_farm_harvest", "rest"].contains(&kind) { return Err(Error::MealUnproven); }
        let event = receipt(world, s(&decision["id"]), day)?;
        let effect = &event["data"]["effects"];
        if effect["outcome"] != kind || event["subject"] != o.household { return Err(Error::MealUnproven); }
        if kind != "rest" {
            let work = &world["society"]["labor"]["actions"][s(&decision["id"])];
            let work_kind = if kind == "forage" {"frontier_forage"} else {kind};
            if world["society"]["labor"]["day"] != day || work["kind"] != work_kind
                || work["location"] != o.household || work["workers"] != decision["member_ids"]
                || i(&effect["labor"]) != array(&decision["member_ids"]).len() as i64
                || array(&decision["member_ids"]).is_empty()
                || array(&work["workers"]).iter().any(|id|
                    world["society"]["labor"]["claims"][s(id)] != decision["id"])
            { return Err(Error::MissingWork); }
        }
        let gained = match effect.get("food") { Some(v) => integer(v)?, None => 0 };
        let food = o.meal.carried_food.checked_add(gained).ok_or(Error::ArithmeticOverflow)?;
        if gained < 0 || food < o.meal.population { return Err(Error::MealUnproven); }
        let closing = food - o.meal.population;
        let state = &world["society"]; let party = &state["frontier"]["parties"][&o.household];
        if integer(&party["food"])? != closing || integer(&party["hunger"])? != 0
            || food_context::members(state, &o.household).map_err(|_| Error::MealUnproven)? != o.current_members
        { return Err(Error::MealUnproven); }
        let mut allocations = BTreeMap::new();
        for id in &o.current_members {
            let meal = &state["people"][id]["reproductive"]["food"];
            if meal["day"] != day || meal["score"] != 100 || meal["received"].as_f64() != Some(1.0)
                || meal["location"] != o.household
                || meal["cause"] != format!("frontier_subsistence/{}/day/{day}", o.household)
            { return Err(Error::MealUnproven); }
            allocations.insert(id.clone(), meal.clone());
        }
        let result = MealResult { day, needed: o.meal.population, opening_food: o.meal.carried_food,
            acquired_food: gained, consumed: o.meal.population, closing_food: closing, action_receipt: i(&event["id"]), allocations };
        let mut next = self.clone(); next.status = Status::Completed;
        next.revision = self.revision.checked_add(1).ok_or(Error::ArithmeticOverflow)?;
        let transition = Transition { intention: self.id.clone(), from_revision: self.revision,
            to_revision: next.revision, day, actor_id: o.actor_id.clone(), actor_name: o.actor_name.clone(),
            change: Change::Completed, reasons: vec!["actual_full_meal".into()], decision: decision.clone(),
            review: review.clone(), result: Some(result), receipt: Some(event) };
        next.latest_transition = Some(transition.clone());
        self.check_next(&next, &transition)?;
        Ok((next, transition))
    }
}

fn exit_action(kind: &str) -> bool {
    ["travel", "explore", "abandon", "enter_settlement", "build", "help_build", "cofounding_found", "cofounding_withdraw",
        "cofounding_cancel", "cofounding_reconsider"].contains(&kind)
}

fn transition_valid(plan: &Intention, t: &Transition) -> bool {
    let o = &t.review.observation;
    if t.intention != plan.id || t.to_revision != plan.revision || t.from_revision < 0
        || t.from_revision.checked_add(1) != Some(t.to_revision) || t.day != plan.last_day
        || t.day <= plan.origin.day || o.meal.day != t.day || o.world != plan.origin.world
        || o.household != plan.origin.household || t.actor_id != o.actor_id || t.actor_name != o.actor_name
        || t.reasons.is_empty() || t.reasons.iter().any(|r| ![
            "roster_changed", "resources_or_work_changed", "conditional_window_missed",
            "actor_changed_intention", "fresh_named_reconsideration", "actual_full_meal",
        ].contains(&r.as_str())) || t.review.check_decision(&t.decision).is_err()
    { return false; }
    match t.change {
        Change::Reviewed | Change::Revised => plan.status == Status::Active
            && !exit_action(s(&t.decision["chosen"])) && t.result.is_none() && t.receipt.is_none(),
        Change::Abandoned => plan.status == Status::Abandoned
            && exit_action(s(&t.decision["chosen"])) && t.result.is_none() && t.receipt.is_none(),
        Change::Completed => {
            let (Some(result), Some(receipt)) = (&t.result, &t.receipt) else { return false; };
            let gain = receipt["data"]["effects"].get("food").map_or(Some(0), food_context::integer);
            plan.status == Status::Completed && result.day == t.day && result.needed == o.meal.population
                && result.consumed == result.needed && result.opening_food == o.meal.carried_food
                && Some(result.acquired_food) == gain && result.acquired_food >= 0
                && result.opening_food.checked_add(result.acquired_food)
                    .and_then(|food| food.checked_sub(result.consumed)) == Some(result.closing_food)
                && result.closing_food >= 0 && receipt["id"] == result.action_receipt
                && result.action_receipt > 0 && receipt["at"] == t.day * crate::DAY
                && result.allocations.len() == o.current_members.len()
                && o.current_members.iter().all(|id| {
                    let Some(meal) = result.allocations.get(id) else { return false; };
                    meal["day"] == t.day && meal["score"] == 100 && meal["received"].as_f64() == Some(1.0)
                        && meal["location"] == plan.origin.household
                        && meal["cause"] == format!("frontier_subsistence/{}/day/{}", plan.origin.household, t.day)
                })
                && receipt["subject"] == plan.origin.household
                && receipt["data"]["action_id"] == t.decision["id"]
                && receipt["data"]["decision_id"] == t.decision["id"]
                && receipt["data"]["attribution"]["actor_id"] == t.actor_id
                && receipt["data"]["attribution"]["actor_name"] == t.actor_name
                && crate::history::valid_event(receipt, t.day * crate::DAY, result.action_receipt)
                && receipt["data"]["effects"]["outcome"] == t.decision["chosen"]
                && ["forage", "frontier_farm_harvest", "rest"].contains(&s(&t.decision["chosen"]))
        }
    }
}
