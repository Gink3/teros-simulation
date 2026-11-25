//! Read current local facts for a conditional food budget. No policy activation,
//! work assignment, resource withdrawal or persisted authorization happens here.
use super::{food_budget, worker_available_in_state};
use crate::util::s;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Sector = (i64, i64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    WorldMismatch,
    WrongDay,
    ForeignIndex,
    HouseholdUnavailable,
    InvalidHousehold,
    InvalidRoster,
    InvalidPerson,
    MissingObservation,
    InvalidObservation,
    OccupiedHabitat,
    FutureLaborClock,
    ArithmeticOverflow,
}

impl Error {
    pub fn code(self) -> &'static str {
        match self {
            Self::WorldMismatch => "food_context_world_mismatch",
            Self::WrongDay => "food_context_wrong_day",
            Self::ForeignIndex => "food_context_foreign_or_expired_index",
            Self::HouseholdUnavailable => "food_context_household_unavailable",
            Self::InvalidHousehold => "food_context_invalid_household",
            Self::InvalidRoster => "food_context_invalid_roster",
            Self::InvalidPerson => "food_context_invalid_person",
            Self::MissingObservation => "food_context_missing_local_observation",
            Self::InvalidObservation => "food_context_invalid_local_observation",
            Self::OccupiedHabitat => "food_context_occupied_habitat",
            Self::FutureLaborClock => "food_context_future_workday",
            Self::ArithmeticOverflow => "food_context_overflow",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Competitor {
    pub household: String,
    pub possible_withdrawals: [i64; 3],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Facts {
    pub household: String,
    pub current_members: Vec<String>,
    /// Observed capable members, not an assignment or promise of future work.
    pub recovery_foragers: Vec<String>,
    pub competitors: Vec<Competitor>,
    pub input: food_budget::Input,
}

impl Facts {
    pub fn forecast(&self) -> Result<food_budget::Forecast, food_budget::Refusal> {
        food_budget::forecast(&self.input)
    }
}

pub(super) fn integer(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| {
        let f = value.as_f64()?;
        (f.is_finite() && f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_991.0)
            .then_some(f as i64)
    })
}

fn nonnegative(value: &Value) -> Option<i64> {
    integer(value).filter(|n| *n >= 0)
}

fn sector(value: &Value) -> Option<Sector> {
    let row = value.as_array().filter(|v| v.len() == 2)?;
    Some((nonnegative(&row[0])?, nonnegative(&row[1])?))
}

pub(super) fn frame(state: &Value, graph: &Value, day: i64) -> Result<(), Error> {
    if s(&state["world"]).is_empty() || state["world"] != graph["world"] {
        return Err(Error::WorldMismatch);
    }
    if day < 1 || integer(&graph["simulation_day"]) != Some(day - 1) {
        return Err(Error::WrongDay);
    }
    if state.get("labor").and_then(|v| v.get("day")).is_some_and(|v| {
        integer(v).map_or(true, |labor_day| labor_day > day)
    }) {
        return Err(Error::FutureLaborClock);
    }
    Ok(())
}

fn local_party(id: &str, party: &Value) -> Result<Option<Sector>, Error> {
    if party["id"] != id {
        return Err(Error::InvalidHousehold);
    }
    match s(&party["status"]) {
        "established" | "dissolved" => return Ok(None),
        "camped" | "searching" => {}
        _ => return Err(Error::InvalidHousehold),
    }
    let travel = party["travel"].as_object().ok_or(Error::InvalidHousehold)?;
    if !travel.is_empty() {
        return Ok(None);
    }
    sector(&party["chunk"]).map(Some).ok_or(Error::InvalidHousehold)
}

/// Private, derived state for ONE frontier pass. Keep it on that pass's stack,
/// update it after changes of location/status/site, and discard it at its end.
/// It contains identities, not cached food, rosters, permissions or forecasts.
/// The public observer below always builds a fresh independent reference index.
#[derive(Debug)]
pub(crate) struct LocalIndex {
    world: String,
    day: i64,
    state_address: usize,
    graph_address: usize,
    parties: BTreeMap<Sector, BTreeSet<String>>,
    party_sectors: BTreeMap<String, Sector>,
    sites: BTreeMap<Sector, BTreeSet<String>>,
    site_sectors: BTreeMap<String, Sector>,
}

impl LocalIndex {
    pub(crate) fn new(state: &Value, graph: &Value, day: i64) -> Result<Self, Error> {
        frame(state, graph, day)?;
        let mut result = Self {
            world: s(&state["world"]).to_owned(),
            day,
            state_address: state as *const Value as usize,
            graph_address: graph as *const Value as usize,
            parties: BTreeMap::new(),
            party_sectors: BTreeMap::new(),
            sites: BTreeMap::new(),
            site_sectors: BTreeMap::new(),
        };
        for (id, party) in state["frontier"]["parties"]
            .as_object().ok_or(Error::InvalidHousehold)?
        {
            result.update_party(id, party)?;
        }
        for site in graph["sites"].as_array().ok_or(Error::InvalidObservation)? {
            result.update_site(site)?;
        }
        Ok(result)
    }

    pub(crate) fn update_party(&mut self, id: &str, party: &Value) -> Result<(), Error> {
        let next = local_party(id, party)?;
        if let Some(old) = self.party_sectors.remove(id) {
            if let Some(rows) = self.parties.get_mut(&old) {
                rows.remove(id);
                if rows.is_empty() { self.parties.remove(&old); }
            }
        }
        if let Some(at) = next {
            self.parties.entry(at).or_default().insert(id.to_owned());
            self.party_sectors.insert(id.to_owned(), at);
        }
        Ok(())
    }

    pub(crate) fn update_site(&mut self, site: &Value) -> Result<(), Error> {
        let id = s(&site["id"]);
        let next = if site["kind"] == "settlement" {
            if id.is_empty() { return Err(Error::InvalidObservation); }
            Some(sector(&site["chunk"]).ok_or(Error::InvalidObservation)?)
        } else { None };
        if let Some(old) = self.site_sectors.remove(id) {
            if let Some(rows) = self.sites.get_mut(&old) {
                rows.remove(id);
                if rows.is_empty() { self.sites.remove(&old); }
            }
        }
        if let Some(at) = next {
            self.sites.entry(at).or_default().insert(id.to_owned());
            self.site_sectors.insert(id.to_owned(), at);
        }
        Ok(())
    }

    /// Identities of physically present active households in the same coarse
    /// cell. Never exposes their carried food, needs, weights or future work.
    pub(crate) fn local_households(&self,state:&Value,graph:&Value,day:i64,household:&str)->Result<Vec<String>,Error>{
        self.check(state,graph,day)?;
        let Some(at)=local_party(household,&state["frontier"]["parties"][household])?else{return Ok(vec![]);};
        let mut result=Vec::new();
        if let Some(ids)=self.parties.get(&at){for id in ids{
            if id!=household && local_party(id,&state["frontier"]["parties"][id])?==Some(at){result.push(id.clone());}
        }}
        Ok(result)
    }

    /// Public same-cell settlement identities, never their resource accounts.
    pub(crate) fn local_settlements(&self,state:&Value,graph:&Value,day:i64,household:&str)->Result<Vec<String>,Error>{
        self.check(state,graph,day)?;let Some(at)=local_party(household,&state["frontier"]["parties"][household])?else{return Ok(vec![]);};
        Ok(self.sites.get(&at).into_iter().flat_map(|ids|ids.iter()).cloned().collect())
    }

    fn check(&self, state: &Value, graph: &Value, day: i64) -> Result<(), Error> {
        frame(state, graph, day)?;
        if self.day != day || self.world != s(&state["world"])
            || self.state_address != state as *const Value as usize
            || self.graph_address != graph as *const Value as usize
        {
            return Err(Error::ForeignIndex);
        }
        Ok(())
    }
}

pub(super) fn members(state: &Value, household: &str) -> Result<Vec<String>, Error> {
    let roster = state["frontier"]["parties"][household]["household_members"]
        .as_array().ok_or(Error::InvalidRoster)?;
    let mut seen = BTreeSet::new();
    let mut result = Vec::new();
    for row in roster {
        let id = row.as_str().filter(|id| !id.is_empty()).ok_or(Error::InvalidRoster)?;
        if !seen.insert(id) { return Err(Error::InvalidRoster); }
        let person = &state["people"][id];
        if person["id"] != id || person["household_id"] != household
            || !person["alive"].is_boolean()
        { return Err(Error::InvalidPerson); }
        if person["alive"] == true && person["location"] == household {
            result.push(id.to_owned());
        }
    }
    result.sort();
    Ok(result)
}

pub(super) fn foragers(state: &Value, roster: &[String], day: i64) -> Result<Vec<String>, Error> {
    let mut result = Vec::new();
    for id in roster {
        let person = &state["people"][id];
        let born = integer(&person["born_day"]).ok_or(Error::InvalidPerson)?;
        let age = day.checked_sub(born).ok_or(Error::ArithmeticOverflow)?;
        let skill = match person["skills"].get("foraging") {
            Some(v) => nonnegative(v).ok_or(Error::InvalidPerson)?,
            None => 0,
        };
        if age >= 16 * 365 && skill >= 1 { result.push(id.clone()); }
    }
    Ok(result)
}

fn capacity(count: usize, per_worker: i64) -> Result<i64, Error> {
    i64::try_from(count).ok().and_then(|n| n.checked_mul(per_worker))
        .ok_or(Error::ArithmeticOverflow)
}

/// Derive current local facts without changing the world. Resource renewal is
/// not executed here: a stale observation remains stale and its forecast fails.
/// This currently addresses unoccupied camp habitat; a town's food reserve is
/// never silently treated as the household's carried food or accessible forage.
pub fn observe(state: &Value, graph: &Value, household: &str, day: i64) -> Result<Facts, Error> {
    let index = LocalIndex::new(state, graph, day)?;
    observe_indexed(state, graph, household, day, &index)
}

pub(crate) fn observe_indexed(
    state: &Value, graph: &Value, household: &str, day: i64, index: &LocalIndex,
) -> Result<Facts, Error> {
    let _scope = crate::profiling::scope("household_food.observe");
    index.check(state, graph, day)?;
    let party = &state["frontier"]["parties"][household];
    if party["status"] != "camped" { return Err(Error::HouseholdUnavailable); }
    let at = local_party(household, party)?.ok_or(Error::HouseholdUnavailable)?;
    if index.party_sectors.get(household) != Some(&at) { return Err(Error::ForeignIndex); }
    if index.sites.contains_key(&at) { return Err(Error::OccupiedHabitat); }
    let roster = members(state, household)?;
    if roster.is_empty() { return Err(Error::HouseholdUnavailable); }
    let next = day.checked_add(1).ok_or(Error::ArithmeticOverflow)?;
    let last = day.checked_add(2).ok_or(Error::ArithmeticOverflow)?;
    let mut demand = [i64::try_from(roster.len()).map_err(|_| Error::ArithmeticOverflow)?; 3];
    for id in &roster {
        let pregnancy = &state["people"][id]["reproductive"]["pregnancy"];
        if pregnancy.is_null() || pregnancy.as_object().is_some_and(|m| m.is_empty()) { continue; }
        let count = nonnegative(&pregnancy["count"]).filter(|n| (1..=3).contains(n))
            .ok_or(Error::InvalidPerson)?;
        let due = nonnegative(&pregnancy["due_day"]).ok_or(Error::InvalidPerson)?;
        // Reproduction follows frontier work, so a birth today first increases
        // tomorrow's meal, not the already observed roster of today's meal.
        for (offset, meal_day) in [(1, next), (2, last)] {
            if due < meal_day {
                demand[offset] = demand[offset].checked_add(count).ok_or(Error::ArithmeticOverflow)?;
            }
        }
    }
    let recovery_foragers: Vec<_> = foragers(state, &roster, day)?.into_iter()
        .filter(|id| worker_available_in_state(state, id, household, next, "frontier_forage"))
        .collect();
    // Match actual frontier execution. In particular, a legacy food model must
    // not receive the catchment model's higher yield merely by asking for facts.
    let per_worker = if crate::economy::food_support::enabled(state) { 4 } else { 3 };
    let mut withdrawals = [0_i64; 3];
    let mut competitors = Vec::new();
    for other in index.parties.get(&at).into_iter().flatten() {
        if other == household { continue; }
        let p = &state["frontier"]["parties"][other];
        if local_party(other, p)? != Some(at) { return Err(Error::ForeignIndex); }
        crate::profiling::counts(|| [("household_food.local_households_examined", 1)]);
        let other_roster = members(state, other)?;
        let last_day = nonnegative(&p["last_day"]).ok_or(Error::InvalidHousehold)?;
        let fatigue = nonnegative(&p["fatigue"]).filter(|n| *n <= 6).ok_or(Error::InvalidHousehold)?;
        if last_day > day { return Err(Error::FutureLaborClock); }
        let mut possible = [0_i64; 3];
        for (offset, future) in [day, next, last].into_iter().enumerate() {
            let crew = foragers(state, &other_roster, future)?;
            let count = if offset == 0 {
                if last_day == day || fatigue == 6 { 0 } else {
                    crew.iter().filter(|id| worker_available_in_state(
                        state, id, other, day, "frontier_forage",
                    )).count()
                }
            } else { crew.len() };
            possible[offset] = capacity(count, per_worker)?;
            withdrawals[offset] = withdrawals[offset].checked_add(possible[offset])
                .ok_or(Error::ArithmeticOverflow)?;
        }
        competitors.push(Competitor { household: other.clone(), possible_withdrawals: possible });
    }
    let key = format!("{},{}", at.0, at.1);
    let patch = &state["frontier"]["patches"][&key];
    if !patch.is_object() { return Err(Error::MissingObservation); }
    let stock = |name: &str| nonnegative(&patch[name]).ok_or(Error::InvalidObservation);
    let input = food_budget::Input {
        day,
        observed_day: stock("last_day")?,
        carried_food: nonnegative(&party["food"]).ok_or(Error::InvalidHousehold)?,
        underfed_days: nonnegative(&party["hunger"]).ok_or(Error::InvalidHousehold)?,
        fatigue: nonnegative(&party["fatigue"]).ok_or(Error::InvalidHousehold)?,
        meal_demand: demand,
        habitat_food: stock("food")?,
        habitat_capacity: stock("capacity")?,
        habitat_renewal: stock("rate")?,
        own_foraging_capacity: capacity(recovery_foragers.len(), per_worker)?,
        other_withdrawals: withdrawals,
    };
    Ok(Facts { household: household.to_owned(), current_members: roster,
        recovery_foragers, competitors, input })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> (Value, Value) {
        let mut state = json!({"world":"test","seed":42,"people":{},"food_support":{"version":2},"labor":{"day":100,"claims":{}},
            "frontier":{"parties":{},"patches":{"0,0":{"food":20,"capacity":20,"rate":4,"last_day":101}}}});
        for h in ["a", "b"] {
            let ids: Vec<_> = (0..3).map(|n| format!("{h}/{n}")).collect();
            state["frontier"]["parties"][h] = json!({"id":h,"status":"camped","chunk":[0,0],
                "travel":{},"household_members":ids,"last_day":100,"food":0,"hunger":1,"fatigue":4});
            for (n, id) in ids.iter().enumerate() {
                state["people"][id] = json!({"id":id,"household_id":h,"location":h,"alive":true,
                    "born_day":if n<2 {-10000} else {-1000},"skills":{"foraging":1},
                    "reproductive":{"pregnancy":{}}});
            }
        }
        (state, json!({"world":"test","simulation_day":100,"sites":[]}))
    }

    #[test]
    fn real_local_facts_keep_other_private_food_out_of_the_budget() {
        let (mut state, graph) = fixture();
        let before = state.clone();
        let facts = observe(&state, &graph, "a", 101).unwrap();
        assert_eq!(state, before);
        assert_eq!(facts.current_members.len(), 3);
        assert_eq!(facts.recovery_foragers, vec!["a/0", "a/1"]);
        assert_eq!(facts.input.meal_demand, [3; 3]);
        assert_eq!(facts.input.other_withdrawals, [8; 3]);
        assert_eq!(facts.forecast().unwrap().meals[1].closing_food, 5);
        state["frontier"]["parties"]["b"]["food"] = json!(99999);
        assert_eq!(observe(&state, &graph, "a", 101).unwrap(), facts);
    }

    #[test]
    fn imminent_children_add_meals_after_birth_without_adding_foragers() {
        let (mut state, graph) = fixture();
        state["people"]["a/0"]["reproductive"]["pregnancy"] = json!({"count":3,"due_day":101});
        let facts = observe(&state, &graph, "a", 101).unwrap();
        assert_eq!(facts.input.meal_demand, [3, 6, 6]);
        assert_eq!(facts.input.own_foraging_capacity, 8);
        state["people"]["a/0"]["reproductive"]["pregnancy"]["due_day"] = json!(102);
        assert_eq!(observe(&state, &graph, "a", 101).unwrap().input.meal_demand, [3, 3, 6]);
    }

    #[test]
    fn processed_or_claimed_neighbors_are_not_deducted_twice_today() {
        let (mut state, graph) = fixture();
        state["frontier"]["parties"]["b"]["last_day"] = json!(101);
        assert_eq!(observe(&state, &graph, "a", 101).unwrap().input.other_withdrawals, [0, 8, 8]);
        state["frontier"]["parties"]["b"]["last_day"] = json!(100);
        state["labor"] = json!({"day":101,"claims":{"b/0":"earlier"}});
        assert_eq!(observe(&state, &graph, "a", 101).unwrap().input.other_withdrawals, [4, 8, 8]);
    }

    #[test]
    fn future_recovery_keeps_service_restrictions_but_expires_todays_claims() {
        let (mut state, graph) = fixture();
        state["labor"] = json!({"day":101,"claims":{"a/0":"earlier"}});
        assert_eq!(observe(&state, &graph, "a", 101).unwrap().input.own_foraging_capacity, 8);
        state["militia"] = json!({"assignments":{"a/0":"unit/0","a/1":"unit/1"},"records":{
            "unit/0":{"person_id":"a/0","status":"enlisted"},
            "unit/1":{"person_id":"a/1","status":"return_due"}}});
        let facts = observe(&state, &graph, "a", 101).unwrap();
        assert!(facts.recovery_foragers.is_empty());
        assert_eq!(facts.forecast(), Err(food_budget::Refusal::NoForagers));
    }

    #[test]
    fn recovery_yield_uses_the_actual_active_food_model() {
        let (mut state, graph) = fixture();
        for n in 3..7 {
            let id = format!("a/{n}");
            state["people"][&id] = json!({"id":id,"household_id":"a","location":"a","alive":true,
                "born_day":-1000,"skills":{"foraging":1}});
            state["frontier"]["parties"]["a"]["household_members"].as_array_mut().unwrap().push(json!(id));
        }
        assert!(observe(&state, &graph, "a", 101).unwrap().forecast().is_ok());
        state.as_object_mut().unwrap().remove("food_support");
        let facts = observe(&state, &graph, "a", 101).unwrap();
        assert_eq!(facts.input.own_foraging_capacity, 6);
        assert_eq!(facts.input.other_withdrawals, [6; 3]);
        assert_eq!(facts.forecast(), Err(food_budget::Refusal::UnderfedBeforeRecovery { day_offset: 1 }));
    }

    #[test]
    fn changed_rosters_moves_and_sites_match_a_fresh_reference() {
        let (mut state, mut graph) = fixture();
        let mut index = LocalIndex::new(&state, &graph, 101).unwrap();
        state["frontier"]["parties"]["b"]["chunk"] = json!([1, 0]);
        index.update_party("b", &state["frontier"]["parties"]["b"]).unwrap();
        assert_eq!(observe_indexed(&state, &graph, "a", 101, &index), observe(&state, &graph, "a", 101));
        assert!(observe_indexed(&state, &graph, "a", 101, &index).unwrap().competitors.is_empty());
        state["frontier"]["parties"]["b"]["chunk"] = json!([0, 0]);
        index.update_party("b", &state["frontier"]["parties"]["b"]).unwrap();
        state["people"]["b/0"]["alive"] = json!(false);
        let indexed = observe_indexed(&state, &graph, "a", 101, &index).unwrap();
        assert_eq!(indexed.input.other_withdrawals, [4; 3]);
        assert_eq!(indexed, observe(&state, &graph, "a", 101).unwrap());
        let site = json!({"id":"town","kind":"settlement","chunk":[0,0],"food_reserve":1000});
        graph["sites"].as_array_mut().unwrap().push(site.clone());
        index.update_site(&site).unwrap();
        assert_eq!(observe_indexed(&state, &graph, "a", 101, &index), Err(Error::OccupiedHabitat));
        assert_eq!(observe(&state, &graph, "a", 101), Err(Error::OccupiedHabitat));
    }

    #[test]
    fn stale_stock_is_not_refreshed_and_unknown_rosters_fail() {
        let (mut state, graph) = fixture();
        state["frontier"]["patches"]["0,0"]["last_day"] = json!(100);
        let facts = observe(&state, &graph, "a", 101).unwrap();
        assert_eq!(facts.forecast(), Err(food_budget::Refusal::StaleObservation));
        assert_eq!(state["frontier"]["patches"]["0,0"]["last_day"], 100);
        state["frontier"]["parties"]["b"].as_object_mut().unwrap().remove("household_members");
        assert_eq!(observe(&state, &graph, "a", 101), Err(Error::InvalidRoster));
    }

    #[test]
    fn foreign_frames_expired_indices_and_future_workdays_are_rejected() {
        let (mut state, mut graph) = fixture();
        let index = LocalIndex::new(&state, &graph, 101).unwrap();
        let foreign = state.clone();
        assert_eq!(observe_indexed(&foreign, &graph, "a", 101, &index), Err(Error::ForeignIndex));
        let mut wrong = graph.clone();
        wrong["world"] = json!("elsewhere");
        assert_eq!(observe(&state, &wrong, "a", 101), Err(Error::WorldMismatch));
        assert_eq!(observe(&state, &graph, "a", 102), Err(Error::WrongDay));
        graph["simulation_day"] = json!(101);
        assert_eq!(observe_indexed(&state, &graph, "a", 102, &index), Err(Error::ForeignIndex));
        graph["simulation_day"] = json!(100);
        state["labor"]["day"] = json!(102);
        assert_eq!(observe(&state, &graph, "a", 101), Err(Error::FutureLaborClock));
    }

    #[test]
    fn moving_the_observed_household_requires_an_index_update() {
        let (mut state, graph) = fixture();
        let mut index = LocalIndex::new(&state, &graph, 101).unwrap();
        state["frontier"]["parties"]["a"]["chunk"] = json!([2, 0]);
        state["frontier"]["patches"]["2,0"] = state["frontier"]["patches"]["0,0"].clone();
        assert_eq!(observe_indexed(&state, &graph, "a", 101, &index), Err(Error::ForeignIndex));
        index.update_party("a", &state["frontier"]["parties"]["a"]).unwrap();
        let facts = observe_indexed(&state, &graph, "a", 101, &index).unwrap();
        assert!(facts.competitors.is_empty());
        assert_eq!(facts, observe(&state, &graph, "a", 101).unwrap());
    }
}
