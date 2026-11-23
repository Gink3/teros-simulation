//! Household-facing frontier food rules and persisted meal observations.
use super::{integer, strv};
use serde_json::{json, Value};

fn whole(v: &Value, min: i64, max: i64) -> bool {
    crate::util::whole(v, min, max)
}
fn n(v: &Value, fallback: i64) -> i64 {
    v.as_i64()
        .or_else(|| v.as_f64().filter(|x| x.fract() == 0.0).map(|x| x as i64))
        .unwrap_or(fallback)
}

/// Match TerosFrontierSurvival.initialize, including the priority upgrade rule.
pub fn initialize(state: &mut Value, day: i64, priority: bool) {
    if !state["frontier"].is_object() {
        return;
    }
    if state["frontier"]["survival"].is_object() {
        if !priority || n(&state["frontier"]["survival"]["version"], 0) >= 2 {
            return;
        }
        state["frontier"]["survival"]["version"] = json!(2);
        state["frontier"]["survival"]["started_day"] = json!(day);
        state["frontier"]["survival"]["origin"] =
            json!("need-first household choices begin here; prior choices stay unchanged");
        return;
    }
    state["frontier"]["survival"] = json!({"version":if priority {2} else {1},"started_day":day,"meal_order":"chosen_foraging_before_meal","wild_food_access":"common","origin":"simulation rule begins here; earlier access and meal timing remain unrecorded"});
}

pub fn enabled(state: &Value, graph: &Value) -> bool {
    state["frontier"]["survival"].is_object()
        && (!graph["day_work"].is_object() || n(&graph["day_work"]["version"], 0) >= 9)
}

// These actions are offered only after current agreement authority and workers
// have been checked. Food urgency must not turn a voluntary pact into captivity;
// retaining an offer neither creates permission nor raises its choice weight.
fn is_agreement_exit(kind: &str) -> bool {
    matches!(kind, "cofounding_withdraw" | "cofounding_cancel" | "cofounding_reconsider")
}

/// Apply need-first option multipliers without changing the speaker's named weights.
pub fn prioritize(state: &Value, party: &Value, population: i64, options: &Value) -> Value {
    if n(&state["frontier"]["survival"]["version"], 0) < 2
        || n(&party["food"], 0) >= population * 3
        || !options.is_object()
    {
        return options.clone();
    }
    let mut result = options.clone();
    if result.get("frontier_farm_harvest").is_some() {
        result["frontier_farm_harvest"]=json!(n(&result["frontier_farm_harvest"],0)*12);
    }
    let urgent = n(&party["food"], 0) < population || n(&party["hunger"], 0) > 0;
    if result.get("forage").is_some() {
        result["forage"] = json!(n(&result["forage"], 0) * 12);
        // Frontier options offer entry only after current approval, real beds,
        // food reserves and sustainable support have all passed. Local forage
        // should not hide that already feasible source of shelter and meals.
        if result.get("enter_settlement").is_some() {
            result["enter_settlement"] = json!(n(&result["enter_settlement"], 0) * 12);
        }
        if urgent {
            if let Some(m) = result.as_object_mut() {
                m.retain(|k, _| is_agreement_exit(k) || k == "forage" || k == "rest" || k == "enter_settlement" || k == "frontier_farm_harvest");
            }
        }
    } else {
        for action in [
            "travel",
            "explore",
            "survey",
            "abandon",
            "seek_admission",
            "enter_settlement",
        ] {
            if result.get(action).is_some() {
                result[action] = json!(n(&result[action], 0) * 12);
            }
        }
        if urgent {
            if let Some(m) = result.as_object_mut() {
                m.retain(|k, _| {
                    is_agreement_exit(k) || [
                        "rest",
                        "frontier_farm_harvest",
                        "travel",
                        "explore",
                        "survey",
                        "abandon",
                        "seek_admission",
                        "enter_settlement",
                    ]
                    .contains(&k.as_str())
                });
            }
        }
    }
    result
}

pub fn common_food(state: &Value, graph: &Value, site: &Value) -> bool {
    enabled(state, graph)
        && site.is_object()
        && site
            .get("wild_food_access")
            .and_then(Value::as_str)
            .unwrap_or(
                &state["frontier"]["survival"]["wild_food_access"]
                    .as_str()
                    .unwrap_or(""),
            )
            == "common"
}

pub fn observe(
    state: &Value,
    graph: &Value,
    party: &Value,
    patch: &Value,
    population: i64,
    meal_due: i64,
    work_before_meal: bool,
) -> Value {
    let chunk = &party["chunk"];
    let index = super::ruins::site_index(graph, chunk);
    let site = index.map(|i| &graph["sites"][i]);
    let available = super::ruins::food_available(state, graph, party, patch);
    let key = format!("{},{}", integer(&chunk[0], 0), integer(&chunk[1], 0));
    let source = site.map(|s| strv(&s["id"])).unwrap_or_else(|| "");
    let access = site
        .map(|s| strv(&s["wild_food_access"]).to_owned())
        .unwrap_or_else(|| "unsettled habitat".into());
    let source = if source.is_empty() {
        format!("habitat/{key}")
    } else {
        source.to_owned()
    };
    let access = if access.is_empty() {
        state["frontier"]["survival"]["wild_food_access"]
            .as_str()
            .unwrap_or("")
            .to_owned()
    } else {
        access
    };
    json!({"version":1,"day":integer(&party["last_day"],0),"people":population,"carried_food":integer(&party["food"],0),"meal_due":meal_due,"planning_food":(integer(&party["food"],0)-meal_due).max(0),"accessible_wild_food":available,"source":source,"access":access,"fatigue":integer(&party["fatigue"],0),"underfed_days":integer(&party["hunger"],0),"work_before_meal":work_before_meal&&meal_due>0})
}

pub fn decision_errors(value: &Value) -> Vec<String> {
    let keys = [
        "version",
        "day",
        "people",
        "carried_food",
        "meal_due",
        "planning_food",
        "accessible_wild_food",
        "source",
        "access",
        "fatigue",
        "underfed_days",
        "work_before_meal",
    ];
    if !value.is_object() || keys.iter().any(|k| value.get(*k).is_none()) {
        return vec!["Invalid frontier survival observation".into()];
    }
    if !whole(&value["version"], 1, 1)
        || !whole(&value["day"], 0, 1_000_000)
        || !whole(&value["people"], 1, 100_000)
        || !whole(&value["carried_food"], 0, 100_000_000)
        || !whole(&value["meal_due"], 0, n(&value["people"], 0))
        || !whole(&value["accessible_wild_food"], 0, 100_000_000)
        || n(&value["planning_food"], -1)
            != (n(&value["carried_food"], 0) - n(&value["meal_due"], 0)).max(0)
        || !value["source"].is_string()
        || !value["access"].is_string()
        || !whole(&value["fatigue"], 0, 6)
        || !whole(&value["underfed_days"], 0, 1_000_000)
        || !value["work_before_meal"].is_boolean()
        || (value["work_before_meal"] == true && n(&value["meal_due"], 0) <= 0)
    {
        return vec!["Frontier needs changed its actual food or timing observations".into()];
    }
    vec![]
}

pub fn errors(state: &Value, graph: &Value) -> Vec<String> {
    let model = &state["frontier"]["survival"];
    if model.is_null() {
        return vec![];
    }
    if !model.is_object()
        || model.as_object().map_or(0, |x| x.len()) != 5
        || !whole(&model["version"], 1, 2)
        || !whole(&model["started_day"], 0, n(&graph["simulation_day"], 0))
        || model["meal_order"] != "chosen_foraging_before_meal"
        || !["common", "residents_only"].contains(&model["wild_food_access"].as_str().unwrap_or(""))
        || !model["origin"].is_string()
    {
        return vec!["Invalid frontier survival rules".into()];
    }
    if graph["sites"].as_array().is_some_and(|sites| {
        sites.iter().any(|s| {
            s.get("wild_food_access").is_some()
                && !["common", "residents_only"]
                    .contains(&s["wild_food_access"].as_str().unwrap_or(""))
        })
    }) {
        return vec!["Invalid wild-food access policy".into()];
    }
    if let Some(decisions) = state["decisions"].as_object() {
        for d in decisions.values() {
            if d.get("frontier_needs").is_some() {
                let e = decision_errors(&d["frontier_needs"]);
                if !e.is_empty() {
                    return e;
                }
            }
        }
    }
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn urgent_foraging_keeps_ready_admission_without_inventing_unavailable_entry() {
        let state = json!({"frontier":{"survival":{"version":2}}});
        let hungry = json!({"food":0,"hunger":1});
        let options = json!({"forage":3,"enter_settlement":5,"claim":4,"rest":1});
        assert_eq!(prioritize(&state,&hungry,4,&options),
            json!({"forage":36,"enter_settlement":60,"rest":1}));
        assert!(prioritize(&state,&hungry,4,&json!({"forage":3,"rest":1}))
            .get("enter_settlement").is_none());
        let legacy = json!({"frontier":{"survival":{"version":1}}});
        assert_eq!(prioritize(&legacy,&hungry,4,&options), options);
    }
    #[test]
    fn emergency_food_priority_preserves_only_already_offered_agreement_exit_rights() {
        let state = json!({"frontier":{"survival":{"version":2}}});
        let hungry = json!({"food":0,"hunger":1});
        for forage in [false, true] {
            let mut offered = json!({"rest":1,"cofounding_withdraw":2,
                "cofounding_cancel":3,"cofounding_reconsider":4,"cofounding_build":5});
            if forage { offered["forage"] = json!(3); }
            let prioritized = prioritize(&state, &hungry, 4, &offered);
            for right in ["cofounding_withdraw", "cofounding_cancel", "cofounding_reconsider"] {
                assert_eq!(prioritized[right], offered[right], "survival urgency cannot revoke an offered right or force it with a weight boost");
            }
            assert!(prioritized.get("cofounding_build").is_none());
            assert_eq!(prioritize(&state, &hungry, 4, &json!({"rest":1})), json!({"rest":1}),
                "priority never creates an exit without a current authorized offer");
            let legacy = json!({"frontier":{"survival":{"version":1}}});
            assert_eq!(prioritize(&legacy, &hungry, 4, &offered), offered);
        }
    }
    #[test]
    fn priority_preserves_only_urgent_frontier_survival_choices() {
        let state = json!({"frontier":{"survival":{"version":2}}});
        let party = json!({"food":2,"hunger":1});
        assert_eq!(
            prioritize(&state, &party, 4, &json!({"forage":3,"travel":5,"rest":1})),
            json!({"forage":36,"rest":1})
        );
        assert_eq!(
            prioritize(
                &state,
                &party,
                4,
                &json!({"travel":2,"survey":1,"claim":4,"rest":1})
            ),
            json!({"travel":24,"survey":12,"rest":1})
        );
    }
}
