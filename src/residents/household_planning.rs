//! Explicit food/work planning for existing, physically offered camp investments.
//! A quote only changes choice weights. Ordinary execution still establishes
//! ownership, consent, resources and actual worker-day claims independently.
pub mod trace;
use super::{food_context::{self, LocalIndex}, cofounding::daily::Offer};
use crate::util::{i, s, whole};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const MODEL: &str = "food_work_v1";

pub fn enabled(state: &Value) -> bool {
    state["frontier"].get("household_planning").is_some()
}

fn failure(reason: &str) -> String { format!("household_planning:{reason}") }

/// Deliberately explicit: loading never installs or repairs this policy.
pub fn enable(world: &mut Value) -> Result<(), String> {
    if enabled(&world["society"]) {
        let bad = capability_errors(world);
        return if bad.is_empty() { Ok(()) } else { Err(bad.join("; ")) };
    }
    if world["generation_settings"].get("household_planning").is_some() {
        return Err(failure("declared_policy_missing"));
    }
    if world["regional_graph"].get("day_work").is_some() {
        return Err(failure("partial_day_activation"));
    }
    // On an unopened day-zero world this is the same need-first rule that
    // normal day one would install. Only this explicit request installs it now;
    // no older survival version or lost active declaration is repaired.
    if world["regional_graph"]["simulation_day"] == 0
        && world["society"]["frontier"].get("survival").is_none()
    { return install_initial_survival(world); }
    install(world)
}

fn install(world: &mut Value) -> Result<(), String> {
    if !dependencies(world) { return Err(failure("requires_v4_farming_and_survival")); }
    let mut bad = super::cofounding::policy::errors(world);
    bad.extend(crate::economy::frontier_farming::capability_errors(world));
    bad.extend(super::survival::errors(&world["society"], &world["regional_graph"]));
    bad.extend(crate::actions::budget_errors(&world["regional_graph"]));
    if !bad.is_empty() { return Err(bad.join("; ")); }
    world["society"]["frontier"]["household_planning"] = json!({
        "version":1,"enabled_day":world["regional_graph"]["simulation_day"]});
    world["generation_settings"]["household_planning"] = json!(MODEL);
    Ok(())
}

/// The scheduler calls this before initialization can create any residents.
/// A declared new-world policy is permitted only on the untouched generation
/// envelope, never on a saved world's missing population or lost model marker.
pub(crate) fn preflight_initialization(world: &Value, new_residents: bool) -> Result<bool, String> {
    let declared = world["generation_settings"].get("household_planning");
    if declared.is_none() && !enabled(&world["society"]) { return Ok(false); }
    if !new_residents {
        let bad = capability_errors(world);
        return if bad.is_empty() { Ok(false) } else { Err(bad.join("; ")) };
    }
    let settings = &world["generation_settings"];
    let pristine = declared == Some(&json!(MODEL))
        && world["kind"] == "teros_setting_export"
        && world["initialization"] == "settlers"
        && world["society"].as_object().is_some_and(|row| row.is_empty())
        && world["regional_graph"]["simulation_day"] == 0
        && world["regional_graph"].get("day_work").is_none()
        && world["regional_graph"]["sites"].as_array().is_some_and(|rows| rows.is_empty())
        && world["setting_history"] == crate::history::empty(s(&world["regional_graph"]["world"]))
        && settings["founding_communities"] == super::cofounding::policy::MODEL
        && settings["frontier_farming"] == crate::economy::frontier_farming::MODEL
        && settings["food_support"] == "catchment";
    if !pristine { return Err(failure("requires_pristine_generation_envelope")); }
    Ok(true)
}

/// Called only after the pristine-envelope preflight and initial resident,
/// farming and V4 creation. This does not run when an existing save is loaded.
pub(crate) fn initialize_generated(world: &mut Value) -> Result<(), String> {
    if world["generation_settings"]["household_planning"] != MODEL
        || enabled(&world["society"])
    { return Err(failure("invalid_initial_policy_boundary")); }
    install_initial_survival(world)
}

fn install_initial_survival(world: &mut Value) -> Result<(), String> {
    if world["regional_graph"]["simulation_day"] != 0
        || world["regional_graph"].get("day_work").is_some()
        || !world["society"]["frontier"].is_object()
        || world["society"]["frontier"].get("survival").is_some()
    { return Err(failure("invalid_initial_policy_boundary")); }
    super::survival::initialize(&mut world["society"], 0, true);
    if let Err(error) = install(world) {
        world["society"]["frontier"].as_object_mut().unwrap().remove("survival");
        return Err(error);
    }
    Ok(())
}

fn dependencies(world: &Value) -> bool {
    let state = &world["society"];
    whole(&world["regional_graph"]["simulation_day"], 0, 1_000_000)
        && !s(&state["world"]).is_empty()
        && state["world"] == world["regional_graph"]["world"]
        && world["regional_graph"].get("day_work").map_or(true, |work| whole(&work["version"], 9, 17))
        && state["frontier"]["cofounding_policy"]["version"] == 4
        && world["generation_settings"]["founding_communities"] == super::cofounding::policy::MODEL
        && state["frontier"]["farming"]["version"] == 1
        && world["generation_settings"]["frontier_farming"] == crate::economy::frontier_farming::MODEL
        && state["food_support"]["version"] == 2
        && state["frontier"]["survival"]["version"] == 2
        && state["frontier"]["parties"].is_object()
        && world["regional_graph"]["action_budget"].is_object()
}

/// Cheap metadata preflight, before any durable job/meal/labor mutation.
pub fn capability_errors(world: &Value) -> Vec<String> {
    let state = &world["society"];
    let requested = &world["generation_settings"]["household_planning"];
    if !enabled(state) && world["generation_settings"].get("household_planning").is_none() { return vec![]; }
    if !enabled(state) { return vec![failure("missing_policy")]; }
    let row = &state["frontier"]["household_planning"];
    if requested != MODEL || row.as_object().map_or(0, |r| r.len()) != 2
        || row["version"] != 1
        || !whole(&row["enabled_day"], 0, i(&world["regional_graph"]["simulation_day"]))
        || !dependencies(world)
    { return vec![failure("invalid_policy_or_capability")]; }
    vec![]
}

/// Validate retained planning records only in the active policy's known stores.
/// This cold check never scans every person for each deciding household.
pub fn errors(world: &Value) -> Vec<String> {
    let bad=capability_errors(world);
    if !bad.is_empty() || !enabled(&world["society"]) { return bad; }
    let _scope=crate::validation_profile::scope("household_planning.validate_retained");
    let state=&world["society"];
    for value in [&state["decisions"], &state["frontier"]["cofounding_drafts"],
        &state["frontier"]["farming"], &state["sites"]] {
        if let Some(error)=trace::tree_error_at(value,i(&world["regional_graph"]["simulation_day"]),Some(i(&state["seed"]))) { return vec![error]; }
    }
    vec![]
}

pub(super) fn investment(kind: &str) -> bool {
    matches!(kind, "frontier_farm_prepare" | "frontier_farm_sow"
        | "frontier_farm_tend" | "cofounding_build")
}

/// Only restore investments removed by the existing urgency filter. Never
/// remove an already offered healthy choice, manufacture an offer or alter an
/// exit/admission right. Completing a private town changes food custody; it is
/// not covered by this camp-foraging forecast.
pub(crate) fn retain_investments(
    state: &Value, graph: &Value, household: &str, speaker: &str, day: i64,
    raw: &Value, options: &mut Value, offers: &BTreeMap<String, Offer>,
    index: Option<&LocalIndex>,
) -> Result<Option<Value>, String> {
    if !enabled(state) { return Ok(None); }
    let candidates: Vec<_> = offers.iter().filter(|(kind, offer)|
        investment(kind) && raw.get(kind.as_str()).is_some()
            && options.get(kind.as_str()).is_none() && offer.crew.iter().any(|id| id == speaker))
        .map(|(kind, _)| kind.clone()).collect();
    if candidates.is_empty() { return Ok(None); }
    let _scope = crate::profiling::scope("household_food.retain_investments");
    let observation = match index {
        Some(index) => food_context::observe_indexed(state, graph, household, day, index),
        None => food_context::observe(state, graph, household, day),
    };
    let mut review = json!({"model":MODEL,"reviewed":{}});
    match observation {
        Err(reason) => {
            for kind in candidates { review["reviewed"][kind] = json!({"refusal":reason.code()}); }
        }
        Ok(facts) => match facts.forecast() {
            Err(reason) => {
                for kind in candidates { review["reviewed"][kind] = json!({"refusal":reason.code()}); }
            }
            Ok(forecast) => {
                for kind in candidates {
                    // Farm work competes with the urgency multiplier on forage;
                    // the selected resident's own work preference still applies.
                    let multiplier = if kind.starts_with("frontier_farm_") { 12 } else { 1 };
                    let weight = i(&raw[&kind]).checked_mul(multiplier)
                        .ok_or_else(|| failure("weight_overflow"))?;
                    if weight <= 0 { continue; }
                    options[&kind] = json!(weight);
                    review["reviewed"][&kind] = json!({"retained_weight":weight});
                }
                review["facts"] = serde_json::to_value(facts).map_err(|e| e.to_string())?;
                review["forecast"] = serde_json::to_value(forecast).map_err(|e| e.to_string())?;
            }
        },
    }
    Ok(Some(review))
}

/// Re-read facts after the ordinary meal, before actual investment work. This
/// detects changed rosters, stocks, fatigue and local competitors, without
/// crediting any projected food or authorizing a worker/tool/seed expenditure.
pub(crate) fn execution_refusal(
    state: &Value, graph: &Value, decision: &Value, day: i64, index: &LocalIndex,
) -> Option<String> {
    let trace = decision.get("food_planning")?;
    let kind = s(&decision["action"]);
    if trace["reviewed"][kind].get("retained_weight").is_none() { return None; }
    let facts = match food_context::observe_indexed(state, graph, s(&decision["group_id"]), day, index) {
        Ok(facts) => facts,
        Err(e) => return Some(e.code().into()),
    };
    let mut expected = trace["facts"].clone();
    let meal = &trace["forecast"]["meals"][0];
    if trace["model"] != MODEL || meal["day"] != day { return Some(failure("invalid_quote")); }
    expected["input"]["carried_food"] = meal["closing_food"].clone();
    expected["input"]["underfed_days"] = meal["underfed_days"].clone();
    match serde_json::to_value(facts) {
        Ok(current) if current == expected => None,
        _ => Some(failure("food_work_inputs_changed")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Value, Value, BTreeMap<String, Offer>) {
        let mut state = json!({"world":"w","seed":42,"people":{},"labor":{"day":100,"claims":{}},
            "food_support":{"version":2},"frontier":{"household_planning":{"version":1,"enabled_day":0},
            "parties":{},"patches":{"0,0":{"food":40,"capacity":40,"rate":8,"last_day":101}}}});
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
        let offers = BTreeMap::from([("frontier_farm_prepare".into(), Offer {
            weight:20,crew:vec!["a/0".into()],context:json!({})})]);
        (state, json!({"world":"w","simulation_day":100,"sites":[]}), offers)
    }

    fn review(state: &Value, graph: &Value, speaker: &str, offers: &BTreeMap<String, Offer>) -> (Value, Option<Value>) {
        let raw = json!({"forage":3,"frontier_farm_prepare":20,"cofounding_withdraw":1});
        let mut opts = json!({"forage":36,"cofounding_withdraw":1});
        let review = retain_investments(state, graph, "a", speaker, 101, &raw, &mut opts, offers, None).unwrap();
        (opts, review)
    }

    #[test]
    fn affordable_offers_retain_actor_weights_and_private_food_remains_untouched() {
        let (state, graph, offers) = fixture(); let before = state.clone();
        let (opts, review) = review(&state, &graph, "a/0", &offers);
        assert_eq!(opts, json!({"forage":36,"frontier_farm_prepare":240,"cofounding_withdraw":1}));
        let review = review.unwrap();
        assert_eq!(review["facts"]["input"]["carried_food"], 0);
        assert_eq!(review["forecast"]["meals"][0]["underfed_days"], 2);
        assert_eq!(review["forecast"]["meals"][1]["underfed_days"], 0);
        assert_eq!(state, before);
    }

    #[test]
    fn unsafe_or_stale_quotes_refuse_without_revoking_exit_or_food_choices() {
        for variant in 0..4 {
            let (mut state, graph, offers) = fixture();
            match variant {
                0 => state["frontier"]["parties"]["a"]["fatigue"] = json!(5),
                1 => state["frontier"]["patches"]["0,0"]["last_day"] = json!(100),
                2 => {state["frontier"]["patches"]["0,0"]["food"] = json!(0);state["frontier"]["patches"]["0,0"]["rate"] = json!(0);},
                _ => {for id in ["a/0", "a/1"] {state["people"][id]["alive"] = json!(false);}},
            }
            let (opts, review) = review(&state, &graph, "a/0", &offers);
            assert_eq!(opts, json!({"forage":36,"cofounding_withdraw":1}));
            assert!(review.unwrap()["reviewed"]["frontier_farm_prepare"]["refusal"].is_string());
        }
    }

    #[test]
    fn no_offer_no_speaker_crew_or_disabled_policy_never_invents_farming() {
        let (mut state, graph, offers) = fixture();
        assert!(review(&state, &graph, "a/1", &offers).1.is_none());
        assert!(review(&state, &graph, "a/0", &BTreeMap::new()).1.is_none());
        state["frontier"].as_object_mut().unwrap().remove("household_planning");
        assert!(review(&state, &graph, "a/0", &offers).1.is_none());
        assert!(review(&state, &graph, "a/0", &offers).0.get("frontier_farm_prepare").is_none());
    }

    #[test]
    fn ordinary_healthy_choices_are_not_subject_to_a_new_foraging_veto() {
        let (mut state, graph, offers) = fixture();
        state["frontier"]["parties"]["a"]["food"] = json!(600);
        state["frontier"]["patches"]["0,0"]["food"] = json!(0);
        let raw = json!({"frontier_farm_prepare":20,"build":30});let mut opts = raw.clone();
        assert!(retain_investments(&state,&graph,"a","a/0",101,&raw,&mut opts,&offers,None).unwrap().is_none());
        assert_eq!(opts,raw);
    }

    #[test]
    fn execution_rechecks_after_the_real_meal_and_rejects_changed_local_facts() {
        let (mut state, graph, offers) = fixture();
        let (_, trace) = review(&state, &graph, "a/0", &offers);
        let decision = json!({"group_id":"a","action":"frontier_farm_prepare","food_planning":trace.unwrap()});
        state["frontier"]["parties"]["a"]["hunger"] = json!(2);
        let index = LocalIndex::new(&state,&graph,101).unwrap();
        assert!(execution_refusal(&state,&graph,&decision,101,&index).is_none());
        state["frontier"]["patches"]["0,0"]["food"] = json!(39);
        assert_eq!(execution_refusal(&state,&graph,&decision,101,&index).unwrap(),failure("food_work_inputs_changed"));
        state["frontier"]["patches"]["0,0"]["food"] = json!(40);
        state["people"]["a/0"]["alive"] = json!(false);
        assert!(execution_refusal(&state,&graph,&decision,101,&index).is_some());
    }

    #[test]
    fn shared_shelter_work_keeps_its_actual_household_crew_and_unboosted_weight() {
        let (state, graph, _) = fixture(); let before = state.clone();
        let offers = BTreeMap::from([("cofounding_build".into(), Offer {
            weight:25,crew:vec!["a/0".into(),"a/1".into()],context:json!({})})]);
        let raw = json!({"forage":3,"cofounding_build":25,"cofounding_withdraw":1});
        let mut options = json!({"forage":36,"cofounding_withdraw":1});
        let trace = retain_investments(&state,&graph,"a","a/0",101,&raw,&mut options,&offers,None).unwrap().unwrap();
        assert_eq!(options["cofounding_build"],25);
        assert_eq!(trace["reviewed"]["cofounding_build"]["retained_weight"],25);
        assert_eq!(state,before,"quoting shared work cannot spend or reserve another household's labor or escrow");
    }

}
