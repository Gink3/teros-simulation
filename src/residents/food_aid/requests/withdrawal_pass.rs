//! Weighted-choice continuation: retain the real pre-meal choice and record
//! ordinary post-meal refusal without cancelling the request or claiming work.
use super::*;
use crate::residents::food_aid::requests::retraction as withdrawal;
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RetractionAttempt{
    pub(super) intent:withdrawal::Intent,pub(super) decision_receipt:Value,reason:Reason,
}
impl RetractionAttempt{
    pub(super) fn check(&self)->Result<(),Error>{
        withdrawal::meal::check_source(&self.intent,&self.decision_receipt).map_err(Error::Retraction)?;
        if self.decision_receipt["id"].as_i64().map_or(true,|id|id<=self.intent.draft.heard.receipt){return Err(Error::Source);}Ok(())
    }
    fn effects(&self)->Value{json!({"outcome":"food_request_retraction_unavailable","reason":self.reason,"labor":0,"food_transferred":0})}
    pub(super) fn check_row(&self,row:&Value,world:&str)->Result<(),Error>{
        self.check()?;let q=&self.intent.draft;let n=&q.publication.need;let d=&self.intent.decision;
        let parent=self.decision_receipt["id"].as_i64().ok_or(Error::Source)?;
        if n.world!=world||row["kind"]!="food_request_retraction_unavailable"||row["subject"]!=n.household
            ||row["at"].as_i64()!=q.before_meal.day.checked_mul(crate::DAY)||row["location"]!=json!(q.contact.chunk)
            ||row["cause"]!=format!("history/{parent}")||row["id"].as_i64().map_or(true,|id|id<=parent)
            ||row["data"]["action_id"]!=d["id"]||row["data"]["effects"]!=self.effects()
            ||row["data"]["attribution"]!=json!({"actor_id":d["actor_id"],"actor_name":d["actor_name"],"group_id":d["group_id"],"group_name":d["group_name"]}){return Err(Error::Proof);}Ok(())
    }
}
pub(super) fn prepare(world:&Value,book:&Book,action:&str,day:i64)->Result<(withdrawal::Intent,Value),Error>{
    let decision=&world["society"]["decisions"][action];
    let draft:withdrawal::Draft=serde_json::from_value(decision["food_request_retraction"].clone()).map_err(|_|Error::Proof)?;
    let n=&draft.publication.need;
    if draft.before_meal.day!=day||decision["id"]!=action{return Err(Error::Proof);}
    book.check_retraction(&draft)?;
    let rules=crate::residents::food_aid::requests::policy::saved_rules(world).map_err(|_|Error::Proof)?;
    let actual=withdrawal::observe_known(&world["society"],&world["regional_graph"],draft.publication.clone(),draft.heard.clone(),day,rules.as_ref().and_then(|r|r.contact_scope.as_ref())).map_err(|_|Error::Proof)?;
    if actual!=draft{return Err(Error::Proof);}
    let weight=crate::residents::food_aid::requests::choices::withdrawal_weight(&world["society"],&n.author).map_err(|_|Error::Proof)?;
    if weight<=0{return Err(Error::Proof);}
    let intent=withdrawal::Intent{draft,decision:decision.clone()};intent.check_retained().map_err(|_|Error::Proof)?;
    let source=array(&world["setting_history"]["events"]).iter().rev().find(|row|row["domain"]=="decision"&&row["data"]["action_id"]==action).ok_or(Error::Source)?.clone();
    withdrawal::meal::check_source(&intent,&source).map_err(Error::Retraction)?;Ok((intent,source))
}
pub(super) fn execute(world:&mut Value,book:&mut Book,action:&str,intent:withdrawal::Intent,source:Value,day:i64)->Result<Value,Error>{
    if intent.decision["id"]!=action||intent.draft.before_meal.day!=day{return Err(Error::Proof);}
    let parent=source["id"].as_i64().ok_or(Error::Source)?;
    match super::revocations::revoke_entered(world,book,&intent,parent){
        Ok(receipt)=>{crate::profiling::counts(||[("food_request.pass.withdrawals",1)]);Ok(json!({"outcome":withdrawal::ACTION,"labor":1,"food_transferred":0,"withdrawal_receipt":receipt}))},
        Err(error)=>{
            let reason=match error{
                Error::Retraction(withdrawal::meal::Error::ChangedHousehold)=>Reason::ChangedHousehold,
                Error::Retraction(withdrawal::meal::Error::Unavailable)=>Reason::Unavailable,
                Error::Action(ref s)if s=="duplicate_action"=>Reason::DuplicateAction,
                Error::Action(ref s)if s=="action_capacity"=>Reason::ActionCapacity,
                other=>return Err(other),
            };
            if world["rust_execution"].get("error").is_some(){return Err(Error::History);}
            let attempt=RetractionAttempt{intent,decision_receipt:source,reason};attempt.check()?;book.check_retraction(&attempt.intent.draft)?;
            let q=&attempt.intent.draft;let subject=q.publication.need.household.clone();let chunk=q.contact.chunk;let effects=attempt.effects();
            let envelope=Envelope{version:1,world:book.baseline.world.clone(),change:Change::RevokeUnavailable(attempt)};
            let next=world["setting_history"]["sequence"].as_i64().and_then(|seq|seq.checked_add(1)).ok_or(Error::Overflow)?;
            let id=crate::history::record(world,"household_requests","food_request_retraction_unavailable",&subject,
                json!({"action_id":action,"household_food_requests":MODEL,"request_event":envelope,"effects":effects}),day,&format!("history/{parent}"),json!(chunk));
            if id!=next||world["rust_execution"].get("error").is_some(){return Err(Error::History);}
            let row=array(&world["setting_history"]["events"]).iter().find(|row|row["id"]==id).ok_or(Error::History)?;
            if !event_valid(row){return Err(Error::History);}book.apply(row,&envelope)?;
            crate::profiling::counts(||[("food_request.pass.withdrawal_refusals",1)]);Ok(effects)
        }
    }
}

#[cfg(test)]mod tests{
    use super::*;
    use crate::residents::food_aid::{offers,requests::{self,choices::Rules,retraction},choices::tests as aid};
    fn ready()->(Value,Book){
        let(mut w,b,_)=retraction::tests::ready(false);
        w["society"]["frontier"]["parties"]["recipient"]["last_day"]=json!(10);
        w["society"]["people"]["recipient/adult"]["weights"]=json!({withdrawal::ACTION:1,requests::ACTION:0,"work":0,"wait":0,"travel":0,"settle":0,"construction":0,"food_aid_accept":0,"food_aid_offer":0,"food_aid_revoke":0});
        let plan=w["regional_plan"].clone();let graph=w["regional_graph"].clone();crate::residents::frontier_day::patch(&mut w["society"],&plan,&json!([1,1]),11,&graph);(w,b)
    }
    fn run(w:&mut Value,b:&mut Book)->Result<(),String>{offers::advance_frontier_with_requests(w,11,&aid::rules(),b,&Rules::local(3))}
    fn preview(w:&Value,b:&Book)->Result<Value,String>{
        // The real frontier loop marks a household's turn started before it
        // queries choices. Prepare that same source boundary in a copy.
        let mut entered=w.clone();entered["society"]["frontier"]["parties"]["recipient"]["last_day"]=json!(11);
        requests::choices::preview(&entered,"recipient",11,b,&Rules::local(3),&aid::rules())
    }
    #[test]fn actual_weighted_withdrawal_runs_through_source_meal_work_and_replay(){
        let(mut w,mut b)=ready();let before=w.clone();let counter=w["society"]["people"]["recipient/adult"]["decision_counter"].as_i64().unwrap();
        let c=preview(&w,&b).unwrap();assert_eq!(c["chosen"],withdrawal::ACTION);assert_eq!(w,before);
        let profile=crate::profiling::Session::start().unwrap();run(&mut w,&mut b).unwrap();let measured=profile.finish();
        assert_eq!(measured["counters"]["food_request.book_replays"],2);assert_eq!(measured["counters"]["food_request.pass.withdrawal_choices"],1);assert_eq!(measured["counters"]["food_request.pass.withdrawals"],1);
        assert_eq!(w["society"]["people"]["recipient/adult"]["decision_counter"],counter+1);
        let d=&w["society"]["decisions"]["world/frontier/recipient/day/11"];assert_eq!(d["chosen"],withdrawal::ACTION);assert_eq!(d["options"],c["weighted"]);assert_eq!(d["food_request_retraction"],c["food_request_retraction"]);
        let party=&w["society"]["frontier"]["parties"]["recipient"];assert_eq!(party["food"],0);assert_eq!(party["hunger"],2);assert_eq!(party["ledger"]["labor"],2);assert_eq!(party["fatigue"],2);
        assert!(b.public_needs(&w,11).unwrap().is_empty());assert!(b.known_needs(&w,"donor/adult",11).unwrap().is_empty());
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();assert_eq!(rows.iter().filter(|r|r["kind"]=="food_request_revoked").count(),1);
        assert!(!rows.iter().any(|r|r["kind"]=="frontier_food_request_revoke"));
        assert!(crate::history::validate(&w["setting_history"],11*crate::DAY).is_empty());assert_eq!(replay(&w["setting_history"],&b.baseline,11).unwrap(),b);
    }
    #[test]fn absent_and_zero_weights_keep_complete_old_frontier_outputs_identical(){
        let(mut absent,mut a)=ready();absent["society"]["people"]["recipient/adult"]["weights"].as_object_mut().unwrap().remove(withdrawal::ACTION);let mut zero=absent.clone();let mut b=a.clone();zero["society"]["people"]["recipient/adult"]["weights"][withdrawal::ACTION]=json!(0);
        let ca=preview(&absent,&a).unwrap();let cb=preview(&zero,&b).unwrap();assert_eq!(ca,cb);assert!(ca["weighted"].get(withdrawal::ACTION).is_none());
        run(&mut absent,&mut a).unwrap();run(&mut zero,&mut b).unwrap();zero["society"]["people"]["recipient/adult"]["weights"].as_object_mut().unwrap().remove(withdrawal::ACTION);assert_eq!((absent,a),(zero,b));
    }
    #[test]fn mixed_preferences_can_choose_to_leave_the_request_open(){
        let(mut w,b)=ready();w["society"]["people"]["recipient/adult"]["weights"]["wait"]=json!(100);let mut declined=false;
        for seed in 0..32{let mut candidate=w.clone();candidate["society"]["seed"]=json!(seed);let before=candidate.clone();let c=preview(&candidate,&b).unwrap();assert_eq!(candidate,before);assert!(c["weighted"][withdrawal::ACTION].as_i64().unwrap()>0);if c["chosen"]!=withdrawal::ACTION{declined=true;break;}}
        assert!(declined);
    }
    #[test]fn original_requester_and_reachable_actual_listener_are_required(){
        let(w,b)=ready();for change in ["moved","dead_listener","different_speaker","working_requester"]{
            let mut x=w.clone();match change{
                "moved"=>x["society"]["frontier"]["parties"]["donor"]["chunk"]=json!([2,1]),
                "dead_listener"=>{x["society"]["people"]["donor/adult"]["alive"]=json!(false);x["society"]["frontier"]["parties"]["donor"]["members"]=json!(["donor/child"]);},
                "different_speaker"=>{let view=b.withdrawal_view("world","recipient","recipient/child",11).unwrap();assert!(view.is_none());continue;},
                _=>{assert!(crate::residents::reserve_labor_in_state(&mut x["society"],11,"other_work","survey","recipient",&["recipient/adult".into()]));},
            }
            let before=x.clone();let c=preview(&x,&b).unwrap();assert!(c["weighted"].get(withdrawal::ACTION).is_none(),"{change}");assert_eq!(x,before);
        }
    }
    #[test]fn invalid_personal_weights_fail_without_silent_fallback(){
        for weight in [json!(-1),json!(1.5),json!("yes"),Value::Null]{let(mut w,b)=ready();w["society"]["people"]["recipient/adult"]["weights"][withdrawal::ACTION]=weight;let before=w.clone();assert!(preview(&w,&b).unwrap_err().contains("invalid_withdrawal_weight"));assert_eq!(w,before);}
    }
    #[test]fn actual_starvation_after_selection_retains_named_unpaid_withdrawal_attempt(){
        let(mut w,mut b)=ready();w["society"]["frontier"]["parties"]["recipient"]["hunger"]=json!(2);run(&mut w,&mut b).unwrap();
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let attempt=rows.iter().find(|r|r["kind"]=="food_request_retraction_unavailable").unwrap();assert_eq!(attempt["data"]["effects"]["reason"],"changed_household");assert_eq!(attempt["data"]["effects"]["labor"],0);assert!(event_valid(attempt));
        assert!(rows.iter().any(|r|r["kind"]=="frontier_starvation"));assert!(!rows.iter().any(|r|r["kind"]=="food_request_revoked"));assert_eq!(b.public_needs(&w,11).unwrap().len(),1);
        assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["ledger"]["labor"],1);assert_eq!(replay(&w["setting_history"],&b.baseline,11).unwrap(),b);
        let mut bad=attempt.clone();bad["data"]["effects"]["labor"]=json!(1);assert!(!event_valid(&bad));
    }
    #[test]fn duplicate_action_refuses_without_replacing_a_claim_or_erasing_the_request(){
        let(mut w,mut b)=ready();let action="world/frontier/recipient/day/11";w["regional_graph"]["action_day"]=json!(11);w["regional_graph"]["committed_actions"][action]=json!(777);run(&mut w,&mut b).unwrap();
        assert_eq!(w["regional_graph"]["committed_actions"][action],777);assert_eq!(b.public_needs(&w,11).unwrap().len(),1);let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();assert!(rows.iter().any(|r|r["kind"]=="food_request_retraction_unavailable"&&r["data"]["effects"]["reason"]=="duplicate_action"));
        assert_eq!(replay(&w["setting_history"],&b.baseline,11).unwrap(),b);
    }
    #[test]fn policy_owned_daily_withdrawals_preserve_whole_native_census_on_clone_and_reload(){
        use crate::native_document::NativeDocument;
        let mut w=requests::policy::tests::configured();w["regional_plan"]["dimensions"]=json!([512,512]);w["society"]["people"]["recipient/adult"]["weights"][withdrawal::ACTION]=json!(1);w["society"]["people"]["recipient/adult"]["weights"]["food_aid_accept"]=json!(0);
        crate::history::sample(&mut w,9);crate::util::canonicalize_in_place(&mut w);let mut owner=NativeDocument::read(serde_json::to_vec(&w).unwrap().as_slice()).unwrap();let mut cloned=owner.clone();
        fn turn(w:&mut Value,day:i64){w["regional_graph"]["day_work"]=json!({"version":15,"day":day,"stage":20});crate::residents::frontier_day::advance(w,day).unwrap();crate::history::sample(w,day);w["regional_graph"]["simulation_day"]=json!(day);w["regional_graph"].as_object_mut().unwrap().remove("day_work");assert!(requests::policy::errors(w).is_empty());}
        for day in [10,11]{turn(&mut w,day);owner.with_world(|v|turn(v,day)).unwrap();cloned.with_world(|v|turn(v,day)).unwrap();assert!(canonical(&serde_json::to_value(&owner).unwrap())==canonical(&w),"whole native census/world differs on day {day}");assert!(canonical(&serde_json::to_value(&cloned).unwrap())==canonical(&w),"whole cloned census/world differs on day {day}");owner=NativeDocument::read(serde_json::to_vec(&owner).unwrap().as_slice()).unwrap();}
        assert_eq!(array(&w["setting_history"]["snapshots"]).len(),3);assert_eq!(w["society"]["decisions"]["world/frontier/recipient/day/11"]["chosen"],withdrawal::ACTION);assert!(w["society"]["food_requests"]["active"].as_object().unwrap().is_empty());
    }
}
