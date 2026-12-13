use serde_json::{json, Value};
use teros_simulation::geography::husbandry;

fn world() -> Value {
    json!({"regional_plan":{"climate":{"landscape":"living_v2"}},
           "regional_graph":{"world":"world","simulation_day":0,"sites":[{"id":"s","kind":"settlement","chunk":[1,2],"population":1,"food_reserve":8,"forage_stock":500,"forage_ledger_period":0}]},
           "regional_wildlife":{"cohorts":[{"id":"flock","species":"waterfowl","population":8,"captured":0,"chunk":[1,2]}]},
           "society":{"people":{"p":{"id":"p","name":"Ada","alive":true,"born_day":-8000,"location":"s"}}}})
}

fn run(w: &mut Value, day: i64) {
    husbandry::advance(w, day).unwrap();
    w["regional_graph"]["simulation_day"] = json!(day);
    let e = husbandry::errors(w);
    assert!(e.is_empty(), "day {day} {e:?}");
}

#[test]
fn captivity_needs_available_named_labor_and_living_local_animals() {
    for failure in ["busy", "absent", "not_local", "too_few"] {
        let mut w = world();
        match failure {
            "busy" => w["society"]["labor"] = json!({"day":1,"claims":{"p":"other"}}),
            "absent" => w["society"]["people"]["p"]["location"] = json!("other"),
            "not_local" => w["regional_wildlife"]["cohorts"][0]["chunk"] = json!([2, 3]),
            _ => w["regional_wildlife"]["cohorts"][0]["population"] = json!(2),
        }
        run(&mut w, 1);
        assert_eq!(w["regional_wildlife"]["cohorts"][0]["captured"], 0);
        assert_eq!(w["society"]["husbandry"]["sites"], json!({}));
    }
    let mut w = world();
    run(&mut w, 1);
    assert_eq!(w["society"]["labor"]["claims"]["p"], "husbandry/s/1");
    assert_eq!(w["regional_wildlife"]["cohorts"][0]["population"], 6);
    assert_eq!(w["society"]["husbandry"]["sites"]["s"]["population"], 2);
    w["regional_graph"]["sites"][0]["forage_stock"] = json!(0);
    for day in 2..=65 {
        run(&mut w, day);
    }
    assert_eq!(w["society"]["husbandry"]["sites"]["s"]["status"], "lost");
}

#[test]
fn productive_breeding_requires_two_generations_and_closes_balances_after_restart() {
    let mut w = world();
    for day in 1..=218 {
        run(&mut w, day);
        if day == 100 {
            assert_eq!(w["society"]["husbandry"]["sites"]["s"]["generation"], 1);
            assert_eq!(husbandry::collect(&mut w["society"], "s", 5, day), 0);
            w = serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();
        }
    }
    assert_eq!(w["society"]["husbandry"]["sites"]["s"]["generation"], 2);
    assert_eq!(husbandry::collect(&mut w["society"], "s", 5, 218), 2);
    assert_eq!(husbandry::collect(&mut w["society"], "s", 5, 218), 0);
    assert_eq!(husbandry::manure(&mut w["society"], "s", 5), 5);
    assert!(husbandry::errors(&w).is_empty());
    let mut bad = w.clone();
    bad["society"]["husbandry"]["sites"]["s"]["food"] = json!(1);
    assert!(!husbandry::errors(&bad).is_empty());
    let mut bad = w.clone();
    bad["regional_wildlife"]["cohorts"][0]["captured"] = json!(0);
    assert!(!husbandry::errors(&bad).is_empty());
    let mut bad = w.clone();
    bad["society"]["husbandry"]["sites"]["s"]["lineage"][1]["day"] = json!(42);
    assert!(!husbandry::errors(&bad).is_empty());
}

fn developed() -> Value {
    let mut w = world();
    w["regional_plan"]["seed"] = json!(42);
    w["regional_plan"]["climate"]["landscape"] = json!("living_v3");
    w["regional_graph"]["sites"][0]["forage_stock"] = json!(3000);
    w["society"]["works"]["sites"]["s"]["buildings"] =
        json!({"barn":{"status":"complete"},"pasture":{"status":"complete"}});
    w
}

#[test]
fn hay_is_cut_by_a_free_worker_and_debited_exactly_once() {
    let mut w = developed();
    for day in 1..=28 {
        run(&mut w, day);
    }
    let h = &w["society"]["husbandry"]["sites"]["s"];
    let m = &h["management"];
    assert!(m["fodder_cut"].as_i64().unwrap() > 0);
    assert_eq!(m["sheltered_days"], 27);
    assert_eq!(m["pasture_days"], 27);
    assert_eq!(m["last_cutter"], "p");
    w["regional_graph"]["sites"][0]["food_ecology"] = json!({"temperature":-5});
    for day in 29..=40 {
        run(&mut w, day);
    }
    let h = &w["society"]["husbandry"]["sites"]["s"];
    let m = &h["management"];
    let stored = m["fodder"].as_i64().unwrap();
    assert!(m["fodder_fed"].as_i64().unwrap() > 0);
    let town = &w["regional_graph"]["sites"][0];
    assert_eq!(
        3000 - town["forage_stock"].as_i64().unwrap(),
        h["grazed"].as_i64().unwrap() + stored + m["fodder_spoiled"].as_i64().unwrap()
    );
    w["society"]["husbandry"]["sites"]["s"]["management"]["fodder"] = json!(stored + 1);
    assert!(!husbandry::errors(&w).is_empty());
}

#[test]
fn breeders_illness_and_paid_collection_survive_a_restart() {
    let mut w = developed();
    for day in 1..=650 {
        run(&mut w, day);
        if day == 200 {
            w = serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();
        }
    }
    let h = &w["society"]["husbandry"]["sites"]["s"];
    let m = &h["management"];
    assert!(m["generations"].as_i64().unwrap() >= 2);
    assert!(m["sick_days"].as_i64().unwrap() > 0);
    assert!(m["delivered"].as_i64().unwrap() > 0);
    assert_eq!(
        m["delivered"],
        w["regional_graph"]["sites"][0]["ledger_harvested"]
    );
    assert_eq!(m["last_delivery"]["worker"], "p");
    let h = &mut w["society"]["husbandry"]["sites"]["s"];
    h["management"]["traits"]["yield"] = json!(999);
    assert!(!husbandry::errors(&w).is_empty());
}

#[test]
fn nearby_breeders_exchange_after_maturity_and_balance_both_lines() {
    let mut w = developed();
    let mut town = w["regional_graph"]["sites"][0].clone();
    town["id"] = json!("t");
    town["chunk"] = json!([2, 2]);
    w["regional_graph"]["sites"]
        .as_array_mut()
        .unwrap()
        .push(town);
    w["society"]["people"]["q"] =
        json!({"id":"q","name":"Lin","born_day":-8000,"alive":true,"location":"t"});
    w["regional_wildlife"]["cohorts"]
        .as_array_mut()
        .unwrap()
        .push(
            json!({"id":"other","species":"waterfowl","chunk":[2,2],"captured":0,"population":8}),
        );
    // Free the two keepers for exchange by providing adults for the hay cut.
    for (id, site) in [("aa", "s"), ("ab", "t")] {
        w["society"]["people"][id] = json!({"id":id,"born_day":-8000,"alive":true,"location":site});
    }
    w["regional_graph"]["chunk_grid"] = json!([4, 4]);
    w["regional_graph"]["roads"] =
        json!([{"from":"s","to":"t","path":[[1,2],[2,2]],"condition":100}]);
    w["society"]["commerce"]["travel_policy"] =
        json!({"model":"metric","cell_m":[8000,8000],"speed_m_day":24000});
    for day in 1..=1000 {
        run(&mut w, day);
        let sites = &w["society"]["husbandry"]["sites"];
        if sites["s"]["management"]["exchanges"] == 1 {
            let a = &sites["s"]["management"]["last_exchange"];
            let b = &sites["t"]["management"]["last_exchange"];
            assert_eq!(a["received"], b["sent"]);
            assert_eq!(a["sent"], b["received"]);
            assert!(day >= 360);
            assert_eq!(a["metres"], 8000);
            w["society"]["husbandry"]["sites"]["t"]["management"]["last_exchange"]["partner"] =
                json!("unrelated");
            assert!(!husbandry::errors(&w).is_empty());
            return;
        }
    }
    panic!("No mature pair exchanged");
}
