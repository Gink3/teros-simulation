//! Actual combined policy execution; no forced actor weights or decisions.
use serde_json::{json,Value};
use teros_simulation::{geography,history,scheduler,native_document::NativeDocument,
    residents::{food_aid::{policy,choices::Rules},recovery_review::Review},util::{i,array}};
fn rules()->Rules{Rules{offered_meals:1,retained_meals:2,offer_days:1}}
fn world(aid:bool)->Value{
    let mut o=json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,"biome":"forest","initialization":"settlers","settler-parties":16,
        "arrival-layout":"clustered","food-support":"catchment","founding-households":"varied_v1","founding-spacing":"local_claims_v1",
        "founding-communities":"cofounding_v4","frontier-farming":"household_v1","household-planning":"food_work_v1",
        "recovery-planning":"recovery_planning_v1","recovery-danger-scale":64});
    if aid{o["food-aid"]=json!("household_food_aid_v1");o["food-aid-offered-meals"]=json!(1);o["food-aid-retained-meals"]=json!(2);o["food-aid-offer-days"]=json!(1);}
    let mut w=geography::generate(&o).unwrap();scheduler::initialize(&mut w).unwrap();history::sample(&mut w,0);w
}
fn reviews(v:&Value,out:&mut Vec<Review>){match v{
    Value::Object(m)=>{if let Some(raw)=m.get("recovery_review"){out.push(serde_json::from_value(raw.clone()).unwrap());}for child in m.values(){reviews(child,out);}}
    Value::Array(a)=>for child in a{reviews(child,out)},_=>{}
}}
#[test]fn combined_natural_policies_keep_named_aid_timing_and_exact_native_partial_resume(){
    let mut ordinary=world(true);let mut native=NativeDocument::read(serde_json::to_vec(&ordinary).unwrap().as_slice()).unwrap();teros_simulation::util::canonicalize_in_place(&mut ordinary);
    let mut jobs=0;let mut reloads=0;
    while i(&ordinary["regional_graph"]["simulation_day"])<10{
        scheduler::process_job(&mut ordinary).unwrap();native.with_world(scheduler::process_job).unwrap().unwrap();jobs+=1;assert!(jobs<20000);
        if jobs%11==0{
            assert!(scheduler::validate_checkpoint(&mut ordinary).is_empty(),"{:?}",scheduler::validate_checkpoint(&mut ordinary));
            assert!(native.with_world(scheduler::validate_checkpoint).unwrap().is_empty());
            native=NativeDocument::read(serde_json::to_vec(&native).unwrap().as_slice()).unwrap();teros_simulation::util::canonicalize_in_place(&mut ordinary);reloads+=1;
        }
    }
    assert!(reloads>0);assert_eq!(serde_json::to_value(&native).unwrap(),ordinary);assert_eq!(array(&ordinary["setting_history"]["snapshots"]).len(),11);
    let mut retained=Vec::new();reviews(&ordinary["society"]["decisions"],&mut retained);
    assert!(!retained.is_empty());let mut actions=0;
    for r in &retained{r.check().unwrap();let timing=r.observation.food_aid_timing.as_ref().unwrap();assert_eq!(timing.enabled_day,0);
        for a in &r.observation.actions{if a.action.starts_with("food_aid_"){actions+=1;let p=r.appraisal.actions[&a.action].projection.as_ref().unwrap();assert_eq!(p.acquired_food,0);assert_eq!(p.food_before_meal,r.observation.meal.carried_food);}}
    }
    assert!(actions>0,"Actual generated opportunities must occur");
    assert!(native.with_world(scheduler::validate_checkpoint).unwrap().is_empty());
    eprintln!("FOOD_AID_RECOVERY_NATIVE jobs={jobs} reloads={reloads} reviews={} offered_aid_entries={actions}",retained.len());
}
#[test]fn activation_preserves_older_untimed_reviews_and_binds_new_world_declarations(){
    let mut w=world(false);while i(&w["regional_graph"]["simulation_day"])<2{scheduler::process_job(&mut w).unwrap();}
    let mut old=Vec::new();reviews(&w["society"]["decisions"],&mut old);assert!(!old.is_empty());assert!(old.iter().all(|r|r.observation.food_aid_timing.is_none()));
    policy::enable(&mut w,&rules()).unwrap();let mut native=NativeDocument::read(serde_json::to_vec(&w).unwrap().as_slice()).unwrap();teros_simulation::util::canonicalize_in_place(&mut w);
    for _ in 0..2{scheduler::process_day(&mut w).unwrap();native.with_world(scheduler::process_day).unwrap().unwrap();}
    assert_eq!(serde_json::to_value(&native).unwrap(),w);assert!(native.with_world(scheduler::validate_checkpoint).unwrap().is_empty());
    let rows=teros_simulation::chronicle::rows(&w["setting_history"]).unwrap();let mut all=Vec::new();for row in &rows{reviews(&row["data"],&mut all);}
    assert!(all.iter().any(|r|r.observation.food_aid_timing.is_none()));assert!(all.iter().any(|r|r.observation.food_aid_timing.as_ref().is_some_and(|t|t.enabled_day==2)));
    let mut broken=w.clone();broken["society"].as_object_mut().unwrap().remove("food_aid");broken["generation_settings"].as_object_mut().unwrap().remove("food_aid");broken["setting_history"].as_object_mut().unwrap().remove("food_aid_model");
    assert!(!scheduler::validate_checkpoint(&mut broken).is_empty());
}
