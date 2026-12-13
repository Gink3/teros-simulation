use serde_json::json;
use teros_simulation::geography::{living, regional_world};
#[test]
fn rules_are_bound_to_the_atlas_identity() {
    let mut config =
        json!({"version":1,"landscape":"living_v1","scope":"planet","chunk_grid":[16,8]});
    let mut plan = regional_world::build(42, &config, "planet");
    assert!(living(&plan));
    assert!(regional_world::validate(&plan).is_empty());
    config["landscape"] = json!("living_v2");
    let farms = regional_world::build(42, &config, "planet");
    assert!(living(&farms));
    assert!(teros_simulation::geography::agrarian(&farms));
    assert!(regional_world::validate(&farms).is_empty());
    assert_ne!(farms["profile_id"], plan["profile_id"]);
    assert_eq!(farms["cells"], plan["cells"]);
    config["landscape"] = json!("watershed_v1");
    let old = regional_world::build(42, &config, "planet");
    assert!(!living(&old));
    assert_ne!(old["profile_id"], plan["profile_id"]);
    plan["climate"]["landscape"] = json!("watershed_v1");
    assert!(!regional_world::validate(&plan).is_empty());
}

#[test]
fn only_planetary_roads_cross_the_longitude_seam() {
    use teros_simulation::geography::regional_graph::route;
    for width in [8, 128] {
        let mut plan = json!({"climate":{"landscape":"living_v1","scope":"planet"},
            "chunks":vec![json!({"dry_cells":4}); width*64]});
        assert_eq!(
            route((0, 0), (width - 1, 0), &plan, width, 64),
            [(0, 0), (width - 1, 0)]
        );
        plan["climate"]["scope"] = json!("region");
        assert_eq!(route((0, 0), (width - 1, 0), &plan, width, 64).len(), width);
    }
}
