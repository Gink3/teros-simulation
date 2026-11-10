mod common;
use serde_json::{json, Value};
use std::io::Read;
use teros_simulation::{
    residents::{self, cultures, learned_values as learned, politics, upbringing},
    scheduler, util,
};
const PARENT: &str = "person/founder/0/0";
const PARTNER: &str = "person/founder/0/1";
const CHILD: &str = "person/founder/0/2";
fn opening() -> Value {
    let mut raw = String::new();
    flate2::read::GzDecoder::new(&include_bytes!("fixtures/world-forest-16-30.json.gz")[..])
        .read_to_string(&mut raw)
        .unwrap();
    let mut f: Value = serde_json::from_str(&raw).unwrap();
    util::canonicalize_in_place(&mut f);
    f["before"].clone()
}
fn prepared() -> Value {
    let mut w = opening();
    learned::enable(&mut w).unwrap();
    upbringing::enable(&mut w).unwrap();
    upbringing::initialize_opening_children(&mut w).unwrap();
    w
}
fn setup() -> Value {
    let mut w = prepared();
    cultures::initialize(&mut w, &cultures::builtin()).unwrap();
    w
}
#[test]
fn declared_adults_know_all_subjects_while_children_resources_and_counters_stay_unchanged() {
    let mut w = prepared();
    let before = w.clone();
    cultures::initialize(&mut w, &cultures::builtin()).unwrap();
    for field in [
        "regional_plan",
        "regional_graph",
        "regional_wildlife",
        "setting_history",
    ] {
        assert_eq!(w[field], before[field], "{field}");
    }
    for (id, p) in w["society"]["people"].as_object().unwrap() {
        for field in [
            "genes",
            "location",
            "weights",
            "decision_counter",
            "caregiver_ids",
            "parent_ids",
        ] {
            assert_eq!(
                p[field], before["society"]["people"][id][field],
                "{id}/{field}"
            );
        }
        if upbringing::enrolled(p) {
            assert_eq!(*p, before["society"]["people"][id]);
            assert!(learned::values(&w["society"], id)
                .as_object()
                .unwrap()
                .values()
                .all(Value::is_null));
        } else {
            assert_eq!(
                p["politics"]["learned"]["axes"].as_object().unwrap().len(),
                19
            );
            assert!(p["politics"]["cultural_background"].is_object());
        }
    }
    assert!(
        scheduler::validate(&w).is_empty(),
        "{:?}",
        scheduler::validate(&w)
    );
    assert_ne!(
        w["society"]["people"][PARENT]["politics"]["learned"]["axes"],
        w["society"]["people"][PARTNER]["politics"]["learned"]["axes"]
    );
}
#[test]
fn definitions_and_independent_fields_reproduce_without_reapplying_a_baseline() {
    let mut a = setup();
    let mut b = prepared();
    let reordered: Value = serde_json::from_str(&cultures::builtin().to_string()).unwrap();
    cultures::initialize(&mut b, &reordered).unwrap();
    assert_eq!(a, b);
    let declared = cultures::declared_values(&a["society"], PARENT).unwrap();
    assert_eq!(
        declared,
        a["society"]["people"][PARENT]["politics"]["learned"]["axes"]
    );
    let fields = declared.as_object().unwrap();
    assert!(fields.values().any(|a| a["position"] != a["importance"]));
    assert!(fields.values().any(|a| a["importance"] != a["conviction"]));
    a["society"]["people"][PARENT]["politics"]["learned"]["axes"]["force"]["position"] = json!(0);
    let edited = a.clone();
    cultures::initialize(&mut a, &cultures::builtin()).unwrap();
    assert_eq!(a, edited);
    assert_eq!(
        cultures::declared_values(&a["society"], PARENT).unwrap(),
        declared
    );
    a["society"]["people"][PARENT]["location"] = json!("a later residence");
    assert!(cultures::errors(&a["society"], 10).is_empty());
    assert_eq!(
        cultures::declared_values(&a["society"], PARENT).unwrap(),
        declared
    );
}
#[test]
fn household_cohort_and_individual_blend_weights_have_distinct_effects() {
    let mut definitions = cultures::builtin();
    definitions["blend"] = json!({"household":10000,"origin":0,"individual":0});
    let mut w = prepared();
    cultures::initialize(&mut w, &definitions).unwrap();
    assert_eq!(
        w["society"]["people"][PARENT]["politics"]["learned"]["axes"],
        w["society"]["people"][PARTNER]["politics"]["learned"]["axes"]
    );
    let p = &w["society"]["people"][PARENT]["politics"]["cultural_background"];
    let other = &w["society"]["people"][PARTNER]["politics"]["cultural_background"];
    assert_eq!(p["household_profile"], other["household_profile"]);
    assert_eq!(p["origin_profile"], other["origin_profile"]);
    definitions["blend"] = json!({"household":0,"origin":10000,"individual":0});
    let mut w = prepared();
    cultures::initialize(&mut w, &definitions).unwrap();
    assert_eq!(
        w["society"]["people"][PARENT]["politics"]["learned"]["axes"],
        w["society"]["people"][PARTNER]["politics"]["learned"]["axes"]
    );
    definitions["blend"] = json!({"household":0,"origin":0,"individual":10000});
    let mut w = prepared();
    cultures::initialize(&mut w, &definitions).unwrap();
    assert_ne!(
        w["society"]["people"][PARENT]["politics"]["learned"]["axes"],
        w["society"]["people"][PARTNER]["politics"]["learned"]["axes"]
    );
}
#[test]
fn full_range_sampling_is_not_clamped_to_a_profile_center_and_zero_weight_disables_selection() {
    let mut definitions = cultures::builtin();
    definitions["blend"] = json!({"household":10000,"origin":0,"individual":0});
    definitions["defaults"]["position"] = json!({"center":0,"spread":0,"uniform_bps":10000});
    for (id, p) in definitions["profiles"].as_object_mut().unwrap() {
        p["weight"] = json!(if id == "archive_circles" { 1 } else { 0 });
        p["position"] = learned::AXES
            .iter()
            .map(|a| (a.to_string(), json!(0)))
            .collect::<serde_json::Map<_, _>>()
            .into();
    }
    let mut w = prepared();
    cultures::initialize(&mut w, &definitions).unwrap();
    let mut low = 10000;
    let mut high = 0;
    for p in w["society"]["people"]
        .as_object()
        .unwrap()
        .values()
        .filter(|p| !upbringing::enrolled(p))
    {
        assert_eq!(
            p["politics"]["cultural_background"]["household_profile"],
            "archive_circles"
        );
        assert_eq!(
            p["politics"]["cultural_background"]["origin_profile"],
            "archive_circles"
        );
        for a in p["politics"]["learned"]["axes"]
            .as_object()
            .unwrap()
            .values()
        {
            low = low.min(util::i(&a["position"]));
            high = high.max(util::i(&a["position"]));
        }
    }
    assert!(low < 1000 && high > 9000, "{low}..{high}");
}
#[test]
fn malformed_definitions_fail_before_any_world_mutation() {
    let good = cultures::builtin();
    let mut bads = vec![];
    for (key, value) in [
        ("version", json!(2)),
        ("id", json!("bad/id")),
        ("axes", json!(["force"])),
        ("surprise", json!(true)),
    ] {
        let mut bad = good.clone();
        bad[key] = value;
        bads.push(bad);
    }
    for value in [json!(-1), json!(10001), json!(0.5)] {
        let mut bad = good.clone();
        bad["profiles"]["river_league"]["position"]["force"] = value;
        bads.push(bad);
    }
    let mut bad = good.clone();
    bad["blend"]["individual"] = json!(0);
    bads.push(bad);
    let mut bad = good.clone();
    bad["defaults"]["position"]["uniform_bps"] = json!(0);
    bads.push(bad);
    let mut bad = good.clone();
    bad["profiles"]["river_league"]["position"]["unknown_axis"] = json!(50);
    bads.push(bad);
    let mut bad = good.clone();
    for p in bad["profiles"].as_object_mut().unwrap().values_mut() {
        p["weight"] = json!(0);
    }
    bads.push(bad);
    for bad in bads {
        assert!(!cultures::definition_errors(&bad).is_empty());
        let mut w = prepared();
        let before = w.clone();
        assert!(cultures::initialize(&mut w, &bad).is_err());
        assert_eq!(w, before);
    }
    let mut w = opening();
    let before = w.clone();
    assert!(cultures::initialize(&mut w, &good).is_err());
    assert_eq!(w, before);
    let mut w = prepared();
    w["regional_graph"]["day_work"] = json!({});
    let before = w.clone();
    assert!(cultures::initialize(&mut w, &good).is_err());
    assert_eq!(w, before);
    let mut w = prepared();
    w["regional_graph"]["simulation_day"] = json!(1);
    let before = w.clone();
    assert!(cultures::initialize(&mut w, &good).is_err());
    assert_eq!(w, before);
}
#[test]
fn frozen_definitions_hash_and_background_references_are_checked() {
    let w = setup();
    for (field, value) in [
        ("definitions_sha256", json!("forged")),
        ("declared_day", json!(1)),
        ("version", json!(2)),
    ] {
        let mut bad = w.clone();
        bad["society"]["politics"]["cultures"][field] = value;
        assert!(!politics::errors(&bad["society"], 0).is_empty());
    }
    let mut bad = w.clone();
    bad["society"]["politics"]["cultures"]["definitions"]["profiles"]["river_league"]["position"]
        ["wealth"] = json!(0);
    assert!(!cultures::errors(&bad["society"], 0).is_empty());
    let mut bad = w.clone();
    bad["society"]["people"][PARENT]["politics"]["cultural_background"]["household_profile"] =
        json!("invented");
    assert!(!cultures::errors(&bad["society"], 0).is_empty());
    let mut bad = w.clone();
    bad["society"]["people"][PARENT]["politics"]
        .as_object_mut()
        .unwrap()
        .remove("cultural_background");
    assert!(!cultures::errors(&bad["society"], 0).is_empty());
    let mut bad = w.clone();
    bad["society"]["politics"]
        .as_object_mut()
        .unwrap()
        .remove("cultures");
    assert!(!politics::errors(&bad["society"], 0).is_empty());
    let mut w = w.clone();
    let before = w.clone();
    let mut replacement = cultures::builtin();
    replacement["defaults"]["position"]["center"] = json!(0);
    assert!(cultures::initialize(&mut w, &replacement).is_err());
    assert_eq!(w, before);
}
#[test]
fn culture_does_not_become_a_newborn_gene_or_mature_belief_assignment() {
    let f: Value = serde_json::from_str(include_str!("fixtures/residents_reference.json")).unwrap();
    let row = &f["reproduction"][0];
    let mut w = row["before"].clone();
    util::canonicalize_in_place(&mut w);
    learned::enable(&mut w).unwrap();
    upbringing::enable(&mut w).unwrap();
    cultures::initialize(&mut w, &cultures::builtin()).unwrap();
    let ids: std::collections::BTreeSet<_> = w["society"]["people"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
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
                "supplied reproduction fixture",
            );
        }
        residents::reproduction::advance(&mut w, day).unwrap();
        w["regional_graph"]["simulation_day"] = json!(day);
    }
    let babies: Vec<_> = w["society"]["people"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(id, _)| !ids.contains(*id))
        .collect();
    assert!(!babies.is_empty());
    for (_, p) in babies {
        assert!(upbringing::enrolled(p));
        assert!(p["politics"]["learned"]["axes"]
            .as_object()
            .unwrap()
            .is_empty());
        assert!(p["politics"].get("cultural_background").is_none());
        assert_eq!(p["parent_ids"].as_array().unwrap().len(), 2);
    }
    assert!(politics::errors(
        &w["society"],
        util::i(&w["regional_graph"]["simulation_day"])
    )
    .is_empty());
}
#[test]
fn new_subjects_reach_children_through_automatic_decisions_and_resume_exactly() {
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
        if jobs % 13 == 0 {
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
    let old = [
        "authority",
        "participation",
        "heredity",
        "redistribution",
        "communal_ownership",
        "local_autonomy",
    ];
    assert!(full["society"]["people"]
        .as_object()
        .unwrap()
        .values()
        .filter(|p| upbringing::enrolled(p))
        .any(|p| p["politics"]["upbringing"]["introductions"]
            .as_object()
            .unwrap()
            .keys()
            .any(|a| !old.contains(&a.as_str()))));
}
