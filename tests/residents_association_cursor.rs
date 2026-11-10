use flate2::read::GzDecoder;
use serde_json::Value;
use std::io::Read;

fn fixture() -> Value {
    let mut bytes = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/residents-association-stall.json.gz").as_slice())
        .read_to_end(&mut bytes)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
fn imported_association_candidate_refusal_advances_its_cursor() {
    let mut world = fixture();
    let before = world["regional_graph"]["day_work"]["association_work"].clone();
    assert_eq!(before["phase"], 4);
    assert_eq!(before["scope"]["step"], 1);
    assert_eq!(before["scope"]["person"], 2);
    assert_eq!(before["scope"]["candidate"], 1);

    teros_simulation::residents::process_job(&mut world, "associations", 271).unwrap();

    let after = &world["regional_graph"]["day_work"]["association_work"];
    let advanced = after.is_null()
        || after["phase"] != before["phase"]
        || after["index"] != before["index"]
        || after["scope"]["person"].as_i64().unwrap_or(0)
            > before["scope"]["person"].as_i64().unwrap_or(0)
        || after["scope"]["candidate"].as_i64().unwrap_or(0)
            > before["scope"]["candidate"].as_i64().unwrap_or(0)
        || after["scope"]["step"] != before["scope"]["step"];
    assert!(advanced, "association review repeated the same candidate");
}
