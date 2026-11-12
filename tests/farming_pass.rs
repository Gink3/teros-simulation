mod common;
use flate2::read::GzDecoder;
use serde_json::Value;
use std::io::Read;
use teros_simulation::{economy::farming, households, profiling, scheduler, util};
#[test]
fn a_saved_household_job_before_farming_rebuilds_candidates_and_matches_public_jobs() {
    let mut raw = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/world-forest-16-30.json.gz").as_slice())
        .read_to_end(&mut raw)
        .unwrap();
    let fixture: Value = serde_json::from_slice(&raw).unwrap();
    let mut world = fixture["before"].clone();
    scheduler::initialize(&mut world).unwrap();
    let mut checked = -1;
    let mut snapshot = None;
    for _ in 0..20_000 {
        let day = util::i(&world["regional_graph"]["simulation_day"]) + 1;
        if world["regional_graph"]["day_work"]["stage"] == 4 && checked != day {
            checked = day;
            let mut probe = world.clone();
            households::run_stage(&mut probe, "crop_work", day).unwrap();
            let offers = util::keys(&probe["society"]["people"]).iter().any(|id| {
                farming::propose(
                    &probe["society"],
                    &probe["regional_graph"],
                    &probe["regional_plan"],
                    id,
                    day,
                )
                .get("kind")
                .is_some()
            });
            if offers {
                let session = profiling::Session::start().unwrap();
                assert!(scheduler::process_job(&mut world).unwrap().is_none());
                let report = session.finish();
                assert_eq!(world["regional_graph"]["day_work"]["stage"], 4);
                assert!(
                    world["regional_graph"]["day_work"]
                        .get("admission_work")
                        .is_some()
                        || world["regional_graph"]["day_work"]
                            .get("tool_work")
                            .is_some()
                );
                assert!(report["components"]
                    .get("farming.index_resident_addresses")
                    .is_none());
                assert!(scheduler::validate_checkpoint(&mut world).is_empty());
                snapshot = Some(world);
                break;
            }
        }
        scheduler::process_job(&mut world).unwrap();
    }
    let snapshot =
        snapshot.expect("real source forest reaches farming after household preparation");
    let mut fast: Value = serde_json::from_slice(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
    util::canonicalize_in_place(&mut fast);
    let mut ordinary = fast.clone();
    let session = profiling::Session::start().unwrap();
    let actual = scheduler::process_day(&mut fast).unwrap();
    let report = session.finish();
    assert_eq!(
        report["components"]["farming.index_resident_addresses"]["calls"],
        1
    );
    assert!(
        report["components"]["farming.indexed_physical_members"]["calls"]
            .as_u64()
            .unwrap()
            > 0
    );
    let expected = loop {
        if let Some(sample) = scheduler::process_job(&mut ordinary).unwrap() {
            break sample;
        }
    };
    assert!(util::same(&actual, &expected));
    assert!(util::same(&fast, &ordinary));
    assert!(scheduler::validate(&fast).is_empty());
    assert!(scheduler::validate(&ordinary).is_empty());
    assert!(util::same(
        &common::semantic_blocks(&fast),
        &common::semantic_blocks(&ordinary)
    ));
    // A later day must construct its own candidates, never reuse a saved index.
    let next_fast = scheduler::process_day(&mut fast).unwrap();
    let next_slow = loop {
        if let Some(sample) = scheduler::process_job(&mut ordinary).unwrap() {
            break sample;
        }
    };
    assert!(util::same(&next_fast, &next_slow));
    assert!(util::same(&fast, &ordinary));
}
