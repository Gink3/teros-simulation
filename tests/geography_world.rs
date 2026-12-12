use serde_json::json;
use teros_simulation::geography::{climate, generate, regional_graph, regional_world, wildlife};

fn assert_reference(actual: &serde_json::Value, expected: &serde_json::Value, label: &str) {
    fn diff(a: &serde_json::Value, b: &serde_json::Value, path: &str) -> Option<String> {
        if a == b {
            return None;
        }
        if let (Some(aa), Some(bb)) = (a.as_object(), b.as_object()) {
            for k in aa.keys().chain(bb.keys()) {
                let p = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                match (aa.get(k), bb.get(k)) {
                    (Some(x), Some(y)) => {
                        if let Some(d) = diff(x, y, &p) {
                            return Some(d);
                        }
                    }
                    _ => return Some(format!("{p}: {bb:?} != {aa:?}")),
                }
            }
        } else if let (Some(aa), Some(bb)) = (a.as_array(), b.as_array()) {
            if aa.len() != bb.len() {
                return Some(format!("{path}.length: {} != {}", bb.len(), aa.len()));
            }
            for (i, (x, y)) in aa.iter().zip(bb).enumerate() {
                if let Some(d) = diff(x, y, &format!("{path}[{i}]")) {
                    return Some(d);
                }
            }
        }
        Some(format!("{path}: expected {b:?}, actual {a:?}"))
    }
    if let Some(d) = diff(actual, expected, "") {
        panic!("{label} source mismatch: {d}")
    }
}

#[test]
fn atlas_generation_matches_godot_reference_exports() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("geography_world_fixtures.json")).unwrap();
    for case in cases {
        let actual = regional_world::build(42, &case["config"], "quiet_valley:level2");
        let expected = &case["plan"];
        if actual != *expected {
            for (key, limit) in [
                ("cells", 8usize),
                ("chunks", 3),
                ("lakes", 2),
                ("rivers", 2),
            ] {
                let a = actual[key].as_array().unwrap();
                let e = expected[key].as_array().unwrap();
                for i in 0..a.len().min(e.len()).min(limit) {
                    if a[i] != e[i] {
                        panic!("{key}[{i}] actual={} expected={}", a[i], e[i]);
                    }
                }
            }
            panic!(
                "mismatch outside early items: actual profile {} expected {}",
                actual["profile_id"], expected["profile_id"]
            );
        }
    }
}

#[test]
fn regional_graph_matches_godot_opening_fixture() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("geography_graph_fixtures.json")).unwrap();
    let plan = regional_world::build(
        42,
        &json!({"version":1,"scope":"region","region_biome":"forest","chunk_grid":[8,8]}),
        "graph-fixture",
    );
    let actual = regional_graph::build(&plan);
    assert_eq!(actual, fixture["graph"]);
}

#[test]
fn established_generation_returns_full_export_envelope() {
    let f: serde_json::Value =
        serde_json::from_str(include_str!("geography_graph_fixtures.json")).unwrap();
    let world=generate(&json!({"seed":42,"profile":"graph-fixture","scope":"region","width":8,"height":8,"biome":"forest","initialization":"established"})).unwrap();
    assert_eq!(world["kind"], "teros_setting_export");
    assert_eq!(world["format_version"], 1);
    assert_eq!(world["regional_plan"], f["plan"]);
    assert_eq!(world["regional_graph"], f["graph"]);
    assert_eq!(
        world["regional_wildlife"],
        wildlife::initialize(&f["plan"], 0)
    );
    for key in [
        "regional_plan",
        "regional_graph",
        "society",
        "setting_history",
        "regional_wildlife",
        "generation_settings",
        "seed",
        "profile_id",
        "format_version",
        "kind",
    ] {
        assert!(world.get(key).is_some(), "missing export field {key}")
    }
}

#[test]
fn wildlife_weather_and_cohort_decisions_match_godot_fixture() {
    let f: serde_json::Value =
        serde_json::from_str(include_str!("geography_wildlife_fixtures.json")).unwrap();
    let plan = regional_world::build(
        42,
        &json!({"version":1,"scope":"planet","chunk_grid":[32,16]}),
        "wildlife-test",
    );
    let mut model = wildlife::initialize(&plan, 0);
    assert_reference(&model, &f["opening"], "opening wildlife");
    wildlife::advance(&mut model, &plan, 1);
    assert_reference(&model, &f["day_one"], "day one wildlife");
    wildlife::advance(&mut model, &plan, 172);
    assert_reference(&model, &f["summer"], "summer wildlife");
    wildlife::advance(&mut model, &plan, 354);
    assert_reference(&model, &f["final"], "final wildlife");
    assert!(wildlife::errors(&model, &plan, 354).is_empty());
    for c in f["weather"].as_array().unwrap() {
        let p = (
            c["chunk"][0].as_u64().unwrap() as usize,
            c["chunk"][1].as_u64().unwrap() as usize,
        );
        let d = c["day"].as_i64().unwrap();
        assert_reference(
            &wildlife::weather(&plan, p, d),
            &c["weather"],
            "wildlife weather",
        );
    }
}

#[test]
fn regional_generation_builds_conserved_watersheds_and_chunk_contracts() {
    let config = json!({"version":1,"chunk_grid":[20,20]});
    for seed in [731204, 42, 173] {
        let plan = regional_world::build(seed, &config, "fixture");
        assert!(regional_world::validate(&plan).is_empty());
        assert_eq!(plan["cells"].as_array().unwrap().len(), 1600);
        assert_eq!(plan["chunks"].as_array().unwrap().len(), 400);
        assert_eq!(plan["seams"].as_object().unwrap().len(), 840);
        assert!(plan.get("terrain_map").is_none());
        let cells = plan["cells"].as_array().unwrap();
        let mut source = 0.0;
        let mut out = 0.0;
        for (i, c) in cells.iter().enumerate() {
            source += c["runoff"].as_f64().unwrap();
            let p = c["drain_to"].as_i64().unwrap();
            if p < 0 {
                out += c["discharge"].as_f64().unwrap()
            } else {
                assert_ne!(p as usize, i);
                assert!(cells[p as usize]["rank"].as_i64().unwrap() < c["rank"].as_i64().unwrap());
            }
        }
        assert!((source - out).abs() < 0.01);
        assert!(plan["rivers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["width"].as_i64().unwrap() >= 32));
        let contract = regional_world::chunk_contract(&plan, 19, 19);
        assert_eq!(contract, regional_world::chunk_contract(&plan, 19, 19));
        assert_eq!(regional_world::chunk_contract(&plan, 20, 0), json!({}));
    }
}

#[test]
fn atlas_validation_accepts_godot_integral_float_exports_without_normalizing_clones() {
    fn godot_numbers(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Number(number) => {
                if let Some(integer) = number.as_i64() {
                    *value = json!(integer as f64);
                }
            }
            serde_json::Value::Array(rows) => rows.iter_mut().for_each(godot_numbers),
            serde_json::Value::Object(rows) => rows.values_mut().for_each(godot_numbers),
            _ => {}
        }
    }
    let config = json!({"version":1,"scope":"planet","chunk_grid":[32,16]});
    let mut plan = regional_world::build(42, &config, "godot-float-export");
    godot_numbers(&mut plan);
    let errors = regional_world::validate(&plan);
    assert!(errors.is_empty(), "{errors:?}");
    plan["cells"][3]["drain_to"] = json!(999_999.0);
    assert!(!regional_world::validate(&plan).is_empty());
}

#[test]
fn modern_plan_preserves_climate_contract_and_rejects_corruption() {
    let config = json!({"version":1,"scope":"planet","chunk_grid":[32,16]});
    let plan = regional_world::build(42, &config, "wildlife-test");
    assert!(regional_world::validate(&plan).is_empty());
    assert_eq!(plan["generator_version"], 2);
    assert_eq!(plan["climate"]["projection"], "equirectangular");
    let c = &plan["cells"][0];
    assert_eq!(
        c["latitude"].as_f64().unwrap(),
        climate::latitude(0, 32, &plan["climate"])
    );
    let mut bad = plan.clone();
    bad["cells"][100]["discharge"] = json!(bad["cells"][100]["discharge"].as_f64().unwrap() + 1.0);
    assert!(!regional_world::validate(&bad).is_empty());
}

#[test]
fn resources_only_attach_to_settlements_even_when_another_resource_is_closer() {
    let cfg = json!({"version":1,"scope":"region","chunk_grid":[32,32],"region_biome":"mixed","width_km":256});
    let plan = regional_world::build(42, &cfg, "quiet_valley:level2");
    let graph = regional_graph::build(&plan);
    let sites = graph["sites"].as_array().unwrap();
    assert!(sites.iter().filter(|s| s["kind"]=="resource").count() > 1);
    for resource in sites.iter().filter(|s| s["kind"]=="resource") {
        assert_eq!(sites.iter().filter(|s| s["kind"]=="settlement" &&
            s["resource_sites"].as_array().unwrap().contains(&resource["id"])).count(), 1);
    }
}
