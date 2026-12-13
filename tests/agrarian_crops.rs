//! Exercise real CLI crops, cold reload, fertility, and livestock accounts.
use serde_json::{json, Value};
use std::{fs, process::Command};
use teros_simulation::{
    economy::farming,
    geography::{regional_world, watershed},
    util::{array, i},
};

#[test]
fn grain_and_drought_response_depend_on_the_local_climate() {
    let mut plan = regional_world::build(
        42,
        &json!({"version":1,"landscape":"living_v2","scope":"region","chunk_grid":[8,8],"width_km":128}),
        "crops",
    );
    let site = json!({"chunk":[0,0],"elevation":0.5});
    plan["chunks"][0]["elevation"] = json!(0.5);
    for (temp, crop) in [(1, "barley"), (14, "wheat"), (25, "millet")] {
        for idx in [0, 1, 16, 17] {
            let c = &mut plan["cells"][idx];
            c["temperature_c"] = json!(temp);
            c["moisture"] = json!(0.6);
            c["latitude"] = json!(40);
            c["biome"] = json!("grassland");
            c["discharge"] = json!(0);
            c["lake"] = json!("");
        }
        let profile = farming::profile(&plan, &site);
        assert_eq!(profile["crop"], crop);
        assert_eq!(profile["suitable"], true);
    }
    let normal = watershed::crop_factor(&plan, &site["chunk"], 130);
    for idx in [0, 1, 16, 17] {
        plan["cells"][idx]["moisture"] = json!(0);
    }
    assert!(watershed::crop_factor(&plan, &site["chunk"], 130) < normal);
    assert_eq!(farming::profile(&plan, &site)["suitable"], false);
}

#[test]
fn tundra_farmers_plant_tend_and_harvest_without_inventing_biomass() {
    let dir = format!("build/crops-{}", std::process::id());
    fs::create_dir_all(&dir).unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args(args)
            .current_dir(&dir)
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
        "--width=8",
        "--height=8",
        "--width-km=128",
        "--biome=tundra",
        "--landscape=living_v2",
        "--settler-parties=4",
        "--output=start.json",
    ]);
    run(&[
        "advance",
        "--input=start.json",
        "--days=150",
        "--output=planted.json",
    ]);
    run(&[
        "advance",
        "--input=planted.json",
        "--days=70",
        "--output=end.json",
    ]);
    run(&["validate", "--input=end.json"]);
    let mut end: Value =
        serde_json::from_slice(&fs::read(format!("{dir}/end.json")).unwrap()).unwrap();
    let state = &mut end["society"];
    let mut crops = 0;
    let mut owner_site = None;
    for (id, site) in state["sites"].as_object().unwrap() {
        let mut applied = 0;
        for p in array(&site["farming"]["plots"]) {
            if i(&p["harvest_count"]) > 0 {
                assert_eq!(p["crop"], "barley");
                assert_eq!(i(&p["mature_day"]) - i(&p["sown_day"]), 70);
                crops += i(&p["harvested_food"]);
                owner_site = Some(id.clone());
            }
            applied += i(&p["manure_total"]);
            assert_eq!(
                i(&p["grown_biomass"]),
                i(&p["harvested_food"])
                    + i(&p["harvested_seeds"])
                    + i(&p["spoiled_biomass"])
                    + i(&p["biomass"])
            );
        }
        assert_eq!(applied, i(&state["husbandry"]["sites"][id]["manure_used"]));
    }
    assert!(crops > 0);
    let field = &mut state["sites"][owner_site.unwrap()]["farming"]["plots"][0];
    field["fertility"] = json!(1001);
    assert!(!farming::validate(&end["society"], &end["regional_graph"]).is_empty());
}
