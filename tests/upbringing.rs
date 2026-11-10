mod common;
use serde_json::{json, Value};
use std::io::Read;
use teros_simulation::{
    residents::{
        self, learned_values as learned, politics, social_learning as social, upbringing,
        value_salience,
    },
    scheduler, util,
};
const CHILD: &str = "person/founder/0/2";
const PARENT: &str = "person/founder/0/0";
fn opening() -> Value {
    let mut raw = String::new();
    flate2::read::GzDecoder::new(&include_bytes!("fixtures/world-forest-16-30.json.gz")[..])
        .read_to_string(&mut raw)
        .unwrap();
    let mut f: Value = serde_json::from_str(&raw).unwrap();
    util::canonicalize_in_place(&mut f);
    f["before"].clone()
}
fn setup() -> Value {
    let mut w = opening();
    learned::enable(&mut w).unwrap();
    upbringing::enable(&mut w).unwrap();
    upbringing::initialize_opening_children(&mut w).unwrap();
    w
}
fn choose_topic(w: &mut Value, topic: &str) {
    for (key, a) in w["society"]["people"][PARENT]["politics"]["learned"]["axes"]
        .as_object_mut()
        .unwrap()
    {
        a["importance"] = json!(if key == topic { 10000 } else { 0 });
    }
    w["society"]["people"][PARENT]["weights"]["teach_values"] = json!(100);
    w["society"]["people"][PARENT]["weights"]["wait"] = json!(0);
    w["society"]["people"][CHILD]["weights"]["learn_values"] = json!(100);
    w["society"]["people"][CHILD]["weights"]["wait"] = json!(0);
}
fn talk(w: &mut Value, day: i64) -> Value {
    w["regional_graph"]["simulation_day"] = json!(day - 1);
    let p = social::propose(w, PARENT, CHILD, day).unwrap();
    assert_eq!(p["kind"], "political_conversation");
    social::commit(w, &p).unwrap()
}
fn valid(w: &Value, day: i64) {
    assert!(
        learned::errors(&w["society"], day).is_empty(),
        "{:?}",
        learned::errors(&w["society"], day)
    );
    assert!(
        learned::world_errors(w).is_empty(),
        "{:?}",
        learned::world_errors(w)
    );
    assert!(
        upbringing::world_errors(w).is_empty(),
        "{:?}",
        upbringing::world_errors(w)
    );
}
#[test]
fn upgrades_preserve_existing_children_and_dependencies_and_reject_partial_days() {
    let mut w = opening();
    let before = w.clone();
    assert!(upbringing::enable(&mut w).is_err());
    assert_eq!(w, before);
    learned::enable(&mut w).unwrap();
    let people = w["society"]["people"].clone();
    let history = w["setting_history"].clone();
    upbringing::enable(&mut w).unwrap();
    assert_eq!(w["society"]["people"], people);
    assert_eq!(w["setting_history"], history);
    assert!(social::enabled(&w["society"]));
    assert!(value_salience::enabled(&w["society"]));
    let same = w.clone();
    upbringing::enable(&mut w).unwrap();
    assert_eq!(same, w);
    w["regional_graph"]["day_work"] = json!({});
    let same = w.clone();
    assert!(upbringing::enable(&mut w).is_err());
    assert_eq!(same, w);
}
#[test]
fn opening_children_have_unknown_values_without_erasing_declared_adult_beliefs() {
    let mut w = opening();
    learned::enable(&mut w).unwrap();
    let adult = w["society"]["people"][PARENT].clone();
    upbringing::enable(&mut w).unwrap();
    let history = w["setting_history"].clone();
    upbringing::initialize_opening_children(&mut w).unwrap();
    assert_eq!(w["society"]["people"][PARENT], adult);
    assert_eq!(w["setting_history"], history);
    assert!(w["society"]["people"][CHILD]["politics"]["learned"]["axes"]
        .as_object()
        .unwrap()
        .is_empty());
    assert!(politics::preferences(&w["society"], CHILD)
        .as_object()
        .unwrap()
        .values()
        .all(Value::is_null));
    assert!(learned::values(&w["society"], CHILD)
        .as_object()
        .unwrap()
        .values()
        .all(Value::is_null));
    assert!(politics::affinities(&w["society"], CHILD)
        .as_object()
        .unwrap()
        .values()
        .all(|v| *v == 50));
    assert!(!politics::complete_program(&politics::preferences(
        &w["society"],
        CHILD
    )));
    assert!(
        scheduler::validate(&w).is_empty(),
        "{:?}",
        scheduler::validate(&w)
    );
    let same = w.clone();
    upbringing::initialize_opening_children(&mut w).unwrap();
    assert_eq!(w, same);
    w["regional_graph"]["simulation_day"] = json!(1);
    assert!(upbringing::initialize_opening_children(&mut w).is_err());
}
#[test]
fn actual_births_start_unknown_and_preserve_biological_parentage() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/residents_reference.json")).unwrap();
    let row = &fixture["reproduction"][0];
    let mut w = row["before"].clone();
    util::canonicalize_in_place(&mut w);
    learned::enable(&mut w).unwrap();
    upbringing::enable(&mut w).unwrap();
    let ids: std::collections::BTreeSet<_> = w["society"]["people"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    for p in w["society"]["people"].as_object_mut().unwrap().values_mut() {
        for a in p["politics"]["learned"]["axes"]
            .as_object_mut()
            .unwrap()
            .values_mut()
        {
            a["position"] = json!(9999);
        }
    }
    for _ in 0..util::i(&row["days"]) {
        let day = util::i(&w["regional_graph"]["simulation_day"]) + 1;
        let meals: Vec<_> = w["regional_graph"]["sites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| (util::s(&s["id"]).to_owned(), util::i(&s["population"])))
            .collect();
        for (place, pop) in meals {
            politics::meal(
                &mut w["society"],
                &place,
                day,
                pop,
                pop,
                "supplied birth fixture",
            );
        }
        residents::reproduction::advance(&mut w, day).unwrap();
        w["regional_graph"]["simulation_day"] = json!(day);
    }
    let children: Vec<_> = w["society"]["people"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(id, _)| !ids.contains(*id))
        .collect();
    assert!(!children.is_empty());
    for (_, p) in children {
        assert!(p["politics"]["learned"]["axes"]
            .as_object()
            .unwrap()
            .is_empty());
        assert_eq!(p["politics"]["upbringing"]["origin"], "birth");
        assert_eq!(p["parent_ids"].as_array().unwrap().len(), 2);
        assert!(p["inheritance"].is_object());
        let mut bad = w.clone();
        let child_id = util::s(&p["id"]);
        bad["society"]["people"][child_id]["politics"]
            .as_object_mut()
            .unwrap()
            .remove("upbringing");
        bad["society"]["people"][child_id]["politics"]["learned"]["axes"] = w["society"]["people"]
            .as_object()
            .unwrap()
            .values()
            .find(|p| !upbringing::enrolled(p))
            .unwrap()["politics"]["learned"]["axes"]
            .clone();
        assert!(!upbringing::errors(
            &bad["society"],
            util::i(&w["regional_graph"]["simulation_day"])
        )
        .is_empty());
    }
    valid(&w, util::i(&w["regional_graph"]["simulation_day"]));
}
#[test]
fn only_joint_consent_introduces_a_belief_and_keeps_its_first_receipt() {
    let mut w = setup();
    choose_topic(&mut w, "authority");
    w["society"]["people"][PARENT]["weights"]["teach_values"] = json!(0);
    assert_eq!(talk(&mut w, 7)["accepted"], false);
    assert!(
        w["society"]["people"][CHILD]["politics"]["upbringing"]["introductions"]
            .as_object()
            .unwrap()
            .is_empty()
    );
    choose_topic(&mut w, "authority");
    let accepted = talk(&mut w, 14);
    assert_eq!(accepted["accepted"], true);
    let first = w["society"]["people"][CHILD]["politics"]["upbringing"]["introductions"]
        ["authority"]
        .clone();
    assert_eq!(first["receipt"], accepted["receipt"]);
    assert!(politics::preferences(&w["society"], CHILD)["authority"].is_number());
    assert!(politics::preferences(&w["society"], CHILD)["heredity"].is_null());
    talk(&mut w, 21);
    assert_eq!(
        w["society"]["people"][CHILD]["politics"]["upbringing"]["introductions"]["authority"],
        first
    );
    valid(&w, 21);
}
#[test]
fn a_complete_program_requires_each_actual_first_encounter() {
    let mut w = setup();
    for (n, topic) in [
        "authority",
        "participation",
        "heredity",
        "redistribution",
        "communal_ownership",
        "local_autonomy",
    ]
    .iter()
    .enumerate()
    {
        assert!(!politics::complete_program(&politics::preferences(
            &w["society"],
            CHILD
        )));
        choose_topic(&mut w, topic);
        assert_eq!(talk(&mut w, (n as i64 + 1) * 7)["accepted"], true);
        valid(&w, (n as i64 + 1) * 7);
    }
    assert!(politics::complete_program(&politics::preferences(
        &w["society"],
        CHILD
    )));
    assert_eq!(
        w["society"]["people"][CHILD]["politics"]["upbringing"]["introductions"]
            .as_object()
            .unwrap()
            .len(),
        6
    );
}
#[test]
fn original_exposure_survives_later_topics_json_and_diagnostic_eviction() {
    let mut w = setup();
    choose_topic(&mut w, "authority");
    talk(&mut w, 7);
    choose_topic(&mut w, "redistribution");
    talk(&mut w, 14);
    for day in 15..80 {
        teros_simulation::history::record(
            &mut w,
            "welfare",
            "political_reconsideration",
            PARENT,
            json!({"declared_test_event":true}),
            day,
            "declared archive pressure",
            json!([]),
        );
    }
    w["setting_history"]["events"] = json!([]);
    w = serde_json::from_str(&w.to_string()).unwrap();
    valid(&w, 80);
    let mut bad = w.clone();
    bad["society"]["people"][CHILD]["politics"]["upbringing"]["introductions"]["authority"]
        ["receipt"] = json!(999999);
    assert!(!upbringing::world_errors(&bad).is_empty());
    let mut bad = w.clone();
    bad["setting_history"]["chronicle"]["blocks"][0]["payload_sha256"] = json!("bad");
    assert!(!upbringing::world_errors(&bad).is_empty());
    let mut bad = w.clone();
    bad["society"]["people"][CHILD]["politics"]["upbringing"]["introductions"]["authority"]
        ["receipt"] = bad["society"]["people"][CHILD]["politics"]["upbringing"]["introductions"]
        ["redistribution"]["receipt"]
        .clone();
    assert!(!upbringing::world_errors(&bad).is_empty());
}
#[test]
fn unknown_governance_axes_cannot_become_a_zero_platform_or_eat_a_learning_opportunity() {
    let mut w = setup();
    let day = 20 * 365;
    w["regional_graph"]["simulation_day"] = json!(day - 1);
    let place = util::s(&w["society"]["people"][CHILD]["location"]).to_owned();
    let pop = residents::members(&w, &place).len() as i64;
    politics::meal(
        &mut w["society"],
        &place,
        day,
        0,
        pop,
        "controlled observed shortfall",
    );
    let before = w["society"]["people"][CHILD]["politics"]["learned"].clone();
    learned::review(&mut w, CHILD, day).unwrap();
    assert_eq!(w["society"]["people"][CHILD]["politics"]["learned"], before);
    // Use an occupied settlement to exercise the platform guards, not just age/site refusal.
    let mut raw = String::new();
    flate2::read::GzDecoder::new(&include_bytes!("fixtures/government-charter-enact.json.gz")[..])
        .read_to_string(&mut raw)
        .unwrap();
    let mut source: Value = serde_json::from_str(&raw).unwrap();
    util::canonicalize_in_place(&mut source);
    let mut town = source["before"].clone();
    learned::enable(&mut town).unwrap();
    upbringing::enable(&mut town).unwrap();
    let id = "person/founder/1/0";
    // Declare a fresh proposal opportunity in this controlled political fixture.
    town["society"]["institutions"]["proposals"] = json!({});
    let day = util::i(&town["regional_graph"]["simulation_day"]) + 1;
    assert_eq!(
        residents::organizations::propose(
            &town["society"],
            &town["regional_graph"],
            "association_invite",
            id,
            "",
            day
        )["kind"],
        "association_invite"
    );
    assert_eq!(
        teros_simulation::government::propose(
            &town["society"],
            &town["regional_graph"],
            "institution_propose",
            id,
            "",
            day
        )["kind"],
        "institution_propose"
    );
    // Missing axes are invalid on this imported adult, but the proposal boundary
    // must avoid manufacturing a zero program before whole-world validation.
    town["society"]["people"][id]["politics"]["learned"]["axes"] = json!({});
    let day = util::i(&town["regional_graph"]["simulation_day"]) + 1;
    assert_eq!(
        residents::organizations::propose(
            &town["society"],
            &town["regional_graph"],
            "association_invite",
            &id,
            "",
            day
        ),
        json!({})
    );
    assert_eq!(
        teros_simulation::government::propose(
            &town["society"],
            &town["regional_graph"],
            "institution_propose",
            &id,
            "",
            day
        ),
        json!({})
    );
}
#[test]
fn malformed_enrollment_missing_exposures_and_orphan_policies_are_rejected() {
    let mut w = setup();
    choose_topic(&mut w, "authority");
    talk(&mut w, 7);
    for field in [
        "learning",
        "social_learning",
        "value_salience",
        "upbringing",
    ] {
        let mut bad = w.clone();
        bad["society"]["politics"]
            .as_object_mut()
            .unwrap()
            .remove(field);
        assert!(!politics::errors(&bad["society"], 7).is_empty(), "{field}");
    }
    for (key, value) in [
        ("origin", json!("invented")),
        ("born_day", json!(-99999)),
        ("enrolled_day", json!(8)),
        ("version", json!(2)),
        ("extra", json!(true)),
    ] {
        let mut bad = w.clone();
        bad["society"]["people"][CHILD]["politics"]["upbringing"][key] = value;
        assert!(!politics::errors(&bad["society"], 7).is_empty(), "{key}");
    }
    let mut bad = w.clone();
    bad["society"]["people"][CHILD]["politics"]["upbringing"]["introductions"] = json!({});
    assert!(!politics::errors(&bad["society"], 7).is_empty());
    let mut bad = w.clone();
    bad["society"]["people"][CHILD]["politics"]["learned"]["axes"]["wealth"] =
        json!({"position":5000,"importance":5000,"conviction":5000,"remainder":0});
    assert!(!politics::errors(&bad["society"], 7).is_empty());
}
#[test]
fn autonomous_childhood_learning_matches_serialized_job_continuation() {
    let mut full = setup();
    for p in full["society"]["people"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        p["weights"]["teach_values"] = json!(100);
        p["weights"]["learn_values"] = json!(100);
        p["weights"]["wait"] = json!(0);
    }
    let mut resumed = full.clone();
    for _ in 0..14 {
        scheduler::process_day(&mut full).unwrap();
    }
    let mut jobs = 0;
    while util::i(&resumed["regional_graph"]["simulation_day"]) < 14 {
        scheduler::process_job(&mut resumed).unwrap();
        jobs += 1;
        if jobs % 11 == 0 {
            let bad = scheduler::validate_checkpoint(&mut resumed);
            assert!(bad.is_empty(), "{bad:?}");
            resumed = serde_json::from_str(&resumed.to_string()).unwrap();
        }
    }
    for w in [&full, &resumed] {
        let bad = scheduler::validate(w);
        assert!(bad.is_empty(), "{bad:?}");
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
    assert!(
        !full["society"]["people"][CHILD]["politics"]["upbringing"]["introductions"]
            .as_object()
            .unwrap()
            .is_empty()
    );
}
