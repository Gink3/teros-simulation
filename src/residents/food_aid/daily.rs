//! Explicit entered frontier-pass component. Activation/scheduler dispatch and
//! complete refusal/feature acceptance remain separate from this adapter.
use super::*;
use crate::residents::food_aid::{choices::{self,Rules},requests};

fn expected_refusal(e:&Error)->bool{
    match e{
        Error::RequestUnavailable|Error::Refused(_)|Error::Unknown|Error::AlreadyOpen|Error::Reopened|Error::Decision|Error::Meal|Error::Work=>true,
        Error::Action(reason)=>["duplicate_action","action_capacity"].contains(&reason.as_str()),
        _=>false,
    }
}
pub(crate) struct DailyPass<'a>{
    book:&'a mut Book,failed:&'a mut bool,owner:usize,day:i64,rules:Rules,index:Option<choices::Index>,requests:Option<requests::book::Pass<'a>>,
}
impl DailyPass<'_>{
    pub(crate) fn expire_due(&mut self,world:&mut Value)->Result<(),String>{
        if let Some(requests)=&mut self.requests{requests.expire(world)?;}
        let (result,failed)={
            let mut entered=self.entered(world).map_err(|e|format!("food_aid_daily:{e:?}"))?;
            let due:Vec<_>=entered.book.active.iter().filter(|(_,a)|entered.day>a.opening.evidence.terms.expires_day).map(|(id,_)|id.clone()).collect();
            let result=due.into_iter().try_for_each(|donor|entered.expire(&donor).map(|_|()));
            (result,entered.failed)
        };
        *self.failed|=failed;result.map_err(|e|format!("food_aid_daily:{e:?}"))
    }
    pub(crate) fn attach(&mut self,state:&Value,graph:&Value)->Result<(),String>{
        self.index=Some(choices::Index::new(state,graph,self.book,self.day)?);Ok(())
    }
    pub(crate) fn query(&self)->choices::Query<'_>{
        choices::Query{index:self.index.as_ref().expect("Entered frontier index"),book:self.book,rules:&self.rules,requests:self.requests.as_ref().map(|p|p.query(self.index.as_ref().expect("Entered frontier index").local()))}
    }
    pub(crate) fn refresh(&mut self,id:&str,party:&Value)->Result<(),String>{
        self.index.as_mut().ok_or("Missing frontier food aid index")?.update_party(id,party)
    }
    fn entered<'a>(&'a mut self,world:&'a mut Value)->Result<Session<'a>,Error>{
        if world as *mut Value as usize!=self.owner{return Err(Error::Frame);}
        if *self.failed{return Err(Error::History);}
        Ok(Session{world,book:BookSlot::Borrowed(self.book),request_view:self.requests.as_ref().map(|p|p.response_book()),day:self.day,failed:false})
    }
    pub(crate) fn remember_request(&mut self,world:&mut Value,action:&str)->Result<(),String>{
        self.requests.as_mut().ok_or("Food request choice without entered request pass")?.remember(world,action)
    }
    pub(crate) fn execute(&mut self,world:&mut Value,action:&str)->Result<Value,String>{
        if [requests::ACTION,requests::retraction::ACTION].contains(&s(&world["society"]["decisions"][action]["chosen"])){
            return self.requests.as_mut().ok_or("Food request action without entered request pass")?.execute(world,action);
        }
        let d=world["society"]["decisions"][action].clone();
        let donor=s(&d["food_aid_context"]["terms"]["donor"]).to_owned();let kind=s(&d["chosen"]).to_owned();
        let (result,failed)={
            let mut entered=self.entered(world).map_err(|e|format!("food_aid_daily:{e:?}"))?;
            let result=entered.execute(action);(result,entered.failed)
        };
        *self.failed|=failed;
        match result{
            Ok(id)=>{
                if kind==requests::book::RESPOND{
                    self.requests.as_mut().ok_or("Response without entered request pass")?.observe_response(world,id)?;
                }
                self.index.as_mut().ok_or("Missing frontier food aid index")?.update_offer(self.book,&donor);
                Ok(json!({"outcome":kind,"labor":1,"food_transferred":if kind=="food_aid_accept"{i(&d["food_aid_context"]["terms"]["quantity"])}else{0},"aid_receipt":id}))
            }
            // The actual choice remains authoritative even when its current
            // conditional terms can no longer execute. This is not free work.
            Err(e) if !failed && expected_refusal(&e)=>{
                let effects=json!({"outcome":"food_aid_unavailable","reason":format!("{e:?}"),"labor":0,"food_transferred":0});
                let subject=s(&d["group_id"]);let next=world["setting_history"]["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or("Food aid refusal sequence overflow")?;
                if world["setting_history"].get("food_aid_model").is_none(){world["setting_history"]["food_aid_model"]=self.book.declaration();}
                let receipt=crate::history::record(world,"frontier","food_aid_unavailable",subject,
                    json!({"action_id":action,"effects":effects,"food_aid_attempt":MODEL,"decision":d}),self.day,&format!("decision/{action}"),
                    world["society"]["frontier"]["parties"][subject]["chunk"].clone());
                if receipt!=next{*self.failed=true;return Err("Food aid refusal publication failed".into());}
                // Never replace a pre-existing lease or claim failed work.
                Ok(effects)
            }
            Err(e)=>Err(format!("food_aid_daily:{e:?}")),
        }
    }
}
/// Run the actual complete frontier daily loop from an explicitly entered
/// phase20 boundary, with one validated aid book and refreshed local index.
/// This component does not install policy, advance clocks or enable scheduler
/// support; ordinary scheduler/direct advance guards remain in place.
pub fn advance_frontier(world:&mut Value,day:i64,rules:&Rules)->Result<(),String>{
    rules.check()?;
    let mut session=Session::begin(world,day).map_err(|e|format!("food_aid_daily:{e:?}"))?;
    if session.book.policy.as_ref().is_some_and(|policy|policy.rules!=*rules){return Err("food_aid_policy:saved_rules_are_immutable".into());}
    let owner=session.world as *mut Value as usize;
    let result={
        let mut pass=DailyPass{book:&mut session.book,failed:&mut session.failed,owner,day,rules:rules.clone(),index:None,requests:None};
        crate::residents::frontier_day::advance_with_aid(session.world,day,&mut pass)
    };
    result?;session.finish().map_err(|e|format!("food_aid_daily:{e:?}"))
}

/// Explicit library integration of request choices into the real daily loop.
/// Caller owns/persists the request book with the complete NativeDocument.
/// This does not install a world policy, CLI flag or persist the request book.
pub fn advance_frontier_with_requests(world:&mut Value,day:i64,rules:&Rules,book:&mut requests::book::Book,request_rules:&requests::choices::Rules)->Result<(),String>{
    rules.check()?;
    let mut requests=requests::book::Pass::begin(world,book,day,request_rules)?;
    let mut session=Session::begin(world,day).map_err(|e|format!("food_aid_daily:{e:?}"))?;
    if session.book.policy.as_ref().is_some_and(|p|p.rules!=*rules){return Err("food_aid_policy:saved_rules_are_immutable".into());}
    let owner=session.world as *mut Value as usize;
    {
        let mut pass=DailyPass{book:&mut session.book,failed:&mut session.failed,owner,day,rules:rules.clone(),index:None,requests:Some(requests)};
        crate::residents::frontier_day::advance_with_aid(session.world,day,&mut pass)?;
        requests=pass.requests.take().expect("Entered request pass");
    }
    requests.finish(session.world)?;session.finish().map_err(|e|format!("food_aid_daily:{e:?}"))
}

// A refusal is a retained named attempt, never an offer or transfer. Validate
// its version/choice/terms/attribution/zero effects; it does not certify current
// permissions or make a historical balance available to a later action.
pub(crate) fn attempt_valid(row:&Value)->bool{
    if row["data"]["food_aid_attempt"]!=MODEL||row["data"].get("household_food_aid").is_some()
        ||row["domain"]!="frontier"||row["kind"]!="food_aid_unavailable"{return false;}
    let d=&row["data"]["decision"];let effects=&row["data"]["effects"];let kind=s(&d["chosen"]);let actor=s(&d["actor_id"]);
    let Ok(t)=serde_json::from_value::<Terms>(d["food_aid_context"]["terms"].clone())else{return false;};
    if t.check_shape().is_err()||!crate::chronicle::decision_proof(d,i(&row["at"]))
        ||d["day"].as_i64().and_then(|day|day.checked_mul(crate::DAY))!=row["at"].as_i64()
        ||i(&d["day"])<t.offered_day||(["food_aid_offer",requests::book::RESPOND].contains(&kind)&&d["day"]!=t.offered_day)
        ||d["id"]!=format!("{}/frontier/{}/day/{}",t.world,s(&d["group_id"]),i(&d["day"]))
        ||d["action"]!=kind||d["accepted"]!=true||!["food_aid_offer","food_aid_accept","food_aid_revoke",requests::book::RESPOND].contains(&kind)
        ||d["member_ids"]!=json!([actor])||s(&d["actor_name"]).is_empty()||s(&d["group_name"]).is_empty()
        ||!d["options"].as_object().is_some_and(|options|!options.is_empty()&&options.iter().all(|(k,v)|!k.is_empty()&&v.as_i64().is_some_and(|n|n>=0)))
        ||!d["options"][kind].as_i64().is_some_and(|n|n>0)
        ||s(&d["group_id"])!=if kind=="food_aid_accept"{t.recipient.as_str()}else{t.donor.as_str()}
        ||row["subject"]!=d["group_id"]||row["data"]["action_id"]!=d["id"]||row["cause"]!=format!("decision/{}",s(&d["id"]))
        ||row["data"]["attribution"]!=json!({"actor_id":d["actor_id"],"actor_name":d["actor_name"],"group_id":d["group_id"],"group_name":d["group_name"]})
        ||effects.as_object().map(|o|o.len())!=Some(4)||effects["outcome"]!="food_aid_unavailable"
        ||effects["labor"]!=0||effects["food_transferred"]!=0{return false;}
    if requests::book::check_response_choice(&t,d).is_err(){return false;}
    if (kind=="food_aid_accept"&&!t.recipient_contacts.iter().any(|id|id==actor))||(kind!="food_aid_accept"&&actor!=t.author){return false;}
    let reason=s(&effects["reason"]);
    ["Unknown","AlreadyOpen","Reopened","Decision","Meal","Work","Action(\"duplicate_action\")","Action(\"action_capacity\")"].contains(&reason)
        ||["Frame","Household","Roster","Actor","Locality","Travel","Rest","Labor","Terms","Expired","Food","Overflow"]
            .iter().any(|name|reason==format!("Refused({name})"))
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::residents::food_aid::{choices::tests as choice,offers};
    fn weights(w:&mut Value,h:&str,kind:&str){
        w["society"]["people"][format!("{h}/adult")]["weights"]=json!({kind:1,"work":0,"wait":0,"travel":0,"construction":0,"settle":0});
    }
    fn world()->Value{
        let mut w=choice::world();
        for h in ["donor","recipient"]{w["society"]["frontier"]["parties"][h]["last_day"]=json!(9);}
        weights(&mut w,"donor","food_aid_offer");weights(&mut w,"recipient","food_aid_accept");w
    }
    #[test]fn actual_daily_loop_chooses_pays_transfers_and_feeds_a_later_meal_with_one_session(){
        let mut w=world();let profile=crate::profiling::Session::start().unwrap();advance_frontier(&mut w,10,&choice::rules()).unwrap();
        let p=profile.finish();assert_eq!(p["counters"]["food_aid.load.calls"],1);assert_eq!(p["counters"]["food_aid.session.begins"],1);
        assert_eq!(p["counters"]["food_aid.choice.index_builds"],1);assert_eq!(p["counters"]["food_aid.session.incremental_writes"],2);
        let parties=&w["society"]["frontier"]["parties"];assert_eq!(parties["donor"]["food"],16);assert_eq!(parties["recipient"]["food"],2);
        for h in ["donor","recipient"]{
            assert_eq!(parties[h]["ledger"]["labor"],1);assert_eq!(parties[h]["fatigue"],1);
            assert_eq!(w["society"]["people"][format!("{h}/adult")]["decision_counter"],1);
        }
        assert_eq!(w["society"]["people"]["recipient/adult"]["reproductive"]["food"]["score"],0);
        let d=&w["society"]["decisions"]["world/frontier/donor/day/10"];assert_eq!(d["chosen"],"food_aid_offer");
        let r=&w["society"]["decisions"]["world/frontier/recipient/day/10"];assert_eq!(r["chosen"],"food_aid_accept");
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();
        assert_eq!(rows.iter().filter(|r|r["kind"]=="food_aid_opened").count(),1);
        assert_eq!(rows.iter().filter(|r|r["kind"]=="food_aid_accepted").count(),1);
        // Ordinary work retains its own lease; no duplicate generic effect
        // overwrites either completed action with a new receipt.
        let work=rows.iter().find(|r|r["kind"]=="food_aid_offered").unwrap();
        assert_eq!(w["regional_graph"]["committed_actions"]["world/frontier/donor/day/10"],work["id"]);
        let accepted=rows.iter().find(|r|r["kind"]=="food_aid_accepted").unwrap();
        assert_eq!(w["regional_graph"]["committed_actions"]["world/frontier/recipient/day/10"],accepted["id"]);
        assert!(offers::load(&w,10).unwrap().active.is_empty());
        w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"]["day_work"]["day"]=json!(11);
        advance_frontier(&mut w,11,&choice::rules()).unwrap();
        assert_eq!(w["society"]["people"]["recipient/adult"]["reproductive"]["food"]["score"],100);offers::load(&w,11).unwrap();
    }
    fn failed_relief()->Value{
        let rules=Rules{offered_meals:7,retained_meals:2,offer_days:1};let mut w=choice::opened_with_rules(&rules);
        crate::residents::frontier_day::consume_meal_for_aid_test(&mut w,"recipient",10,"waiting_meal");
        w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"]["day_work"]["day"]=json!(11);
        w["society"]["people"]["donor/adult"]["weights"]=json!({"work":0,"wait":1,"travel":0,"construction":0,"settle":0,"food_aid_offer":0,"food_aid_accept":0,"food_aid_revoke":0});
        weights(&mut w,"recipient","food_aid_accept");
        advance_frontier(&mut w,11,&rules).unwrap();w
    }
    #[test]fn actual_donor_meal_can_invalidate_communicated_aid_without_aborting_the_pass(){
        let w=failed_relief();let book=offers::load(&w,11).unwrap();assert!(book.active.contains_key("donor"));assert!(book.transfers.is_empty());
        assert_eq!(w["society"]["frontier"]["parties"]["donor"]["food"],16);
        assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["food"],0);
        assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["ledger"]["labor"],0);
        assert!(w["regional_graph"]["committed_actions"].get("world/frontier/recipient/day/11").is_none());
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let attempt=rows.iter().find(|r|r["data"].get("food_aid_attempt").is_some()).unwrap();
        assert!(attempt_valid(attempt));assert_eq!(attempt["data"]["effects"]["reason"],"Refused(Food)");
        assert_eq!(attempt["data"]["attribution"]["actor_id"],"recipient/adult");assert!(crate::chronicle::major(attempt));
        assert!(w["setting_history"]["chronicle"]["index"].get(i(&attempt["id"]).to_string()).is_some());
    }
    #[test]fn failed_relief_is_retained_and_validated_without_the_recent_ring_or_current_choices(){
        let mut w=failed_relief();let expected=offers::load(&w,11).unwrap();
        let durable:Vec<_>=crate::chronicle::rows(&w["setting_history"]).unwrap().into_iter()
            .filter(|row|w["setting_history"]["chronicle"]["index"].get(i(&row["id"]).to_string()).is_some()).collect();
        assert!(durable.len()<=64);let archive=&mut w["setting_history"]["chronicle"];
        archive["blocks"]=json!([crate::codec::pack(&durable).unwrap()]);archive["tail"]=json!([]);archive["tail_bytes"]=json!(0);
        for row in &durable{archive["index"][i(&row["id"]).to_string()]=json!(0);}
        w["setting_history"]["events"]=json!([]);w["society"]["decisions"]=json!({});
        let restored:Value=serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();assert_eq!(offers::load(&restored,11).unwrap(),expected);
        let rows=crate::chronicle::rows(&restored["setting_history"]).unwrap();assert_eq!(rows.iter().filter(|r|r["data"]["food_aid_attempt"]==MODEL).count(),1);
    }
    #[test]fn refusal_rows_cannot_claim_work_transfer_or_other_names_and_legacy_labels_stay_legacy(){
        let w=failed_relief();let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let row=rows.iter().find(|r|r["data"].get("food_aid_attempt").is_some()).unwrap();
        for kind in ["quantity","labor","actor","choice","version","reason","cause","subject","foreign_id"]{
            let mut r=row.clone();match kind{
                "quantity"=>r["data"]["effects"]["food_transferred"]=json!(10),"labor"=>r["data"]["effects"]["labor"]=json!(1),
                "actor"=>r["data"]["attribution"]["actor_id"]=json!("donor/adult"),"choice"=>r["data"]["decision"]["options"]["food_aid_accept"]=json!(0),
                "version"=>r["data"]["food_aid_attempt"]=json!("future"),"reason"=>r["data"]["effects"]["reason"]=json!("anything"),
                "cause"=>r["cause"]=json!("calendar"),"foreign_id"=>{let id="foreign/frontier/recipient/day/11";r["data"]["decision"]["id"]=json!(id);r["data"]["action_id"]=json!(id);r["cause"]=json!(format!("decision/{id}"));},_=>r["subject"]=json!("other"),
            }
            assert!(!offers::event_valid(&r),"{kind}");
        }
        let mut legacy=row.clone();legacy["data"].as_object_mut().unwrap().remove("food_aid_attempt");
        assert!(offers::event_valid(&legacy));assert!(!crate::chronicle::major(&legacy));
    }
    #[test]fn an_existing_lease_is_not_replaced_by_a_named_refusal_receipt(){
        let mut w=world();let a="world/frontier/donor/day/10";
        w["regional_graph"]["action_day"]=json!(10);w["regional_graph"]["committed_actions"]=json!({a:0});
        weights(&mut w,"recipient","rest");
        advance_frontier(&mut w,10,&choice::rules()).unwrap();assert_eq!(w["regional_graph"]["committed_actions"][a],0);
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let r=rows.iter().find(|r|r["data"]["action_id"]==a&&r["data"].get("food_aid_attempt").is_some()).unwrap();
        assert_eq!(r["data"]["effects"]["reason"],"Action(\"duplicate_action\")");assert!(attempt_valid(r));
        let b=offers::load(&w,10).unwrap();assert!(b.active.is_empty());assert!(b.transfers.is_empty());
    }
    #[test]fn direct_legacy_advance_still_refuses_staged_aid_before_mutating(){
        let mut w=world();let old=w.clone();assert_eq!(crate::residents::frontier_day::advance(&mut w,10),Err("Household food aid execution is not integrated".into()));assert_eq!(w,old);
    }
    #[test]fn invalid_rules_or_model_dependencies_refuse_before_expiring_any_offer(){
        let mut w=choice::opened();w["regional_graph"]["simulation_day"]=json!(11);w["regional_graph"]["day_work"]["day"]=json!(12);
        let old=w.clone();let bad=Rules{offered_meals:0,retained_meals:2,offer_days:1};assert!(advance_frontier(&mut w,12,&bad).is_err());assert_eq!(w,old);
        w["society"]["frontier"]["recovery_planning"]=json!({});let old=w.clone();assert!(advance_frontier(&mut w,12,&choice::rules()).is_err());assert_eq!(w,old);
    }
    #[test]fn a_pass_cannot_be_entered_with_another_world_even_with_identical_json(){
        let(mut w,a)=super::super::tests::selected_offer();let mut other=w.clone();let old=other.clone();
        let mut session=Session::begin(&mut w,10).unwrap();let owner=session.world as *mut Value as usize;
        let mut pass=DailyPass{book:&mut session.book,failed:&mut session.failed,owner,day:10,rules:choice::rules(),index:None,requests:None};
        assert!(pass.execute(&mut other,&a).unwrap_err().contains("Frame"));assert_eq!(other,old);drop(pass);session.finish().unwrap();
    }
    #[test]fn fatal_preflight_restores_all_detached_world_fields(){
        let mut w=world();w["society"]["frontier"]["parties"]["donor"]["ledger"]["labor"]=json!(i64::MAX);
        assert!(advance_frontier(&mut w,10,&choice::rules()).unwrap_err().contains("Overflow"));
        for field in ["society","regional_graph","regional_plan"]{assert!(w[field].is_object(),"{field}");}
        assert_eq!(w["society"]["frontier"]["parties"]["donor"]["food"],18);assert_eq!(w["regional_graph"]["day_work"]["stage"],20);
        assert!(offers::load(&w,10).unwrap().active.is_empty());
    }
    #[test]fn entered_daily_pass_matches_native_reload_and_clone_with_real_older_component_census(){
        use crate::native_document::NativeDocument;
        let mut ordinary=world();ordinary["regional_plan"]["dimensions"]=json!([512,512]);
        crate::history::sample(&mut ordinary,9);
        assert_eq!(crate::history::validate(&ordinary["setting_history"],10*crate::DAY),Vec::<String>::new());
        let mut native=NativeDocument::read(serde_json::to_vec(&ordinary).unwrap().as_slice()).unwrap();
        crate::util::canonicalize_in_place(&mut ordinary);
        advance_frontier(&mut ordinary,10,&choice::rules()).unwrap();crate::history::sample(&mut ordinary,10);
        native.with_world(|w|{advance_frontier(w,10,&choice::rules()).unwrap();crate::history::sample(w,10);}).unwrap();
        assert_eq!(serde_json::to_value(&native).unwrap(),ordinary);
        let bytes=serde_json::to_vec(&native).unwrap();let mut native=NativeDocument::read(bytes.as_slice()).unwrap();
        crate::util::canonicalize_in_place(&mut ordinary);
        native.with_world(|w|{assert_eq!(array(&w["setting_history"]["snapshots"]).len(),1);offers::load(w,10).unwrap();}).unwrap();
        let mut cloned=native.clone();
        ordinary["regional_graph"]["simulation_day"]=json!(10);ordinary["regional_graph"]["day_work"]["day"]=json!(11);
        advance_frontier(&mut ordinary,11,&choice::rules()).unwrap();crate::history::sample(&mut ordinary,11);
        for document in [&mut native,&mut cloned]{
            document.with_world(|w|{
                w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"]["day_work"]["day"]=json!(11);
                advance_frontier(w,11,&choice::rules()).unwrap();crate::history::sample(w,11);offers::load(w,11).unwrap();
            }).unwrap();
        }
        assert_eq!(array(&ordinary["setting_history"]["snapshots"]).len(),3);
        assert_eq!(serde_json::to_value(&native).unwrap(),ordinary);assert_eq!(serde_json::to_value(&cloned).unwrap(),ordinary);
        let reloaded=NativeDocument::read(serde_json::to_vec(&native).unwrap().as_slice()).unwrap();
        crate::util::canonicalize_in_place(&mut ordinary);assert_eq!(serde_json::to_value(&reloaded).unwrap(),ordinary);
        // These are controlled entered phase20 component states and actual
        // samples, not completed scheduler days or a generated annual world.
    }

}
