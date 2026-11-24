//! Read current facts at the frontier's before-choice boundary. No observer
//! activation, renewal, decisions, resource grants or authorization occurs.
//! This is not yet called by frontier execution or exposed as a CLI feature.
use super::{food_context, recovery_appraisal::{self, Effect, MealContext, OfferedAction}, ruins, survival};
use crate::util::s;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Context(food_context::Error),
    WorldMismatch,
    WrongPhase,
    UnsupportedMealModel,
    HouseholdUnavailable,
    InvalidActor,
    AlreadyDecided,
    InvalidResource,
    InvalidOptions,
    InvalidHarvest,
    InvalidObservation,
    ArithmeticOverflow,
}
impl From<food_context::Error> for Error {
    fn from(e: food_context::Error) -> Self { Self::Context(e) }
}

/// Versioned current-meal timing only; never a quote for future food or a
/// transfer authority. Older observations omit this field and retain meaning.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AidTiming {
    pub version: u32,
    pub model: String,
    pub enabled_day: i64,
}
impl AidTiming {
    pub(super) fn check(&self, day: i64) -> bool {
        self.version == 1 && self.model == super::food_aid::MODEL
            && self.enabled_day >= 0 && self.enabled_day < day
    }
    pub(super) fn capture(state: &Value, day: i64) -> Result<Option<Self>, Error> {
        let book = &state["food_aid"];
        let Some(raw) = book.get("policy") else { return Ok(None); };
        let policy: super::food_aid::policy::Request = serde_json::from_value(raw.clone())
            .map_err(|_| Error::InvalidObservation)?;
        policy.check().map_err(|_| Error::InvalidObservation)?;
        let enabled_day = food_context::integer(&book["started_day"])
            .ok_or(Error::InvalidObservation)?;
        let timing = Self { version: 1, model: policy.model, enabled_day };
        if !timing.check(day) || book["version"] != 1 || book["world"] != state["world"]
            || book["accounts"]["version"] != 1 || book["accounts"]["world"] != state["world"]
            || book["accounts"]["day"] != enabled_day
        { return Err(Error::InvalidObservation); }
        Ok(Some(timing))
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub world: String,
    pub household: String,
    pub actor_id: String,
    pub actor_name: String,
    pub current_members: Vec<String>,
    pub meal: MealContext,
    pub forage_source: String,
    pub accessible_food: i64,
    /// The complete crew that current frontier choice would select for forage.
    pub forage_crew: Vec<String>,
    pub unavailable_foragers: Vec<String>,
    pub harvest_proposal: Option<Value>,
    pub actions: Vec<OfferedAction>,
    pub unconfirmed: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub food_aid_timing: Option<AidTiming>,
}

fn nonnegative(v: &Value) -> Option<i64> { food_context::integer(v).filter(|n| *n >= 0) }

/// Called after the day's patch refresh and party clock, before remembering its
/// daily frontier decision or eating. Read the authoritative party, not choose's
/// separate post-meal planning copy. Existing callbacks must enforce this scope.
pub fn observe(
    state: &Value, plan: &Value, graph: &Value, household: &str,
    actor: &str, day: i64, weighted: &Value,
) -> Result<Observation, Error> {
    observe_at(state, plan, graph, household, actor, day, weighted, None)
}

/// Recheck the observation after this exact daily decision was remembered but
/// before any action lease/meal. This cannot reopen the public choice boundary.
pub(crate) fn recheck_decision(
    state: &Value, plan: &Value, graph: &Value, observation: &Observation, decision: &Value,
) -> Result<(), Error> {
    let id = format!("{}/frontier/{}/day/{}", observation.world, observation.household, observation.meal.day);
    if decision["id"] != id || decision["day"] != observation.meal.day
        || decision["actor_id"] != observation.actor_id || state["decisions"][&id] != *decision
    { return Err(Error::AlreadyDecided); }
    let weights: serde_json::Map<String, Value> = observation.actions.iter()
        .map(|a| (a.action.clone(), Value::from(a.weight))).collect();
    let actual = observe_at(state, plan, graph, &observation.household, &observation.actor_id,
        observation.meal.day, &Value::Object(weights), Some(decision))?;
    if actual != *observation { return Err(Error::InvalidObservation); }
    Ok(())
}

fn observe_at(
    state: &Value, plan: &Value, graph: &Value, household: &str,
    actor: &str, day: i64, weighted: &Value, recorded: Option<&Value>,
) -> Result<Observation, Error> {
    food_context::frame(state, graph, day)?;
    let seed = nonnegative(&plan["seed"]).ok_or(Error::WorldMismatch)?;
    let profile = s(&plan["profile_id"]);
    if profile.is_empty() || graph["world"] != format!("{profile}/seed/{seed}")
        || food_context::integer(&state["seed"]) != Some(seed)
        || food_context::integer(&graph["seed"]) != Some(seed)
        || graph["chunk_grid"] != plan["chunk_grid"]
    { return Err(Error::WorldMismatch); }
    if food_context::integer(&graph["day_work"]["day"]) != Some(day)
        || food_context::integer(&graph["day_work"]["stage"]) != Some(20)
    { return Err(Error::WrongPhase); }
    if !survival::enabled(state, graph) || state["frontier"]["survival"]["version"] != 2
        || state["frontier"]["survival"]["meal_order"] != "chosen_foraging_before_meal"
        || state["food_support"]["version"] != 2
    { return Err(Error::UnsupportedMealModel); }
    let party = &state["frontier"]["parties"][household];
    if household.is_empty() || party["id"] != household
        || !["camped", "searching"].contains(&s(&party["status"]))
        || food_context::integer(&party["last_day"]) != Some(day)
    { return Err(Error::HouseholdUnavailable); }
    let travelling = !party["travel"].as_object().ok_or(Error::HouseholdUnavailable)?.is_empty();
    let action_id = format!("{}/frontier/{household}/day/{day}", s(&graph["world"]));
    if state["decisions"].get(&action_id).is_some_and(|d| recorded != Some(d))
        || graph["committed_actions"].get(&action_id).is_some()
    { return Err(Error::AlreadyDecided); }
    let members = food_context::members(state, household)?;
    if members.is_empty() { return Err(Error::HouseholdUnavailable); }
    let person = &state["people"][actor];
    let age = day.checked_sub(food_context::integer(&person["born_day"]).ok_or(Error::InvalidActor)?)
        .ok_or(Error::ArithmeticOverflow)?;
    if !members.iter().any(|id| id == actor) || age < 16 * 365 || s(&person["name"]).is_empty() {
        return Err(Error::InvalidActor);
    }
    let chunk = party["chunk"].as_array().filter(|v| v.len() == 2).ok_or(Error::InvalidResource)?;
    let x = nonnegative(&chunk[0]).ok_or(Error::InvalidResource)?;
    let y = nonnegative(&chunk[1]).ok_or(Error::InvalidResource)?;
    let cols = nonnegative(&plan["chunk_grid"][0]).ok_or(Error::InvalidResource)?;
    let rows = nonnegative(&plan["chunk_grid"][1]).ok_or(Error::InvalidResource)?;
    if x >= cols || y >= rows { return Err(Error::InvalidResource); }
    let patch = &state["frontier"]["patches"][format!("{x},{y}")];
    let food = nonnegative(&patch["food"]).ok_or(Error::InvalidResource)?;
    let capacity = nonnegative(&patch["capacity"]).ok_or(Error::InvalidResource)?;
    if food > capacity || food_context::integer(&patch["last_day"]) != Some(day) {
        return Err(Error::InvalidResource);
    }
    let site = ruins::site_index(graph, &party["chunk"]).map(|n| &graph["sites"][n]);
    if site.is_some_and(|v| s(&v["id"]).is_empty() || nonnegative(&v["forage_stock"]).is_none()) {
        return Err(Error::InvalidResource);
    }
    let available = ruins::food_available_at(state, graph, party, patch, site);
    if available < 0 { return Err(Error::InvalidResource); }
    let source = site.map_or_else(|| format!("habitat/{x},{y}"), |v| s(&v["id"]).to_owned());
    let crew = food_context::foragers(state, &members, day)?;
    let unavailable: Vec<_> = crew.iter().filter(|id| !super::worker_available_in_state(
        state, id, household, day, "frontier_forage",
    )).cloned().collect();
    let meal = MealContext {
        day, observed_day: day,
        population: i64::try_from(members.len()).map_err(|_| Error::ArithmeticOverflow)?,
        carried_food: nonnegative(&party["food"]).ok_or(Error::InvalidResource)?,
        underfed_days: nonnegative(&party["hunger"]).ok_or(Error::InvalidResource)?,
        fatigue: nonnegative(&party["fatigue"]).filter(|n| *n <= 6).ok_or(Error::InvalidResource)?,
    };
    let weighted = weighted.as_object().filter(|m| !m.is_empty()).ok_or(Error::InvalidOptions)?;
    let mut actions = Vec::with_capacity(weighted.len());
    let mut unknown = BTreeMap::new();
    let mut harvest = None;
    let food_aid_timing = AidTiming::capture(state, day)?;
    for (name, weight) in weighted {
        if name.is_empty() { return Err(Error::InvalidOptions); }
        let weight = nonnegative(weight).ok_or(Error::InvalidOptions)?;
        let effect = match name.as_str() {
            "food_aid_offer" | "food_aid_accept" | "food_aid_revoke"
                if food_aid_timing.is_some() => Effect::AfterMeal,
            "rest" => Effect::Rest,
            "forage" => {
                if travelling {
                    unknown.insert(name.clone(), "travel_in_progress".into());
                    Effect::Unknown
                } else if crew.is_empty() || !unavailable.is_empty() || meal.fatigue == 6 {
                    unknown.insert(name.clone(), "complete_forage_crew_unavailable".into());
                    Effect::Unknown
                } else {
                    Effect::Forage {
                        workers: i64::try_from(crew.len()).map_err(|_| Error::ArithmeticOverflow)?,
                        yield_per_worker: 4, accessible_food: available,
                    }
                }
            }
            "frontier_farm_harvest" => {
                let offer = crate::economy::frontier_farming::propose(state, plan, graph, household, actor, day)
                    .map_err(|_| Error::InvalidHarvest)?;
                match offer.filter(|p| p["kind"] == "frontier_farm_harvest") {
                    Some(p) => {
                        let biomass = nonnegative(&p["plot"]["biomass"]).ok_or(Error::InvalidHarvest)?;
                        harvest = Some(p); Effect::Harvest { ripe_biomass: biomass }
                    }
                    None => { unknown.insert(name.clone(), "named_owned_harvest_unavailable".into()); Effect::Unknown }
                }
            }
            "enter_settlement" | "seek_admission" | "wait_admission" | "build" | "help_build"
            | "timber" | "survey" | "claim" | "travel" | "explore" | "abandon" | "reassess"
            | "claim_ruin" | "cofounding_withdraw" | "cofounding_cancel" | "cofounding_reconsider"
            | "cofounding_build" | "cofounding_found" | "cofounding_camp" | "cofounding_propose"
            | "cofounding_consent" | "frontier_farm_prepare" | "frontier_farm_sow" | "frontier_farm_tend"
                => Effect::AfterMeal,
            _ => { unknown.insert(name.clone(), "unsupported_action_effect".into()); Effect::Unknown }
        };
        recovery_appraisal::project(&meal, &effect).map_err(|_| Error::InvalidResource)?;
        actions.push(OfferedAction { action: name.clone(), weight, effect });
    }
    Ok(Observation {
        world: s(&graph["world"]).to_owned(), household: household.into(),
        actor_id: actor.into(), actor_name: s(&person["name"]).into(), current_members: members,
        meal, forage_source: source, accessible_food: available, forage_crew: crew,
        unavailable_foragers: unavailable, harvest_proposal: harvest, actions,
        unconfirmed: unknown, food_aid_timing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn fixture() -> (Value, Value, Value, Value) {
        let mut state = json!({"world":"w/seed/42","seed":42,"people":{},"decisions":{},"labor":{},
            "food_support":{"version":2},"frontier":{"survival":{"version":2,"wild_food_access":"common","meal_order":"chosen_foraging_before_meal"},
            "parties":{"h":{"id":"h","name":"Household","status":"camped","chunk":[0,0],"last_day":101,"travel":{},
                "household_members":["a","b","child"],"food":0,"hunger":2,"fatigue":4}},
            "patches":{"0,0":{"last_day":101,"food":620,"capacity":620}}}});
        for (id, age) in [("a", 30), ("b", 30), ("child", 5)] {
            state["people"][id] = json!({"id":id,"name":format!("Named {id}"),"alive":true,
                "household_id":"h","location":"h","born_day":101-age*365,"skills":{"foraging":1}});
        }
        let cells = vec![json!({"moisture":0.5,"temperature_c":15,"latitude":30}); 4];
        let plan = json!({"profile_id":"w","seed":42,"chunk_grid":[1,1],
            "chunks":[{"elevation":0.5,"biomes":["woodland"]}],
            "cells":cells});
        let graph = json!({"world":"w/seed/42","seed":42,"chunk_grid":[1,1],"simulation_day":100,
            "sites":[],"groups":[],"committed_actions":{},"day_work":{"day":101,"stage":20,"version":17}});
        (state, plan, graph, json!({"forage":32040,"rest":360}))
    }
    fn read(s: &Value, p: &Value, g: &Value, w: &Value) -> Result<Observation, Error> {
        observe(s, p, g, "h", "a", 101, w)
    }

    #[test]
    fn named_current_observation_reads_owned_before_meal_stock_without_mutating() {
        let (mut s, p, g, w) = fixture(); s["frontier"]["parties"]["h"]["food"] = json!(20);
        s["frontier"]["parties"]["other"] = json!({"food":9999});
        let before = (s.clone(), p.clone(), g.clone(), w.clone()); let f = read(&s, &p, &g, &w).unwrap();
        assert_eq!(f.actor_name, "Named a"); assert_eq!(f.meal.carried_food, 20);
        assert_eq!(f.meal.population, 3); assert_eq!(f.forage_crew, vec!["a", "b"]);
        let r = recovery_appraisal::appraise(&f.meal, &f.actions, 256).unwrap();
        assert_eq!(r.actions["rest"].projection.as_ref().unwrap().closing_food, 17);
        assert_eq!((s, p, g, w), before);
    }

    #[test]
    fn a_claimed_crew_member_does_not_become_a_smaller_invented_forage_crew() {
        let (mut s, p, g, w) = fixture();
        s["labor"] = json!({"day":101,"claims":{"b":"existing work"}});
        let f = read(&s, &p, &g, &w).unwrap();
        assert_eq!(f.forage_crew, vec!["a", "b"]); assert_eq!(f.unavailable_foragers, vec!["b"]);
        assert_eq!(f.actions.iter().find(|a| a.action == "forage").unwrap().effect, Effect::Unknown);
        assert!(!recovery_appraisal::appraise(&f.meal, &f.actions, 256).unwrap().has_safer_alternative);
    }

    #[test]
    fn held_service_skills_and_current_presence_are_rechecked() {
        let (mut s, p, g, w) = fixture();
        s["militia"] = json!({"assignments":{"b":"unit"},"records":{"unit":{"person_id":"b","status":"enlisted"}}});
        assert_eq!(read(&s, &p, &g, &w).unwrap().unavailable_foragers, vec!["b"]);
        s["militia"] = Value::Null; s["people"]["b"]["skills"]["foraging"] = json!(0);
        assert_eq!(read(&s, &p, &g, &w).unwrap().forage_crew, vec!["a"]);
        s["people"]["b"]["location"] = json!("away"); s["people"]["child"]["alive"] = json!(false);
        assert_eq!(read(&s, &p, &g, &w).unwrap().meal.population, 1);
    }

    #[test]
    fn an_ongoing_journey_does_not_certify_a_new_gathering_action() {
        let (mut s, p, g, w) = fixture();
        s["frontier"]["parties"]["h"]["status"] = json!("searching");
        s["frontier"]["parties"]["h"]["travel"] = json!({"destination":[1,0],"remaining":2});
        let f = read(&s, &p, &g, &w).unwrap();
        assert_eq!(f.unconfirmed["forage"], "travel_in_progress");
        assert!(!recovery_appraisal::appraise(&f.meal, &f.actions, 256).unwrap().has_safer_alternative);
    }

    #[test]
    fn an_unsupported_meal_order_or_food_model_cannot_credit_pre_meal_food() {
        let (s, p, g, w) = fixture();
        let mut bad = s.clone(); bad["frontier"]["survival"]["meal_order"] = json!("meal_before_forage");
        assert_eq!(read(&bad, &p, &g, &w), Err(Error::UnsupportedMealModel));
        let mut bad = s.clone(); bad["food_support"]["version"] = json!(1);
        assert_eq!(read(&bad, &p, &g, &w), Err(Error::UnsupportedMealModel));
    }

    #[test]
    fn common_site_stock_uses_first_match_and_never_the_granary_or_patch() {
        let (s, p, mut g, w) = fixture();
        g["sites"] = json!([{"id":"first","kind":"settlement","status":"stable","chunk":[0,0],
            "population":10,"forage_stock":2,"food_reserve":9999,"wild_food_access":"common"},
            {"id":"second","kind":"settlement","chunk":[0,0],"forage_stock":9000}]);
        let f = read(&s, &p, &g, &w).unwrap(); assert_eq!(f.accessible_food, 2); assert_eq!(f.forage_source, "first");
        assert!(!recovery_appraisal::appraise(&f.meal, &f.actions, 256).unwrap().has_safer_alternative);
        g["sites"][0]["wild_food_access"] = json!("private");
        assert_eq!(read(&s, &p, &g, &w).unwrap().accessible_food, 0);
    }

    #[test]
    fn a_completed_choice_or_nonfrontier_prefix_cannot_quote_another_daily_meal() {
        let (mut s, p, mut g, w) = fixture(); let id = "w/seed/42/frontier/h/day/101";
        s["decisions"][id] = json!({}); assert_eq!(read(&s, &p, &g, &w), Err(Error::AlreadyDecided));
        s["decisions"] = json!({}); g["committed_actions"][id] = json!(0);
        assert_eq!(read(&s, &p, &g, &w), Err(Error::AlreadyDecided));
        g["committed_actions"] = json!({}); g["day_work"]["stage"] = json!(21);
        assert_eq!(read(&s, &p, &g, &w), Err(Error::WrongPhase));
    }

    #[test]
    fn foreign_frames_stale_resources_and_future_claim_clocks_refuse() {
        let (s, p, g, w) = fixture();
        let mut bad = p.clone(); bad["profile_id"] = json!("foreign");
        assert_eq!(read(&s, &bad, &g, &w), Err(Error::WorldMismatch));
        let mut bad = s.clone(); bad["frontier"]["patches"]["0,0"]["last_day"] = json!(100);
        assert_eq!(read(&bad, &p, &g, &w), Err(Error::InvalidResource));
        let mut bad = s.clone(); bad["labor"] = json!({"day":102,"claims":{}});
        assert_eq!(read(&bad, &p, &g, &w), Err(Error::Context(food_context::Error::FutureLaborClock)));
    }

    #[test]
    fn roster_corruption_child_speakers_and_duplicate_members_do_not_supply_labor() {
        let (s, p, g, w) = fixture();
        assert_eq!(observe(&s, &p, &g, "h", "child", 101, &w), Err(Error::InvalidActor));
        let mut bad = s.clone(); bad["frontier"]["parties"]["h"]["household_members"] = json!(["a", "a"]);
        assert_eq!(read(&bad, &p, &g, &w), Err(Error::Context(food_context::Error::InvalidRoster)));
        let mut bad = s.clone(); bad["people"]["b"]["household_id"] = json!("other");
        assert_eq!(read(&bad, &p, &g, &w), Err(Error::Context(food_context::Error::InvalidPerson)));
    }

    #[test]
    fn town_entry_and_unrecognized_effects_do_not_quote_promised_food() {
        let (s, p, g, _) = fixture();
        let w = json!({"enter_settlement":100,"future_spell":500,"rest":360});
        let f = read(&s, &p, &g, &w).unwrap(); let r = recovery_appraisal::appraise(&f.meal, &f.actions, 256).unwrap();
        assert!(r.actions["enter_settlement"].projection.as_ref().unwrap().would_starve);
        assert_eq!(r.actions["future_spell"].projection, None); assert!(!r.has_safer_alternative);
    }

    #[test]
    fn a_harvest_requires_the_selected_owners_current_tools_and_ripe_plot() {
        // Declared query fixture; actual growth/conservation is independently
        // covered by frontier_farming tests. No scheduler harvest is claimed here.
        let (mut s, p, g, _) = fixture();
        crate::economy::farming::initial_kit(&mut s["people"]["a"]);
        let mut plot = crate::economy::farming::empty_plot("a", "plot");
        plot["phase"] = json!("ripe"); plot["biomass"] = json!(11);
        s["frontier"]["farming"] = json!({"version":1,"enabled_day":0,"parcels":{"0,0":{"plots":[plot]}}});
        let w = json!({"frontier_farm_harvest":100,"rest":360});
        let f = read(&s, &p, &g, &w).unwrap(); assert!(f.harvest_proposal.is_some());
        assert_eq!(f.actions.iter().find(|a| a.action == "frontier_farm_harvest").unwrap().effect,
            Effect::Harvest { ripe_biomass: 11 });
        s["people"]["a"]["farming"]["uses"] = json!(0);
        assert!(read(&s, &p, &g, &w).unwrap().harvest_proposal.is_none());
        s["people"]["a"]["farming"]["uses"] = json!(80);
        assert!(observe(&s, &p, &g, "h", "b", 101, &w).unwrap().harvest_proposal.is_none());
    }
}
