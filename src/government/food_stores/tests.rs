use super::*;
fn municipal()->(Value,String){
    let(mut w,proposal)=crate::government::food_authority::tests::before("charter");let place=s(&proposal["place"]).to_owned();let expected=proposal["day"].as_i64().unwrap();
    // Enact at the real day-open boundary before unrelated jobs spend the
    // candidate's labor. Contributions still wait for the actual daily meal.
    crate::scheduler::process_job(&mut w).unwrap();
    assert_eq!(w["regional_graph"]["day_work"]["day"],expected);
    assert_eq!(w["regional_graph"]["day_work"]["stage"],1);
    let fresh=crate::government::propose(&w["society"],&w["regional_graph"],s(&proposal["kind"]),s(&proposal["person_id"]),s(&proposal["target"]),expected);
    assert!(!fresh.as_object().unwrap().is_empty(),"candidate unavailable after day open");
    let result=crate::government::commit(&mut w,&fresh).unwrap();assert_eq!(result["committed"],true,"{result}");
    (w,place)
}
fn after_meal(mut w:Value,place:String)->(Value,String,String){
    let mut selected=None;
    for _ in 0..300 {
        if w["regional_graph"]["day_work"]["stage"]==8 {
            let d=day(&w).unwrap();
            if let Some(actor)=crate::residents::available_workers_in_state(&w["society"],&place,d,"public_food_contribution").into_iter().next(){selected=Some(actor);break;}
        }
        crate::scheduler::process_job(&mut w).unwrap();
    }
    let actor=selected.expect("real civic fixture must retain an unspent owner after a meal");
    w["society"]["people"][&actor]["weights"]["public_food_give"]=json!(1);w["society"]["people"][&actor]["weights"]["public_food_keep"]=json!(0);(w,place,actor)
}
fn ready()->(Value,String,String){let(w,p)=municipal();after_meal(w,p)}
pub(super) fn funded()->(Value,String,String){let(mut w,town,actor)=ready();let p=prepare(&w,&town,&actor,3,2).unwrap();contribute(&mut w,&p).unwrap();(w,town,actor)}
#[test]fn actual_private_owner_can_fund_a_public_account_without_appropriation_or_meal_credit(){
    let(mut w,site,actor)=ready();let before=w.clone();let p=prepare(&w,&site,&actor,3,2).unwrap();assert_eq!(w,before);let public=p.authority.polity.clone();let receipt=contribute(&mut w,&p).unwrap();assert!(receipt>0);
    assert_eq!(town(&w,&site).unwrap()["food_reserve"],number(&town(&before,&site).unwrap()["food_reserve"]).unwrap()-3);let b=load(&w).unwrap();assert_eq!(b.pools[&public].food,3);assert_eq!(b.pools[&public].donated,3);assert_eq!(town(&w,&site).unwrap()["public_food_given"],3);
    assert_eq!(w["society"]["institutions"]["treasuries"],before["society"]["institutions"]["treasuries"]);for(id,p)in before["society"]["people"].as_object().unwrap(){assert_eq!(w["society"]["people"][id]["reproductive"],p["reproductive"]);}
    assert!(food_grants::Book::allowances(&w).unwrap().is_empty());assert!(crate::history::validate(&w["setting_history"],day(&w).unwrap()*crate::DAY).is_empty());
}
#[test]fn keeping_food_is_a_paid_named_choice_but_does_not_fund_a_granary(){
    let(mut w,site,actor)=ready();w["society"]["people"][&actor]["weights"]["public_food_give"]=json!(0);w["society"]["people"][&actor]["weights"]["public_food_keep"]=json!(1);let before=w.clone();let p=prepare(&w,&site,&actor,3,2).unwrap();assert_eq!(p.decision["chosen"],"keep");contribute(&mut w,&p).unwrap();assert_eq!(w["regional_graph"]["sites"],before["regional_graph"]["sites"]);assert!(load(&w).unwrap().pools.is_empty());assert_eq!(w["society"]["people"][&actor]["decision_counter"].as_i64(),before["society"]["people"][&actor]["decision_counter"].as_i64().map(|n|n+1));assert_eq!(w["society"]["labor"]["claims"][&actor],p.decision["id"]);
}
#[test]fn control_or_office_does_not_let_an_unrelated_person_spend_private_food(){
    let(mut w,site,actor)=ready();let before=w.clone();let stranger=w["society"]["people"].as_object().unwrap().keys().find(|id|w["society"]["people"][*id]["household_id"]!=w["society"]["people"][&actor]["household_id"]).unwrap().clone();assert!(prepare(&w,&site,&stranger,3,2).is_err());assert_eq!(w,before);
    let p=prepare(&w,&site,&actor,3,2).unwrap();w["society"]["people"][&actor]["decision_counter"]=json!(number(&w["society"]["people"][&actor]["decision_counter"]).unwrap()+1);let before=w.clone();assert_eq!(contribute(&mut w,&p),Err(Error::Stale));assert_eq!(w,before);
}
#[test]fn balanced_pool_forgery_and_missing_or_changed_declarations_fail_replay(){
    let(w,site,_)=funded();let polity=load(&w).unwrap().pools.keys().next().unwrap().clone();
    for change in ["balanced","marker","missing","anchor"]{let mut bad=w.clone();match change{
        "balanced"=>{bad["society"]["institutions"]["food_stores"][&polity]["food"]=json!(4);bad["society"]["institutions"]["food_stores"][&polity]["donated"]=json!(4);},
        "marker"=>{let n=array(&bad["regional_graph"]["sites"]).iter().position(|t|t["id"]==site).unwrap();bad["regional_graph"]["sites"][n]["public_food_given"]=json!(4);},
        "missing"=>{bad["setting_history"]["municipal_food_grants_model"].as_object_mut().unwrap().remove(FIELD);},
        _=>bad["setting_history"]["municipal_food_grants_model"][FIELD]["first_sequence"]=json!(1),
    }assert!(load(&bad).is_err(),"{change}");}
}
#[test]fn complete_native_reload_and_actual_daily_open_keep_food_perishable(){
    use crate::native_document::NativeDocument;
    let(mut ordinary,_,_)=funded();let w=ordinary.clone();let mut native=NativeDocument::from_value(w.clone());native.with_world(|v|load(v)).unwrap().unwrap();native.with_world(crate::scheduler::process_job).unwrap().unwrap();crate::scheduler::process_job(&mut ordinary).unwrap();let mut copy=NativeDocument::read(serde_json::to_vec(&native).unwrap().as_slice()).unwrap();
    for _ in 0..35{crate::scheduler::process_day(&mut ordinary).unwrap();native.with_world(crate::scheduler::process_day).unwrap().unwrap();}
    copy.with_world(|world| {
        let mut sequence = crate::scheduler::DaySequence::new(world);
        for _ in 0..35 { sequence.step(None).unwrap(); }
    }).unwrap();
    assert!(canonical(&serde_json::to_value(&native).unwrap())==canonical(&serde_json::to_value(&copy).unwrap()));
    assert_eq!(canonical(&ordinary),canonical(&serde_json::to_value(&native).unwrap()));
    native.with_world(|w|{let b=load(w).unwrap();let p=b.pools.values().next().unwrap();assert!(p.spoiled>0);assert_eq!(p.food+p.spoiled,3);assert_eq!(p.released,0);}).unwrap();
    let mut bad=native.clone();bad.with_world(|w|{let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let id=rows.iter().rev().find(|r|r["kind"]=="public_food_decay").unwrap()["id"].clone();edit_history(w,|r|{if r["id"]==id{r["location"]=json!([1,1]);}});assert!(load(w).is_err());}).unwrap();
}

#[test]fn buffers_missing_preferences_and_spent_work_refuse_without_mutation(){
    let(mut w,town,actor)=ready();let before=w.clone();
    assert_eq!(prepare(&w,&town,&actor,i64::MAX,2),Err(Error::Unavailable));assert_eq!(w,before);
    w["society"]["people"][&actor]["weights"].as_object_mut().unwrap().remove("public_food_give");
    w["society"]["people"][&actor]["weights"].as_object_mut().unwrap().remove("public_food_keep");
    let before=w.clone();assert_eq!(prepare(&w,&town,&actor,3,2),Err(Error::NoPreference));assert_eq!(w,before);
    w["society"]["people"][&actor]["weights"]["public_food_give"]=json!(1);
    let p=prepare(&w,&town,&actor,3,2).unwrap();contribute(&mut w,&p).unwrap();let before=w.clone();assert!(prepare(&w,&town,&actor,1,2).is_err());assert_eq!(w,before);
}
fn ballot(w:&mut Value,town:&str){
    let a=food_authority::observe(w,town).unwrap();let d=day(w).unwrap();
    let voter=crate::residents::available_workers_in_state(&w["society"],town,d,food_grants::ACTION).into_iter().find(|id|a.electorate.iter().any(|m|m.id==*id)).unwrap();
    for(choice,weight)in [("approve",1),("refuse",0),("abstain",0)]{w["society"]["people"][&voter]["weights"][format!("food_grant_{choice}")]=json!(weight);}
    let p=food_grants::draft_issue(w,town,&voter,1,d+1).unwrap();let intent=food_grants::prepare_vote(w,&p,&voter).unwrap();food_grants::cast(w,&intent).unwrap();
}
#[test]fn real_ballots_before_and_after_funding_keep_independent_history_anchors(){
    for early in [true,false]{
        let(mut w,town)=municipal();if early{ballot(&mut w,&town);}
        let(mut w,town,actor)=after_meal(w,town);let p=prepare(&w,&town,&actor,3,2).unwrap();contribute(&mut w,&p).unwrap();
        if !early{crate::scheduler::process_day(&mut w).unwrap();crate::scheduler::process_job(&mut w).unwrap();ballot(&mut w,&town);}
        assert!(load(&w).is_ok());assert!(food_grants::load(&w).is_ok());assert!(crate::chronicle::validate(&w["setting_history"],day(&w).unwrap()*crate::DAY).is_empty());
        assert!(w["setting_history"]["municipal_food_grants_model"]["first_sequence"].as_i64().unwrap()>0);
    }
}

fn edit_history(w:&mut Value,edit:impl Fn(&mut Value)){
    let h=&mut w["setting_history"];
    for block in h["chronicle"]["blocks"].as_array_mut().unwrap(){let mut rows=crate::codec::decode(block,64).unwrap();for row in &mut rows{edit(row);}*block=crate::codec::pack(&rows).unwrap();}
    for row in h["chronicle"]["tail"].as_array_mut().unwrap(){edit(row);}for row in h["events"].as_array_mut().unwrap(){edit(row);}
    h["chronicle"]["tail_bytes"]=json!(array(&h["chronicle"]["tail"]).iter().map(|r|crate::codec::text(r).len()).sum::<usize>());
}
#[test]fn rewriting_both_source_copies_cannot_move_or_reparent_a_contribution(){
    let(w,_,_)=funded();let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let effect=rows.iter().find(|r|r["data"][MARKER]==MODEL).unwrap();let parent=effect["data"]["public_food_event"]["source"]["id"].clone();let receipt=effect["id"].clone();
    for(key,value)in [("cause",json!("unrelated_choice")),("subject",json!("unrelated-polity")),("location",json!([1,1]))]{let mut bad=w.clone();edit_history(&mut bad,|row|{if row["id"]==parent{row[key]=value.clone();}if row["id"]==receipt{row["data"]["public_food_event"]["source"][key]=value.clone();}});assert!(load(&bad).is_err(),"{key}");}
    let mut bad=w.clone();edit_history(&mut bad,|row|{if row["id"]==parent{row["data"]["attribution"]["actor_name"]=json!("Invented Actor");}if row["id"]==receipt{row["data"]["public_food_event"]["source"]["data"]["attribution"]["actor_name"]=json!("Invented Actor");}});assert!(load(&bad).is_err());
}
#[test]fn a_current_food_number_without_its_period_balance_cannot_fund_a_pool(){
    let(mut w,site,actor)=ready();let n=array(&w["regional_graph"]["sites"]).iter().position(|t|t["id"]==site).unwrap();let q=w["regional_graph"]["sites"][n]["food_reserve"].as_i64().unwrap();w["regional_graph"]["sites"][n]["food_reserve"]=json!(q+1);let before=w.clone();assert_eq!(prepare(&w,&site,&actor,3,2),Err(Error::Proof));assert_eq!(w,before);
}
