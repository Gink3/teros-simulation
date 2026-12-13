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
