//! Paid, directly communicated retraction. Physical aid offers remain independent.
use super::*;
use crate::residents::food_aid::requests::retraction as withdrawal;
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Revocation{
    pub(super) evidence:withdrawal::meal::Evidence,pub(super) work:Value,
    labor_before:i64,labor_after:i64,fatigue_after:i64,
}
impl Revocation{
    fn check(&self)->Result<(),Error>{
        self.evidence.check_retained().map_err(Error::Retraction)?;let q=&self.evidence.intent.draft;let n=&q.publication.need;
        if self.evidence.decision_receipt["id"].as_i64().map_or(true,|id|id<=q.heard.receipt)
            ||self.work!=json!({"kind":withdrawal::ACTION,"location":n.household,"workers":[n.author]})
            ||self.labor_before<0||self.labor_before.checked_add(1)!=Some(self.labor_after)
            ||self.fatigue_after!=q.before_meal.fatigue+1{return Err(Error::Proof);}Ok(())
    }
    fn notice(&self)->Value{
        let q=&self.evidence.intent.draft;
        json!({"publication":q.publication,"listener":q.contact.member.id,"listener_name":q.contact.member.name,"day":q.before_meal.day})
    }
    pub(super) fn check_row(&self,row:&Value,world:&str)->Result<(),Error>{
        self.check()?;let q=&self.evidence.intent.draft;let n=&q.publication.need;let d=&self.evidence.intent.decision;
        let parent=self.evidence.decision_receipt["id"].as_i64().ok_or(Error::Source)?;
        if n.world!=world||row["kind"]!="food_request_revoked"||row["subject"]!=n.household
            ||row["at"].as_i64()!=q.before_meal.day.checked_mul(crate::DAY)||row["location"]!=json!(q.contact.chunk)
            ||row["cause"]!=format!("history/{parent}")||row["id"].as_i64().map_or(true,|id|id<=parent)
            ||row["data"]["action_id"]!=d["id"]||row["data"]["notice"]!=self.notice()
            ||row["data"]["effects"]!=json!({"outcome":"food_request_revoked","labor":1,"food_transferred":0})
            ||row["data"]["attribution"]!=json!({"actor_id":d["actor_id"],"actor_name":d["actor_name"],"group_id":d["group_id"],"group_name":d["group_name"]}){return Err(Error::Proof);}Ok(())
    }
}
impl Book{
    pub(in crate::residents::food_aid::requests) fn withdrawal_view(&self,world:&str,household:&str,author:&str,day:i64)->Result<Option<(PublishedNeed,HeardNeed)>,Error>{
        if world!=self.baseline.world||day<self.last_day{return Err(Error::Frame);}
        let Some(active)=self.active.get(household)else{return Ok(None);};let need=&active.opening.need;
        if need.author!=author||day>need.expires_day{return Ok(None);}
        let listener=s(&active.opening.evidence.intent.decision["food_request_context"]["contact"]["member"]["id"]);
        let Some(known)=self.heard.get(listener).and_then(|rows|rows.get(&active.receipt))else{return Ok(None);};
        Ok(Some((PublishedNeed{receipt:active.receipt,need:need.clone()},known.communication.public_view(known.receipt))))
    }
    pub(super) fn check_retraction(&self,q:&withdrawal::Draft)->Result<(),Error>{
        q.check_shape().map_err(|_|Error::Proof)?;let n=&q.publication.need;let day=q.before_meal.day;
        if n.world!=self.baseline.world||day<=self.baseline.day||day<self.last_day{return Err(Error::Frame);}
        let active=self.active.get(&n.household).ok_or(Error::NotOpen)?;
        if active.receipt!=q.publication.receipt||active.opening.need!=*n{return Err(Error::NotOpen);}
        let heard=self.heard.get(&q.heard.listener).and_then(|known|known.get(&q.publication.receipt)).ok_or(Error::Proof)?;
        if heard.communication.public_view(heard.receipt)!=q.heard{return Err(Error::Proof);}Ok(())
    }
    pub(super) fn apply_revocation(&mut self,r:&Revocation,day:i64)->Result<(),Error>{
        r.check()?;let q=&r.evidence.intent.draft;self.check_retraction(q)?;
        if day!=q.before_meal.day{return Err(Error::Proof);}
        let receipt=q.publication.receipt;self.active.remove(&q.publication.need.household);self.offered.remove(&receipt);
        let known=self.heard.get_mut(&q.heard.listener).ok_or(Error::Proof)?;known.remove(&receipt);
        if known.is_empty(){self.heard.remove(&q.heard.listener);}Ok(())
    }
}
/// Explicit cold transaction. Caller persists the returned book with the whole
/// native owner. Delivery to the original hearer is part of this paid encounter;
/// no listener work/choice, financial cancellation, food or meal credit is added.
pub fn revoke_in(world:&mut Value,book:&mut Book,intent:&withdrawal::Intent,decision_receipt:i64)->Result<i64,Error>{
    world["setting_history"]["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    frame(world,book,intent.draft.before_meal.day)?;revoke_entered(world,book,intent,decision_receipt)
}
pub(super) fn revoke_entered(world:&mut Value,book:&mut Book,intent:&withdrawal::Intent,decision_receipt:i64)->Result<i64,Error>{
    let _scope=crate::profiling::scope("food_request.revoke");let q=&intent.draft;let n=&q.publication.need;let day=q.before_meal.day;
    super::super::policy::saved_rules(world).map_err(|_|Error::Proof)?;
    book.check_retraction(q)?;
    let evidence=withdrawal::meal::capture_entered(world,intent,decision_receipt).map_err(Error::Retraction)?;
    let action=s(&intent.decision["id"]);let state=&world["society"];
    if !crate::residents::worker_available_in_state(state,&n.author,&n.household,day,withdrawal::ACTION){return Err(Error::Retraction(withdrawal::meal::Error::Unavailable));}
    let before=state["frontier"]["parties"][&n.household]["ledger"]["labor"].as_i64().filter(|v|*v>=0).ok_or(Error::Work)?;
    let after=before.checked_add(1).ok_or(Error::Overflow)?;
    let r=Revocation{evidence,work:json!({"kind":withdrawal::ACTION,"location":n.household,"workers":[n.author]}),labor_before:before,labor_after:after,fatigue_after:q.before_meal.fatigue+1};
    let r:Revocation=serde_json::from_value(canonical(&json!(r))).map_err(|_|Error::Proof)?;r.check()?;
    let labor=&state["labor"];if labor["day"]==day&&(!labor["claims"].is_object()||!labor["actions"].is_object()||labor["actions"].get(action).is_some()){return Err(Error::Work);}
    super::super::super::offers::request_lease_preflight(&world["regional_graph"],action,day).map_err(|e|match e{
        crate::residents::food_aid::offers::Error::Action(reason)=>Error::Action(reason),crate::residents::food_aid::offers::Error::Frame=>Error::Frame,_=>Error::Book,
    })?;
    let next=world["setting_history"]["sequence"].as_i64().and_then(|seq|seq.checked_add(1)).ok_or(Error::Overflow)?;
    if let Err(reason)=crate::actions::claim_action(&mut world["regional_graph"],action,day){
        world["rust_execution"]["error"]=json!(format!("Food request retraction lease changed after preflight: {reason}"));return Err(Error::History);
    }
    if !crate::residents::reserve_labor_in_state(&mut world["society"],day,action,withdrawal::ACTION,&n.household,&[n.author.clone()]){
        world["rust_execution"]["error"]=json!("Food request retraction labor changed after preflight");return Err(Error::Work);
    }
    let notice=r.notice();let e=Envelope{version:1,world:book.baseline.world.clone(),change:Change::Revoke(r)};
    let id=crate::history::record(world,"household_requests","food_request_revoked",&n.household,
        json!({"action_id":action,"household_food_requests":MODEL,"request_event":e,"notice":notice,"effects":{"outcome":"food_request_revoked","labor":1,"food_transferred":0}}),day,&format!("history/{decision_receipt}"),json!(q.contact.chunk));
    if id!=next||world["rust_execution"].get("error").is_some(){world["rust_execution"]["error"]=json!("Food request retraction publication failed");return Err(Error::History);}
    let Change::Revoke(r)=&e.change else{unreachable!()};let party=&mut world["society"]["frontier"]["parties"][&n.household];party["ledger"]["labor"]=json!(r.labor_after);party["fatigue"]=json!(r.fatigue_after);
    crate::actions::complete_action(&mut world["regional_graph"],action,id);
    let Some(row)=array(&world["setting_history"]["events"]).iter().find(|r|r["id"]==id)else{
        world["rust_execution"]["error"]=json!("Food request retraction receipt missing after publication");return Err(Error::History);
    };
    if !event_valid(row)||book.apply(row,&e).is_err(){world["rust_execution"]["error"]=json!("Food request retraction book failed");return Err(Error::History);}Ok(id)
}

#[cfg(test)]mod tests{
    use super::*;
    use crate::residents::food_aid::{offers,requests::{retraction,policy,choices::Rules}};
    fn prepare(w:&mut Value,b:&Book,publication:i64)->(withdrawal::Intent,i64){
        let day=w["regional_graph"]["day_work"]["day"].as_i64().unwrap();
        let draft=retraction::observe(w,b,"recipient","recipient/adult",publication,"donor/adult",day).unwrap();
        let id=format!("world/frontier/recipient/day/{day}");
        w["society"]["decisions"][&id]=json!({"id":id,"day":day,"accepted":true,"action":withdrawal::ACTION,"chosen":withdrawal::ACTION,
            "actor_id":"recipient/adult","actor_name":draft.author_name,"group_id":"recipient","group_name":draft.household_name,
            "member_ids":["recipient/adult"],"options":{withdrawal::ACTION:1,"rest":1},"food_request_retraction":draft,"future":{"kept":true}});
        let intent=retraction::bind(w,b,&draft,&id).unwrap();
        let receipt=crate::history::record(w,"decision",withdrawal::ACTION,"recipient",json!({"action_id":id,"decision":intent.decision}),day,"frontier_needs",json!(draft.contact.chunk));
        (intent,receipt)
    }
    fn eat(w:&mut Value,intent:&withdrawal::Intent){let q=&intent.draft;crate::residents::frontier_day::consume_meal_for_aid_test(w,&q.publication.need.household,q.before_meal.day,s(&intent.decision["id"]));}
    fn prepared()->(Value,Book,withdrawal::Intent,i64){
        let(mut w,b,publication)=retraction::tests::ready(false);let(intent,receipt)=prepare(&mut w,&b,publication);eat(&mut w,&intent);(w,b,intent,receipt)
    }
    #[test]fn paid_retraction_spends_one_work_claim_and_delivers_only_to_the_original_hearer(){
        let(mut w,mut b,intent,source)=prepared();let before=w.clone();let q=&intent.draft;let action=s(&intent.decision["id"]);let day=q.before_meal.day;
        let profile=crate::profiling::Session::start().unwrap();let id=revoke_in(&mut w,&mut b,&intent,source).unwrap();let measured=profile.finish();
        assert_eq!(measured["counters"]["food_request.book_replays"],1);
        assert_eq!(w["society"]["people"],before["society"]["people"]);assert_eq!(w["society"]["food_aid"],before["society"]["food_aid"]);
        let party=&w["society"]["frontier"]["parties"]["recipient"];let old=&before["society"]["frontier"]["parties"]["recipient"];
        assert_eq!(party["food"],old["food"]);assert_eq!(party["hunger"],old["hunger"]);assert_eq!(party["ledger"]["consumed_food"],old["ledger"]["consumed_food"]);
        assert_eq!(party["ledger"]["labor"].as_i64(),old["ledger"]["labor"].as_i64().map(|n|n+1));assert_eq!(party["fatigue"].as_i64(),old["fatigue"].as_i64().map(|n|n+1));
        assert_eq!(w["society"]["labor"]["claims"]["recipient/adult"],action);assert_eq!(w["regional_graph"]["committed_actions"][action],id);
        assert!(b.public_needs(&w,day).unwrap().is_empty());assert!(b.known_needs(&w,"donor/adult",day).unwrap().is_empty());
        assert_eq!(replay(&w["setting_history"],&b.baseline,day).unwrap(),b);
        let row=crate::chronicle::rows(&w["setting_history"]).unwrap().into_iter().find(|r|r["id"]==id).unwrap();assert!(event_valid(&row));
        assert_eq!(row["cause"],format!("history/{source}"));assert_eq!(row["data"]["notice"]["listener"],"donor/adult");
        let notice=serde_json::to_string(&row["data"]["notice"]).unwrap();for private in ["before_meal","carried_food","consumed_ledger","born_day","support"]{assert!(!notice.contains(private));}
        let old=(w.clone(),b.clone());assert_eq!(revoke_in(&mut w,&mut b,&intent,source),Err(Error::NotOpen));assert_eq!((w,b),old);
    }
    #[test]fn an_existing_transfer_and_later_real_meal_survive_request_retraction(){
        let(mut w,mut b,p)=retraction::tests::ready(true);let(intent,source)=prepare(&mut w,&b,p);eat(&mut w,&intent);
        let aid_before=offers::load(&w,12).unwrap();assert_eq!(aid_before.transfers["recipient"].received,2);let balance=w["society"]["food_aid"].clone();
        revoke_in(&mut w,&mut b,&intent,source).unwrap();assert_eq!(w["society"]["food_aid"],balance);assert_eq!(offers::load(&w,12).unwrap(),aid_before);
        assert_eq!(w["society"]["people"]["recipient/adult"]["reproductive"]["food"]["score"],100);assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["food"],0);
        assert!(b.offered_responses(&w,12).unwrap().is_empty());
    }
    #[test]fn an_unaccepted_offer_remains_independently_acceptable_after_a_retraction(){
        let aid=crate::residents::food_aid::choices::Rules{offered_meals:1,retained_meals:2,offer_days:3};
        let mut w=crate::residents::food_aid::choices::tests::world();
        // Initial capability is declared before any simulated turn, not gifted
        // to a running resident. Actual finite foraging funds the later meal.
        w["society"]["people"]["recipient/adult"]["skills"]["foraging"]=json!(1);
        w["society"]["people"]["recipient/adult"]["weights"]=json!({crate::residents::food_aid::requests::ACTION:1,"work":0,"wait":0,"travel":0,"settle":0,"construction":0,"food_aid_accept":0,"food_aid_offer":0,"food_aid_revoke":0});
        w["society"]["people"]["donor/adult"]["weights"]=json!({"work":0,"wait":1,"travel":0,"settle":0,"construction":0,"food_aid_accept":0,"food_aid_offer":0,"food_aid_revoke":0});
        w["regional_graph"].as_object_mut().unwrap().remove("day_work");for household in ["donor","recipient"]{w["society"]["frontier"]["parties"][household]["last_day"]=json!(9);}
        let mut b=Book::empty(Baseline::observe(&w).unwrap()).unwrap();w["regional_graph"]["day_work"]=json!({"version":15,"day":10,"stage":20});
        offers::advance_frontier_with_requests(&mut w,10,&aid,&mut b,&Rules{request_days:3}).unwrap();let p=b.public_needs(&w,10).unwrap()[0].receipt;
        w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"]["day_work"]["day"]=json!(11);
        w["society"]["people"]["donor/adult"]["weights"][RESPOND]=json!(1);w["society"]["people"]["donor/adult"]["weights"]["wait"]=json!(0);
        w["society"]["people"]["recipient/adult"]["weights"]["food_aid_accept"]=json!(0);w["society"]["people"]["recipient/adult"]["weights"]["work"]=json!(1);
        offers::advance_frontier_with_requests(&mut w,11,&aid,&mut b,&Rules{request_days:3}).unwrap();
        assert_eq!(w["society"]["decisions"]["world/frontier/recipient/day/11"]["chosen"],"forage");assert_eq!(offers::load(&w,11).unwrap().active.len(),1);
        w["regional_graph"]["simulation_day"]=json!(11);w["regional_graph"]["day_work"]["day"]=json!(12);w["society"]["frontier"]["parties"]["recipient"]["last_day"]=json!(12);
        let(intent,source)=prepare(&mut w,&b,p);eat(&mut w,&intent);let old=offers::load(&w,12).unwrap();revoke_in(&mut w,&mut b,&intent,source).unwrap();assert_eq!(offers::load(&w,12).unwrap(),old);
        // Finish the other household's actual frontier turn; the already
        // completed recipient turn is skipped, not charged a second meal.
        offers::advance_frontier_with_requests(&mut w,12,&aid,&mut b,&Rules{request_days:3}).unwrap();
        w["society"]["people"]["recipient/adult"]["weights"]["work"]=json!(0);w["society"]["people"]["recipient/adult"]["weights"][crate::residents::food_aid::requests::ACTION]=json!(0);w["society"]["people"]["recipient/adult"]["weights"]["food_aid_accept"]=json!(1);
        w["regional_graph"]["simulation_day"]=json!(12);w["regional_graph"]["day_work"]["day"]=json!(13);
        offers::advance_frontier_with_requests(&mut w,13,&aid,&mut b,&Rules{request_days:3}).unwrap();
        assert_eq!(w["society"]["decisions"]["world/frontier/recipient/day/13"]["chosen"],"food_aid_accept");assert_eq!(offers::load(&w,13).unwrap().transfers["recipient"].received,2);
        assert!(b.public_needs(&w,13).unwrap().is_empty());
        w["regional_graph"]["simulation_day"]=json!(13);w["regional_graph"]["day_work"]["day"]=json!(14);
        offers::advance_frontier_with_requests(&mut w,14,&aid,&mut b,&Rules{request_days:3}).unwrap();
        assert_eq!(w["society"]["people"]["recipient/adult"]["reproductive"]["food"]["score"],100);

    }
    #[test]fn a_selected_response_that_has_not_been_paid_cannot_open_after_retraction(){
        use crate::residents::food_aid::{choices::tests as aid,requests};
        let(mut w,mut b,p)=retraction::tests::ready(false);
        w["society"]["people"]["donor/adult"]["weights"][RESPOND]=json!(1);w["society"]["people"]["donor/adult"]["weights"]["wait"]=json!(0);
        w["society"]["frontier"]["parties"]["donor"]["last_day"]=json!(11);
        let plan=w["regional_plan"].clone();let graph=w["regional_graph"].clone();crate::residents::frontier_day::patch(&mut w["society"],&plan,&json!([1,1]),11,&graph);
        let choice=requests::choices::preview(&w,"donor",11,&b,&Rules{request_days:3},&aid::rules()).unwrap();assert_eq!(choice["chosen"],RESPOND);
        let response=aid::remember_and_eat_at(&mut w,"donor",&choice,11);
        let(intent,source)=prepare(&mut w,&b,p);eat(&mut w,&intent);revoke_in(&mut w,&mut b,&intent,source).unwrap();
        let before=w.clone();assert_eq!(offers::execute_selected(&mut w,&response,11),Err(offers::Error::RequestUnavailable));assert_eq!(w,before);
        let terms:crate::residents::food_aid::Terms=serde_json::from_value(choice["food_aid_context"]["terms"].clone()).unwrap();
        assert_eq!(offers::publish_open(&mut w,&terms,&response),Err(offers::Error::RequestUnavailable));assert_eq!(w,before);
        assert!(b.public_needs(&w,11).unwrap().is_empty());
    }
    #[test]fn actual_source_death_after_the_saved_choice_refuses_without_spending_withdrawal_work(){
        let(mut w,mut b,p)=retraction::tests::ready(false);w["society"]["frontier"]["parties"]["recipient"]["hunger"]=json!(2);
        let(intent,source)=prepare(&mut w,&b,p);eat(&mut w,&intent);let before=(w.clone(),b.clone());
        assert_eq!(revoke_in(&mut w,&mut b,&intent,source),Err(Error::Retraction(withdrawal::meal::Error::ChangedHousehold)));assert_eq!((w.clone(),b.clone()),before);
        assert!(crate::chronicle::rows(&w["setting_history"]).unwrap().iter().any(|r|r["kind"]=="frontier_starvation"));assert_eq!(b.public_needs(&w,11).unwrap().len(),1);
    }
    #[test]fn changed_contact_or_work_refuses_while_a_busy_listener_can_still_hear(){
        for kind in ["moved","claimed","listener_busy"]{
            let(mut w,mut b,intent,source)=prepared();match kind{
                "moved"=>w["society"]["frontier"]["parties"]["donor"]["chunk"]=json!([2,1]),
                "claimed"=>assert!(crate::residents::reserve_labor_in_state(&mut w["society"],11,"other_work","survey","recipient",&["recipient/adult".into()])),
                _=>{crate::actions::claim_action(&mut w["regional_graph"],"listener_work",11).unwrap();assert!(crate::residents::reserve_labor_in_state(&mut w["society"],11,"listener_work","survey","donor",&["donor/adult".into()]));},
            }
            let before=(w.clone(),b.clone());let result=revoke_in(&mut w,&mut b,&intent,source);
            if kind=="listener_busy"{assert!(result.is_ok());assert_eq!(w["society"]["labor"]["claims"]["donor/adult"],"listener_work");assert_eq!(w["society"]["frontier"]["parties"]["donor"],before.0["society"]["frontier"]["parties"]["donor"]);}
            else{assert_eq!(result,Err(Error::Retraction(withdrawal::meal::Error::Unavailable)));assert_eq!((w,b),before);}
        }
    }
    #[test]fn finite_duplicate_capacity_and_overflow_refusals_preserve_every_field(){
        for kind in ["duplicate","capacity","labor_overflow","sequence_overflow"]{
            let(mut w,mut b,intent,source)=prepared();let action=s(&intent.decision["id"]);let expected=match kind{
                "duplicate"=>{w["regional_graph"]["action_day"]=json!(11);w["regional_graph"]["committed_actions"][action]=json!(77);Error::Action("duplicate_action".into())},
                "capacity"=>{for n in 0..crate::actions::MAX_ACTION_RECEIPTS{crate::actions::claim_action(&mut w["regional_graph"],&format!("busy/{n}"),11).unwrap();}Error::Action("action_capacity".into())},
                "labor_overflow"=>{w["society"]["frontier"]["parties"]["recipient"]["ledger"]["labor"]=json!(i64::MAX);Error::Overflow},
                _=>{w["setting_history"]["sequence"]=json!(i64::MAX);Error::Overflow},
            };let before=(w.clone(),b.clone());assert_eq!(revoke_in(&mut w,&mut b,&intent,source),Err(expected));assert_eq!((w,b),before);
        }
    }
    #[test]fn static_withdrawal_payloads_cannot_rewrite_work_delivery_or_the_parent_choice(){
        let(mut w,mut b,intent,source)=prepared();let id=revoke_in(&mut w,&mut b,&intent,source).unwrap();let row=crate::chronicle::rows(&w["setting_history"]).unwrap().into_iter().find(|r|r["id"]==id).unwrap();
        for kind in ["notice","labor","cause","work","speaker","food"]{
            let mut bad=row.clone();match kind{
                "notice"=>bad["data"]["notice"]["listener"]=json!("other"),"labor"=>bad["data"]["effects"]["labor"]=json!(0),"cause"=>bad["cause"]=json!("process"),
                "work"=>bad["data"]["request_event"]["change"]["value"]["work"]["workers"]=json!(["donor/adult"]),"speaker"=>bad["data"]["attribution"]["actor_name"]=json!("other"),_=>bad["data"]["effects"]["food_transferred"]=json!(2),
            }assert!(!event_valid(&bad),"{kind}");
        }
        w["setting_history"]["events"]=json!([]);assert_eq!(replay(&w["setting_history"],&b.baseline,11).unwrap(),b);assert!(b.known_needs(&w,"donor/adult",11).unwrap().is_empty());
    }
    #[test]fn cold_writer_requires_explicit_policy_book_persistence_and_retains_complete_native_census(){
        use crate::native_document::NativeDocument;
        fn initial()->Value{
            let mut w=policy::tests::configured();w["regional_plan"]["dimensions"]=json!([512,512]);crate::history::sample(&mut w,9);
            w["regional_graph"]["day_work"]=json!({"version":15,"day":10,"stage":20});crate::residents::frontier_day::advance(&mut w,10).unwrap();crate::history::sample(&mut w,10);
            w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"]["day_work"]["day"]=json!(11);w["society"]["frontier"]["parties"]["recipient"]["last_day"]=json!(11);w
        }
        fn execute(w:&mut Value){
            let mut b:Book=serde_json::from_value(w["society"]["food_requests"].clone()).unwrap();let p=b.public_needs(w,11).unwrap()[0].receipt;
            let(intent,source)=prepare(w,&b,p);eat(w,&intent);revoke_in(w,&mut b,&intent,source).unwrap();assert!(!policy::errors(w).is_empty());
            w["society"]["food_requests"]=json!(b);assert!(policy::errors(w).is_empty());crate::history::sample(w,11);
        }
        let mut ordinary=initial();crate::util::canonicalize_in_place(&mut ordinary);let mut owner=NativeDocument::read(serde_json::to_vec(&ordinary).unwrap().as_slice()).unwrap();let mut cloned=owner.clone();
        execute(&mut ordinary);owner.with_world(execute).unwrap();cloned.with_world(execute).unwrap();assert_eq!(array(&ordinary["setting_history"]["snapshots"]).len(),3);
        assert_eq!(serde_json::to_value(&owner).unwrap(),ordinary);assert_eq!(serde_json::to_value(&cloned).unwrap(),ordinary);
        let mut owner=NativeDocument::read(serde_json::to_vec(&owner).unwrap().as_slice()).unwrap();owner.with_world(|w|assert!(policy::errors(w).is_empty())).unwrap();crate::util::canonicalize_in_place(&mut ordinary);assert_eq!(serde_json::to_value(&owner).unwrap(),ordinary);
    }
    #[test]fn changed_archived_actual_source_refuses_under_warmed_owner_proofs(){
        use crate::{native_document::NativeDocument,validation_profile::{Report,Phase}};
        let(mut w,mut b,intent,source)=prepared();revoke_in(&mut w,&mut b,&intent,source).unwrap();w["setting_history"]["events"]=json!([]);
        let arc=&mut w["setting_history"]["chronicle"];let mut rows=Vec::new();for block in array(&arc["blocks"]){rows.extend(crate::codec::decode(block,64).unwrap());}rows.extend(array(&arc["tail"]).iter().cloned());
        arc["blocks"]=json!([]);arc["tail"]=json!([]);arc["tail_bytes"]=json!(0);arc["index"]=json!({});for(position,row)in rows.iter().enumerate(){arc["blocks"].as_array_mut().unwrap().push(crate::codec::pack(&[row.clone()]).unwrap());arc["index"][row["id"].as_i64().unwrap().to_string()]=json!(position);}
        let mut owner=NativeDocument::read(serde_json::to_vec(&w).unwrap().as_slice()).unwrap();// Enter the same private proof scope used by native aid readers. No
        // serialized validity or foreign-owner cache is supplied by the test.
        owner.with_world(|w|crate::native_document::with_aid_history_proofs(w,||b.public_needs(w,11))).unwrap().unwrap();
        let mut report=Report::new(true);owner.with_world(|w|report.measure(Phase::Checkpoint,||crate::native_document::with_aid_history_proofs(w,||b.public_needs(w,11)))).unwrap().unwrap().unwrap();assert!(crate::util::i(&report.finish()["phases"]["checkpoint"]["counters"]["archive.reused_blocks"])>0);
        owner.with_world(|w|{let blocks=w["setting_history"]["chronicle"]["blocks"].as_array_mut().unwrap();let mut changed=false;for block in blocks{let mut rows=crate::codec::decode(block,64).unwrap();if rows[0]["id"]==source{rows[0]["data"]["future_extension"]=json!("changed");*block=crate::codec::pack(&rows).unwrap();changed=true;}}assert!(changed);}).unwrap();
        assert!(owner.with_world(|w|crate::native_document::with_aid_history_proofs(w,||b.public_needs(w,11))).unwrap().is_err());let ordinary=serde_json::to_value(&owner).unwrap();assert!(crate::history::validate(&ordinary["setting_history"],11*crate::DAY).is_empty());assert!(b.public_needs(&ordinary,11).is_err());
    }
}
