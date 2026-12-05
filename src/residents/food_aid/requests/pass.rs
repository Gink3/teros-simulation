//! One exclusive frontier pass. The caller cannot mutate the world/book between
//! queries and entered operations; cold replay happens at entry and finish.
use super::*;
use crate::residents::{food_aid::requests::{self,choices::{Query,Rules}},food_context::LocalIndex};
pub(crate) struct Pass<'a>{
    book:&'a mut Book,owner:usize,day:i64,rules:Rules,failed:bool,pending:Option<Pending>,
}
enum Pending{Request(Intent,Value),Retraction(requests::retraction::Intent,Value)}
fn fail(e:Error)->String{format!("food_request_daily:{e:?}")}
impl<'a> Pass<'a>{
    pub(crate) fn begin(world:&Value,book:&'a mut Book,day:i64,rules:&Rules)->Result<Self,String>{
        rules.check()?;frame(world,book,day).map_err(fail)?;
        if rules.contact_scope.is_some()&&requests::policy::saved_rules(world)?.as_ref()!=Some(rules){return Err("Civic contacts require matching saved request activation".into());}
        crate::profiling::counts(||[("food_request.pass.begins",1)]);
        Ok(Self{book,owner:world as *const Value as usize,day,rules:rules.clone(),failed:false,pending:None})
    }
    fn check(&self,world:&Value)->Result<(),Error>{
        if self.owner!=world as *const Value as usize{return Err(Error::Frame);}
        if self.failed||world["rust_execution"].get("error").is_some(){return Err(Error::History);}
        crate::residents::food_aid::frame(&world["society"],&world["regional_graph"],self.day).map_err(|_|Error::Frame)?;
        if world["setting_history"]["world"]!=self.book.baseline.world{return Err(Error::Frame);}Ok(())
    }
    fn poison(&mut self,world:&mut Value,error:Error)->String{
        self.failed=true;world["rust_execution"]["error"]=json!(format!("Food request pass failed: {error:?}"));fail(error)
    }
    pub(in crate::residents::food_aid) fn response_book(&self)->&Book{&*self.book}
    pub(crate) fn query<'q>(&'q self,index:&'q LocalIndex)->Query<'q>{Query{index,book:self.book,rules:&self.rules}}
    /// Capture the real saved choice and actual receipt BEFORE its source meal.
    /// No fabricated decision or inferred post-meal missing receipt is accepted.
    pub(crate) fn remember(&mut self,world:&mut Value,action:&str)->Result<(),String>{
        self.check(world).map_err(fail)?;
        if world["society"]["decisions"][action]["chosen"]==requests::retraction::ACTION{
            if self.pending.is_some(){return Err(self.poison(world,Error::Proof));}
            return match super::withdrawal_pass::prepare(world,self.book,action,self.day){
                Ok((intent,row))=>{self.pending=Some(Pending::Retraction(intent,row));crate::profiling::counts(||[("food_request.pass.withdrawal_choices",1)]);Ok(())},
                Err(e)=>Err(self.poison(world,e)),
            };
        }
        let result=(||->Result<(Intent,Value),Error>{
            if self.pending.is_some(){return Err(Error::Proof);}
            let d=&world["society"]["decisions"][action];
            let request:requests::Draft=serde_json::from_value(d["food_request_context"]["request"].clone()).map_err(|_|Error::Proof)?;
            if request.observed_day!=self.day||self.day.checked_add(self.rules.request_days)!=Some(request.expires_day){return Err(Error::Proof);}
            let intent=requests::bind(world,&request,action).map_err(|_|Error::Proof)?;
            let contact:communication::Contact=serde_json::from_value(d["food_request_context"]["contact"].clone()).map_err(|_|Error::Proof)?;
            let actual=communication::observe(world,&request.household,&request.author,&contact.member.id,self.day).map_err(Error::Contact)?;
            if actual!=contact||!self.book.may_request(&request.world,&request.household,self.day)?{return Err(Error::Proof);}
            let row=array(&world["setting_history"]["events"]).iter().rev().find(|row|row["domain"]=="decision"&&row["data"]["action_id"]==action).ok_or(Error::Source)?.clone();
            meal::check_source(&intent,&row).map_err(Error::Meal)?;Ok((intent,row))
        })();
        match result{Ok(pending)=>{self.pending=Some(Pending::Request(pending.0,pending.1));crate::profiling::counts(||[("food_request.pass.saved_choices",1)]);Ok(())},Err(e)=>Err(self.poison(world,e))}
    }
    pub(crate) fn execute(&mut self,world:&mut Value,action:&str)->Result<Value,String>{
        self.check(world).map_err(fail)?;
        let result=(||->Result<Value,Error>{
            let pending=self.pending.take().ok_or(Error::Proof)?;
            let(intent,source)=match pending{
                Pending::Request(intent,source)=>(intent,source),
                Pending::Retraction(intent,source)=>return super::withdrawal_pass::execute(world,self.book,action,intent,source,self.day),
            };
            if intent.decision["id"]!=action{return Err(Error::Proof);}
            let parent=source["id"].as_i64().ok_or(Error::Source)?;
            match publish_entered(world,self.book,&intent,parent){
                Ok(publication)=>{
                    let listener=s(&intent.decision["food_request_context"]["contact"]["member"]["id"]);
                    let hearing=communicate_entered(world,self.book,publication,listener,self.day)?;
                    Ok(json!({"outcome":requests::ACTION,"labor":1,"food_transferred":0,"request_receipt":publication,"hearing_receipt":hearing}))
                }
                Err(error)=>{
                    let reason=match error{
                        Error::Meal(meal::Error::ChangedHousehold)=>Reason::ChangedHousehold,
                        Error::Meal(meal::Error::Unavailable)=>Reason::Unavailable,
                        Error::Action(ref s)if s=="duplicate_action"=>Reason::DuplicateAction,
                        Error::Action(ref s)if s=="action_capacity"=>Reason::ActionCapacity,
                        other=>return Err(other),
                    };
                    let attempt=Attempt{intent,decision_receipt:source,reason};attempt.check()?;
                    let r=&attempt.intent.request;
                    if !self.book.may_request(&r.world,&r.household,self.day)?{return Err(Error::Proof);}
                    let effects=json!({"outcome":"food_request_unavailable","reason":attempt.reason,"labor":0,"food_transferred":0});
                    let subject=r.household.clone();let chunk=r.chunk;
                    let e=Envelope{version:1,world:r.world.clone(),change:Change::Unavailable(attempt)};
                    let next=world["setting_history"]["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
                    let id=crate::history::record(world,"household_requests","food_request_unavailable",&subject,
                        json!({"action_id":action,"household_food_requests":MODEL,"request_event":e,"effects":effects}),self.day,&format!("history/{parent}"),json!(chunk));
                    if id!=next||world["rust_execution"].get("error").is_some(){return Err(Error::History);}
                    let row=array(&world["setting_history"]["events"]).iter().find(|row|row["id"]==id).ok_or(Error::History)?;
                    if !event_valid(row){return Err(Error::History);}self.book.apply(row,&e)?;
                    crate::profiling::counts(||[("food_request.pass.refusals",1)]);Ok(effects)
                }
            }
        })();
        result.map_err(|e|self.poison(world,e))
    }
    pub(crate) fn observe_response(&mut self,world:&mut Value,receipt:i64)->Result<(),String>{
        self.check(world).map_err(fail)?;
        let result=(||->Result<(),Error>{
            let row=array(&world["setting_history"]["events"]).iter().find(|r|r["id"]==receipt).ok_or(Error::Source)?;
            let opening=crate::residents::food_aid::offers::response_opening(row).map_err(|_|Error::Proof)?;
            self.book.apply_response(row,&opening)?;crate::profiling::counts(||[("food_request.pass.response_offers",1)]);Ok(())
        })();result.map_err(|e|self.poison(world,e))
    }
    pub(crate) fn expire(&mut self,world:&mut Value)->Result<(),String>{
        self.check(world).map_err(fail)?;
        expire_entered(world,self.book,self.day).map(|_|()).map_err(|e|self.poison(world,e))
    }
    pub(crate) fn finish(&mut self,world:&mut Value)->Result<(),String>{
        self.check(world).map_err(fail)?;
        let result=if self.pending.is_some(){Err(Error::Proof)}else{frame(world,self.book,self.day)};
        result.map_err(|e|self.poison(world,e))
    }
}

#[cfg(test)]mod tests{
    use super::*;
    use crate::residents::food_aid::{offers,choices::tests as aid,requests::choices::tests as choice};
    fn ready()->(Value,Book){let(mut w,b)=choice::fixture();for h in ["donor","recipient"]{w["society"]["frontier"]["parties"][h]["last_day"]=json!(9);}(w,b)}
    fn run(w:&mut Value,b:&mut Book,day:i64){offers::advance_frontier_with_requests(w,day,&aid::rules(),b,&choice::rules()).unwrap();}
    #[test]fn actual_daily_choice_meal_work_and_hearing_keep_food_finite(){
        let(mut w,mut b)=ready();let profile=crate::profiling::Session::start().unwrap();run(&mut w,&mut b,10);let measured=profile.finish();
        assert_eq!(measured["counters"]["food_request.book_replays"],2);assert_eq!(measured["counters"]["food_request.pass.saved_choices"],1);
        let p=&w["society"]["frontier"]["parties"]["recipient"];
        assert_eq!(p["food"],0);assert_eq!(p["ledger"]["consumed_food"],0);assert_eq!(p["ledger"]["labor"],1);assert_eq!(p["fatigue"],1);
        let d=&w["society"]["decisions"]["world/frontier/recipient/day/10"];assert_eq!(d["chosen"],requests::ACTION);assert_eq!(d["food_request_context"]["selection"]["counter"],0);assert_eq!(w["society"]["people"]["recipient/adult"]["decision_counter"],1);
        let known=b.known_needs(&w,"donor/adult",10).unwrap();assert_eq!(known.len(),1);assert_eq!(known[0].publication.need.quantity,2);
        assert_eq!(w["regional_graph"]["committed_actions"]["world/frontier/recipient/day/10"],known[0].publication.receipt);
        assert_eq!(w["society"]["labor"]["claims"]["recipient/adult"],d["id"]);assert!(offers::load(&w,10).unwrap().transfers.is_empty());
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();assert_eq!(rows.iter().filter(|r|r["kind"]=="food_requested").count(),1);assert_eq!(rows.iter().filter(|r|r["kind"]=="food_request_heard").count(),1);
        assert!(!rows.iter().any(|r|r["domain"]=="frontier"&&r["data"]["action_id"]==d["id"]));
    }
    #[test]fn source_starvation_after_choice_records_the_named_failed_request(){
        let(mut w,mut b)=ready();w["society"]["frontier"]["parties"]["recipient"]["hunger"]=json!(2);run(&mut w,&mut b,10);
        assert!(b.public_needs(&w,10).unwrap().is_empty());assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["ledger"]["labor"],0);
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let row=rows.iter().find(|r|r["kind"]=="food_request_unavailable").unwrap();
        assert_eq!(row["data"]["effects"]["reason"],"changed_household");assert_eq!(row["data"]["attribution"]["actor_id"],"recipient/adult");assert!(event_valid(row));
        assert_eq!(row["data"]["request_event"]["change"]["value"]["intent"]["request"]["before_meal"]["members"].as_array().unwrap().len(),2);
        for kind in ["labor","food","cause","name","reason"]{let mut bad=row.clone();match kind{
            "labor"=>bad["data"]["effects"]["labor"]=json!(1),"food"=>bad["data"]["effects"]["food_transferred"]=json!(1),"cause"=>bad["cause"]=json!("process"),"name"=>bad["data"]["attribution"]["actor_name"]=json!("Other"),_=>bad["data"]["request_event"]["change"]["value"]["reason"]=json!("invented")};assert!(!event_valid(&bad),"{kind}");}
        assert!(!w["society"]["people"]["recipient/adult"]["alive"].as_bool().unwrap()||!w["society"]["people"]["recipient/child"]["alive"].as_bool().unwrap());
    }
    #[test]fn duplicate_lease_is_preserved_and_expiry_allows_a_new_hearing(){
        let(mut w,mut b)=ready();let action="world/frontier/recipient/day/10";
        w["regional_graph"]["action_day"]=json!(10);w["regional_graph"]["committed_actions"][action]=json!(0);run(&mut w,&mut b,10);
        assert_eq!(w["regional_graph"]["committed_actions"][action],0);assert!(b.public_needs(&w,10).unwrap().is_empty());
        assert!(crate::chronicle::rows(&w["setting_history"]).unwrap().iter().any(|r|r["kind"]=="food_request_unavailable"&&r["data"]["effects"]["reason"]=="duplicate_action"));
        let(mut w,mut b)=ready();run(&mut w,&mut b,10);let first=b.known_needs(&w,"donor/adult",10).unwrap()[0].publication.receipt;
        // Controlled next entered boundary; no claim to simulate skipped day11.
        w["regional_graph"]["simulation_day"]=json!(11);w["regional_graph"]["day_work"]["day"]=json!(12);run(&mut w,&mut b,12);
        let known=b.known_needs(&w,"donor/adult",12).unwrap();assert_eq!(known.len(),1);assert_ne!(known[0].publication.receipt,first);assert_eq!(known[0].heard_day,12);
    }
    #[test]fn ordinary_and_complete_native_owner_continue_identical_request_days(){
        use crate::native_document::NativeDocument;
        let(mut ordinary,mut a)=ready();ordinary["regional_plan"]["dimensions"]=json!([512,512]);crate::history::sample(&mut ordinary,9);
        let mut native=NativeDocument::read(serde_json::to_vec(&ordinary).unwrap().as_slice()).unwrap();crate::util::canonicalize_in_place(&mut ordinary);let mut b=a.clone();
        run(&mut ordinary,&mut a,10);crate::history::sample(&mut ordinary,10);
        native.with_world(|w|{run(w,&mut b,10);crate::history::sample(w,10);}).unwrap();
        assert_eq!(a,b);assert_eq!(serde_json::to_value(&native).unwrap(),ordinary);
        let mut native=NativeDocument::read(serde_json::to_vec(&native).unwrap().as_slice()).unwrap();crate::util::canonicalize_in_place(&mut ordinary);
        b=serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();let mut cloned=native.clone();let mut c=b.clone();
        ordinary["regional_graph"]["simulation_day"]=json!(10);ordinary["regional_graph"]["day_work"]["day"]=json!(11);run(&mut ordinary,&mut a,11);crate::history::sample(&mut ordinary,11);
        for(owner,book)in [(&mut native,&mut b),(&mut cloned,&mut c)]{
            owner.with_world(|w|{assert_eq!(array(&w["setting_history"]["snapshots"]).len(),1);w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"]["day_work"]["day"]=json!(11);run(w,book,11);crate::history::sample(w,11);}).unwrap();
        }
        assert_eq!(a,b);assert_eq!(a,c);assert_eq!(array(&ordinary["setting_history"]["snapshots"]).len(),3);
        assert_eq!(serde_json::to_value(&native).unwrap(),ordinary);assert_eq!(serde_json::to_value(&cloned).unwrap(),ordinary);
        // Actual entered frontier loops and census samples, not completed
        // scheduler jobs, persisted new-policy worlds or annual acceptance.
    }
    #[test]fn fatal_preflight_restores_world_fields_without_claiming_request_work(){
        let(mut w,mut b)=ready();let old=b.clone();w["society"]["frontier"]["parties"]["recipient"]["ledger"]["labor"]=json!(i64::MAX);
        let error=offers::advance_frontier_with_requests(&mut w,10,&aid::rules(),&mut b,&choice::rules()).unwrap_err();assert!(error.contains("Overflow"));
        for field in ["society","regional_graph","regional_plan"]{assert!(w[field].is_object(),"{field}");}
        assert!(w["rust_execution"]["error"].is_string());assert_eq!(b,old);assert_eq!(w["society"]["people"]["recipient/adult"]["decision_counter"],1);
        assert!(w["society"]["labor"]["claims"].get("recipient/adult").is_none());assert!(w["regional_graph"]["committed_actions"].get("world/frontier/recipient/day/10").is_none());
        assert!(b.public_needs(&w,10).is_err());let before=w.clone();assert!(offers::advance_frontier_with_requests(&mut w,10,&aid::rules(),&mut b,&choice::rules()).is_err());assert_eq!(w,before);
    }
    #[test]fn bad_rules_books_and_foreign_worlds_fail_before_entered_writes(){
        let(mut w,mut b)=ready();let old=(w.clone(),b.clone());
        assert!(offers::advance_frontier_with_requests(&mut w,10,&aid::rules(),&mut b,&Rules::local(0)).is_err());assert_eq!((w.clone(),b.clone()),old);
        let mut forged=serde_json::to_value(&b).unwrap();forged["last_request_day"]["recipient"]=json!(10);let mut forged:Book=serde_json::from_value(forged).unwrap();
        assert!(offers::advance_frontier_with_requests(&mut w,10,&aid::rules(),&mut forged,&choice::rules()).is_err());assert_eq!(w,old.0);
        let mut other=w.clone();let before=other.clone();let mut pass=Pass::begin(&w,&mut b,10,&choice::rules()).unwrap();assert!(pass.remember(&mut other,"missing").is_err());assert_eq!(other,before);pass.finish(&mut w).unwrap();
    }
}
