use serde_json::json;
use teros_simulation::geography::{regional_graph, regional_world, watershed, wildlife};

#[test]
fn landscape_and_cohorts_survive_restart_and_reject_tampering() {
    let config =
        json!({"version":1,"landscape":"watershed_v1","scope":"planet","chunk_grid":[32,16]});
    let mut plan = regional_world::build(42, &config, "physical");
    assert_eq!(plan["generator_version"], 3);
    assert!(regional_world::validate(&plan).is_empty());
    let mut stock = wildlife::initialize(&plan, 0);
    let mut direct = stock.clone();
    wildlife::advance(&mut direct, &plan, 90);
    wildlife::advance(&mut stock, &plan, 29);
    stock = serde_json::from_slice(&serde_json::to_vec(&stock).unwrap()).unwrap();
    wildlife::advance(&mut stock, &plan, 90);
    assert_eq!(stock, direct);
    assert!(wildlife::errors(&stock, &plan, 90).is_empty());
    stock["cohorts"][0]["births"] = json!(4);
    assert!(!wildlife::errors(&stock, &plan, 90).is_empty());
    plan["chunks"][0]["dry_cells"] = json!(5);
    assert!(!regional_world::validate(&plan).is_empty());
}

#[test]
fn settlements_and_their_resources_have_dry_access() {
    let config = json!({"version":1,"landscape":"watershed_v1","scope":"region","chunk_grid":[32,32],"width_km":256,"region_biome":"mixed"});
    let plan = regional_world::build(42, &config, "physical");
    let graph = regional_graph::build(&plan);
    let sites = graph["sites"].as_array().unwrap();
    assert!(sites.iter().any(|r| r["kind"] == "resource"));
    let mut start = None;
    for site in sites.iter().filter(|r| r["kind"] == "settlement") {
        let x = site["chunk"][0].as_u64().unwrap() as usize;
        let y = site["chunk"][1].as_u64().unwrap() as usize;
        assert_eq!(watershed::habitat(&plan, x, y)["viable"], true);
        for resource in site["resource_sites"].as_array().unwrap() {
            assert!(graph["roads"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["from"] == site["id"] && &r["to"] == resource));
        }
        start = site["id"].as_str();
    }
    let world =
        json!({"regional_plan":plan,"regional_graph":graph,"setting_history":{"sequence":0}});
    let region = teros_simulation::projection::export(&world, start.unwrap(), true).unwrap();
    assert!(!region["roads"].as_array().unwrap().is_empty());
    let physical = teros_simulation::projection::export_layout(&world, start.unwrap(), true, true).unwrap();
    assert_eq!(physical["roads"], region["roads"]);
    assert_eq!(physical["start"], region["start"]);
    for (key, package) in region["settlements"].as_object().unwrap() {
        assert!(package.get("physical").is_none());
        let local = &physical["settlements"][key];
        assert_eq!(local["census"], package["census"]);
        let rows = local["physical"]["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 128);
        assert!(rows.iter().all(|row| {
            let line = row.as_str().unwrap();
            line.len() == 128 && line.bytes().all(|tile| (b'0'..=b'7').contains(&tile))
        }));
        for gate in local["gateways"].as_array().unwrap() {
            let x = gate["point"][0].as_u64().unwrap() as usize;
            let y = gate["point"][1].as_u64().unwrap() as usize;
            assert!(matches!(rows[y].as_str().unwrap().as_bytes()[x], b'6' | b'7'));
        }
        assert!(package["window"]["ground"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row.as_array().unwrap().iter().any(|v| v != "water")));
    }
}
