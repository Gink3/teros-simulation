mod common;
use serde_json::{json, Value};
use std::io::Read;
use teros_simulation::{
    residents::{self, learned_values as learned, politics},
    scheduler, util,
};
fn opening() -> Value {
    let mut raw = String::new();
    flate2::read::GzDecoder::new(&include_bytes!("fixtures/world-forest-16-30.json.gz")[..])
        .read_to_string(&mut raw)
        .unwrap();
    let mut fixture: Value = serde_json::from_str(&raw).unwrap();
    util::canonicalize_in_place(&mut fixture);
    fixture["before"].clone()
}
fn adult(w: &Value) -> String {
    w["society"]["people"]
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, p)| util::i(&p["born_day"]) < -20 * 365)
        .unwrap()
        .0
        .clone()
}
fn setup() -> (Value, String) {
    let mut w = opening();
    let id = adult(&w);
    learned::enable(&mut w).unwrap();
    let profile = w["society"]["people"][&id]["politics"]["profile"]
        .as_str()
        .unwrap()
        .to_string();
    w["society"]["politics"]["profiles"][&profile]["food_response"] = json!({"redistribution":2});
    w["society"]["people"][&id]["weights"]["reconsider"] = json!(100);
    w["society"]["people"][&id]["weights"]["wait"] = json!(0);
    w["society"]["people"][&id]["politics"]["learned"]["axes"]["redistribution"] =
        json!({"position":1000,"importance":10000,"conviction":0,"remainder":0});
    (w, id)
}
fn observe(w: &mut Value, id: &str, day: i64, received: i64) {
    w["regional_graph"]["simulation_day"] = json!(day - 1);
    let place = w["society"]["people"][id]["location"]
        .as_str()
        .unwrap()
        .to_string();
    let pop = residents::members(w, &place).len() as i64;
    politics::meal(
        &mut w["society"],
        &place,
        day,
        received * pop,
        pop,
        "declared controlled ration allocation",
    );
}
#[test]
fn conversion_preserves_current_preferences_and_does_not_invent_new_values_or_past() {
    let mut w = opening();
    let id = adult(&w);
    let old = politics::preferences(&w["society"], &id);
    let hist = w["setting_history"].clone();
    learned::enable(&mut w).unwrap();
    assert_eq!(politics::preferences(&w["society"], &id), old);
    assert!(learned::values(&w["society"], &id)["force"].is_null());
    assert_eq!(w["setting_history"], hist);
    let same = w.clone();
    learned::enable(&mut w).unwrap();
    assert_eq!(w, same);
    assert!(
        scheduler::validate(&w).is_empty(),
        "{:?}",
        scheduler::validate(&w)
    );
}
#[test]
fn chosen_learning_exceeds_lifetime_cap_and_reaches_both_endpoints() {
    let (mut w, id) = setup();
    let old_experience = w["society"]["people"][&id]["politics"]["experience"].clone();
    for n in 1..=50 {
        observe(&mut w, &id, n * 7, 0);
        learned::review(&mut w, &id, n * 7).unwrap();
    }
    assert_eq!(
        learned::position(&w["society"], &id, "redistribution"),
        Some(10000)
    );
    assert_eq!(
        w["society"]["people"][&id]["politics"]["experience"],
        old_experience
    );
    assert_eq!(
        politics::preferences(&w["society"], &id)["redistribution"],
        100
    );
    assert!(
        learned::world_errors(&w).is_empty(),
        "{:?}",
        learned::world_errors(&w)
    );
    assert!(
        learned::errors(&w["society"], 350).is_empty(),
        "{:?}",
        learned::errors(&w["society"], 350)
    );
    let profile = w["society"]["people"][&id]["politics"]["profile"]
        .as_str()
        .unwrap()
        .to_string();
    w["society"]["politics"]["profiles"][&profile]["food_response"] = json!({"redistribution":-2});
    for n in 51..=100 {
        observe(&mut w, &id, n * 7, 0);
        learned::review(&mut w, &id, n * 7).unwrap();
    }
    assert_eq!(
        learned::position(&w["society"], &id, "redistribution"),
        Some(0)
    );
    assert!(learned::errors(&w["society"], 700).is_empty());
    assert!(learned::world_errors(&w).is_empty());
}
#[test]
fn refusal_is_named_durable_and_does_not_spend_resources_or_rewrite_values() {
    let (mut w, id) = setup();
    w["society"]["people"][&id]["weights"]["reconsider"] = json!(0);
    observe(&mut w, &id, 7, 0);
    let before = w["society"]["people"][&id]["politics"]["learned"]["axes"].clone();
    let sites = w["regional_graph"]["sites"].clone();
    let groups = w["regional_graph"]["groups"].clone();
    let labor = w["society"]["labor"].clone();
    learned::review(&mut w, &id, 7).unwrap();
    let proof = &w["society"]["people"][&id]["politics"]["learned"]["latest_review"];
    assert_eq!(proof["decision"]["accepted"], false);
    assert_eq!(proof["decision"]["actor_id"], id);
    assert_eq!(
        w["society"]["people"][&id]["politics"]["learned"]["axes"],
        before
    );
    assert_eq!(w["regional_graph"]["sites"], sites);
    assert_eq!(w["regional_graph"]["groups"], groups);
    assert_eq!(w["society"]["labor"], labor);
    let row = w["setting_history"]["events"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert_eq!(row["data"]["attribution"]["actor_id"], id);
    assert_eq!(row["data"]["chronicle"], true);
    assert!(learned::world_errors(&w).is_empty());
    let same = w.clone();
    learned::review(&mut w, &id, 7).unwrap();
    assert_eq!(w, same, "Retry rerolled or repeated the transaction");
}
#[test]
fn missing_food_evidence_children_and_dead_residents_do_not_review() {
    let (mut w, id) = setup();
    w["regional_graph"]["simulation_day"] = json!(6);
    let before = w.clone();
    learned::review(&mut w, &id, 7).unwrap();
    assert_eq!(w, before);
    observe(&mut w, &id, 7, 1);
    let before = w.clone();
    learned::review(&mut w, &id, 7).unwrap();
    assert_eq!(w, before);
    observe(&mut w, &id, 8, 0);
    w["society"]["people"][&id]["born_day"] = json!(0);
    let before = w.clone();
    learned::review(&mut w, &id, 8).unwrap();
    assert_eq!(w, before);
    w["society"]["people"][&id]["born_day"] = json!(-10000);
    w["society"]["people"][&id]["alive"] = json!(false);
    let before = w.clone();
    learned::review(&mut w, &id, 8).unwrap();
    assert_eq!(w, before);
}
#[test]
fn tiny_learning_survives_roundtrip_and_conviction_is_not_an_absolute_lock() {
    let (mut w, id) = setup();
    w["society"]["people"][&id]["politics"]["learned"]["axes"]["redistribution"]["importance"] =
        json!(100);
    w["society"]["people"][&id]["politics"]["learned"]["axes"]["redistribution"]["conviction"] =
        json!(10000);
    for n in 1..=20 {
        observe(&mut w, &id, n * 7, 0);
        learned::review(&mut w, &id, n * 7).unwrap();
        w = serde_json::from_str(&w.to_string()).unwrap();
    }
    assert_eq!(
        learned::position(&w["society"], &id, "redistribution"),
        Some(1002)
    );
    assert!(learned::errors(&w["society"], 140).is_empty());
    assert!(learned::world_errors(&w).is_empty());
}
#[test]
fn organizations_use_current_learned_positions_not_the_old_profile() {
    let (mut w, id) = setup();
    let mut program = politics::preferences(&w["society"], &id);
    program["redistribution"] = json!(100);
    let before = residents::organizations::fit(&w["society"], &id, &program);
    for n in 1..=45 {
        observe(&mut w, &id, n * 7, 0);
        learned::review(&mut w, &id, n * 7).unwrap();
    }
    assert!(residents::organizations::fit(&w["society"], &id, &program) > before);
    assert_eq!(
        residents::organizations::fit(&w["society"], &id, &program),
        100
    );
}
#[test]
fn saved_review_rejects_forged_changes_and_keeps_evidence_outside_diagnostic_ring() {
    let (mut w, id) = setup();
    observe(&mut w, &id, 7, 0);
    learned::review(&mut w, &id, 7).unwrap();
    w["setting_history"]["events"] = json!([]);
    assert!(learned::world_errors(&w).is_empty());
    let mut bad = w.clone();
    bad["society"]["people"][&id]["politics"]["learned"]["latest_review"]["changes"]
        ["redistribution"]["response"] = json!(199);
    assert!(!learned::world_errors(&bad).is_empty());
    let mut bad = w.clone();
    bad["society"]["people"][&id]["politics"]["learned"]["axes"]["redistribution"]["position"] =
        json!(9999);
    assert!(!learned::errors(&bad["society"], 7).is_empty());
    let mut bad = w.clone();
    bad["setting_history"]["chronicle"]["index"] = json!({});
    assert!(!learned::world_errors(&bad).is_empty());
    let mut bad = w.clone();
    bad["society"]["people"][&id]["politics"]["learned"]["axes"]["redistribution"]["remainder"] =
        json!(i64::MIN);
    assert!(!learned::errors(&bad["society"], 7).is_empty());
}
#[test]
fn conversion_is_explicit_and_rejects_partial_days_without_mutation() {
    let mut w = opening();
    scheduler::process_job(&mut w).unwrap();
    let before = w.clone();
    assert!(learned::enable(&mut w).is_err());
    assert_eq!(w, before);
    let mut w = opening();
    let id = adult(&w);
    w["society"]["people"][&id]["politics"]["learned"] = json!({});
    assert!(!politics::errors(&w["society"], 0).is_empty());
}
#[test]
fn complete_days_and_interrupted_jobs_match_with_learning_enabled() {
    let mut full = opening();
    // A declared short-supply opening, rather than injecting opinion changes.
    // Food conservation retains the matching initial ledger; ordinary choices
    // and meals must generate the actual hungry observation and review.
    for party in full["society"]["frontier"]["parties"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        party["food"] = json!(8);
        party["ledger"]["initial_food"] = json!(8);
    }
    for person in full["society"]["people"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        person["weights"]["work"] = json!(0);
        person["weights"]["wait"] = json!(0);
        person["weights"]["reconsider"] = json!(100);
    }
    full["setting_history"] =
        teros_simulation::history::empty(full["regional_graph"]["world"].as_str().unwrap());
    teros_simulation::history::sample(&mut full, 0);
    learned::enable(&mut full).unwrap();
    let mut interrupted = full.clone();
    for _ in 0..14 {
        scheduler::process_day(&mut full).unwrap();
    }
    // Persist after arbitrary jobs, including the welfare/institutions boundary.
    let mut checkpoints = 0;
    while util::i(&interrupted["regional_graph"]["simulation_day"]) < 14 {
        scheduler::process_job(&mut interrupted).unwrap();
        checkpoints += 1;
        if checkpoints % 11 == 0 {
            let errors = scheduler::validate_checkpoint(&mut interrupted);
            assert!(errors.is_empty(), "{errors:?}");
            interrupted = serde_json::from_str(&interrupted.to_string()).unwrap();
        }
    }
    assert!(
        scheduler::validate(&full).is_empty(),
        "{:?}",
        scheduler::validate(&full)
    );
    assert!(scheduler::validate(&interrupted).is_empty());
    for key in [
        "regional_plan",
        "regional_graph",
        "society",
        "setting_history",
        "regional_wildlife",
    ] {
        assert_eq!(
            common::semantic_blocks(&full[key]),
            common::semantic_blocks(&interrupted[key]),
            "{key}"
        );
    }
    assert!(checkpoints > 50);
    let rows = teros_simulation::chronicle::rows(&full["setting_history"]).unwrap();
    assert!(
        rows.iter().any(|r| r["kind"] == "political_reconsideration"
            && r["data"]["decision"]["accepted"] == true),
        "Full pipeline did not exercise accepted reconsideration"
    );
}
#[test]
fn newborns_receive_the_enabled_policy_without_inheriting_parental_learned_positions() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/residents_reference.json")).unwrap();
    let row = &fixture["reproduction"][0];
    let mut w = row["before"].clone();
    util::canonicalize_in_place(&mut w);
    learned::enable(&mut w).unwrap();
    let opening = w["society"]["people"].as_object().unwrap().len();
    let initial_ids: std::collections::BTreeSet<_> = w["society"]["people"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    for person in w["society"]["people"].as_object_mut().unwrap().values_mut() {
        for axis in person["politics"]["learned"]["axes"]
            .as_object_mut()
            .unwrap()
            .values_mut()
        {
            axis["position"] = json!(9999);
        }
    }
    for _ in 0..util::i(&row["days"]) {
        let day = util::i(&w["regional_graph"]["simulation_day"]) + 1;
        let meals: Vec<_> = w["regional_graph"]["sites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                (
                    s["id"].as_str().unwrap().to_string(),
                    util::i(&s["population"]),
                )
            })
            .collect();
        for (place, pop) in meals {
            politics::meal(
                &mut w["society"],
                &place,
                day,
                pop,
                pop,
                "declared supplied reproduction fixture",
            );
        }
        residents::reproduction::advance(&mut w, day).unwrap();
        w["regional_graph"]["simulation_day"] = json!(day);
    }
    assert!(w["society"]["people"].as_object().unwrap().len() > opening);
    for (id, child) in w["society"]["people"].as_object().unwrap() {
        if !initial_ids.contains(id) {
            assert!(child["politics"]["learned"]["axes"]
                .as_object()
                .unwrap()
                .values()
                .all(|a| a["position"] != 9999));
        }
    }
    let day = util::i(&w["regional_graph"]["simulation_day"]);
    assert!(
        learned::errors(&w["society"], day).is_empty(),
        "{:?}",
        learned::errors(&w["society"], day)
    );
    assert!(w["society"]["people"]
        .as_object()
        .unwrap()
        .values()
        .all(|p| p["politics"]["learned"].is_object()));
}

#[test]
fn an_older_residents_last_review_is_verified_from_compressed_durable_history() {
    let (mut w, id) = setup();
    observe(&mut w, &id, 7, 0);
    learned::review(&mut w, &id, 7).unwrap();
    let other = w["society"]["people"]
        .as_object()
        .unwrap()
        .iter()
        .find(|(key, p)| *key != &id && util::i(&p["born_day"]) < -20 * 365)
        .unwrap()
        .0
        .clone();
    let profile = w["society"]["people"][&other]["politics"]["profile"]
        .as_str()
        .unwrap()
        .to_owned();
    w["society"]["politics"]["profiles"][profile]["food_response"] = json!({"redistribution":2});
    w["society"]["people"][&other]["weights"]["reconsider"] = json!(100);
    w["society"]["people"][&other]["weights"]["wait"] = json!(0);
    for n in 2..=70 {
        observe(&mut w, &other, n * 7, 0);
        learned::review(&mut w, &other, n * 7).unwrap();
    }
    assert!(!w["setting_history"]["chronicle"]["blocks"]
        .as_array()
        .unwrap()
        .is_empty());
    w["setting_history"]["events"] = json!([]);
    assert!(learned::errors(&w["society"], 490).is_empty());
    assert!(
        learned::world_errors(&w).is_empty(),
        "{:?}",
        learned::world_errors(&w)
    );
    w["setting_history"]["chronicle"]["blocks"][0]["payload_sha256"] = json!("invalid");
    assert!(!learned::world_errors(&w).is_empty());
}
