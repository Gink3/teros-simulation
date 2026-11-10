mod common;
use serde_json::{json, Value};
use std::io::Read;
use teros_simulation::{
    residents::{learned_values, organizations, politics, value_salience as salience},
    scheduler, util,
};

fn world() -> Value {
    let mut raw = String::new();
    flate2::read::GzDecoder::new(&include_bytes!("fixtures/government-charter-enact.json.gz")[..])
        .read_to_string(&mut raw)
        .unwrap();
    let mut f: Value = serde_json::from_str(&raw).unwrap();
    util::canonicalize_in_place(&mut f);
    f["before"].clone()
}
fn opening() -> Value {
    let mut raw = String::new();
    flate2::read::GzDecoder::new(&include_bytes!("fixtures/world-forest-16-30.json.gz")[..])
        .read_to_string(&mut raw)
        .unwrap();
    let mut f: Value = serde_json::from_str(&raw).unwrap();
    util::canonicalize_in_place(&mut f);
    f["before"].clone()
}
fn setup() -> (Value, String) {
    let mut w = world();
    learned_values::enable(&mut w).unwrap();
    salience::enable(&mut w).unwrap();
    (w, "person/founder/1/0".into())
}
fn axis(w: &mut Value, id: &str, name: &str, position: i64, importance: i64) {
    let a = &mut w["society"]["people"][id]["politics"]["learned"]["axes"][name];
    a["position"] = json!(position);
    a["importance"] = json!(importance);
}
fn all(w: &mut Value, id: &str, position: i64, importance: i64) {
    for name in [
        "authority",
        "participation",
        "heredity",
        "redistribution",
        "communal_ownership",
        "local_autonomy",
    ] {
        axis(w, id, name, position, importance);
    }
}
fn program(value: i64) -> Value {
    json!({"authority":value,"participation":value,"heredity":value,"redistribution":value,"communal_ownership":value,"local_autonomy":value})
}
#[test]
fn explicit_activation_preserves_people_history_and_legacy_evaluation() {
    let mut w = world();
    assert!(salience::enable(&mut w).is_err());
    learned_values::enable(&mut w).unwrap();
    let before = w.clone();
    salience::enable(&mut w).unwrap();
    for field in ["setting_history", "regional_graph"] {
        assert_eq!(w[field], before[field]);
    }
    assert_eq!(w["society"]["people"], before["society"]["people"]);
    let same = w.clone();
    salience::enable(&mut w).unwrap();
    assert_eq!(same, w);
    assert!(politics::errors(&w["society"], 64).is_empty());
    w["regional_graph"]["day_work"] = json!({});
    assert!(salience::enable(&mut w).is_err());
    let mut orphan = world();
    orphan["society"]["politics"]["value_salience"] =
        same["society"]["politics"]["value_salience"].clone();
    assert!(!politics::errors(&orphan["society"], 64).is_empty());
}
#[test]
fn importance_changes_ranking_and_indifference_is_not_perfect_agreement() {
    let (mut w, id) = setup();
    all(&mut w, &id, 0, 5000);
    axis(&mut w, &id, "authority", 10000, 5000);
    let s = &w["society"];
    assert_eq!(organizations::fit(s, &id, &program(100)), 17);
    assert_eq!(organizations::fit(s, &id, &program(0)), 84);
    all(&mut w, &id, 0, 0);
    axis(&mut w, &id, "authority", 10000, 10000);
    assert_eq!(organizations::fit(&w["society"], &id, &program(100)), 100);
    assert_eq!(organizations::fit(&w["society"], &id, &program(0)), 0);
    axis(&mut w, &id, "authority", 10000, 0);
    assert_eq!(organizations::fit(&w["society"], &id, &program(100)), 50);
    assert_eq!(organizations::fit(&w["society"], &id, &program(0)), 50);
    assert_eq!(salience::fit(&w["society"], &id, &json!({"force":100})), 50);
    w["society"]["politics"]
        .as_object_mut()
        .unwrap()
        .remove("value_salience");
    assert_eq!(organizations::fit(&w["society"], &id, &program(100)), 17);
}
#[test]
fn affinities_share_fixed_point_scores_and_do_not_assign_membership() {
    let (mut w, id) = setup();
    all(&mut w, &id, 0, 0);
    axis(&mut w, &id, "authority", 5049, 10000);
    w["society"]["politics"]["ideologies"]["example"] = program(51);
    let before = w["society"]["organizations"].clone();
    // Compute distance before display rounding: |50.49-51| is 0.51, not 1.
    assert_eq!(politics::affinities(&w["society"], &id)["example"], 100);
    assert_eq!(organizations::fit(&w["society"], &id, &program(51)), 100);
    assert_eq!(w["society"]["organizations"], before);
    axis(&mut w, &id, "authority", 0, 10000);
    assert_eq!(politics::affinities(&w["society"], &id)["example"], 49);
}
#[test]
fn malformed_policies_and_invalid_weights_fail_validation() {
    let (w, id) = setup();
    for (key, value) in [
        ("version", json!(2)),
        ("enabled_day", json!(65)),
        ("axes", json!(["force"])),
        ("surprise", json!(true)),
    ] {
        let mut bad = w.clone();
        bad["society"]["politics"]["value_salience"][key] = value;
        assert!(!politics::errors(&bad["society"], 64).is_empty(), "{key}");
    }
    for value in [json!(-1), json!(10001), json!(0.5)] {
        let mut bad = w.clone();
        bad["society"]["people"][&id]["politics"]["learned"]["axes"]["authority"]["importance"] =
            value;
        assert!(!politics::errors(&bad["society"], 64).is_empty());
    }
}
#[test]
fn real_invitation_endorsement_uses_importance_and_rejects_stale_inputs() {
    let (mut w, leader) = setup();
    let learner = "person/founder/1/1";
    all(&mut w, &leader, 10000, 5000);
    all(&mut w, learner, 0, 0);
    axis(&mut w, learner, "authority", 10000, 10000);
    w["society"]["people"][&leader]["weights"]["organize"] = json!(100);
    w["society"]["people"][&leader]["weights"]["wait"] = json!(0);
    w["society"]["people"][learner]["weights"]["associate"] = json!(100);
    w["society"]["people"][learner]["weights"]["wait"] = json!(0);
    let invite = organizations::propose(
        &w["society"],
        &w["regional_graph"],
        "association_invite",
        &leader,
        "",
        65,
    );
    assert_eq!(invite["kind"], "association_invite", "{invite}");
    let result = organizations::commit(&mut w, &invite).unwrap();
    assert_eq!(result["committed"], true, "{result}");
    let target = w["society"]["organizations"]["invitations"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap()
        .clone();
    let p = organizations::propose(
        &w["society"],
        &w["regional_graph"],
        "association_endorse",
        learner,
        &target,
        65,
    );
    assert_eq!(p["program_fit"], 100, "{p}");
    assert_eq!(
        organizations::choice(&w["society"]["people"][learner], &p, 100),
        100
    );
    let old = w.clone();
    axis(&mut w, learner, "authority", 10000, 5000);
    let same_fit = organizations::propose(
        &w["society"],
        &w["regional_graph"],
        "association_endorse",
        learner,
        &target,
        65,
    );
    assert_eq!(same_fit["program_fit"], p["program_fit"]);
    let edited_same_fit = w.clone();
    assert_eq!(
        organizations::commit(&mut w, &p).unwrap()["reason"],
        "stale_inputs"
    );
    assert_eq!(w, edited_same_fit);
    w = old.clone();
    w["society"]["people"][learner]["politics"]["learned"]["axes"]["authority"]["conviction"] =
        json!(10000);
    assert_eq!(
        organizations::propose(
            &w["society"],
            &w["regional_graph"],
            "association_endorse",
            learner,
            &target,
            65
        ),
        p
    );
    w = old.clone();
    axis(&mut w, learner, "participation", 0, 10000);
    let edited = w.clone();
    let refused = organizations::commit(&mut w, &p).unwrap();
    assert_eq!(refused["reason"], "stale_inputs");
    assert_eq!(w, edited);
    let fresh = organizations::propose(
        &w["society"],
        &w["regional_graph"],
        "association_endorse",
        learner,
        &target,
        65,
    );
    assert_eq!(fresh["program_fit"], 50);
    assert_eq!(
        organizations::choice(&w["society"]["people"][learner], &fresh, 100),
        50
    );
    w = old;
    assert_eq!(
        organizations::commit(&mut w, &p).unwrap()["committed"],
        true
    );
    assert!(
        w["society"]["organizations"]["invitations"][&target]["signatures"]
            .get(learner)
            .is_some()
    );
    let decision = &w["society"]["decisions"][util::s(&p["action_id"])];
    assert_eq!(
        decision["value_salience"],
        p["expected_person"]["value_salience"]
    );
    assert!(salience::decision_errors(decision).is_empty());
    let mut forged = decision.clone();
    forged["association_context"]["program_fit"] = json!(0);
    assert!(!salience::decision_errors(&forged).is_empty());
    let other = "person/founder/1/3";
    w["society"]["people"][other]["weights"]["associate"] = json!(100);
    w["society"]["people"][other]["weights"]["wait"] = json!(0);
    all(&mut w, other, 10000, 5000);
    let endorse = organizations::propose(
        &w["society"],
        &w["regional_graph"],
        "association_endorse",
        other,
        &target,
        65,
    );
    assert_eq!(
        organizations::commit(&mut w, &endorse).unwrap()["committed"],
        true
    );
    w["regional_graph"]["simulation_day"] = json!(65);
    let ratify = organizations::propose(
        &w["society"],
        &w["regional_graph"],
        "association_ratify",
        &leader,
        &target,
        66,
    );
    assert_eq!(
        organizations::commit(&mut w, &ratify).unwrap()["committed"],
        true
    );
    let movement = w["society"]["organizations"]["movements"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap()
        .clone();
    w["regional_graph"]["simulation_day"] = json!(66);
    let leave = organizations::propose(
        &w["society"],
        &w["regional_graph"],
        "association_leave",
        learner,
        &movement,
        67,
    );
    assert_eq!(leave["program_fit"], 100);
    let leaving_decision = teros_simulation::residents::prepare_decision(&mut w, &leave).unwrap();
    assert_eq!(
        leaving_decision["association_context"]["program"],
        program(100)
    );
    assert!(salience::decision_errors(&leaving_decision).is_empty());
    // Subsequent edits must not reinterpret an honest past choice.
    axis(&mut w, learner, "authority", 0, 0);
    assert!(
        salience::decision_errors(&w["society"]["decisions"][util::s(&p["action_id"])]).is_empty()
    );
}
#[test]
fn opted_in_world_matches_serialized_atomic_job_continuation() {
    let mut full = opening();
    learned_values::enable(&mut full).unwrap();
    salience::enable(&mut full).unwrap();
    teros_simulation::residents::social_learning::enable(&mut full).unwrap();
    let mut resumed = full.clone();
    for _ in 0..8 {
        scheduler::process_day(&mut full).unwrap();
    }
    let mut n = 0;
    while util::i(&resumed["regional_graph"]["simulation_day"]) < 8 {
        scheduler::process_job(&mut resumed).unwrap();
        n += 1;
        if n % 13 == 0 {
            let bad = scheduler::validate_checkpoint(&mut resumed);
            assert!(bad.is_empty(), "{bad:?}");
            resumed = serde_json::from_str(&resumed.to_string()).unwrap();
        }
    }
    for w in [&full, &resumed] {
        assert!(
            scheduler::validate(w).is_empty(),
            "{:?}",
            scheduler::validate(w)
        );
    }
    for field in [
        "regional_plan",
        "regional_graph",
        "society",
        "regional_wildlife",
        "setting_history",
    ] {
        assert_eq!(
            common::semantic_blocks(&full[field]),
            common::semantic_blocks(&resumed[field]),
            "{field}"
        );
    }
}
