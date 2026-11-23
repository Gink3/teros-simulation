use serde_json::{json,Value};
use teros_simulation::{geography,scheduler,residents::{self,cofounding::{policy,registry}},native_document::NativeDocument,util::{i,array}};
fn world(families:i64)->Value {
    let mut w=geography::generate(&json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,"biome":"forest",
        "initialization":"settlers","settler-parties":families,"arrival-layout":"clustered","food-support":"catchment",
        "founding-households":"varied_v1","founding-spacing":"local_claims_v1","founding-communities":"cofounding_v4"})).unwrap();
    scheduler::initialize(&mut w).unwrap();w
}
#[test]
fn opt_in_installs_an_empty_book_and_preserves_seeded_people_and_capital() {
    let w=world(16);assert!(policy::enabled(&w["society"]));assert!(registry::load(&w["society"],&w["regional_graph"],0).unwrap().records.is_empty());
    let mut expected=0;
    for n in 0..16 {
        let h=format!("founders/{n}");let count=residents::frontier::opening_household_size(42,&h,true);
        expected+=count;let p=&w["society"]["frontier"]["parties"][&h];
        assert_eq!(array(&p["household_members"]).len(),count);assert_eq!(p["status"],"searching");assert!(p.get("cofounding_camp").is_none());
    }
    assert_eq!(w["society"]["people"].as_object().unwrap().len(),expected);
    assert!(scheduler::validate(&w).is_empty(),"{:?}",scheduler::validate(&w));
}
#[test]
fn missing_or_unknown_policy_and_capabilities_fail_before_job_mutation() {
    for variant in 0..4 {
        let mut w=world(4);
        match variant {
            0=>{w["society"]["frontier"].as_object_mut().unwrap().remove("cofounding_policy");},
            1=>w["society"]["frontier"]["cofounding_policy"]["version"]=json!(999),
            2=>{w["society"].as_object_mut().unwrap().remove("food_support");},
            _=>{w["regional_graph"].as_object_mut().unwrap().remove("action_budget");},
        }
        let before=w.clone();assert!(scheduler::process_job(&mut w).is_err());assert_eq!(w,before);
    }
}
#[test]
fn natural_varied_coarrivals_make_named_proposals_ballots_and_finite_camps() {
    let mut w=world(16);
    for day in 1..=120 {
        scheduler::process_day(&mut w).unwrap_or_else(|e|panic!("day {day}: {e}"));
    }
    let book=registry::load(&w["society"],&w["regional_graph"],120).unwrap();
    let responses:usize=book.records.values().map(|e|e.agreement.responses.len()).sum();
    let camps=book.records.values().filter(|e|e.camp.is_some()).count();
    let foundations=book.records.values().filter(|e|e.foundation.is_some()).count();
    let living=w["society"]["people"].as_object().unwrap().values().filter(|p|p["alive"]==true).count();
    eprintln!("NATURAL120 proposals={} responses={responses} camps={camps} foundations={foundations} living={living}",book.records.len());
    let dir=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("build/policy-checks");std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("natural120.json"),serde_json::to_vec(&w).unwrap()).unwrap();
    assert!(!book.records.is_empty());assert!(responses>0);assert!(camps>0);
    assert!(scheduler::validate(&w).is_empty(),"{:?}",scheduler::validate(&w));
    let private:Vec<_>=array(&w["regional_graph"]["sites"]).iter()
        .filter(|site|w["society"]["sites"][site["id"].as_str().unwrap()].get("cofounding_charter").is_none())
        .collect();
    assert!(!private.is_empty(),"natural run must exercise individual founding");
    for site in private {
        let founder=site["founder_ids"][0].as_str().unwrap();
        let owner=&w["society"]["people"][founder]["household_id"];
        assert_eq!(&site["owner_household"],owner,"private founding must retain its actual household");
        assert!(array(&site["founder_ids"]).iter().all(|id|
            w["society"]["people"][id.as_str().unwrap()]["household_id"]==*owner));
        assert!(w["society"]["frontier"].get("cooperation").is_none());
    }
    for entry in book.records.values() {
        assert!(!entry.opening.decision["actor_name"].as_str().unwrap().is_empty());
        if let Some(c)=&entry.camp {assert!(c.valid(entry,120));}
    }
}
#[test]
fn actual_partial_job_native_owner_reload_continues_identically_with_new_census_data() {
    let mut w=world(4);
    for _ in 0..1000 {
        scheduler::process_job(&mut w).unwrap();
        if w["regional_graph"]["day_work"].is_object()
            && !w["society"]["frontier"]["cofounding_drafts"]["records"].as_object().unwrap().is_empty() {break;}
    }
    assert!(w["regional_graph"]["day_work"].is_object());
    assert!(!w["society"]["frontier"]["cofounding_drafts"]["records"].as_object().unwrap().is_empty());
    assert!(scheduler::validate_checkpoint(&mut w).is_empty(),"{:?}",scheduler::validate_checkpoint(&mut w));
    teros_simulation::util::canonicalize_in_place(&mut w);
    let owner=NativeDocument::from_value(w.clone());let mut owner=NativeDocument::read(serde_json::to_vec(&owner).unwrap().as_slice()).unwrap();
    let goal=i(&w["regional_graph"]["simulation_day"])+15;
    while i(&w["regional_graph"]["simulation_day"])<goal {scheduler::process_job(&mut w).unwrap();}
    owner.with_world(|w|while i(&w["regional_graph"]["simulation_day"])<goal {scheduler::process_job(w).unwrap();}).unwrap();
    assert!(serde_json::to_value(owner).unwrap()==w,"full native owner must match independent ordinary partial-job continuation");
    assert!(scheduler::validate(&w).is_empty(),"{:?}",scheduler::validate(&w));
}
#[test]
fn named_ballots_use_post_daily_choice_counters_and_never_auto_enroll_invitees() {
    let mut w=world(4);
    for _ in 0..10 {scheduler::process_day(&mut w).unwrap();}
    let book=registry::load(&w["society"],&w["regional_graph"],10).unwrap();
    assert!(!book.records.is_empty());let mut ballots=0;
    for e in book.records.values(){for r in e.agreement.responses.values(){for v in &r.votes{
        ballots+=1;assert_eq!(r.decision["cofounding_context"]["counters"][&v.person_id],v.counter);
        assert!(i(&w["society"]["people"][&v.person_id]["decision_counter"])>v.counter);
    }}}
    assert!(ballots>0);
}

#[test]
fn invitation_trace_tampering_or_deletion_cannot_fall_back_to_legacy_execution() {
    let mut w=world(4);for _ in 0..5 {scheduler::process_day(&mut w).unwrap();}
    let id=w["society"]["frontier"]["cofounding_drafts"]["records"].as_object().unwrap().keys().next().unwrap().clone();
    for variant in 0..4 {
        let mut bad=w.clone();let entry=&mut bad["society"]["frontier"]["cofounding_drafts"]["records"][&id];
        let context=&mut entry["opening"]["decision"]["cofounding_context"];
        match variant {
            0=>{context.as_object_mut().unwrap().remove("invitation_choice");},
            1=>context["invitation_choice"]["rule"]=json!("unknown"),
            2=>context["invitation_choice"]["counter"]=json!(i64::MAX),
            _=>context["invitation_choice"]["members"]=json!(["foreign_family"]),
        }
        let before=bad.clone();assert!(scheduler::process_job(&mut bad).is_err());assert_eq!(bad,before);
    }
}
#[test]
fn policy_activation_is_idempotent_and_partial_days_cannot_be_converted() {
    let mut w=world(4);let before=w.clone();policy::enable(&mut w).unwrap();assert_eq!(w,before);
    scheduler::process_job(&mut w).unwrap();let before=w.clone();assert!(policy::enable(&mut w).is_err());assert_eq!(w,before);
    assert!(geography::generate(&json!({"founding-communities":"cofounding_v4","food-support":"legacy"})).is_err());
}

#[test]
fn existing_client_cooperation_request_keeps_the_actual_active_v4_policy() {
    let mut w=world(4);let before=w.clone();
    residents::communities::enable(&mut w).unwrap();assert_eq!(w,before);
    scheduler::process_job(&mut w).unwrap();let before=w.clone();
    residents::communities::enable(&mut w).unwrap();assert_eq!(w,before,"already-active policy is not a partial-day upgrade");
    for variant in 0..3 {
        let mut bad=w.clone();
        match variant {
            0=>{bad["society"]["frontier"].as_object_mut().unwrap().remove("cofounding_policy");},
            1=>bad["society"]["frontier"]["cofounding_policy"]["version"]=json!(999),
            _=>{bad["society"]["frontier"].as_object_mut().unwrap().remove("cofounding_drafts");},
        }
        let before=bad.clone();assert!(residents::communities::enable(&mut bad).is_err());assert_eq!(bad,before);
    }
}
