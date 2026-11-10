mod common;
use serde_json::{json, Value};
use std::io::Read;
use teros_simulation::{
    geography,
    residents::{self, magic},
    scheduler, util,
};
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
fn setup() -> Value {
    let mut w = opening();
    magic::initialize(&mut w, &magic::builtin()).unwrap();
    w
}
fn all_gifted_rules() -> Value {
    let mut r = magic::builtin();
    r["founder_bands"] = json!([{"id":"gifted","weight_bps":10000,"minimum":1,"maximum":100}]);
    r["inherited_gift_bps"] = json!([10000, 10000, 10000]);
    r
}
#[test]
fn magic_is_optional_latent_and_does_not_change_materials_counters_genes_or_beliefs() {
    let mut w = opening();
    let before = w.clone();
    magic::initialize(&mut w, &magic::builtin()).unwrap();
    for field in [
        "regional_plan",
        "regional_graph",
        "regional_wildlife",
        "setting_history",
    ] {
        assert_eq!(w[field], before[field]);
    }
    for (id, p) in w["society"]["people"].as_object().unwrap() {
        let mut without = p.clone();
        without.as_object_mut().unwrap().remove("magic");
        assert_eq!(without, before["society"]["people"][id]);
        let capacity = magic::capacity(&w["society"], id);
        assert_eq!(capacity["can_cast"], false);
        assert_eq!(capacity["reserve"], 0);
        assert_eq!(capacity["throughput"], 0);
        assert_eq!(capacity["known_spells"], json!([]));
        assert_eq!(p["magic"]["affinities"].as_object().unwrap().len(), 8);
    }
    assert!(
        scheduler::validate(&w).is_empty(),
        "{:?}",
        scheduler::validate(&w)
    );
    let same = w.clone();
    magic::initialize(&mut w, &magic::builtin()).unwrap();
    assert_eq!(w, same);
    assert!(magic::capacity(&before["society"], CHILD).is_null());
}
#[test]
fn founder_gifts_are_not_a_quota_and_affinities_vary_independently() {
    let mut gifted = 0;
    let mut total = 0;
    let mut one_parent_seen = false;
    for seed in 0..32 {
        let mut w = opening();
        w["society"]["seed"] = json!(seed);
        magic::initialize(&mut w, &magic::builtin()).unwrap();
        for p in w["society"]["people"]
            .as_object()
            .unwrap()
            .values()
            .filter(|p| p["magic"]["source"]["kind"] == "declared_founder")
        {
            total += 1;
            if util::i(&p["magic"]["potential"]) > 0 {
                gifted += 1;
            }
            assert!(p["magic"]["affinities"]
                .as_object()
                .unwrap()
                .values()
                .all(|v| (5000..=15000).contains(&util::i(v))));
        }
        for p in w["society"]["people"]
            .as_object()
            .unwrap()
            .values()
            .filter(|p| p["magic"]["source"]["kind"] == "declared_opening_child")
        {
            let gifted_parents = util::array(&p["magic"]["source"]["parents"])
                .iter()
                .filter(|p| util::i(&p["potential"]) > 0)
                .count();
            if gifted_parents == 1 {
                one_parent_seen = true;
                assert_eq!(p["magic"]["source"]["gift_chance_bps"], 2200);
            }
            if gifted_parents == 0 {
                assert_eq!(p["magic"]["source"]["gift_chance_bps"], 1200);
            }
        }
    }
    assert!(gifted > 0 && gifted < total, "{gifted}/{total}");
    assert!(one_parent_seen);
    let w = setup();
    let a = &w["society"]["people"]["person/founder/0/0"]["magic"]["affinities"];
    let b = &w["society"]["people"]["person/founder/0/1"]["magic"]["affinities"];
    assert_ne!(a, b);
    assert!(a.as_object().unwrap().values().any(|v| *v != a["ember"]));
}
#[test]
fn inherited_probability_uses_known_biological_parents_and_records_unknowns() {
    let mut r = all_gifted_rules();
    r["inherited_gift_bps"][2] = json!(0);
    let mut w = opening();
    magic::initialize(&mut w, &r).unwrap();
    let child = &w["society"]["people"][CHILD]["magic"];
    assert_eq!(child["source"]["gift_chance_bps"], 0);
    assert_eq!(child["potential"], 0);
    assert_eq!(child["latent"], false);
    assert!(child["source"]["parents"]
        .as_array()
        .unwrap()
        .iter()
        .all(|p| util::i(&p["potential"]) > 0));
    let mut w = opening();
    w["society"]["people"][CHILD]
        .as_object_mut()
        .unwrap()
        .remove("parent_ids");
    magic::initialize(&mut w, &r).unwrap();
    let child = &w["society"]["people"][CHILD]["magic"];
    assert_eq!(child["source"]["gift_chance_bps"], 10000);
    assert!(child["source"]["parents"]
        .as_array()
        .unwrap()
        .iter()
        .all(|p| p["id"].is_null() && p["potential"].is_null()));
    assert!(util::i(&child["potential"]) > 0);
    assert!(magic::errors(&w["society"], 0).is_empty());
}
#[test]
fn guaranteed_mutation_replaces_the_blend_and_is_reproducible() {
    let mut r = all_gifted_rules();
    r["mutation_bps"] = json!(10000);
    r["parent_blend_bps"] = json!(10000);
    r["variation"] = json!(0);
    let mut a = opening();
    let mut b = opening();
    magic::initialize(&mut a, &r).unwrap();
    magic::initialize(&mut b, &r).unwrap();
    assert_eq!(a, b);
    let children: Vec<_> = a["society"]["people"]
        .as_object()
        .unwrap()
        .values()
        .filter(|p| p["magic"]["source"]["kind"] == "declared_opening_child")
        .collect();
    assert!(!children.is_empty());
    for p in &children {
        let m = &p["magic"];
        assert_eq!(m["potential"], m["source"]["mutation_potential"]);
        assert_eq!(m["source"]["variation"], 0);
        assert!((1..=100).contains(&util::i(&m["potential"])));
    }
    assert!(children
        .iter()
        .any(|p| p["magic"]["source"]["before_mutation"] != p["magic"]["potential"]));
    let frozen = a.clone();
    magic::initialize(&mut a, &r).unwrap();
    assert_eq!(a, frozen);
}
fn births() -> Value {
    let f: Value = serde_json::from_str(include_str!("fixtures/residents_reference.json")).unwrap();
    let row = &f["reproduction"][0];
    let mut w = row["before"].clone();
    util::canonicalize_in_place(&mut w);
    let mut r = all_gifted_rules();
    r["mutation_bps"] = json!(10000);
    magic::initialize(&mut w, &r).unwrap();
    for _ in 0..util::i(&row["days"]) {
        let day = util::i(&w["regional_graph"]["simulation_day"]) + 1;
        let meals: Vec<_> = w["regional_graph"]["sites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| (util::s(&s["id"]).to_owned(), util::i(&s["population"])))
            .collect();
        for (place, pop) in meals {
            residents::politics::meal(
                &mut w["society"],
                &place,
                day,
                pop,
                pop,
                "supplied reproductive fixture",
            );
        }
        residents::reproduction::advance(&mut w, day).unwrap();
        w["regional_graph"]["simulation_day"] = json!(day);
    }
    w
}
#[test]
fn real_parent_consented_births_retain_exact_inheritance_in_the_durable_receipt() {
    let mut w = births();
    let children: Vec<_> = w["society"]["people"]
        .as_object()
        .unwrap()
        .values()
        .filter(|p| p["magic"]["source"]["kind"] == "birth")
        .collect();
    assert!(!children.is_empty());
    for p in children {
        assert!(util::i(&p["magic"]["birth_receipt"]) > 0);
        assert_eq!(p["magic"]["source"]["parents"][0]["id"], p["parent_ids"][0]);
        assert_eq!(p["magic"]["source"]["parents"][1]["id"], p["parent_ids"][1]);
    }
    assert!(
        magic::errors(
            &w["society"],
            util::i(&w["regional_graph"]["simulation_day"])
        )
        .is_empty(),
        "{:?}",
        magic::errors(
            &w["society"],
            util::i(&w["regional_graph"]["simulation_day"])
        )
    );
    assert!(
        magic::world_errors(&w).is_empty(),
        "{:?}",
        magic::world_errors(&w)
    );
    let receipt = w["society"]["people"]
        .as_object()
        .unwrap()
        .values()
        .find(|p| p["magic"]["source"]["kind"] == "birth")
        .unwrap()["magic"]["birth_receipt"]
        .clone();
    let mut forged = w.clone();
    let row = forged["setting_history"]["chronicle"]["tail"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["id"] == receipt)
        .unwrap();
    row["data"]["parent_decisions"][0]["actor_id"] = json!("unrelated-person");
    assert!(!magic::world_errors(&forged).is_empty());
    for day in 8..78 {
        teros_simulation::history::record(
            &mut w,
            "population",
            "birth",
            "declared_test",
            json!({"archive_pressure":true}),
            day,
            "declared archive pressure",
            json!([]),
        );
    }
    w["setting_history"]["events"] = json!([]);
    w = serde_json::from_str(&w.to_string()).unwrap();
    assert!(magic::world_errors(&w).is_empty());
    let id = w["society"]["people"]
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, p)| p["magic"]["source"]["kind"] == "birth")
        .unwrap()
        .0
        .clone();
    let mut bad = w.clone();
    bad["society"]["people"][id]["magic"]["birth_receipt"] = json!(999999);
    assert!(!magic::world_errors(&bad).is_empty());
    let mut bad = w.clone();
    bad["setting_history"]["chronicle"]["blocks"][0]["payload_sha256"] = json!("bad");
    assert!(!magic::world_errors(&bad).is_empty());
}
#[test]
fn malformed_rules_orphan_records_and_unimplemented_awakened_states_fail() {
    let good = magic::builtin();
    let mut bads = vec![];
    for (field, value) in [
        ("version", json!(2)),
        ("schools", json!(["ember"])),
        ("mutation_bps", json!(10001)),
        ("variation", json!(-1)),
        ("parent_blend_bps", json!(0.5)),
        ("extra", json!(true)),
    ] {
        let mut bad = good.clone();
        bad[field] = value;
        bads.push(bad);
    }
    let mut bad = good.clone();
    bad["founder_bands"][0]["maximum"] = json!(1);
    bads.push(bad);
    let mut bad = good.clone();
    bad["inherited_gift_bps"][0] = json!(0);
    bads.push(bad);
    for bad in bads {
        let mut w = opening();
        let before = w.clone();
        assert!(magic::initialize(&mut w, &bad).is_err());
        assert_eq!(w, before);
    }
    let w = setup();
    let mut bad = w.clone();
    bad["society"].as_object_mut().unwrap().remove("magic");
    assert!(!magic::errors(&bad["society"], 0).is_empty());
    for (field, value) in [
        ("potential", json!(999999999999_i64)),
        ("latent", json!(false)),
        ("awakened", json!(true)),
        ("reserve", json!(100)),
    ] {
        let mut bad = w.clone();
        bad["society"]["people"][CHILD]["magic"][field] = value;
        if field == "latent" && w["society"]["people"][CHILD]["magic"]["latent"] == false {
            continue;
        }
        assert!(!magic::errors(&bad["society"], 0).is_empty(), "{field}");
    }
    let mut bad = w.clone();
    bad["society"]["magic"]["rules_sha256"] = json!("bad");
    assert!(!magic::errors(&bad["society"], 0).is_empty());
    let mut w = opening();
    w["regional_graph"]["day_work"] = json!({});
    let before = w.clone();
    assert!(magic::initialize(&mut w, &good).is_err());
    assert_eq!(w, before);
    let mut w = opening();
    w["regional_graph"]["simulation_day"] = json!(1);
    let before = w.clone();
    assert!(magic::initialize(&mut w, &good).is_err());
    assert_eq!(w, before);
}
#[test]
fn aggregate_births_are_rejected_before_mutating_the_world() {
    let mut w = setup();
    let before = w.clone();
    assert!(residents::begin(
        &mut w,
        &json!({"kind":"settlement_birth","action_id":"unsupported","day":1})
    )
    .is_err());
    assert_eq!(w, before);
    w["society"]["pending"]["unsupported"] = json!({"kind":"group_growth_birth","day":1});
    let before = w.clone();
    assert!(residents::complete(&mut w, "unsupported", 1).is_err());
    assert_eq!(w, before);
}
#[test]
fn full_and_saved_atomic_jobs_match_through_actual_magical_births() {
    for food_policy in ["catchment", "legacy"] {
        let mut full = geography::generate(
        &json!({"seed":42,"scope":"region","width":8,"height":8,"initialization":"established","biome":"forest","width-km":512,"food-support":food_policy}),
    )
    .unwrap();
        scheduler::initialize(&mut full).unwrap();
        magic::initialize(&mut full, &magic::builtin()).unwrap();
        let r = &mut full["society"]["reproduction"]["rules"];
        r["supported_days"] = json!(1);
        r["gestation_days"] = json!(2);
        r["attempt_interval_days"] = json!(1);
        r["twins_bps"] = json!(0);
        r["triplets_bps"] = json!(0);
        for p in full["society"]["people"]
            .as_object_mut()
            .unwrap()
            .values_mut()
        {
            p["weights"]["family"] = json!(1000);
            p["weights"]["wait"] = json!(0);
        }
        let mut resumed = full.clone();
        for _ in 0..4 {
            scheduler::process_day(&mut full).unwrap();
        }
        let mut jobs = 0;
        while util::i(&resumed["regional_graph"]["simulation_day"]) < 4 {
            scheduler::process_job(&mut resumed).unwrap();
            jobs += 1;
            if jobs % 17 == 0 {
                let bad = scheduler::validate_checkpoint(&mut resumed);
                assert!(bad.is_empty(), "{food_policy}, job {jobs}: {bad:?}");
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
        let births = full["society"]["people"]
            .as_object()
            .unwrap()
            .values()
            .any(|p| p["magic"]["source"]["kind"] == "birth");
        assert_eq!(
            births,
            food_policy == "legacy",
            "Food support must still govern births: {food_policy}"
        );
    }
}
