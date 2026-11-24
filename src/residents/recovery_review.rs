//! Bind an experimental current-choice appraisal to its named observation and
//! replay the eventual decision. This is not a policy, intention, action lease,
//! historical access certificate, or simulation hook.
use super::{food_context, recovery_appraisal as math, recovery_context as context};
use crate::util::s;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MODEL: &str = "recovery_planning_v1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub born_day: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub format_version: i64,
    pub model: String,
    pub seed: i64,
    /// Counter before this actual choice, never the next day's counter.
    pub counter: i64,
    pub people: Vec<Person>,
    pub observation: context::Observation,
    pub appraisal: math::Appraisal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Observation(context::Error),
    Appraisal(math::Error),
    InvalidSelection,
    InvalidRoster,
    InvalidSnapshot,
    AppraisalChanged,
    DecisionChanged,
    ChoiceChanged,
    ForeignWorld,
    ResidentChanged,
}

fn sorted_ids(ids: &[String]) -> bool {
    ids.iter().all(|id| !id.is_empty()) && ids.windows(2).all(|p| p[0] < p[1])
}

/// Current facts are checked before retaining a quote. The caller supplies the
/// existing effective action weights; this function does not create offers or
/// increment a decision counter, and cannot activate recovery planning.
pub fn prepare(
    state: &Value, plan: &Value, graph: &Value, household: &str,
    actor: &str, day: i64, weighted: &Value, danger_scale: i64,
) -> Result<Review, Error> {
    let observation = context::observe(state, plan, graph, household, actor, day, weighted)
        .map_err(Error::Observation)?;
    let seed = food_context::integer(&state["seed"]).ok_or(Error::InvalidSelection)?;
    let counter = food_context::integer(&state["people"][actor]["decision_counter"])
        .ok_or(Error::InvalidSelection)?;
    let people = observation.current_members.iter().map(|id| {
        let p = &state["people"][id];
        Ok(Person { id: id.clone(), name: s(&p["name"]).into(),
            born_day: food_context::integer(&p["born_day"]).ok_or(Error::InvalidRoster)? })
    }).collect::<Result<Vec<_>, Error>>()?;
    let appraisal = math::appraise(&observation.meal, &observation.actions, danger_scale)
        .map_err(Error::Appraisal)?;
    let review = Review { format_version: 1, model: MODEL.into(), seed, counter,
        people, observation, appraisal };
    review.check()?;
    Ok(review)
}

impl Review {
    /// Retained-snapshot consistency only. Actual execution must independently
    /// recheck present access, ownership, claims and ordinary action receipts.
    pub fn check(&self) -> Result<(), Error> {
        let o = &self.observation;
        let day = o.meal.day;
        if self.format_version != 1 || self.model != MODEL
            || !(0..=i32::MAX as i64).contains(&self.seed) || self.counter < 0
            || !(1..=1_000_000).contains(&day) || o.world.is_empty() || o.household.is_empty()
            || !o.world.ends_with(&format!("/seed/{}", self.seed))
        { return Err(Error::InvalidSelection); }
        let ids: Vec<_> = self.people.iter().map(|p| p.id.clone()).collect();
        if ids.is_empty() || !sorted_ids(&ids) || ids != o.current_members
            || ids.len() as i64 != o.meal.population
            || self.people.iter().any(|p| p.name.is_empty() || p.born_day > day
                || day.checked_sub(p.born_day).is_none())
        { return Err(Error::InvalidRoster); }
        let adults = self.people.iter().filter(|p| day.checked_sub(p.born_day)
            .is_some_and(|age| age >= 16 * 365)).collect::<Vec<_>>();
        if adults.is_empty() { return Err(Error::InvalidRoster); }
        let speaker = adults[crate::geography::roll(self.seed, &o.household,
            &format!("speaker/{day}"), adults.len())];
        if speaker.id != o.actor_id || speaker.name != o.actor_name {
            return Err(Error::InvalidSelection);
        }
        if !sorted_ids(&o.forage_crew) || !sorted_ids(&o.unavailable_foragers)
            || o.forage_crew.iter().any(|id| !adults.iter().any(|p| &p.id == id))
            || o.unavailable_foragers.iter().any(|id| !o.forage_crew.contains(id))
            || o.accessible_food < 0 || o.forage_source.is_empty()
        { return Err(Error::InvalidSnapshot); }
        if o.food_aid_timing.as_ref().is_some_and(|timing| !timing.check(day)) {
            return Err(Error::InvalidSnapshot);
        }
        for a in &o.actions {
            if ["food_aid_offer", "food_aid_accept", "food_aid_revoke"].contains(&a.action.as_str()) {
                let expected = if o.food_aid_timing.is_some() { math::Effect::AfterMeal }
                    else { math::Effect::Unknown };
                if a.effect != expected { return Err(Error::InvalidSnapshot); }
            }
            let unknown = o.unconfirmed.get(&a.action);
            if matches!(a.effect, math::Effect::Unknown) != unknown.is_some()
                || unknown.is_some_and(|reason| reason.is_empty())
            { return Err(Error::InvalidSnapshot); }
            match a.effect {
                math::Effect::Forage { workers, yield_per_worker, accessible_food }
                    if workers != o.forage_crew.len() as i64 || yield_per_worker != 4
                        || accessible_food != o.accessible_food || !o.unavailable_foragers.is_empty()
                        => return Err(Error::InvalidSnapshot),
                math::Effect::Harvest { ripe_biomass } => {
                    let p = o.harvest_proposal.as_ref().ok_or(Error::InvalidSnapshot)?;
                    if p["kind"] != "frontier_farm_harvest" || p["owner"] != o.actor_id
                        || p["household"] != o.household || p["day"] != day
                        || food_context::integer(&p["plot"]["biomass"]) != Some(ripe_biomass)
                    { return Err(Error::InvalidSnapshot); }
                }
                _ => {}
            }
        }
        if o.unconfirmed.keys().any(|k| !o.actions.iter().any(|a| &a.action == k))
            || (o.harvest_proposal.is_some() != o.actions.iter()
                .any(|a| matches!(a.effect, math::Effect::Harvest { .. })))
        { return Err(Error::InvalidSnapshot); }
        let replay = math::appraise(&o.meal, &o.actions, self.appraisal.danger_scale)
            .map_err(Error::Appraisal)?;
        if replay != self.appraisal { return Err(Error::AppraisalChanged); }
        Ok(())
    }

    /// Bind arithmetic to the actual named decision, after its ordinary draw.
    /// This replays that draw and does not consume any random counter or budget.
    pub fn check_decision(&self, d: &Value) -> Result<(), Error> {
        self.check()?;
        let o = &self.observation;
        let day = o.meal.day;
        if d["id"] != format!("{}/frontier/{}/day/{day}", o.world, o.household)
            || d["day"] != day || d["actor_id"] != o.actor_id || d["actor_name"] != o.actor_name
            || d["group_id"] != o.household || d["accepted"] != true
            || d["action"] != d["chosen"]
        { return Err(Error::DecisionChanged); }
        let weights = d["options"].as_object().ok_or(Error::DecisionChanged)?;
        if weights.len() != self.appraisal.actions.len() || self.appraisal.actions.iter()
            .any(|(k, a)| food_context::integer(&d["options"][k]) != Some(a.adjusted_weight))
        { return Err(Error::DecisionChanged); }
        let mut chosen = "rest";
        let total = self.appraisal.adjusted_total;
        if total > 0 {
            let bound = usize::try_from(total).map_err(|_| Error::InvalidSelection)?;
            let mut draw = crate::geography::roll(self.seed, &o.actor_id,
                &format!("frontier/{day}/{}", self.counter), bound) as i64;
            // Appraisal is a BTreeMap, matching frontier's sorted action order.
            for (action, review) in &self.appraisal.actions {
                draw -= review.adjusted_weight;
                if draw < 0 { chosen = action; break; }
            }
        }
        if s(&d["chosen"]) != chosen { return Err(Error::ChoiceChanged); }
        if let Some(review) = self.appraisal.actions.get(chosen) {
            let expected = match o.actions.iter().find(|a| a.action == chosen).map(|a| &a.effect) {
                Some(math::Effect::Forage { .. }) => Some(serde_json::json!(o.forage_crew)),
                Some(math::Effect::Harvest { .. }) => Some(serde_json::json!([o.actor_id])),
                _ => None,
            };
            if review.projection.is_some() && expected.is_some_and(|crew| d["member_ids"] != crew) {
                return Err(Error::DecisionChanged);
            }
        }
        Ok(())
    }

    /// Bind retained facts to this world's stable named-person registry.
    /// Historical alive/location/food values must not be replaced by today's.
    pub fn check_in_world(&self, state: &Value, decision: &Value) -> Result<(), Error> {
        if state["world"] != self.observation.world
            || food_context::integer(&state["seed"]) != Some(self.seed)
        { return Err(Error::ForeignWorld); }
        if let Some(timing) = &self.observation.food_aid_timing {
            let current = context::AidTiming::capture(state, self.observation.meal.day)
                .map_err(Error::Observation)?;
            if current.as_ref() != Some(timing) { return Err(Error::InvalidSnapshot); }
        }
        for person in &self.people {
            let current = &state["people"][&person.id];
            if current["id"] != person.id || current["name"] != person.name
                || food_context::integer(&current["born_day"]) != Some(person.born_day)
            { return Err(Error::ResidentChanged); }
        }
        self.check_decision(decision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // Declared before-choice query fixture, not a scheduler checkpoint.
    fn fixture() -> (Value, Value, Value, String) {
        let mut state = json!({"world":"w/seed/42","seed":42,"people":{},"decisions":{},"labor":{},
            "food_support":{"version":2},"frontier":{"survival":{"version":2,"wild_food_access":"common","meal_order":"chosen_foraging_before_meal"},
            "parties":{"h":{"id":"h","name":"Household","status":"camped","chunk":[0,0],"last_day":101,"travel":{},
                "household_members":["a","b","child"],"food":0,"hunger":2,"fatigue":4}},
            "patches":{"0,0":{"last_day":101,"food":620,"capacity":620}}}});
        for (id, age) in [("a", 30), ("b", 30), ("child", 5)] {
            state["people"][id] = json!({"id":id,"name":format!("Named {id}"),"alive":true,
                "household_id":"h","location":"h","born_day":101-age*365,"decision_counter":7,
                "skills":{"foraging":1}});
        }
        let plan = json!({"profile_id":"w","seed":42,"chunk_grid":[1,1],
            "chunks":[{"elevation":0.5,"biomes":["woodland"]}],
            "cells":vec![json!({"moisture":0.5,"temperature_c":15,"latitude":30});4]});
        let graph = json!({"world":"w/seed/42","seed":42,"chunk_grid":[1,1],"simulation_day":100,
            "sites":[],"groups":[],"committed_actions":{},"day_work":{"day":101,"stage":20,"version":17}});
        let actor = ["a", "b"][crate::geography::roll(42, "h", "speaker/101", 2)].to_owned();
        (state, plan, graph, actor)
    }

    fn quote(s: &Value, p: &Value, g: &Value, a: &str, weights: &Value) -> Review {
        prepare(s, p, g, "h", a, 101, weights, 256).unwrap()
    }

    // Synthetic selected-decision fixture using the established draw contract;
    // binding this record proves replay, not an executed action or consumed meal.
    fn decision(r: &Review) -> Value {
        let o = &r.observation;
        let weights: serde_json::Map<String, Value> = r.appraisal.actions.iter()
            .map(|(k, a)| (k.clone(), json!(a.adjusted_weight))).collect();
        let mut chosen = "rest";
        if r.appraisal.adjusted_total > 0 {
            let mut draw = crate::geography::roll(r.seed, &o.actor_id,
                &format!("frontier/{}/{}", o.meal.day, r.counter),
                r.appraisal.adjusted_total as usize) as i64;
            for (k, v) in &weights {
                draw -= v.as_i64().unwrap();
                if draw < 0 { chosen = k; break; }
            }
        }
        let crew = match chosen {
            "forage" => o.forage_crew.clone(),
            _ => vec![o.actor_id.clone()],
        };
        json!({"id":format!("{}/frontier/{}/day/{}",o.world,o.household,o.meal.day),
            "day":o.meal.day,"actor_id":o.actor_id,"actor_name":o.actor_name,"group_id":o.household,
            "accepted":true,"action":chosen,"chosen":chosen,"options":weights,"member_ids":crew})
    }

    fn timed_state()->(Value,Value,Value,String){
        let(mut state,plan,graph,actor)=fixture();
        let rules=super::super::food_aid::choices::Rules{offered_meals:1,retained_meals:2,offer_days:1};
        state["food_aid"]=json!({"version":1,"world":state["world"],"started_day":100,
            "policy":super::super::food_aid::policy::Request::new(&rules).unwrap(),"accounts":{"version":1,"world":state["world"],"day":100}});
        (state,plan,graph,actor)
    }
    #[test]fn versioned_aid_quotes_eat_first_without_crediting_conditional_food(){
        let(state,plan,graph,actor)=timed_state();let old=state.clone();
        let review=quote(&state,&plan,&graph,&actor,&json!({"forage":100,"food_aid_offer":100,"food_aid_accept":100,"food_aid_revoke":100}));
        assert_eq!(state,old);let timing=review.observation.food_aid_timing.as_ref().unwrap();assert_eq!(timing.version,1);assert_eq!(timing.enabled_day,100);
        for name in ["food_aid_offer","food_aid_accept","food_aid_revoke"]{
            let item=&review.appraisal.actions[name];let p=item.projection.as_ref().unwrap();
            assert_eq!(p.acquired_food,0);assert_eq!(p.food_before_meal,0);assert_eq!(p.closing_food,0);assert_eq!(p.underfed_days,3);assert!(p.would_starve);
            assert!(p.fatigue_after_action.is_none());assert!(!review.observation.unconfirmed.contains_key(name));
        }
        assert_eq!(review.appraisal.actions["food_aid_accept"].adjusted_weight,1);
        assert_eq!(review.appraisal.actions["food_aid_revoke"].adjusted_weight,100);
        assert_eq!(review.appraisal.actions["food_aid_revoke"].reason,math::Reason::ProtectedRight);
        review.check_in_world(&state,&decision(&review)).unwrap();
        let restored:Review=serde_json::from_slice(&serde_json::to_vec(&review).unwrap()).unwrap();assert_eq!(review,restored);
    }
    #[test]fn legacy_unknown_aid_snapshots_stay_unchanged_after_later_activation(){
        let(state,plan,graph,actor)=fixture();let weights=json!({"forage":100,"food_aid_accept":100,"food_aid_revoke":100});
        let review=quote(&state,&plan,&graph,&actor,&weights);let encoded=serde_json::to_value(&review).unwrap();
        assert!(encoded["observation"].get("food_aid_timing").is_none());assert!(review.observation.food_aid_timing.is_none());
        for name in ["food_aid_accept","food_aid_revoke"]{assert!(review.appraisal.actions[name].projection.is_none());assert_eq!(review.appraisal.actions[name].reason,math::Reason::UnknownOutcome);assert_eq!(review.appraisal.actions[name].adjusted_weight,100);}
        let(active,_,_,_)=timed_state();review.check_in_world(&active,&decision(&review)).unwrap();
        let restored:Review=serde_json::from_value(encoded).unwrap();assert_eq!(restored,review);restored.check().unwrap();
    }
    #[test]fn unknown_stripped_or_foreign_timing_cannot_reinterpret_a_versioned_review(){
        let(state,plan,graph,actor)=timed_state();let r=quote(&state,&plan,&graph,&actor,&json!({"forage":100,"food_aid_accept":100}));
        for kind in ["version","model","epoch","stripped","effect"]{
            let mut changed=r.clone();match kind{
                "version"=>changed.observation.food_aid_timing.as_mut().unwrap().version=2,
                "model"=>changed.observation.food_aid_timing.as_mut().unwrap().model="future".into(),
                "epoch"=>changed.observation.food_aid_timing.as_mut().unwrap().enabled_day=101,
                "stripped"=>changed.observation.food_aid_timing=None,
                _=>changed.observation.actions.iter_mut().find(|a|a.action=="food_aid_accept").unwrap().effect=math::Effect::Unknown,
            }assert!(changed.check().is_err(),"{kind}");
        }
        let mut foreign=state.clone();foreign["food_aid"]["started_day"]=json!(99);foreign["food_aid"]["accounts"]["day"]=json!(99);
        assert!(r.check_in_world(&foreign,&decision(&r)).is_err());
        let mut missing=state.clone();missing.as_object_mut().unwrap().remove("food_aid");assert!(r.check_in_world(&missing,&decision(&r)).is_err());
    }
    #[test]fn actual_prework_recheck_binds_timing_and_rejects_a_legacy_snapshot_downgrade(){
        let(mut state,plan,graph,actor)=timed_state();let r=quote(&state,&plan,&graph,&actor,&json!({"food_aid_accept":10,"rest":0}));let d=decision(&r);
        state["decisions"][s(&d["id"])]=d.clone();context::recheck_decision(&state,&plan,&graph,&r.observation,&d).unwrap();
        let mut legacy=r.observation.clone();legacy.food_aid_timing=None;
        let a=legacy.actions.iter_mut().find(|a|a.action=="food_aid_accept").unwrap();a.effect=math::Effect::Unknown;legacy.unconfirmed.insert(a.action.clone(),"unsupported_action_effect".into());
        assert!(context::recheck_decision(&state,&plan,&graph,&legacy,&d).is_err());
        for value in [Value::Null,json!({"model":"future"})]{let mut invalid=state.clone();invalid["food_aid"]["policy"]=value;assert!(prepare(&invalid,&plan,&graph,"h",&actor,101,&json!({"rest":1}),256).is_err());}
    }
    #[test]
    fn named_current_quote_roundtrips_and_replays_without_mutation_or_extra_draw() {
        let (s, p, g, a) = fixture(); let before = (s.clone(), p.clone(), g.clone());
        let r = quote(&s, &p, &g, &a, &json!({"forage":32040,"rest":360}));
        assert_eq!(r.appraisal.actions["rest"].adjusted_weight, 1);
        assert_eq!(r.appraisal.actions["forage"].adjusted_weight, 32040);
        assert_eq!(r.counter, 7); assert_eq!(r.people.len(), 3);
        let restored: Review = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(r, restored); restored.check_decision(&decision(&r)).unwrap();
        assert_eq!((s, p, g), before);
    }

    #[test]
    fn a_different_adult_cannot_replace_the_actual_current_speaker() {
        let (s, p, g, a) = fixture(); let wrong = if a == "a" {"b"} else {"a"};
        assert_eq!(prepare(&s, &p, &g, "h", wrong, 101, &json!({"rest":1}), 256),
            Err(Error::InvalidSelection));
    }

    #[test]
    fn missing_negative_or_fractional_counter_refuses_instead_of_inventing_history() {
        let (s, p, g, a) = fixture();
        for value in [Value::Null, json!(-1), json!(1.5)] {
            let mut bad = s.clone(); bad["people"][&a]["decision_counter"] = value;
            assert_eq!(prepare(&bad, &p, &g, "h", &a, 101, &json!({"rest":1}), 256),
                Err(Error::InvalidSelection));
        }
    }

    #[test]
    fn cold_binding_rejects_foreign_named_actor_day_world_weights_and_choice() {
        let (s, p, g, a) = fixture(); let r = quote(&s, &p, &g, &a, &json!({"forage":32040,"rest":360}));
        let d = decision(&r); r.check_decision(&d).unwrap();
        for (key, value) in [("id",json!("foreign/frontier/h/day/101")),("day",json!(102)),
            ("actor_id",json!("someone")),("actor_name",json!("Other Name")),
            ("group_id",json!("other")),("accepted",json!(false)),("action",json!("wrong")),
            ("options",json!({"forage":32040,"rest":360}))] {
            let mut bad = d.clone(); bad[key] = value;
            assert_eq!(r.check_decision(&bad), Err(Error::DecisionChanged), "accepted {key}");
        }
        let mut bad = d.clone();
        let other = if d["chosen"] == "forage" {"rest"} else {"forage"};
        bad["chosen"] = json!(other); bad["action"] = json!(other);
        assert_eq!(r.check_decision(&bad), Err(Error::ChoiceChanged));
    }

    #[test]
    fn edited_appraisal_or_roster_and_stock_contradictions_cannot_replay() {
        let (s, p, g, a) = fixture(); let r = quote(&s, &p, &g, &a, &json!({"forage":32040,"rest":360}));
        let mut bad = r.clone(); bad.appraisal.actions.get_mut("rest").unwrap().adjusted_weight = 360;
        assert_eq!(bad.check(), Err(Error::AppraisalChanged));
        let mut bad = r.clone(); bad.observation.meal.observed_day = 100;
        assert_eq!(bad.check(), Err(Error::Appraisal(math::Error::StaleObservation)));
        let mut bad = r.clone(); bad.people[0].id = bad.people[1].id.clone();
        assert_eq!(bad.check(), Err(Error::InvalidRoster));
        let mut bad = r.clone(); bad.observation.accessible_food = 9999;
        assert_eq!(bad.check(), Err(Error::InvalidSnapshot));
        let mut bad = r.clone(); bad.observation.unavailable_foragers = vec!["b".into()];
        assert_eq!(bad.check(), Err(Error::InvalidSnapshot));
    }

    #[test]
    fn strict_retained_shape_rejects_added_fields_at_each_layer() {
        let (s, p, g, a) = fixture(); let r = quote(&s, &p, &g, &a, &json!({"forage":1,"rest":1}));
        for path in ["", "/people/0", "/observation", "/observation/meal", "/appraisal",
            "/appraisal/actions/forage", "/observation/actions/0/effect/facts"] {
            let mut bad = serde_json::to_value(&r).unwrap();
            bad.pointer_mut(path).unwrap().as_object_mut().unwrap().insert("extra_food".into(),json!(9999));
            assert!(serde_json::from_value::<Review>(bad).is_err(), "accepted extras at {path}");
        }
    }

    #[test]
    fn zero_preferences_and_existing_withdrawal_rights_survive_binding() {
        let (s, p, g, a) = fixture();
        let r = quote(&s, &p, &g, &a, &json!({"forage":0,"rest":360}));
        assert_eq!(r.appraisal.actions["forage"].adjusted_weight, 0);
        assert_eq!(r.appraisal.actions["rest"].adjusted_weight, 360);
        r.check_decision(&decision(&r)).unwrap();
        let r = quote(&s, &p, &g, &a, &json!({"forage":32040,"cofounding_withdraw":360,"rest":360}));
        assert_eq!(r.appraisal.actions["cofounding_withdraw"].adjusted_weight, 360);
        assert_eq!(r.appraisal.actions["rest"].adjusted_weight, 1);
        r.check_decision(&decision(&r)).unwrap();
    }

    #[test]
    fn zero_total_replays_the_existing_rest_fallback() {
        let (s, p, g, a) = fixture(); let r = quote(&s, &p, &g, &a, &json!({"forage":0,"rest":0}));
        let d = decision(&r); assert_eq!(d["chosen"], "rest"); r.check_decision(&d).unwrap();
    }

    #[test]
    fn required_rest_and_unconfirmed_food_never_create_a_safer_offer() {
        let (mut s, p, g, a) = fixture(); s["frontier"]["parties"]["h"]["fatigue"] = json!(6);
        let r = quote(&s, &p, &g, &a, &json!({"forage":32040,"rest":360,"future_spell":500}));
        assert!(!r.appraisal.has_safer_alternative);
        assert_eq!(r.appraisal.actions["rest"].adjusted_weight, 360);
        assert_eq!(r.appraisal.actions["future_spell"].projection, None);
        r.check_decision(&decision(&r)).unwrap();
    }

    #[test]
    fn selected_owners_harvest_remains_bound_to_its_actual_ordinary_proposal() {
        let (mut s, p, g, a) = fixture(); crate::economy::farming::initial_kit(&mut s["people"][&a]);
        let mut plot = crate::economy::farming::empty_plot(&a, "plot");
        plot["phase"] = json!("ripe"); plot["biomass"] = json!(11);
        s["frontier"]["farming"] = json!({"version":1,"enabled_day":0,"parcels":{"0,0":{"plots":[plot]}}});
        let r = quote(&s, &p, &g, &a, &json!({"frontier_farm_harvest":100,"rest":360}));
        assert!(r.observation.harvest_proposal.is_some()); r.check_decision(&decision(&r)).unwrap();
        let mut bad = r.clone(); bad.observation.harvest_proposal.as_mut().unwrap()["owner"] = json!("other");
        assert_eq!(bad.check(), Err(Error::InvalidSnapshot));
    }

    #[test]
    fn world_binding_checks_stable_identity_without_rewriting_historical_life_or_location() {
        let (mut s, p, g, a) = fixture();
        let r = quote(&s, &p, &g, &a, &json!({"forage":32040,"rest":360}));
        let d = decision(&r); r.check_in_world(&s, &d).unwrap();
        s["people"][&a]["alive"] = json!(false);
        s["people"][&a]["location"] = json!("another-town");
        s["frontier"]["parties"]["h"]["food"] = json!(999);
        r.check_in_world(&s, &d).unwrap();
        let mut bad = s.clone(); bad["world"] = json!("foreign/seed/42");
        assert_eq!(r.check_in_world(&bad, &d), Err(Error::ForeignWorld));
        let mut bad = s.clone(); bad["people"][&a]["name"] = json!("Substitute");
        assert_eq!(r.check_in_world(&bad, &d), Err(Error::ResidentChanged));
        let mut bad = s.clone(); bad["people"]["child"]["born_day"] = json!(99);
        assert_eq!(r.check_in_world(&bad, &d), Err(Error::ResidentChanged));
    }

    #[test]
    fn a_food_quote_cannot_be_bound_to_a_smaller_or_substituted_actual_crew() {
        let (s, p, g, a) = fixture();
        let r = quote(&s, &p, &g, &a, &json!({"forage":1,"rest":0}));
        let d = decision(&r); assert_eq!(d["chosen"], "forage");
        r.check_decision(&d).unwrap();
        for crew in [json!([a]), json!(["foreign","worker"]), json!(["a","a"])] {
            let mut bad = d.clone(); bad["member_ids"] = crew;
            assert_eq!(r.check_decision(&bad), Err(Error::DecisionChanged));
        }
    }
}

