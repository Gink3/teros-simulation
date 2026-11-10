use serde_json::{json, Value};
use teros_simulation::conflict;

fn fixture() -> Value {
    let mut world = json!({
        "regional_graph": {
            "simulation_day": 0,
            "day_work": {"version": 17, "day": 1, "stage": 2}
        },
        "society": {
            "world": "fixture/world",
            "people": {},
            "groups": {},
            "institutions": {"autonomous": true},
            "contested_authority": {
                "version": 1, "started_day": 0, "last_day": 0,
                "sequence": 0, "cases": {}, "origin": "fixture"
            },
            "militia": {
                "version": 1, "started_day": 0, "last_day": 0,
                "sequence": 0, "calls": {}, "records": {},
                "assignments": {}, "ledger": {}, "opening_axes": -1,
                "equipment_day": -1,
                "origin": "fixture"
            }
        }
    });
    conflict::initialize(&mut world, 0).unwrap();
    world
}

fn drain_with_json_checkpoints(mut world: Value, stage: &str, registry: &str, work_key: &str) {
    let mut jobs = 0;
    loop {
        let done = conflict::process_job(&mut world, stage, 1).unwrap();
        jobs += 1;
        assert!(jobs < 64, "{stage} did not finish its empty roster");
        world = serde_json::from_str(&serde_json::to_string(&world).unwrap()).unwrap();
        assert!(
            conflict::validate(&world).is_empty(),
            "{stage} checkpoint rejected: {:?}; campaigns={}; militia={}; clashes={}; work={}",
            conflict::validate(&world),
            world["society"]["campaigns"],
            world["society"]["militia"],
            world["society"]["clashes"],
            world["regional_graph"]["day_work"]
        );
        if done {
            break;
        }
        assert!(world["regional_graph"]["day_work"][work_key].is_object());
    }
    assert!(world["regional_graph"]["day_work"][work_key].is_null());
    assert_eq!(world["society"][registry]["last_day"], 1);
}

#[test]
fn campaign_work_resumes_after_each_serialization_boundary() {
    drain_with_json_checkpoints(fixture(), "reform_campaigns", "campaigns", "campaign_work");
}

#[test]
fn clash_work_resumes_after_each_serialization_boundary() {
    drain_with_json_checkpoints(fixture(), "reform_clashes", "clashes", "clash_work");
}

#[test]
fn militia_work_resumes_after_each_serialization_boundary() {
    drain_with_json_checkpoints(fixture(), "reform_militia", "militia", "militia_work");
}
