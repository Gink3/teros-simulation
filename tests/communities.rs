mod common;
use serde_json::{json, Value};
use teros_simulation::{
    geography,
    residents::{communities, frontier_day},
    scheduler, util,
};
fn world(seed: i64, modern: bool, families: i64) -> Value {
    let mut w=geography::generate(&json!({"seed":seed,"scope":"region","width":8,"height":8,"width-km":512,"biome":"forest","initialization":"settlers","settler-parties":families,"arrival-layout":"clustered","food-support":"catchment","founding-households":"fixed_four","founding-spacing":"legacy","founding-communities":if modern {"cooperative_v1"} else {"legacy"}})).unwrap();
    scheduler::initialize(&mut w).unwrap();
    w
}
#[test]
fn supplied_coarrivals_can_wait_for_real_construction_without_forcing_refusal_or_travel() {
    let mut w = world(42, true, 4);
    let peer = w["society"]["frontier"]["parties"]["founders/1"].clone();
    w["society"]["frontier"]["parties"]["founders/1"]["status"] = json!("camped");
    let mut party = w["society"]["frontier"]["parties"]["founders/0"].clone();
    let x = util::i(&party["chunk"][0]);
    let y = util::i(&party["chunk"][1]);
    party["known"][format!("{x},{y}")] =
        teros_simulation::residents::frontier::facts(&w["regional_plan"], x as usize, y as usize);
    let adults = vec![
        "person/founder/0/0".to_owned(),
        "person/founder/0/1".to_owned(),
    ];
    let opts = |w: &Value| {
        frontier_day::options(
            &w["society"],
            &w["regional_plan"],
            &w["regional_graph"],
            &party,
            &json!({"food":100,"timber":100}),
            4,
            &adults,
            1,
        )
        .unwrap()
    };
    assert_eq!(opts(&w)["rest"], 500);
    assert!(
        opts(&w).get("explore").is_some(),
        "ordinary travel remains possible"
    );
    for id in &adults {
        w["society"]["people"][id]["weights"]["settlement_join"] = json!(0);
    }
    assert_eq!(opts(&w)["rest"], 1);
    w["society"]["frontier"]["parties"]["founders/1"] = peer;
}
#[test]
fn fixed_four_coarrivals_choose_shared_towns_and_help_finish_real_housing() {
    let mut w = world(42, true, 16);
    for _ in 0..120 {
        scheduler::process_day(&mut w).unwrap();
    }
    let sites: Vec<_> = util::array(&w["regional_graph"]["sites"])
        .iter()
        .filter(|s| s["kind"] == "settlement" && util::i(&s["population"]) > 0)
        .collect();
    let populations: Vec<_> = sites.iter().map(|s| util::i(&s["population"])).collect();
    eprintln!(
        "COOPERATIVE120 populations={populations:?} living={}",
        w["society"]["people"]
            .as_object()
            .unwrap()
            .values()
            .filter(|p| p["alive"] == true)
            .count()
    );
    assert!(
        sites.iter().any(|s| util::i(&s["population"]) >= 8),
        "co-arrivals never established a shared community"
    );
    assert!(sites
        .iter()
        .all(|s| util::i(&s["housing_capacity"]) >= util::i(&s["population"])));
    assert!(
        scheduler::validate(&w).is_empty(),
        "{:?}",
        scheduler::validate(&w)
    );
    let admitted = w["society"]["admissions"]["records"]
        .as_object()
        .unwrap()
        .values()
        .filter(|r| r["status"] == "admitted")
        .count();
    assert!(
        admitted > 0,
        "larger communities require actual admissions, not invented residents"
    );
    assert!(
        sites.iter().any(|site| {
            w["society"]["frontier"]["parties"]
                .as_object()
                .unwrap()
                .values()
                .filter(|party| {
                    party["status"] == "established"
                        && party["settlement_id"] == site["id"]
                        && party["household_members"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|id| {
                                let p = &w["society"]["people"][id.as_str().unwrap()];
                                p["alive"] == true && p["location"] == site["id"]
                            })
                })
                .count()
                >= 2
        }),
        "shared communities require distinct present households"
    );
    let contributions: Vec<_> = w["society"]["admissions"]["records"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|r| r["housing_work"].as_array().into_iter().flatten())
        .collect();
    assert!(
        !contributions.is_empty(),
        "supplied visitors never chose construction help"
    );
    assert!(
        contributions
            .iter()
            .any(|r| util::i(&r["housing_after"]) > util::i(&r["housing_before"])),
        "guest work never finished a funded shelter"
    );
}

#[test]
fn explicit_upgrade_preserves_saved_people_property_history_and_does_not_invent_owners() {
    let mut w = world(42, false, 4);
    for _ in 0..40 {
        scheduler::process_day(&mut w).unwrap();
    }
    let before = w.clone();
    communities::enable(&mut w).unwrap();
    for field in ["regional_graph", "setting_history"] {
        assert_eq!(w[field], before[field]);
    }
    for field in ["people", "sites", "commerce", "decisions"] {
        assert_eq!(w["society"][field], before["society"][field]);
    }
    let after = w.clone();
    communities::enable(&mut w).unwrap();
    assert_eq!(w, after);
    assert!(
        scheduler::validate(&w).is_empty(),
        "{:?}",
        scheduler::validate(&w)
    );
    scheduler::process_job(&mut w).unwrap();
    let before = w.clone();
    assert!(communities::enable(&mut w).is_err());
    assert_eq!(w, before);
}
#[test]
fn forged_or_lost_community_policy_fails_validation() {
    let w = world(42, true, 4);
    for field in ["version", "enabled_day", "extra"] {
        let mut bad = w.clone();
        bad["society"]["frontier"]["cooperation"][field] = json!(3);
        assert!(!scheduler::validate(&bad).is_empty());
    }
    let mut bad = w.clone();
    bad["society"]["frontier"]["cooperation"]["cohorts"]["arrival/0"] = json!([]);
    assert!(!scheduler::validate(&bad).is_empty());
    let mut bad = w;
    bad["society"]["frontier"]
        .as_object_mut()
        .unwrap()
        .remove("cooperation");
    assert!(!scheduler::validate(&bad).is_empty());
}
#[test]
fn shared_founding_and_admissions_continue_identically_after_a_real_partial_day_save() {
    let mut full = world(42, true, 4);
    let mut resumed = full.clone();
    for _ in 0..45 {
        scheduler::process_day(&mut full).unwrap();
    }
    for _ in 0..137 {
        scheduler::process_job(&mut resumed).unwrap();
    }
    assert!(
        scheduler::validate(&resumed).is_empty(),
        "{:?}",
        scheduler::validate(&resumed)
    );
    resumed = serde_json::from_slice(&serde_json::to_vec(&resumed).unwrap()).unwrap();
    while util::i(&resumed["regional_graph"]["simulation_day"]) < 45 {
        scheduler::process_day(&mut resumed).unwrap();
    }
    assert!(
        util::same(
            &common::semantic_blocks(&full),
            &common::semantic_blocks(&resumed)
        ),
        "resuming cooperative founding changed state/history"
    );
}

#[test]
fn peaceful_consolidation_uses_fresh_known_hosts_and_never_remote_current_stocks() {
    let mut state = json!({"frontier":{"cooperation":{"version":1,"enabled_day":0,"cohorts":{"g":["f0","f1"]}},"parties":{
        "f0":{"arrival_group":"g","status":"established","settlement_id":"a","household_members":["host"]},
        "f1":{"arrival_group":"g","status":"established","settlement_id":"b","household_members":["guest"]}}},
        "people":{"host":{"id":"host","name":"Ada","alive":true,"location":"a"},"guest":{"id":"guest","name":"Bo","alive":true,"location":"b"}}});
    let host = json!({"id":"a","name":"Old Oak","kind":"settlement","population":8,"food_reserve":1000,"housing_capacity":12,"condition":100,"status":"stable","chunk":[0,0]});
    let home = json!({"id":"b","population":4,"kind":"settlement","chunk":[1,0]});
    let mut graph = json!({"sites":[host,home]});
    let report = teros_simulation::economy::knowledge::facts(
        &graph["sites"][0],
        &state["people"]["host"],
        10,
        "delivered local report",
    );
    teros_simulation::economy::knowledge::learn(&mut state["people"]["guest"], &report, 10, "host");
    let party = state["frontier"]["parties"]["f1"].clone();
    let opportunity = communities::consolidation(&state, &graph, &party, &home, 11).unwrap();
    assert_eq!(opportunity["site"], "a");
    assert_eq!(opportunity["information"]["observed_day"], 10);
    // Residents do not magically learn a remote stock change after the report.
    graph["sites"][0]["food_reserve"] = json!(0);
    assert_eq!(
        communities::consolidation(&state, &graph, &party, &home, 11).unwrap(),
        opportunity
    );
    assert!(communities::consolidation(&state, &graph, &party, &home, 41).is_none());
    state["frontier"]["parties"]["f0"]["arrival_group"] = json!("unrelated");
    assert!(communities::consolidation(&state, &graph, &party, &home, 11).is_none());
}
