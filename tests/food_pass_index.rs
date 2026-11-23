use serde_json::{json, Value};
use teros_simulation::{actions, geography, profiling, scheduler, util};

fn opening(food: &str) -> Value {
    let mut world = geography::generate(&json!({"seed":42,"scope":"region",
        "width":16,"height":16,"width-km":512,"biome":"forest",
        "initialization":"settlers","settler-parties":12,"arrival-layout":"scattered",
        "food-support":food}))
    .unwrap();
    scheduler::initialize(&mut world).unwrap();
    actions::enable_resident_budget(&mut world);
    for person in world["society"]["people"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        for (key, value) in [
            ("work", 1000),
            ("travel", 1000),
            ("settle", 100000),
            ("construction", 100000),
            ("wait", 1),
        ] {
            person["weights"][key] = json!(value);
        }
    }
    for _ in 0..24 {
        scheduler::process_day(&mut world).unwrap();
    }
    assert!(
        util::array(&world["regional_graph"]["sites"])
            .iter()
            .filter(|s| s["kind"] == "settlement")
            .count()
            > 1
    );
    world
}

fn by_public_jobs(world: &mut Value) -> Value {
    for _ in 0..100000 {
        if let Some(sample) = scheduler::process_job(world).unwrap() {
            return sample;
        }
    }
    panic!("public job reference did not finish");
}

fn calls(report: &Value, key: &str) -> u64 {
    report["components"][key]["calls"].as_u64().unwrap_or(0)
}

#[test]
fn uninterrupted_food_pass_matches_every_public_job_without_changing_activity() {
    for food in ["catchment", "legacy"] {
        let mut fast = opening(food);
        let mut reference = fast.clone();
        for _ in 0..5 {
            let towns = util::array(&fast["regional_graph"]["sites"])
                .iter()
                .filter(|s| s["kind"] == "settlement")
                .count() as u64;
            let session = profiling::Session::start().unwrap();
            let mut stages = scheduler::StageProfile::new();
            let sample = scheduler::process_day_profiled(&mut fast, &mut stages).unwrap();
            let measured = session.finish();
            let session = profiling::Session::start().unwrap();
            let expected = by_public_jobs(&mut reference);
            let ordinary = session.finish();
            assert_eq!(sample, expected);
            assert_eq!(fast, reference, "{food} complete state differs");
            assert_eq!(measured["counters"], ordinary["counters"]);
            assert_eq!(stages["subsistence"].0, towns);
            assert_eq!(calls(&measured, "food_support.index_topology"), 1);
            assert_eq!(
                calls(&measured, "food_support.index_household_addresses"),
                1
            );
            assert_eq!(calls(&ordinary, "food_support.index_topology"), 0);
            assert_eq!(
                calls(&ordinary, "food_support.index_household_addresses"),
                0
            );
            if food == "catchment" {
                assert_eq!(calls(&measured, "food_support.index_resident_locations"), 1);
                assert_eq!(
                    calls(&measured, "food_support.indexed_physical_members"),
                    towns
                );
                assert_eq!(calls(&measured, "residents.physical_members"), 0);
                assert_eq!(calls(&ordinary, "residents.physical_members"), towns);
                assert_eq!(calls(&ordinary, "food_support.index_resident_locations"), 0);
            } else {
                // Legacy food work does not use physical worker rosters, but
                // contact queries may share the same complete address index.
                assert_eq!(
                    calls(&measured, "food_support.index_resident_locations"),
                    u64::from(calls(&measured, "food_support.indexed_contact_members") > 0)
                );
                assert_eq!(calls(&measured, "food_support.indexed_physical_members"), 0);
            }
        }
        assert!(scheduler::validate(&fast).is_empty());
    }
}

#[test]
fn reloaded_mid_food_checkpoint_rebuilds_context_and_matches_individual_jobs() {
    let mut world = opening("catchment");
    while util::i(&world["regional_graph"]["day_work"]["stage"]) != 7 {
        assert!(scheduler::process_job(&mut world).unwrap().is_none());
    }
    scheduler::process_job(&mut world).unwrap();
    assert_eq!(world["regional_graph"]["day_work"]["index"], 1);
    assert!(scheduler::validate_checkpoint(&mut world).is_empty());
    let mut fast: Value = serde_json::from_slice(&serde_json::to_vec(&world).unwrap()).unwrap();
    util::canonicalize_in_place(&mut fast);
    let mut reference = fast.clone();
    let remaining =
        util::array(&fast["regional_graph"]["day_work"]["settlements"]).len() as u64 - 1;
    let session = profiling::Session::start().unwrap();
    let sample = scheduler::process_day(&mut fast).unwrap();
    let measured = session.finish();
    assert_eq!(sample, by_public_jobs(&mut reference));
    assert_eq!(fast, reference);
    assert_eq!(calls(&measured, "food_support.index_resident_locations"), 1);
    assert_eq!(
        calls(&measured, "food_support.indexed_physical_members"),
        remaining
    );
    // The next invocation must rebuild after later stages may have moved
    // residents or founded settlements; no warmed index survives a day/save.
    let session = profiling::Session::start().unwrap();
    let sample = scheduler::process_day(&mut fast).unwrap();
    let measured = session.finish();
    assert_eq!(sample, by_public_jobs(&mut reference));
    assert_eq!(fast, reference);
    assert_eq!(calls(&measured, "food_support.index_resident_locations"), 1);
    assert!(scheduler::validate(&fast).is_empty());
}

#[test]
fn direct_complete_food_pass_matches_separate_settlement_calls() {
    let mut fast = opening("catchment");
    while util::i(&fast["regional_graph"]["day_work"]["stage"]) != 7 {
        assert!(scheduler::process_job(&mut fast).unwrap().is_none());
    }
    let day = util::i(&fast["regional_graph"]["day_work"]["day"]);
    let ids = util::array(&fast["regional_graph"]["day_work"]["settlements"]).to_vec();
    let mut reference = fast.clone();
    let session = profiling::Session::start().unwrap();
    teros_simulation::economy::food_support::advance_settlements(&mut fast, day).unwrap();
    let measured = session.finish();
    for id in &ids {
        teros_simulation::economy::food_support::advance_settlement(
            &mut reference,
            util::s(id),
            day,
        )
        .unwrap();
    }
    assert_eq!(fast, reference);
    assert_eq!(calls(&measured, "food_support.index_resident_locations"), 1);
    assert_eq!(
        calls(&measured, "food_support.indexed_physical_members"),
        ids.len() as u64
    );
    assert_eq!(calls(&measured, "residents.physical_members"), 0);
}
