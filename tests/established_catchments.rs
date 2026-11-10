mod common;
use serde_json::{json, Value};
use teros_simulation::{
    economy::{established_catchments as catchments, food_support},
    geography,
    residents::magic,
    scheduler, util,
};
fn world(modern: bool, width: i64) -> Value {
    let mut options = json!({"seed":42,"scope":"region","width":8,"height":8,"biome":"forest","width-km":width,"initialization":"established","food-support":"catchment"});
    if modern {
        options["established-catchments"] = json!("habitat_v1");
    }
    let mut w = geography::generate(&options).unwrap();
    scheduler::initialize(&mut w).unwrap();
    w
}
fn stocks(w: &Value) -> Value {
    util::array(&w["regional_graph"]["sites"]).iter().map(|s|json!({"id":s["id"],"population":s["population"],"food":s["food_reserve"],"forage":s["forage_stock"],"opening_food":s["ledger_opening_reserve"],"food_consumed":s["ledger_consumed"],"food_spoiled":s["ledger_spoiled"],"food_gathered":s["ledger_harvested"],"opening_forage":s["forage_ledger_opening"],"regrown":s["forage_ledger_regrown"],"gathered":s["forage_ledger_gathered"]})).collect()
}
#[test]
fn new_habitat_baselines_match_physical_area_without_inventing_stocks_or_history() {
    let old = world(false, 512);
    let new = world(true, 512);
    assert_eq!(stocks(&old), stocks(&new));
    assert_eq!(old["regional_plan"], new["regional_plan"]);
    assert_eq!(old["society"], new["society"]);
    assert_eq!(old["setting_history"], new["setting_history"]);
    assert_eq!(new["society"]["food_support"]["sites"], json!({}));
    let policy = &new["regional_graph"]["established_catchments"];
    assert_eq!(policy["version"], 1);
    assert_eq!(policy["origin"], "new_world");
    for site in util::array(&new["regional_graph"]["sites"])
        .iter()
        .filter(|s| s["kind"] == "settlement")
    {
        let rule = food_support::ecology(
            &new["regional_plan"],
            util::i(&site["chunk"][0]),
            util::i(&site["chunk"][1]),
        );
        assert_eq!(site["food_ecology"], rule);
        assert!(util::i(&site["forage_rate"]) > 5);
        assert_eq!(
            util::i(&site["forage_capacity"]),
            util::i(&site["forage_stock"]).max(util::i(&site["forage_rate"]) * 20)
        );
    }
    assert!(
        scheduler::validate(&new).is_empty(),
        "{:?}",
        scheduler::validate(&new)
    );
    assert!(old["regional_graph"]
        .get("established_catchments")
        .is_none());
}
#[test]
fn explicit_upgrade_preserves_materials_existing_flows_and_prior_events_and_is_idempotent() {
    let mut w = world(false, 512);
    for _ in 0..3 {
        scheduler::process_day(&mut w).unwrap();
    }
    let before = w.clone();
    catchments::enable(&mut w).unwrap();
    assert_eq!(stocks(&w), stocks(&before));
    assert_eq!(w["society"], before["society"]);
    assert_eq!(w["setting_history"], before["setting_history"]);
    assert_eq!(w["regional_plan"], before["regional_plan"]);
    assert_eq!(
        w["regional_graph"]["established_catchments"]["enabled_day"],
        3
    );
    assert_eq!(
        w["regional_graph"]["established_catchments"]["origin"],
        "explicit_upgrade"
    );
    assert!(
        scheduler::validate(&w).is_empty(),
        "{:?}",
        scheduler::validate(&w)
    );
    let same = w.clone();
    catchments::enable(&mut w).unwrap();
    assert_eq!(w, same);
    let mut old = before.clone();
    scheduler::initialize(&mut old).unwrap();
    assert_eq!(old, before);
}
#[test]
fn legacy_food_can_upgrade_explicitly_without_fabricating_past_support() {
    let mut w=geography::generate(&json!({"seed":42,"scope":"region","width":8,"height":8,"biome":"forest","initialization":"established","food-support":"legacy"})).unwrap();
    scheduler::initialize(&mut w).unwrap();
    let before = stocks(&w);
    let history = w["setting_history"].clone();
    catchments::enable(&mut w).unwrap();
    assert_eq!(stocks(&w), before);
    assert_eq!(w["setting_history"], history);
    assert_eq!(w["society"]["food_support"]["started_day"], 0);
    assert_eq!(w["society"]["food_support"]["sites"], json!({}));
    assert!(w["society"].get("frontier").is_none());
    assert!(
        scheduler::validate(&w).is_empty(),
        "{:?}",
        scheduler::validate(&w)
    );
}
#[test]
fn malformed_missing_or_inflated_baselines_fail_validation() {
    let w = world(true, 512);
    for (field, value) in [
        ("version", json!(2)),
        ("enabled_day", json!(1)),
        ("origin", json!("invented")),
        ("extra", json!(true)),
    ] {
        let mut bad = w.clone();
        bad["regional_graph"]["established_catchments"][field] = value;
        assert!(!scheduler::validate(&bad).is_empty(), "{field}");
    }
    let index = util::array(&w["regional_graph"]["sites"])
        .iter()
        .position(|s| s["kind"] == "settlement")
        .unwrap();
    let id = util::s(&w["regional_graph"]["sites"][index]["id"]).to_owned();
    let mut bad = w.clone();
    bad["regional_graph"]["sites"][index]["forage_rate"] = json!(40);
    assert!(!scheduler::validate(&bad).is_empty());
    let mut bad = w.clone();
    bad["regional_graph"]["sites"][index]["forage_capacity"] = json!(100000);
    assert!(!scheduler::validate(&bad).is_empty());
    let mut bad = w.clone();
    bad["regional_graph"]["established_catchments"]["stock_floors"][&id] = json!(1);
    assert!(!scheduler::validate(&bad).is_empty());
    let mut bad = w.clone();
    bad["regional_graph"]["established_catchments"]["stock_floors"]["invented"] = json!(0);
    assert!(!scheduler::validate(&bad).is_empty());
    let mut bad = w.clone();
    bad["society"]
        .as_object_mut()
        .unwrap()
        .remove("food_support");
    assert!(!scheduler::validate(&bad).is_empty());
    // Reverting all physical fields cannot silently erase a declared generation mode.
    let old = world(false, 512);
    let mut bad = w.clone();
    for site in bad["regional_graph"]["sites"].as_array_mut().unwrap() {
        if let Some(base) = util::array(&old["regional_graph"]["sites"])
            .iter()
            .find(|s| s["id"] == site["id"])
        {
            site["forage_rate"] = base["forage_rate"].clone();
            site["forage_capacity"] = base["forage_capacity"].clone();
            site.as_object_mut().unwrap().remove("food_ecology");
        }
    }
    bad["regional_graph"]
        .as_object_mut()
        .unwrap()
        .remove("established_catchments");
    assert!(!scheduler::validate(&bad).is_empty());
}
#[test]
fn partial_days_and_settler_worlds_cannot_be_reinterpreted() {
    let mut w = world(false, 512);
    scheduler::process_job(&mut w).unwrap();
    let before = w.clone();
    assert!(catchments::enable(&mut w).is_err());
    assert_eq!(w, before);
    let mut w =
        geography::generate(&json!({"seed":42,"scope":"region","width":8,"height":8})).unwrap();
    scheduler::initialize(&mut w).unwrap();
    let before = w.clone();
    assert!(catchments::enable(&mut w).is_err());
    assert_eq!(w, before);
    for options in [
        json!({"initialization":"established","established-catchments":"invented"}),
        json!({"initialization":"settlers","established-catchments":"habitat_v1"}),
        json!({"initialization":"established","food-support":"legacy","established-catchments":"habitat_v1"}),
    ] {
        assert!(geography::generate(&options).is_err());
    }
}
fn accelerated_family_choices(w: &mut Value) {
    let r = &mut w["society"]["reproduction"]["rules"];
    r["supported_days"] = json!(1);
    r["gestation_days"] = json!(2);
    r["attempt_interval_days"] = json!(1);
    r["twins_bps"] = json!(0);
    r["triplets_bps"] = json!(0);
    for p in w["society"]["people"].as_object_mut().unwrap().values_mut() {
        p["weights"]["family"] = json!(1000);
        p["weights"]["wait"] = json!(0);
    }
}
#[test]
fn genuine_parent_choices_produce_births_and_resume_with_exact_modern_catchment_state() {
    let mut full = world(true, 512);
    magic::initialize(&mut full, &magic::builtin()).unwrap();
    accelerated_family_choices(&mut full);
    let opening = full["society"]["people"].as_object().unwrap().len();
    let mut resumed = full.clone();
    for _ in 0..4 {
        scheduler::process_day(&mut full).unwrap();
    }
    let mut jobs = 0;
    while util::i(&resumed["regional_graph"]["simulation_day"]) < 4 {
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
    assert!(full["society"]["people"].as_object().unwrap().len() > opening);
    assert!(full["society"]["people"]
        .as_object()
        .unwrap()
        .values()
        .any(|p| p["magic"]["source"]["kind"] == "birth"));
    assert!(teros_simulation::chronicle::rows(&full["setting_history"])
        .unwrap()
        .iter()
        .any(|r| r["kind"] == "birth"
            && r["data"]["parent_decisions"]
                .as_array()
                .is_some_and(|d| d.len() == 2 && d.iter().all(|v| v["accepted"] == true))));
}
#[test]
fn named_food_work_builds_a_real_buffer_and_refusal_never_creates_food() {
    for willing in [true, false] {
        let mut w = world(true, 512);
        for site in w["regional_graph"]["sites"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .filter(|s| s["kind"] == "settlement")
        {
            // A declared empty pantry, not a fabricated earlier consumption event.
            site["food_reserve"] = json!(0);
            site["ledger_opening_reserve"] = json!(0);
        }
        for p in w["society"]["people"].as_object_mut().unwrap().values_mut() {
            p["weights"]["work"] = json!(if willing { 1000 } else { 0 });
            p["weights"]["wait"] = json!(if willing { 0 } else { 100 });
        }
        scheduler::process_day(&mut w).unwrap();
        let foods: Vec<_> = util::array(&w["regional_graph"]["sites"])
            .iter()
            .flat_map(|site| util::array(&site["food_action_window"]).iter())
            .filter(|row| row["day"] == 1)
            .collect();
        assert!(!foods.is_empty());
        for e in foods {
            if willing {
                assert!(util::i(&e["forage_gathered"]) > util::i(&e["food_consumed"]));
                assert!(util::i(&e["food_closing"]) > 0);
            } else {
                assert_eq!(e["forage_gathered"], 0);
                assert_eq!(e["food_closing"], 0);
            }
            assert!(
                util::i(&e["forage_gathered"])
                    <= util::i(&e["forage_opening"]) + util::i(&e["forage_regrown"])
            );
            assert_eq!(
                util::i(&e["food_opening"])
                    + util::i(&e["harvest"])
                    + util::i(&e["forage_gathered"]),
                util::i(&e["food_consumed"])
                    + util::i(&e["storage_spoilage"])
                    + util::i(&e["ruin_spoilage"])
                    + util::i(&e["food_closing"])
            );
            let decision = &w["society"]["decisions"][util::s(&e["action_id"])];
            assert_eq!(decision["accepted"], willing);
            assert!(
                util::i(&e["forage_gathered"])
                    <= util::array(&decision["member_ids"]).len() as i64 * 4
            );
        }
        assert!(
            scheduler::validate(&w).is_empty(),
            "{:?}",
            scheduler::validate(&w)
        );
    }
}
#[test]
fn insufficient_habitat_still_refuses_growth_and_creates_no_wild_food() {
    let mut w = world(true, 8);
    accelerated_family_choices(&mut w);
    let opening = w["society"]["people"].as_object().unwrap().len();
    for s in util::array(&w["regional_graph"]["sites"])
        .iter()
        .filter(|s| s["kind"] == "settlement")
    {
        assert_eq!(s["forage_rate"], 0);
    }
    for _ in 0..4 {
        scheduler::process_day(&mut w).unwrap();
    }
    assert_eq!(w["society"]["people"].as_object().unwrap().len(), opening);
    assert!(w["society"]["people"]
        .as_object()
        .unwrap()
        .values()
        .all(|p| p["reproductive"]["attempt_counter"] == 0));
    for s in util::array(&w["regional_graph"]["sites"])
        .iter()
        .filter(|s| s["kind"] == "settlement")
    {
        assert_eq!(s["forage_ledger_regrown"], 0);
    }
    assert!(
        scheduler::validate(&w).is_empty(),
        "{:?}",
        scheduler::validate(&w)
    );
}
