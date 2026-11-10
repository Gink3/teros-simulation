use serde_json::json;
use teros_simulation::residents::contested;

#[test]
fn contest_cursor_resumes_and_finishes_an_empty_review() {
    let mut world = json!({
        "society": {
            "contested_authority": {"version":1,"started_day":0,"last_day":0,"sequence":0,"cases":{},"origin":"fixture"},
            "institutions": {"autonomous":true,"proposals":{}},
            "people": {}, "organizations": {"movements":{}}, "politics": {"profiles":{}},
            "seed": 1
        },
        "regional_graph": {"simulation_day":0,"world":"fixture","day_work":{"version":17,"day":1,"stage":2}}
    });
    let mut jobs = 0;
    loop {
        let done = contested::process_job(&mut world, "reform_contestation", 1).unwrap();
        jobs += 1;
        world = serde_json::from_str(&world.to_string()).unwrap();
        assert!(jobs < 8);
        if done {
            break;
        }
        assert!(world["regional_graph"]["day_work"]["contest_work"].is_object());
    }
    assert_eq!(world["society"]["contested_authority"]["last_day"], 1);
    assert!(world["regional_graph"]["day_work"]["contest_work"].is_null());
}
