use flate2::read::GzDecoder;
use serde_json::Value;
use std::io::Read;

#[test]
fn resolved_godot_clash_export_passes_the_import_gate() {
    let mut bytes = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/conflict-clash-resolved.json.gz").as_slice())
        .read_to_end(&mut bytes)
        .unwrap();
    let world: Value = serde_json::from_slice(&bytes).unwrap();
    let errors = teros_simulation::conflict::clashes::validate(&world);
    assert!(
        errors.is_empty(),
        "source clash export rejected: {errors:?}"
    );
}

#[test]
fn late_camp_return_matches_godot_home_unavailable_fallback() {
    let mut bytes = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/conflict-camp-late-return.json.gz").as_slice())
        .read_to_end(&mut bytes)
        .unwrap();
    let fixture: Value = serde_json::from_slice(&bytes).unwrap();
    let mut world = fixture["before"].clone();
    let scout_id = world["regional_graph"]["groups"][1]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let day = world["society"]["groups"][&scout_id]["scouting"]["camp_return_day"]
        .as_i64()
        .unwrap();
    teros_simulation::conflict::bandit_scouting::complete_returns(&mut world, day).unwrap();
    for field in ["groups", "sites"] {
        assert_eq!(
            world["regional_graph"][field], fixture["after"]["regional_graph"][field],
            "late-return source parity differs in regional_graph.{field}"
        );
    }
    assert_eq!(
        world["society"]["groups"][&scout_id]["scouting"],
        fixture["after"]["society"]["groups"][&scout_id]["scouting"]
    );
}
