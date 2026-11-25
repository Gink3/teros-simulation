//! Public message references in independently chosen, finite aid offers.
//! An offered response is not acceptance, delivered food or a fulfilled need.
use super::*;
use crate::residents::food_aid::{self,Terms,offers};
pub const RESPOND:&str="food_aid_respond";
pub const RESPONSE_MODEL:&str="household_food_request_response_v1";
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResponseLink{pub model:String,pub heard:HeardNeed}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfferedResponse{
    pub heard:HeardNeed,pub offer_receipt:i64,pub offered_day:i64,pub donor:String,pub quantity:i64,
}
impl ResponseLink{
    pub(crate) fn new(heard:HeardNeed)->Self{Self{model:RESPONSE_MODEL.into(),heard}}
    fn check(&self,t:&Terms,d:&Value)->Result<(),Error>{
        self.heard.check_shape().map_err(Error::Contact)?;let h=&self.heard;let n=&h.publication.need;
        if self.model!=RESPONSE_MODEL||s(&d["chosen"])!=RESPOND||d["action"]!=RESPOND||d["actor_id"]!=h.listener
            ||t.author!=h.listener||t.world!=n.world||t.recipient!=n.household||t.chunk!=n.chunk
            ||t.offered_day<h.heard_day||t.offered_day>n.expires_day{return Err(Error::Proof);}Ok(())
    }
}
pub(crate) fn check_response_choice(t:&Terms,d:&Value)->Result<Option<ResponseLink>,Error>{
    let raw=d["food_aid_context"].get("food_request_response");
    if s(&d["chosen"])!=RESPOND{if raw.is_some(){return Err(Error::Proof);}return Ok(None);}
    let link:ResponseLink=serde_json::from_value(raw.ok_or(Error::Proof)?.clone()).map_err(|_|Error::Proof)?;
    link.check(t,d)?;Ok(Some(link))
}
/// Bind to three actual durable receipts: hearing, original publication and
/// the original named request choice. No live inventory or synthetic message.
pub(crate) fn check_response_source(history:&Value,link:&ResponseLink)->Result<(),Error>{
    if link.model!=RESPONSE_MODEL{return Err(Error::Proof);}
    let h=&link.heard;h.check_shape().map_err(Error::Contact)?;
    if history["world"]!=h.publication.need.world{return Err(Error::Frame);}
    let heard=offers::request_source_row(history,h.receipt).map_err(|_|Error::Source)?;
    let Change::Hear(communication)=envelope(&heard)?.change else{return Err(Error::Source);};
    if communication.public_view(h.receipt)!=*h{return Err(Error::Source);}
    let published=offers::request_source_row(history,h.publication.receipt).map_err(|_|Error::Source)?;
    let Change::Open(opening)=envelope(&published)?.change else{return Err(Error::Source);};
    if opening.need!=h.publication.need{return Err(Error::Source);}
    let selected:communication::Contact=serde_json::from_value(opening.evidence.intent.decision["food_request_context"]["contact"].clone()).map_err(|_|Error::Source)?;
    if selected!=communication.contact{return Err(Error::Source);}
    let captured=&opening.evidence.decision_receipt;
    let original=offers::request_source_row(history,captured["id"].as_i64().ok_or(Error::Source)?).map_err(|_|Error::Source)?;
    if !source_equal(&original,captured){return Err(Error::Source);}Ok(())
}
pub(crate) fn is_response_attempt(row:&Value)->bool{
    row["data"]["food_aid_attempt"]==food_aid::MODEL&&row["data"]["decision"]["chosen"]==RESPOND
}
pub(crate) fn check_response_attempt_source(history:&Value,row:&Value)->Result<(),Error>{
    if !is_response_attempt(row)||!offers::event_valid(row){return Err(Error::Proof);}
    let d=&row["data"]["decision"];let terms:Terms=serde_json::from_value(d["food_aid_context"]["terms"].clone()).map_err(|_|Error::Proof)?;
    let link=check_response_choice(&terms,d)?.ok_or(Error::Proof)?;check_response_source(history,&link)
}
pub(crate) fn is_response_row(row:&Value)->bool{
    row["data"]["household_food_aid"]==food_aid::MODEL&&row["kind"]=="food_aid_opened"
        &&row["data"]["aid_event"]["change"]["facts"]["evidence"]["decision"]["chosen"]==RESPOND
}
/// Cold proposal check from actual history. Historical financial offer readers
/// keep using the original source joins: published offers outlive a request.
pub(in crate::residents::food_aid) fn response_current_from_history(history:&Value,link:&ResponseLink,day:i64)->Result<bool,Error>{
    history["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    let baseline=if let Some(declaration)=history.get("food_requests_model"){
        serde_json::from_value(declaration["baseline"].clone()).map_err(|_|Error::Proof)?
    }else{Baseline{version:1,world:s(&history["world"]).into(),day:0,sequence:0}};
    let book=replay(history,&baseline,day)?;book.response_current(s(&history["world"]),link,day)
}
impl Book{
    pub(in crate::residents::food_aid) fn response_current(&self,world:&str,link:&ResponseLink,day:i64)->Result<bool,Error>{
        if link.model!=RESPONSE_MODEL{return Err(Error::Proof);}link.heard.check_shape().map_err(Error::Contact)?;
        Ok(self.unanswered(world,&link.heard.listener,day)?.contains(&link.heard))
    }

    pub(in crate::residents::food_aid::requests) fn unanswered(&self,world:&str,actor:&str,day:i64)->Result<Vec<HeardNeed>,Error>{
        if self.baseline.world!=world||day<self.last_day{return Err(Error::Frame);}
        Ok(self.heard.get(actor).into_iter().flat_map(|rows|rows.values()).filter(|k|{
            let p=&k.communication.publication;
            day>=k.communication.contact.day&&day<=p.need.expires_day&&!self.offered.contains_key(&p.receipt)
                &&self.active.get(&p.need.household).is_some_and(|a|a.receipt==p.receipt)
        }).map(|k|k.communication.public_view(k.receipt)).collect())
    }
    pub(super) fn apply_response(&mut self,row:&Value,opening:&offers::Opening)->Result<(),Error>{
        let t=&opening.evidence.terms;let d=&opening.evidence.decision;
        let link=check_response_choice(t,d)?.ok_or(Error::Proof)?;let h=&link.heard;
        let id=row["id"].as_i64().ok_or(Error::Proof)?;
        if !is_response_row(row)||id<=self.last_sequence||row["at"].as_i64()!=t.offered_day.checked_mul(crate::DAY)
            ||t.offered_day<self.last_day||t.world!=self.baseline.world||self.offered.contains_key(&h.publication.receipt)
            ||!self.unanswered(&t.world,&h.listener,t.offered_day)?.contains(h){return Err(Error::Proof);}
        self.offered.insert(h.publication.receipt,OfferedResponse{heard:h.clone(),offer_receipt:id,offered_day:t.offered_day,donor:t.donor.clone(),quantity:t.quantity});
        self.last_sequence=id;self.last_day=t.offered_day;Ok(())
    }
    /// Offers actually made in response, not currently available stock or
    /// fulfilled needs. Cold current-world validation still replays real rows.
    pub fn offered_responses(&self,world:&Value,day:i64)->Result<Vec<OfferedResponse>,Error>{
        self.check_current(world,day)?;Ok(self.offered.values().filter(|o|day<=o.heard.publication.need.expires_day).cloned().collect())
    }
}

#[cfg(test)]mod tests{
    use super::*;
    use crate::residents::food_aid::{choices::{self,tests as aid},requests::choices::tests as choice};
    fn ready()->(Value,Book){
        let(mut w,b)=choice::fixture();for h in ["donor","recipient"]{w["society"]["frontier"]["parties"][h]["last_day"]=json!(9);}
        w["society"]["people"]["donor/adult"]["weights"]["wait"]=json!(0);
        w["society"]["people"]["donor/adult"]["weights"][RESPOND]=json!(1);
        w["society"]["people"]["recipient/adult"]["weights"]["food_aid_accept"]=json!(1);(w,b)
    }
    fn run(w:&mut Value,b:&mut Book,day:i64){
        w["regional_graph"]["simulation_day"]=json!(day-1);w["regional_graph"]["day_work"]["day"]=json!(day);
        offers::advance_frontier_with_requests(w,day,&aid::rules(),b,&choice::rules()).unwrap();
    }
    fn requested()->(Value,Book){let(mut w,mut b)=ready();run(&mut w,&mut b,10);(w,b)}
    fn low_food_requested()->(Value,Book){
        // Smaller initial endowment BEFORE any simulated day. Re-observe the
        // actual aid baseline; do not invent spoilage or debit a live world.
        let(mut w,mut b)=ready();let work=w["regional_graph"].as_object_mut().unwrap().remove("day_work").unwrap();
        w["society"].as_object_mut().unwrap().remove("food_aid");
        w["society"]["frontier"]["parties"]["donor"]["food"]=json!(8);w["society"]["frontier"]["parties"]["donor"]["ledger"]["initial_food"]=json!(13);
        w["society"]["food_aid"]=json!(offers::Book::at_boundary(&w).unwrap());w["regional_graph"]["day_work"]=work;
        run(&mut w,&mut b,10);(w,b)
    }
    fn prepare_donor(w:&mut Value){
        w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"]["day_work"]["day"]=json!(11);
        w["society"]["frontier"]["parties"]["donor"]["last_day"]=json!(11);
        let plan=w["regional_plan"].clone();let graph=w["regional_graph"].clone();
        crate::residents::frontier_day::patch(&mut w["society"],&plan,&json!([1,1]),11,&graph);
    }
    fn quote(w:&Value,b:&Book)->BTreeMap<String,choices::Opportunity>{
        let aid_book=offers::load(w,11).unwrap();let st=&w["society"];let g=&w["regional_graph"];let index=choices::Index::new(st,g,&aid_book,11).unwrap();let rules=aid::rules();let request_rules=choice::rules();
        choices::Query{index:&index,book:&aid_book,rules:&rules,requests:Some(crate::residents::food_aid::requests::choices::Query{index:index.local(),book:b,rules:&request_rules})}
            .offers(st,g,"donor","donor/adult",&st["frontier"]["patches"]["1,1"],11).unwrap()
    }
    #[test]fn independent_response_acceptance_and_later_meal_conserve_real_food(){
        let(mut w,mut b)=ready();run(&mut w,&mut b,10);
        assert_eq!(w["society"]["decisions"]["world/frontier/donor/day/10"]["chosen"],"rest");assert!(b.offered_responses(&w,10).unwrap().is_empty());
        assert_eq!(b.known_needs(&w,"donor/adult",10).unwrap().len(),1);assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["food"],0);
        let profile=crate::profiling::Session::start().unwrap();run(&mut w,&mut b,11);let measured=profile.finish();
        assert_eq!(measured["counters"]["food_request.book_replays"],2);assert_eq!(measured["counters"]["food_request.pass.response_offers"],1);
        let d=&w["society"]["decisions"]["world/frontier/donor/day/11"];assert_eq!(d["chosen"],RESPOND);assert_eq!(d["options"][RESPOND],1);
        assert_eq!(w["society"]["decisions"]["world/frontier/recipient/day/11"]["chosen"],"food_aid_accept");
        let made=b.offered_responses(&w,11).unwrap();assert_eq!(made.len(),1);assert_eq!(made[0].quantity,2);assert!(made[0].offer_receipt>made[0].heard.receipt);
        assert_eq!(w["society"]["frontier"]["parties"]["donor"]["food"],14);assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["food"],2);
        let transfers=offers::load(&w,11).unwrap().transfers;assert_eq!(transfers["donor"].given,2);assert_eq!(transfers["recipient"].received,2);
        assert_eq!(w["society"]["people"]["recipient/adult"]["reproductive"]["food"]["score"],0);
        run(&mut w,&mut b,12);assert_eq!(w["society"]["people"]["recipient/adult"]["reproductive"]["food"]["score"],100);
        assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["hunger"],0);assert_eq!(w["society"]["frontier"]["parties"]["donor"]["food"],12);assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["food"],0);
        assert!(b.offered_responses(&w,12).unwrap().is_empty());assert!(serde_json::to_value(&b).unwrap().get("offered").is_none());
    }
    #[test]fn hearing_without_willingness_or_own_surplus_creates_no_response(){
        for kind in ["weight","surplus","rest","claimed","moved"]{
            let(mut w,b)=if kind=="surplus"{low_food_requested()}else{requested()};prepare_donor(&mut w);
            match kind{
                "weight"=>w["society"]["people"]["donor/adult"]["weights"][RESPOND]=json!(0),
                "surplus"=>{},
                "rest"=>w["society"]["frontier"]["parties"]["donor"]["fatigue"]=json!(6),
                "claimed"=>{w["society"]["labor"]["day"]=json!(11);w["society"]["labor"]["claims"]["donor/adult"]=json!("other");},
                _=>w["society"]["frontier"]["parties"]["recipient"]["chunk"]=json!([2,1]),
            }
            let before=w.clone();let c=crate::residents::food_aid::requests::choices::preview(&w,"donor",11,&b,&choice::rules(),&aid::rules()).unwrap();
            assert_ne!(c["chosen"],RESPOND,"{kind}");assert_eq!(w,before);
        }
        let(mut w,mut b)=ready();w["society"]["people"]["donor/adult"]["weights"][RESPOND]=json!(0);run(&mut w,&mut b,10);run(&mut w,&mut b,11);
        assert!(b.offered_responses(&w,11).unwrap().is_empty());assert!(offers::load(&w,11).unwrap().transfers.is_empty());assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["food"],0);
    }
    #[test]fn response_quote_uses_only_heard_message_and_public_recipient_facts(){
        let(mut w,b)=requested();prepare_donor(&mut w);let before=quote(&w,&b)[RESPOND].context.clone();
        let aid_book=offers::load(&w,11).unwrap();w["society"]["frontier"]["parties"]["recipient"]["food"]=json!(999999);w["society"]["frontier"]["parties"]["recipient"]["hunger"]=json!(99);w["society"]["frontier"]["parties"]["recipient"]["fatigue"]=json!(99);w["society"]["people"]["recipient/adult"]["weights"]=json!({"private":99});
        // Observer comparison only: private balance tampering is not a valid
        // complete world and is never used to execute a transaction.
        let st=&w["society"];let g=&w["regional_graph"];let index=choices::Index::new(st,g,&aid_book,11).unwrap();let r=aid::rules();let rr=choice::rules();
        let result=choices::Query{index:&index,book:&aid_book,rules:&r,requests:Some(crate::residents::food_aid::requests::choices::Query{index:index.local(),book:&b,rules:&rr})}.offers(st,g,"donor","donor/adult",&st["frontier"]["patches"]["1,1"],11).unwrap();
        assert_eq!(result[RESPOND].context,before);
        let public=serde_json::to_string(&result[RESPOND].context["food_request_response"]).unwrap();for private in ["before_meal","carried_food","consumed_ledger","born_day"]{assert!(!public.contains(private));}
        assert!(b.unanswered("world","recipient/adult",11).unwrap().is_empty());
    }
    #[test]fn publication_alone_is_not_response_knowledge_and_a_real_hearing_enables_choice(){
        let(mut w,mut b)=choice::fixture();w["society"]["people"]["donor/adult"]["weights"]["wait"]=json!(0);w["society"]["people"]["donor/adult"]["weights"][RESPOND]=json!(1);
        let c=crate::residents::food_aid::requests::choices::preview(&w,"recipient",10,&b,&choice::rules(),&aid::rules()).unwrap();assert_eq!(c["chosen"],super::super::ACTION);
        let action=aid::remember_and_eat(&mut w,"recipient",&c);
        let intent=Intent{request:serde_json::from_value(c["food_request_context"]["request"].clone()).unwrap(),decision:w["society"]["decisions"][&action].clone()};
        let parent=array(&w["setting_history"]["events"]).iter().find(|row|row["domain"]=="decision"&&row["data"]["action_id"]==action).unwrap()["id"].as_i64().unwrap();
        let publication=publish_in(&mut w,&mut b,&intent,parent).unwrap();assert_eq!(b.public_needs(&w,10).unwrap().len(),1);assert!(b.known_needs(&w,"donor/adult",10).unwrap().is_empty());
        let before=w.clone();let c=crate::residents::food_aid::requests::choices::preview(&w,"donor",10,&b,&choice::rules(),&aid::rules()).unwrap();assert_ne!(c["chosen"],RESPOND);assert_eq!(w,before);
        communicate_in(&mut w,&mut b,publication,"donor/adult",10).unwrap();
        let c=crate::residents::food_aid::requests::choices::preview(&w,"donor",10,&b,&choice::rules(),&aid::rules()).unwrap();assert_eq!(c["chosen"],RESPOND);
    }
    #[test]fn mixed_personal_preferences_keep_response_voluntary_and_do_not_mutate_counters(){
        let(mut w,b)=requested();prepare_donor(&mut w);w["society"]["people"]["donor/adult"]["weights"]["wait"]=json!(1);
        let mut selected=std::collections::BTreeSet::new();
        for counter in 1..65{w["society"]["people"]["donor/adult"]["decision_counter"]=json!(counter);let before=w.clone();let c=crate::residents::food_aid::requests::choices::preview(&w,"donor",11,&b,&choice::rules(),&aid::rules()).unwrap();selected.insert(s(&c["chosen"]).to_owned());assert_eq!(w,before);}
        assert!(selected.contains(RESPOND));assert!(selected.iter().any(|s|s!=RESPOND));
    }
    #[test]fn malformed_personal_weights_or_hearing_links_refuse_without_mutation(){
        let(mut w,b)=requested();prepare_donor(&mut w);w["society"]["people"]["donor/adult"]["weights"][RESPOND]=json!(-1);let before=w.clone();assert!(crate::residents::food_aid::requests::choices::preview(&w,"donor",11,&b,&choice::rules(),&aid::rules()).is_err());assert_eq!(w,before);
        let mut link=ResponseLink::new(b.known_needs(&w,"donor/adult",11).unwrap()[0].clone());assert!(check_response_source(&w["setting_history"],&link).is_ok());
        link.heard.receipt+=1;let before=w.clone();assert!(check_response_source(&w["setting_history"],&link).is_err());assert_eq!(w,before);
        let mut other=w.clone();other["setting_history"]["world"]=json!("other");assert!(check_response_source(&other["setting_history"],&link).is_err());
    }
    #[test]fn response_refusal_preserves_existing_lease_and_does_not_mark_an_offer_made(){
        let(mut w,mut b)=requested();let action="world/frontier/donor/day/11";w["regional_graph"]["action_day"]=json!(11);w["regional_graph"]["committed_actions"][action]=json!(0);run(&mut w,&mut b,11);
        assert_eq!(w["regional_graph"]["committed_actions"][action],0);assert!(b.offered_responses(&w,11).unwrap().is_empty());assert!(offers::load(&w,11).unwrap().transfers.is_empty());
        let row=crate::chronicle::rows(&w["setting_history"]).unwrap().into_iter().find(is_response_attempt).unwrap();assert_eq!(row["data"]["effects"]["reason"],"Action(\"duplicate_action\")");assert!(check_response_attempt_source(&w["setting_history"],&row).is_ok());
    }
    #[test]fn unaccepted_responses_can_be_revoked_or_expire_without_food_delivery(){
        for revoke in [true,false]{
            let(mut w,mut b)=ready();w["society"]["people"]["recipient/adult"]["weights"]["food_aid_accept"]=json!(0);
            w["society"]["people"]["donor/adult"]["weights"]["food_aid_revoke"]=json!(if revoke{1}else{0});
            run(&mut w,&mut b,10);run(&mut w,&mut b,11);assert_eq!(b.offered_responses(&w,11).unwrap().len(),1);
            assert!(offers::load(&w,11).unwrap().active.contains_key("donor"));assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["food"],0);
            run(&mut w,&mut b,12);run(&mut w,&mut b,13);
            let aid=offers::load(&w,13).unwrap();assert!(aid.active.is_empty());assert!(aid.transfers.is_empty());
            let expected=if revoke{"food_aid_revoked"}else{"food_aid_expired"};assert!(crate::chronicle::rows(&w["setting_history"]).unwrap().iter().any(|row|row["kind"]==expected));
            assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["ledger"].get("aid_received_food"),None);
        }
    }
    #[test]fn archived_actual_hearing_sources_cannot_be_replaced_by_copied_link_claims(){
        use crate::{native_document::NativeDocument,validation_profile::{Report,Phase}};
        for refused in [false,true]{
            let(mut w,mut b)=requested();
            if refused{w["regional_graph"]["action_day"]=json!(11);w["regional_graph"]["committed_actions"]["world/frontier/donor/day/11"]=json!(0);}
            run(&mut w,&mut b,11);assert_eq!(b.offered_responses(&w,11).unwrap().len(),if refused{0}else{1});
            // Repartition only real already-durable receipts, preserving their
            // source evidence, IDs, actors and every recent/unarchived row.
            let arc=&mut w["setting_history"]["chronicle"];let mut rows=Vec::new();
            for block in array(&arc["blocks"]){rows.extend(crate::codec::decode(block,64).unwrap());}rows.extend(array(&arc["tail"]).iter().cloned());
            arc["blocks"]=json!([]);arc["tail"]=json!([]);arc["tail_bytes"]=json!(0);arc["index"]=json!({});
            for(position,row)in rows.iter().enumerate(){arc["blocks"].as_array_mut().unwrap().push(crate::codec::pack(&[row.clone()]).unwrap());arc["index"][row["id"].as_i64().unwrap().to_string()]=json!(position);}
            let mut owner=NativeDocument::read(serde_json::to_vec(&w).unwrap().as_slice()).unwrap();
            owner.with_world(|w|offers::load(w,11)).unwrap().unwrap();
            let mut report=Report::new(true);owner.with_world(|w|report.measure(Phase::Checkpoint,||offers::load(w,11))).unwrap().unwrap().unwrap();
            assert!(crate::util::i(&report.finish()["phases"]["checkpoint"]["counters"]["archive.reused_blocks"])>0);
            owner.with_world(|w|{
                let blocks=w["setting_history"]["chronicle"]["blocks"].as_array_mut().unwrap();let mut changed=false;
                for block in blocks{
                    let mut rows=crate::codec::decode(block,64).unwrap();
                    if rows[0]["kind"]=="food_request_heard"{rows[0]["data"]["request_event"]["change"]["value"]["contact"]["member"]["name"]=json!("Other");*block=crate::codec::pack(&rows).unwrap();changed=true;}
                }assert!(changed);
            }).unwrap();
            assert!(owner.with_world(|w|offers::load(w,11)).unwrap().is_err(),"refused={refused}");
            let ordinary=serde_json::to_value(&owner).unwrap();
            assert!(crate::history::validate(&ordinary["setting_history"],11*crate::DAY).is_empty());
            assert!(offers::load(&ordinary,11).is_err());assert!(b.offered_responses(&ordinary,11).is_err());
        }
    }
    #[test]fn complete_native_census_reload_clone_and_response_history_match_ordinary(){
        use crate::native_document::NativeDocument;
        let(mut ordinary,mut a)=ready();ordinary["regional_plan"]["dimensions"]=json!([512,512]);crate::history::sample(&mut ordinary,9);
        let mut native=NativeDocument::read(serde_json::to_vec(&ordinary).unwrap().as_slice()).unwrap();crate::util::canonicalize_in_place(&mut ordinary);let mut b=a.clone();
        run(&mut ordinary,&mut a,10);crate::history::sample(&mut ordinary,10);native.with_world(|w|{run(w,&mut b,10);crate::history::sample(w,10);}).unwrap();
        let mut native=NativeDocument::read(serde_json::to_vec(&native).unwrap().as_slice()).unwrap();crate::util::canonicalize_in_place(&mut ordinary);let mut cloned=native.clone();let mut c=b.clone();
        for day in [11,12]{run(&mut ordinary,&mut a,day);crate::history::sample(&mut ordinary,day);
            for(owner,book)in [(&mut native,&mut b),(&mut cloned,&mut c)]{owner.with_world(|w|{assert_eq!(array(&w["setting_history"]["snapshots"]).len(),1);run(w,book,day);crate::history::sample(w,day);offers::load(w,day).unwrap();}).unwrap();}
            assert_eq!(a,b);assert_eq!(a,c);assert_eq!(serde_json::to_value(&native).unwrap(),ordinary);assert_eq!(serde_json::to_value(&cloned).unwrap(),ordinary);
        }
        assert_eq!(array(&ordinary["setting_history"]["snapshots"]).len(),4);
        // Full component frontier days/samples, not policy-enabled scheduler
        // jobs, partial checkpoints, a naturally generated world or annual run.
    }
}
