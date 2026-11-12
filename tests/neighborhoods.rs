mod common;
use serde_json::{json, Value};
use teros_simulation::{
    geography,
    residents::neighborhoods,
    scheduler,
    util::{self, array, i, s},
};
fn generate_opening(width:i64) -> Value {
    let mut w=geography::generate(&json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":width,"biome":"forest","initialization":"settlers","settler-parties":8,"arrival-layout":"clustered","food-support":"catchment"})).unwrap();
    scheduler::initialize(&mut w).unwrap();
    for _ in 0..60 { scheduler::process_day(&mut w).unwrap(); }
    assert!(scheduler::validate(&w).is_empty(),"{:?}",scheduler::validate(&w));
    w
}
fn opening()->Value {
    static CACHE: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    CACHE.get_or_init(||generate_opening(64)).clone()
}
fn roomy_opening()->Value {
    static CACHE: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    CACHE.get_or_init(||generate_opening(256)).clone()
}
fn reports(w: &mut Value) {
    let day = i(&w["regional_graph"]["simulation_day"]);
    let sites = array(&w["regional_graph"]["sites"]).to_vec();
    for site in &sites {
        let observer = w["society"]["people"]
            .as_object()
            .unwrap()
            .values()
            .find(|p| p["alive"] == true && p["location"] == site["id"])
            .cloned();
        let Some(observer) = observer else { continue };
        let report = teros_simulation::economy::knowledge::facts(
            site,
            &observer,
            day,
            "test-authored delivered observation",
        );
        for p in w["society"]["people"].as_object_mut().unwrap().values_mut() {
            teros_simulation::economy::knowledge::learn(p, &report, day, s(&observer["id"]));
        }
    }
}
fn weights(w: &mut Value, choice: &str) {
    for p in w["society"]["people"].as_object_mut().unwrap().values_mut() {
        for key in ["neighbor_coexist", "neighbor_confront", "neighbor_migrate"] {
            p["weights"][key] = json!(if key == choice { 100 } else { 0 });
        }
        for (key, value) in [
            ("neighbor_attack", 100),
            ("neighbor_defend", 100),
            ("neighbor_withdraw", 0),
            ("neighbor_travel", 100),
            ("neighbor_wait", 0),
        ] {
            p["weights"][key] = json!(value);
        }
    }
}
#[test]
fn enabling_neighborhoods_preserves_state_and_requires_completed_days() {
    let mut w = opening();
    let old = w.clone();
    neighborhoods::enable(&mut w).unwrap();
    for k in ["regional_graph", "setting_history"] {
        assert_eq!(w[k], old[k]);
    }
    assert_eq!(w["society"]["people"], old["society"]["people"]);
    let copy = w.clone();
    neighborhoods::enable(&mut w).unwrap();
    assert_eq!(w, copy);
    assert!(
        scheduler::validate(&w).is_empty(),
        "{:?}",
        scheduler::validate(&w)
    );
    scheduler::process_job(&mut w).unwrap();
    let copy = w.clone();
    assert!(neighborhoods::enable(&mut w).is_err());
    assert_eq!(w, copy);
}
#[test]
fn review_and_real_border_travel_are_causal_and_resume_across_jobs() {
    let mut w = opening();
    reports(&mut w);
    weights(&mut w, "neighbor_confront");
    neighborhoods::enable(&mut w).unwrap();
    w["society"]["neighborhoods"]["rules"]["review_days"] = json!(1);
    w["society"]["neighborhoods"]["rules"]["violence_threshold"] = json!(20);
    let mut resumed = w.clone();
    for _ in 0..8 {
        scheduler::process_day(&mut w).unwrap();
        assert!(
            scheduler::validate(&w).is_empty(),
            "day {} {:?}",
            w["regional_graph"]["simulation_day"],
            scheduler::validate(&w)
        );
    }
    let expeditions = &w["society"]["neighborhoods"]["expeditions"];
    eprintln!(
        "BORDER_RESULT parties={}",
        expeditions.as_object().unwrap().len()
    );
    assert!(
        !expeditions.as_object().unwrap().is_empty(),
        "no physically funded departure"
    );
    assert!(
        expeditions
            .as_object()
            .unwrap()
            .values()
            .any(|e| e["battle"].is_object()),
        "no actual encounter"
    );
    // Serialize on both sides of real scheduler boundaries, including partial days.
    let mut jobs = 0;
    while i(&resumed["regional_graph"]["simulation_day"]) < 68 {
        scheduler::process_job(&mut resumed).unwrap();
        jobs += 1;
        if jobs % 101 == 0 {
            let errors = scheduler::validate_checkpoint(&mut resumed);
            assert!(errors.is_empty(), "job {jobs}: {errors:?}");
            resumed = serde_json::from_slice(&serde_json::to_vec(&resumed).unwrap()).unwrap();
        }
    }
    assert!(util::same(
        &common::semantic_blocks(&w),
        &common::semantic_blocks(&resumed)
    ));
}

#[test]
fn no_report_no_choice_and_zero_willingness_prevents_fabricated_friction() {
    let mut w = opening();
    for p in w["society"]["people"].as_object_mut().unwrap().values_mut() {
        p["knowledge"] = json!({});
    }
    weights(&mut w, "neighbor_confront");
    neighborhoods::enable(&mut w).unwrap();
    scheduler::process_day(&mut w).unwrap();
    assert_eq!(w["society"]["neighborhoods"]["pairs"], json!({}));
    let mut zero = opening();
    reports(&mut zero);
    weights(&mut zero, "");
    neighborhoods::enable(&mut zero).unwrap();
    scheduler::process_day(&mut zero).unwrap();
    assert_eq!(zero["society"]["neighborhoods"]["pairs"], json!({}));
}
#[test]
fn peaceful_neighbor_offers_require_family_agreement_and_actual_admission() {
    let mut w = roomy_opening();
    // Authored opening resource endowment, balanced as incoming food.
    for site in w["regional_graph"]["sites"].as_array_mut().unwrap() {
        if site["kind"] == "settlement" && i(&site["population"]) > 0 {
            site["food_reserve"] = json!(i(&site["food_reserve"]) + 200);
            site["ledger_received"] = json!(i(&site["ledger_received"]) + 200);
        }
    }
    reports(&mut w);
    weights(&mut w, "neighbor_migrate");
    neighborhoods::enable(&mut w).unwrap();
    w["society"]["neighborhoods"]["rules"]["review_days"] = json!(7);
    for p in w["society"]["people"].as_object_mut().unwrap().values_mut() {
        for key in ["migration", "settlement_join", "settlement_entry", "travel"] {
            p["weights"][key] = json!(1000);
        }
        p["weights"]["wait"] = json!(0);
        p["weights"]["admission_accept"] = json!(1000);
        p["weights"]["admission_refuse"] = json!(0);
    }
    scheduler::process_day(&mut w).unwrap();
    assert!(!w["society"]["neighborhoods"]["offers"]
        .as_object()
        .unwrap()
        .is_empty());
    assert_eq!(w["society"]["neighborhoods"]["expeditions"], json!({}));
    let offers = w["society"]["neighborhoods"]["offers"].clone();
    let (guest, offer) = offers.as_object().unwrap().iter().next().unwrap();
    let guest = guest.clone();
    let offer = offer.clone();
    // One willing family relocates; its host and the other families stay put.
    for p in w["society"]["people"].as_object_mut().unwrap().values_mut() {
        if p["household_id"] != guest {
            p["weights"]["migration"] = json!(0);
        }
    }

    let mut refusal = w.clone();
    for p in refusal["society"]["people"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        p["weights"]["migration"] = json!(0);
    }
    for _ in 0..20 {
        scheduler::process_day(&mut w).unwrap();
        scheduler::process_day(&mut refusal).unwrap();
    }
    assert_eq!(
        w["society"]["frontier"]["parties"][&guest]["settlement_id"], offer["target"],
        "willing family was not admitted: {}",
        w["society"]["frontier"]["parties"][&guest]
    );
    for (id, offer) in offers.as_object().unwrap() {
        assert_eq!(
            refusal["society"]["frontier"]["parties"][id]["settlement_id"],
            offer["home"]
        );
    }
    assert!(
        scheduler::validate(&w).is_empty(),
        "{:?}",
        scheduler::validate(&w)
    );
    assert!(
        scheduler::validate(&refusal).is_empty(),
        "{:?}",
        scheduler::validate(&refusal)
    );
}
#[test]
fn actual_exchange_casualties_and_tamper_detection() {
    let mut w = opening();
    reports(&mut w);
    weights(&mut w, "neighbor_confront");
    neighborhoods::enable(&mut w).unwrap();
    w["society"]["neighborhoods"]["rules"]["review_days"] = json!(1);
    w["society"]["neighborhoods"]["rules"]["violence_threshold"] = json!(20);
    // Deliberately lethal authored rules exercise actual finite participant loss.
    w["society"]["neighborhoods"]["rules"]["casualty_bps"] = json!(10000);
    for _ in 0..5 {
        scheduler::process_day(&mut w).unwrap();
    }
    assert!(w["society"]["neighborhoods"]["expeditions"]
        .as_object()
        .unwrap()
        .values()
        .any(|e| !array(&e["battle"]["detail"]["result"]["casualties"]).is_empty()));
    assert!(
        scheduler::validate(&w).is_empty(),
        "{:?}",
        scheduler::validate(&w)
    );
    for field in ["closing", "remaining", "loaded"] {
        let mut bad = w.clone();
        let first = bad["society"]["neighborhoods"]["expeditions"]
            .as_object_mut()
            .unwrap()
            .values_mut()
            .next()
            .unwrap();
        first[field] = json!(999);
        assert!(
            !scheduler::validate(&bad).is_empty(),
            "accepted forged {field}"
        );
    }
    let mut bad = w.clone();
    bad["society"]
        .as_object_mut()
        .unwrap()
        .remove("neighborhoods");
    assert!(!scheduler::validate(&bad).is_empty());
}

#[test]
fn related_communities_coexist_and_heat_cannot_spawn_unfunded_residents() {
    let mut friends = opening();
    reports(&mut friends);
    teros_simulation::residents::communities::enable(&mut friends).unwrap();
    neighborhoods::enable(&mut friends).unwrap();
    scheduler::process_day(&mut friends).unwrap();
    for pair in friends["society"]["neighborhoods"]["pairs"]
        .as_object()
        .unwrap()
        .values()
    {
        assert_eq!(
            pair["latest"]["proof"]["context"]["related"], false,
            "related cohorts should default to coexistence"
        );
    }
    let mut w = opening();
    reports(&mut w);
    weights(&mut w, "neighbor_confront");
    for site in w["regional_graph"]["sites"].as_array_mut().unwrap() {
        if site["kind"] == "settlement" {
            site["ledger_spoiled"] = json!(i(&site["ledger_spoiled"]) + i(&site["food_reserve"]));
            site["food_reserve"] = json!(0);
        }
    }
    neighborhoods::enable(&mut w).unwrap();
    w["society"]["neighborhoods"]["rules"]["violence_threshold"] = json!(20);
    scheduler::process_day(&mut w).unwrap();
    assert!(!w["society"]["neighborhoods"]["pairs"]
        .as_object()
        .unwrap()
        .is_empty());
    assert_eq!(w["society"]["neighborhoods"]["expeditions"], json!({}));
    assert!(
        scheduler::validate(&w).is_empty(),
        "{:?}",
        scheduler::validate(&w)
    );
}
