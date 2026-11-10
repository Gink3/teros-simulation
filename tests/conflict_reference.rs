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
