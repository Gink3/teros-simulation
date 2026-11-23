use serde_json::json;
use teros_simulation::{residents::{self,recovery_intention::{self,Change,Error,Intention,Status}},util::s};
#[path="common/recovery_intention.rs"] mod setup;
use setup::{investment,next_choice,actual_meal};

#[test]
fn opening_requires_actual_spent_work_and_published_receipt_without_mutating() {
    let (w,a)=investment();let before=w.clone(); let p=recovery_intention::open(&w,&a,101).unwrap();
    assert_eq!(p.origin.author_id,"a"); assert_eq!(p.candidate_recovery_day,Some(102));
    assert_eq!(p.revision,0); assert_eq!(w,before);
    let restored:Intention=serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap(); restored.check().unwrap();
    assert_eq!(p,restored);
    for variant in 0..7 { let mut bad=w.clone(); match variant {
        0=>bad["regional_graph"]["committed_actions"][&a]=json!(0),
        1=>bad["society"]["labor"]["claims"]["a"]=json!("other-work"),
        2=>bad["setting_history"]["events"][0]["data"]["effects"]["labor"]=json!(0),
        3=>bad["setting_history"]["events"][0]["data"]["effects"]["outcome"]=json!("workers_unavailable"),
        4=>bad["society"]["decisions"][&a]["food_planning"]["forecast"]["recovery_day"]=json!(200),
        5=>bad["setting_history"]["world"]=json!("foreign"),
        _=>bad["society"]["people"]["a"]["decision_counter"]=json!(0),
    } assert!(recovery_intention::open(&bad,&a,101).is_err(),"accepted variant{variant}"); }
}

#[test]
fn a_later_named_actor_reviews_but_a_forecast_does_not_complete_recovery() {
    let (mut w,a)=investment();let p=recovery_intention::open(&w,&a,101).unwrap();
    let (r,d)=next_choice(&mut w,102,"forage"); let before=w.clone();
    assert_eq!(r.observation.actor_id,"c"); assert_ne!(r.observation.actor_id,p.origin.author_id);
    let (next,t)=p.reconsider(&w,&r,&d,0).unwrap(); assert_eq!(w,before);
    assert_eq!(next.status,Status::Active); assert_eq!(next.revision,1);
    assert_eq!(t.actor_id,r.observation.actor_id); assert_eq!(t.decision,d);
    assert!(next.complete(&w,&d,1).is_err(),"a quote is not a meal");
    assert_eq!(p.reconsider(&w,&r,&d,9),Err(Error::StaleRevision));
    assert_eq!(next.reconsider(&w,&r,&d,1),Err(Error::StaleRevision));
    actual_meal(&mut w,&r,&d); let before=w.clone();
    let (done,t)=next.complete(&w,&d,1).unwrap(); assert_eq!(w,before);
    assert_eq!(done.status,Status::Completed); assert_eq!(done.revision,2);
    assert_eq!(t.change,Change::Completed);assert_eq!(t.result.as_ref().unwrap().closing_food,9);
    let restored:Intention=serde_json::from_str(&serde_json::to_string(&done).unwrap()).unwrap();restored.check().unwrap();
    assert_eq!(restored.complete(&w,&d,2),Err(Error::Inactive));
    let mut corrupt=restored;corrupt.latest_transition.as_mut().unwrap().result.as_mut().unwrap().closing_food+=1;
    assert_eq!(corrupt.check(),Err(Error::InvalidPlan));
}

#[test]
fn rechecking_never_reopens_public_choice_and_changed_live_facts_refuse() {
    let (mut w,a)=investment(); let p=recovery_intention::open(&w,&a,101).unwrap(); let (r,d)=next_choice(&mut w,102,"forage");
    assert_eq!(residents::recovery_context::observe(&w["society"],&w["regional_plan"],&w["regional_graph"],
        "h",&r.observation.actor_id,102,&json!({"forage":100,"rest":0})),Err(residents::recovery_context::Error::AlreadyDecided));
    for variant in 0..5 {let mut bad=w.clone();match variant {
        0=>bad["society"]["frontier"]["patches"]["0,0"]["food"]=json!(39),
        1=>bad["society"]["frontier"]["parties"]["h"]["food"]=json!(1),
        2=>bad["society"]["people"]["c"]["alive"]=json!(false),
        3=>bad["society"]["labor"]=json!({"day":102,"claims":{"b":"other"},"actions":{}}),
        _=>bad["regional_graph"]["committed_actions"][s(&d["id"])]=json!(0),
    } assert!(p.reconsider(&bad,&r,&d,0).is_err(),"accepted changed facts{variant}");}
}

#[test]
fn actual_named_exit_abandons_and_a_missed_window_is_revised_not_auto_completed() {
    let (mut w,a)=investment();let p=recovery_intention::open(&w,&a,101).unwrap();
    let (r,d)=next_choice(&mut w,102,"cofounding_withdraw");
    let (abandoned,t)=p.reconsider(&w,&r,&d,0).unwrap();assert_eq!(t.change,Change::Abandoned);
    assert_eq!(abandoned.status,Status::Abandoned); assert_eq!(abandoned.complete(&w,&d,1),Err(Error::Inactive));
    let (mut w,a)=investment();let p=recovery_intention::open(&w,&a,101).unwrap();
    let (r,d)=next_choice(&mut w,103,"forage");let (revised,t)=p.reconsider(&w,&r,&d,0).unwrap();
    assert_eq!(t.change,Change::Revised);assert!(t.reasons.contains(&"conditional_window_missed".to_owned()));
    assert_eq!(revised.candidate_recovery_day,None);assert_eq!(revised.status,Status::Active);
}

#[test]
fn completion_rejects_wrong_work_receipts_and_unallocated_or_invented_food() {
    let (mut w,a)=investment();let p=recovery_intention::open(&w,&a,101).unwrap();let (r,d)=next_choice(&mut w,102,"forage");
    let (next,_)=p.reconsider(&w,&r,&d,0).unwrap();actual_meal(&mut w,&r,&d);
    next.complete(&w,&d,1).unwrap();
    for variant in 0..6 {let mut bad=w.clone();match variant {
        0=>bad["society"]["people"]["c"]["reproductive"]["food"]["received"]=json!(0.5),
        1=>bad["society"]["people"]["b"]["reproductive"]["food"]["cause"]=json!("promised_food"),
        2=>bad["society"]["frontier"]["parties"]["h"]["food"]=json!(999),
        3=>bad["society"]["labor"]["claims"]["a"]=json!("other-work"),
        4=>bad["regional_graph"]["committed_actions"][s(&d["id"])]=json!(0),
        _=>bad["society"]["frontier"]["parties"]["h"]["hunger"]=json!(2),
    } assert!(next.complete(&bad,&d,1).is_err(),"accepted unproven meal{variant}");}
}

#[test]
fn current_book_keeps_one_plan_per_household_and_refuses_reopening_retired_work() {
    let (mut w,a)=investment(); let p=recovery_intention::open(&w,&a,101).unwrap();
    let mut book=recovery_intention::Book::new("w/seed/42"); book.insert(p.clone()).unwrap();
    let before=book.clone(); assert_eq!(book.insert(p.clone()),Err(Error::AlreadyActive)); assert_eq!(book,before);
    let (r,d)=next_choice(&mut w,102,"forage"); let (next,t)=p.reconsider(&w,&r,&d,0).unwrap();
    book.apply(&next,&t).unwrap(); assert_eq!(book.active.len(),1);
    actual_meal(&mut w,&r,&d);let (done,t)=next.complete(&w,&d,1).unwrap();
    book.apply(&done,&t).unwrap(); assert!(book.active.is_empty()); book.check().unwrap();
    assert_eq!(book.insert(p),Err(Error::StaleRevision));
    let restored:recovery_intention::Book=serde_json::from_str(&serde_json::to_string(&book).unwrap()).unwrap();
    assert_eq!(book,restored); assert_eq!(restored.last_opened.len(),1);
}

#[test]
fn retained_links_reject_skipped_revisions_changed_origin_and_missing_completion_allocations() {
    let (mut w,a)=investment();let p=recovery_intention::open(&w,&a,101).unwrap();
    let (r,d)=next_choice(&mut w,102,"forage");let (next,t)=p.reconsider(&w,&r,&d,0).unwrap();p.check_next(&next,&t).unwrap();
    let mut bad=next.clone();bad.revision+=1;assert!(p.check_next(&bad,&t).is_err());
    let mut bad=next.clone();bad.origin.author_name="Substitute".into();assert!(p.check_next(&bad,&t).is_err());
    let mut bad=next.clone();bad.status=Status::Completed;assert!(bad.check().is_err());
    actual_meal(&mut w,&r,&d);let (done,t)=next.complete(&w,&d,1).unwrap();next.check_next(&done,&t).unwrap();
    let mut bad=done.clone();bad.latest_transition.as_mut().unwrap().result.as_mut().unwrap().allocations.remove("b");
    assert!(bad.check().is_err());
    let mut shape=serde_json::to_value(&done).unwrap();shape["unexpected_food"]=json!(9999);
    assert!(serde_json::from_value::<Intention>(shape).is_err());
}
