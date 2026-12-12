//! Check real named withdrawals, source conservation and persistence.
use serde_json::{json, Value};
use std::{fs, process::Command};
use teros_simulation::{
    economy::food_support,
    geography::{regional_world, watershed},
    residents::frontier_day,
    util::{array, i},
};

#[test]
fn grazing_and_human_gathering_share_a_persistent_patch() {
    let plan = regional_world::build(
        42,
        &json!({"version":1,"scope":"region","chunk_grid":[8,8],
        "region_biome":"forest","width_km":32,"landscape":"living_v1"}),
        "test",
    );
    let mut world = json!({"regional_plan":plan,"regional_graph":{"sites":[]},
        "society":{"frontier":{"parties":{},"patches":{}}}});
    let (x, y) = (0..64)
        .map(|n| (n % 8, n / 8))
        .find(|&(x, y)| i(&watershed::habitat(&world["regional_plan"], x, y)["daily_milli"]) > 0)
        .unwrap();
    let at = json!([x, y]);
    let mut state = world["society"].take();
    let opening = frontier_day::patch(
        &mut state,
        &world["regional_plan"],
        &at,
        1,
        &world["regional_graph"],
    );
    world["society"] = state;
    assert_eq!(
        watershed::graze(&mut world, (x, y), 1, 10000),
        i(&opening["food"])
    );
    assert_eq!(watershed::graze(&mut world, (x, y), 1, 1), 0);
    let mut state = world["society"].take();
    let mut daily = state.clone();
    for day in 2..=20 {
        frontier_day::patch(
            &mut daily,
            &world["regional_plan"],
            &at,
            day,
            &world["regional_graph"],
        );
    }
    let late = frontier_day::patch(
        &mut state,
        &world["regional_plan"],
        &at,
        20,
        &world["regional_graph"],
    );
    assert!(i(&late["food"]) > 0);
    assert_eq!(daily, state);
}

#[test]
fn shared_food_survives_reload_and_rejects_created_inventory() {
    let dir = format!("build/catchment-{}", std::process::id());
    fs::create_dir_all(&dir).unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run(&[
        "generate",
        "--seed=42",
        "--scope=region",
        "--width=16",
        "--height=16",
        "--width-km=64",
        "--biome=mixed",
        "--landscape=living_v1",
        "--settler-parties=16",
        "--output=start.json",
    ]);
    run(&[
        "advance",
        "--input=start.json",
        "--days=14",
        "--output=middle.json",
    ]);
    run(&[
        "advance",
        "--input=middle.json",
        "--days=11",
        "--output=end.json",
    ]);
    run(&[
        "advance",
        "--input=start.json",
        "--days=25",
        "--output=direct.json",
    ]);
    run(&["validate", "--input=end.json"]);
    let read = |name: &str| {
        let mut world: Value =
            serde_json::from_slice(&fs::read(format!("{dir}/{name}.json")).unwrap()).unwrap();
        teros_simulation::util::canonicalize_in_place(&mut world);
        world
    };
    let mut end = read("end");
    assert!(end == read("direct"));
    let mut cross_sector = false;
    for event in array(&end["setting_history"]["events"]) {
        let effects = &event["data"]["effects"];
        let supplement = &effects["supplement"];
        let mut total = i(&supplement["fish"]) + i(&supplement["meat"]);
        for receipt in array(&supplement["outlying"]) {
            cross_sector = true;
            assert_ne!(receipt["chunk"], supplement["chunk"]);
            assert!((1..=10000).contains(&i(&receipt["metres"])));
            total += i(&receipt["food"]);
        }
        if total > 0 {
            assert_eq!(i(&effects["food"]), total + i(&effects["local_food"]));
            assert!(i(&effects["food"]) <= i(&effects["labor"]) * 4);
        }
    }
    assert!(cross_sector);
    let valid = |w: &Value| {
        food_support::validate_with_plan(&w["society"], &w["regional_graph"], &w["regional_plan"])
            .is_empty()
    };
    assert!(valid(&end));
    let pool = end["society"]["food_support"]["fisheries"]
        .as_object_mut()
        .unwrap()
        .values_mut()
        .next()
        .unwrap();
    pool["stock"] = json!(i(&pool["stock"]) + 1);
    assert!(!valid(&end));
}
