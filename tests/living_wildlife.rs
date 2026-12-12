use serde_json::{json, Value};
use teros_simulation::geography::{self, regional_world, wildlife};

fn tundra(grid: usize, width: i64) -> Value {
    let cfg = json!({"version":1,"scope":"region","chunk_grid":[grid,grid],"width_km":width,
        "region_biome":"tundra","landscape":"living_v1"});
    let plan = regional_world::build(42, &cfg, "wildlife");
    assert!(geography::living(&plan));
    plan
}

#[test]
fn area_determines_census_only_in_living_worlds() {
    for grid in [8, 16, 32] {
        let mut plan = tundra(grid, 64);
        for c in plan["cells"].as_array_mut().unwrap() {
            c["lake"] = json!("");
            c["biome"] = json!("tundra");
        }
        for c in plan["chunks"].as_array_mut().unwrap() {
            c["dry_cells"] = json!(4);
            c["biomes"] = json!(["tundra"]);
        }
        let model = wildlife::initialize(&plan, 0);
        let cohorts = model["cohorts"].as_array().unwrap();
        assert_eq!(
            cohorts.iter().filter(|c| c["species"] == "caribou").count(),
            2
        );
        assert_eq!(cohorts.iter().filter(|c| c["species"] == "wolf").count(), 1);
        plan["climate"]["landscape"] = json!("watershed_v1");
        assert_eq!(wildlife::initialize(&plan, 0)["opening_population"], 0);
    }
}

#[test]
fn hunt_debits_each_cohort_once_and_checks_partial_day() {
    let plan = tundra(16, 256);
    let mut model = wildlife::initialize(&plan, 0);
    let chunk = model["cohorts"][0]["chunk"].clone();
    let available = model["cohorts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["chunk"] == chunk && c["species"] == "caribou")
        .count();
    assert!(available > 0);
    for _ in 0..available {
        assert_eq!(wildlife::hunt(&mut model, &chunk, 1, "founders/1", 5), 5);
    }
    assert_eq!(wildlife::hunt(&mut model, &chunk, 1, "founders/1", 5), 0);
    assert_eq!(model["cohorts"][0]["spoiled"], 7);
    assert!(!wildlife::errors(&model, &plan, 0).is_empty());
    assert!(wildlife::checkpoint_errors(&model, &plan, 0, true).is_empty());
    wildlife::advance(&mut model, &plan, 1);
    assert!(wildlife::errors(&model, &plan, 1).is_empty());
    model["cohorts"][0]["meat"] = json!(9);
    assert!(!wildlife::errors(&model, &plan, 1).is_empty());
}

#[test]
fn herds_share_finite_biomass_and_predation_survives_reload() {
    let plan = tundra(16, 256);
    let mut model = wildlife::initialize(&plan, 0);
    let chunk = model["cohorts"][0]["chunk"].clone();
    let wolf = model["cohorts"]
        .as_array()
        .unwrap()
        .iter()
        .position(|c| c["species"] == "wolf")
        .unwrap();
    model["cohorts"][wolf]["chunk"] = chunk;
    let mut world = json!({"regional_plan":plan,"regional_wildlife":model,
        "society":{"frontier":{"parties":{},"patches":{}}},"regional_graph":{"sites":[]}});
    for day in 1..=31 {
        geography::run_stage(&mut world, "finish", day).unwrap();
        if day == 1 {
            assert_eq!(world["regional_wildlife"]["cohorts"][wolf]["kills"], 1);
            let mut bad = world["regional_wildlife"].clone();
            bad["cohorts"][wolf]["kills"] = json!(0);
            assert!(!wildlife::errors(&bad, &plan, day).is_empty());
        }
        if day == 15 {
            world = serde_json::from_slice(&serde_json::to_vec(&world).unwrap()).unwrap();
        }
        let errors = wildlife::errors(&world["regional_wildlife"], &plan, day);
        assert!(errors.is_empty(), "{day} {errors:?}");
    }
    let debit = world["society"]["frontier"]["patches"]
        .as_object()
        .unwrap()
        .values()
        .map(|p| p["grazed"].as_i64().unwrap())
        .sum::<i64>();
    let credit = world["regional_wildlife"]["cohorts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["grazed"].as_i64().unwrap())
        .sum::<i64>();
    assert!(debit > 0);
    assert_eq!(debit, credit);
}

#[test]
fn a_traveling_herd_crosses_the_dateline_and_preserves_its_last_decision_after_loss() {
    let mut plan = tundra(8, 64);
    for cell in plan["cells"].as_array_mut().unwrap() {
        cell["lake"] = json!("");
        cell["biome"] = json!("tundra");
    }
    for chunk in plan["chunks"].as_array_mut().unwrap() {
        chunk["dry_cells"] = json!(4);
        chunk["biomes"] = json!(["tundra"]);
    }
    let mut model = wildlife::initialize(&plan, 0);
    let c = &mut model["cohorts"][0];
    c["chunk"] = json!([0, 4]);
    c["journey"] = json!({"target":[7,4],"remaining_m":1000});
    assert!(!wildlife::errors(&model, &plan, 0).is_empty());
    plan["climate"]["scope"] = json!("planet");
    assert!(wildlife::errors(&model, &plan, 0).is_empty());
    wildlife::advance(&mut model, &plan, 1);
    assert_eq!(model["cohorts"][0]["chunk"], json!([7, 4]));
    let last = model["cohorts"][0]["last_decision"].clone();
    let count = model["cohorts"][0]["population"].as_i64().unwrap();
    model["opening_population"] = json!(model["opening_population"].as_i64().unwrap() - count + 1);
    model["cohorts"][0]["population"] = json!(1);
    model["cohorts"][0]["opening_population"] = json!(1);
    assert_eq!(
        wildlife::hunt(&mut model, &json!([7, 4]), 2, "founders/2", 1),
        1
    );
    assert!(wildlife::checkpoint_errors(&model, &plan, 1, true).is_empty());
    wildlife::advance(&mut model, &plan, 40);
    assert_eq!(model["cohorts"][0]["extinct_day"], 2);
    assert_eq!(model["cohorts"][0]["last_decision"], last);
    let errors = wildlife::errors(&model, &plan, 40);
    assert!(errors.is_empty(), "{errors:?}");
}
