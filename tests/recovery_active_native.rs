//! Natural active-plan boundaries, complementing declared transaction fixtures.
use serde_json::{json, Value};
use teros_simulation::{geography, history, scheduler, native_document::NativeDocument,
    residents::recovery_intention::journal::Journal, util::{array, i, s}};

#[test]
fn a_natural_active_production_plan_survives_repeated_partial_native_reload_with_all_census_rows() {
    let options = json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,
        "biome":"forest","initialization":"settlers","settler-parties":4,"arrival-layout":"clustered",
        "food-support":"catchment","founding-households":"varied_v1","founding-spacing":"local_claims_v1",
        "founding-communities":"cofounding_v4","frontier-farming":"household_v1",
        "household-planning":"food_work_v1","recovery-planning":"recovery_planning_v1","recovery-danger-scale":64});
    let mut ordinary = geography::generate(&options).unwrap();
    scheduler::initialize(&mut ordinary).unwrap(); history::sample(&mut ordinary, 0);
    // Find an actual published active plan at a real atomic job boundary. No
    // choice, action, plan, revision, food, worker or outcome is injected.
    let mut search_jobs = 0;
    loop {
        let current = &ordinary["society"]["frontier"]["recovery_planning"]["journal"];
        if ordinary["regional_graph"].get("day_work").is_some()
            && i(&ordinary["regional_graph"]["simulation_day"]) >= 1
            && current["book"]["active"].as_object().is_some_and(|m| !m.is_empty()) { break; }
        scheduler::process_job(&mut ordinary).unwrap(); search_jobs += 1;
        assert!(i(&ordinary["regional_graph"]["simulation_day"]) < 30 && search_jobs < 20000,
            "No natural active plan found in the declared search horizon");
    }
    assert!(scheduler::validate_checkpoint(&mut ordinary).is_empty());
    let initial: Journal = serde_json::from_value(ordinary["society"]["frontier"]["recovery_planning"]["journal"].clone()).unwrap();
    let active_ids: Vec<_> = initial.book.active.values().map(|p| p.id.clone()).collect();
    let opening_census = array(&ordinary["setting_history"]["snapshots"]).len();
    assert!(opening_census >= 2);
    let goal = i(&ordinary["regional_graph"]["simulation_day"]) + 2;
    let bytes = serde_json::to_vec(&ordinary).unwrap();
    teros_simulation::util::canonicalize_in_place(&mut ordinary);
    let mut native = NativeDocument::read(bytes.as_slice()).unwrap();
    let mut jobs = 0; let mut reloads = 0;
    while i(&ordinary["regional_graph"]["simulation_day"]) < goal {
        scheduler::process_job(&mut ordinary).unwrap();
        native.with_world(scheduler::process_job).unwrap().unwrap();
        jobs += 1; assert!(jobs < 20000);
        if jobs % 3 == 0 {
            let complete = serde_json::to_vec(&native).unwrap();
            native = NativeDocument::read(complete.as_slice()).unwrap();
            // Apply the same established numeric normalization at the ordinary
            // input boundary; do not export the borrowed native execution view.
            teros_simulation::util::canonicalize_in_place(&mut ordinary);
            reloads += 1;
        }
    }
    assert!(reloads > 0);
    assert_eq!(serde_json::to_value(&native).unwrap(), ordinary);
    assert_eq!(array(&ordinary["setting_history"]["snapshots"]).len(), opening_census + 2);
    let rows = teros_simulation::chronicle::rows(&ordinary["setting_history"]).unwrap();
    let transitions: Vec<_> = rows.iter().filter(|row| {
        let envelope = &row["data"]["recovery_event"];
        active_ids.iter().any(|id| envelope["plan"]["id"] == *id)
            && envelope["transition"].is_object()
            && !s(&envelope["transition"]["actor_name"]).is_empty()
    }).map(|row| json!({"id":row["id"],"day":i(&row["at"])/teros_simulation::DAY,
        "kind":row["kind"],"actor_name":row["data"]["recovery_event"]["transition"]["actor_name"]})).collect();
    assert!(!transitions.is_empty(), "At least one actual persisted plan must have a named transition after resume");
    let journal: Journal = serde_json::from_value(ordinary["society"]["frontier"]["recovery_planning"]["journal"].clone()).unwrap();
    journal.check_against_history(&ordinary).unwrap();
    assert!(native.with_world(scheduler::validate_checkpoint).unwrap().is_empty());
    let input = serde_json::to_vec(&native).unwrap();
    let mut restored = NativeDocument::read(input.as_slice()).unwrap();
    teros_simulation::util::canonicalize_in_place(&mut ordinary);
    assert_eq!(serde_json::to_value(&restored).unwrap(), ordinary);
    restored.with_world(|world: &mut Value| {
        assert_eq!(array(&world["setting_history"]["snapshots"]).len(), 1);
        let journal: Journal = serde_json::from_value(world["society"]["frontier"]["recovery_planning"]["journal"].clone()).unwrap();
        journal.check_against_history(world).unwrap();
    }).unwrap();
    eprintln!("NATURAL_ACTIVE_NATIVE {}", json!({"opening_completed_day":goal-2,"closing_day":goal,
        "opening_census_rows":opening_census,"closing_census_rows":array(&ordinary["setting_history"]["snapshots"]).len(),
        "resumed_jobs":jobs,"reloads":reloads,"active_plans_at_save":active_ids,"actual_following_transitions":transitions}));
}
