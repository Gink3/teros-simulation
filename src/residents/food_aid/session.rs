//! Exclusive, nonserializable transaction session. Only this module can borrow
//! its world mutably. No owner-address cache, persisted trust or caller-supplied
//! validated book escapes the borrow. Scheduler integration is still separate.
use super::*;
use crate::residents::food_aid::accounts::Account;

// An entered daily pass borrows the same book for each short world reattachment.
// This never clones the book and has no public constructor or validity flag.
#[derive(Debug)]
enum BookSlot<'a>{Owned(Book),Borrowed(&'a mut Book)}
impl std::ops::Deref for BookSlot<'_>{
    type Target=Book;
    fn deref(&self)->&Book{match self{Self::Owned(b)=>b,Self::Borrowed(b)=>b}}
}
impl std::ops::DerefMut for BookSlot<'_>{
    fn deref_mut(&mut self)->&mut Book{match self{Self::Owned(b)=>b,Self::Borrowed(b)=>b}}
}
impl PartialEq<Book> for BookSlot<'_>{fn eq(&self,b:&Book)->bool{**self==*b}}
struct Session<'a> {
    world:&'a mut Value,
    book:BookSlot<'a>,
    request_view:Option<&'a crate::residents::food_aid::requests::book::Book>,
    day:i64,
    failed:bool,
}
impl<'a> Session<'a> {
    fn begin(world:&'a mut Value,day:i64)->Result<Self,Error>{
        let _profile=crate::profiling::scope("food_aid.session.begin");
        let book=load(world,day)?;
        // Unlike the draft cold APIs, session execution requires real opening
        // accounts. No baseline may be minted from a partial transaction.
        if book.accounts.is_none(){return Err(Error::Book);}
        crate::profiling::counts(||[("food_aid.session.begins",1)]);
        Ok(Self{world,book:BookSlot::Owned(book),request_view:None,day,failed:false})
    }
    fn check(&self)->Result<(),Error>{
        if self.failed||self.world["rust_execution"].get("error").is_some(){return Err(Error::History);}
        super::super::frame(&self.world["society"],&self.world["regional_graph"],self.day).map_err(|_|Error::Frame)
    }
    fn account(&self,id:&str)->Result<(),Error>{
        let opening=self.book.accounts.as_ref().and_then(|a|a.accounts.get(id)).ok_or(Error::Book)?;
        Account::observe(&self.world["society"],id).map_err(|_|Error::Book)?.check_change(opening).map_err(|_|Error::Book)?;
        if transactions::counters(&self.world["society"]["frontier"]["parties"][id])?
            !=self.book.transfers.get(id).cloned().unwrap_or_default(){return Err(Error::Book);}
        crate::profiling::counts(||[("food_aid.session.party_checks",1)]);Ok(())
    }
    // These are the only persisted book fields the operations below can change.
    // The baseline and all unrelated entries stay borrowed in the existing tree.
    fn persist(&mut self,donor:&str,recipient:Option<&str>){
        let _profile=crate::profiling::scope("food_aid.session.persist");
        let saved=&mut self.world["society"]["food_aid"];
        let active=saved["active"].as_object_mut().expect("Validated active book");
        if let Some(a)=self.book.active.get(donor){active.insert(donor.into(),json!(a));}else{active.remove(donor);}
        if let Some(day)=self.book.last_offer_day.get(donor){saved["last_offer_day"][donor]=json!(day);}
        for id in std::iter::once(donor).chain(recipient){
            if let Some(total)=self.book.transfers.get(id){saved["transfers"][id]=json!(total);}
        }
        crate::profiling::counts(||[("food_aid.session.incremental_writes",1)]);
    }
    fn outcome(&mut self,result:Result<i64,Error>)->Result<i64,Error>{
        if matches!(&result,Err(Error::History))||self.world["rust_execution"].get("error").is_some(){
            self.failed=true;
            if !self.world["rust_execution"].is_object(){self.world["rust_execution"]=json!({});}
            if self.world["rust_execution"].get("error").is_none(){self.world["rust_execution"]["error"]=json!("Food aid publication failed");}
        }
        result
    }
    fn execute(&mut self,action:&str)->Result<i64,Error>{
        self.check()?;
        let d=&self.world["society"]["decisions"][action];
        if action.is_empty()||d["id"]!=action||d["day"]!=self.day{return Err(Error::Decision);}
        let kind=s(&d["chosen"]).to_owned();
        let terms:Terms=serde_json::from_value(d["food_aid_context"]["terms"].clone()).map_err(|_|Error::Decision)?;
        self.account(&terms.donor)?;
        // Withdrawal needs no living/current recipient; do not turn the
        // recipient's absence, relocation or new needs into a consent lock.
        if kind!="food_aid_revoke"{self.account(&terms.recipient)?;}
        let result=match kind.as_str(){
            "food_aid_offer"|super::super::requests::book::RESPOND=>self.offer(&terms,action),
            "food_aid_accept"=>transactions::accept_in(self.world,&mut self.book,&terms.donor,action,self.day),
            "food_aid_revoke"=>revocation::revoke_in(self.world,&mut self.book,&terms.donor,action,self.day),
            _=>Err(Error::Decision),
        };
        let id=self.outcome(result)?;
        self.persist(&terms.donor,if kind=="food_aid_accept"{Some(&terms.recipient)}else{None});
        Ok(id)
    }
    fn offer(&mut self,t:&Terms,action:&str)->Result<i64,Error>{
        if t.offered_day!=self.day{return Err(Error::Frame);}
        if self.book.active.contains_key(&t.donor){return Err(Error::AlreadyOpen);}
        if self.book.last_offer_day.get(&t.donor).is_some_and(|d|*d>=self.day){return Err(Error::Reopened);}
        let state=&self.world["society"];let graph=&self.world["regional_graph"];let d=&state["decisions"][action];
        evidence::check_choice(t,d).map_err(|_|Error::Decision)?;
        let recorded=array(&self.world["setting_history"]["events"]).iter().rev().find(|row|
            row["domain"]=="decision"&&row["data"]["action_id"]==action).ok_or(Error::Decision)?;
        if recorded["kind"]!=d["chosen"]||recorded["subject"]!=t.donor
            ||recorded["at"].as_i64()!=self.day.checked_mul(crate::DAY)
            ||canonical(&recorded["data"]["decision"])!=canonical(d){return Err(Error::Decision);}
        if d["group_name"]!=state["frontier"]["parties"][&t.donor]["name"]{return Err(Error::Decision);}
        if let Some(link)=super::super::requests::book::check_response_choice(t,d).map_err(|_|Error::Proof)?{
            super::super::requests::book::check_response_source(&self.world["setting_history"],&link).map_err(|_|Error::Proof)?;
            let current=match self.request_view{
                Some(book)=>book.response_current(s(&state["world"]),&link,self.day),
                None=>super::super::requests::book::response_current_from_history(&self.world["setting_history"],&link,self.day),
            }.map_err(|_|Error::Proof)?;
            if !current{return Err(Error::RequestUnavailable);}

        }
        let current=super::super::draft(state,graph,&t.donor,&t.recipient,&t.author,self.day,t.quantity,t.retained_meals,t.expires_day).map_err(Error::Refused)?;
        if current!=*t{return Err(Error::Proof);}
        let before:BeforeMeal=serde_json::from_value(d["food_aid_context"]["before_meal"].clone()).map_err(|_|Error::Meal)?;
        let meal=PostMeal::capture(state,graph,action,&before).map_err(|_|Error::Meal)?;
        if let Some(policy)=&self.book.policy{policy.check_quote(t,meal.closing_food).map_err(|_|Error::Proof)?;}
        if state["labor"]["day"]==self.day && (!state["labor"]["claims"].is_object()||!state["labor"]["actions"].is_object()
            ||state["labor"]["actions"].get(action).is_some()){return Err(Error::Work);}
        let labor=state["frontier"]["parties"][&t.donor]["ledger"]["labor"].as_i64().filter(|n|*n>=0).ok_or(Error::Work)?;
        let labor_after=labor.checked_add(1).ok_or(Error::Overflow)?;
        transactions::lease_available(graph,action,self.day)?;
        let next=self.world["setting_history"]["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
        let closing=next.checked_add(1).ok_or(Error::Overflow)?;
        // All expected refusals precede the first real claim. Subsequent
        // failures are internal publication failures and poison the session.
        transactions::claim_work(self.world,action,self.day,"food_aid_offer",&t.donor,&t.author)?;
        let work=crate::history::record(self.world,"frontier","food_aid_offered",&t.donor,
            json!({"action_id":action,"effects":{"outcome":"food_aid_offered","terms":t,"labor":1,"food_transferred":0}}),
            self.day,&format!("decision/{action}"),json!(t.chunk));
        if work!=next{return Err(Error::History);}
        crate::actions::complete_action(&mut self.world["regional_graph"],action,work);
        // Capture the actual post-meal state before applying work fatigue.
        let id=publish_open_in(self.world,&mut self.book,t,action).map_err(|_|Error::History)?;
        if id!=closing{return Err(Error::History);}
        let p=&mut self.world["society"]["frontier"]["parties"][&t.donor];
        p["ledger"]["labor"]=json!(labor_after);p["fatigue"]=json!((meal.before.fatigue+1).min(6));
        Ok(id)
    }
    fn expire(&mut self,donor:&str)->Result<i64,Error>{
        self.check()?;
        let result=expire_in(self.world,&mut self.book,donor,self.day);
        let id=self.outcome(result)?;self.persist(donor,None);Ok(id)
    }
    fn finish(self)->Result<(),Error>{
        let _profile=crate::profiling::scope("food_aid.session.finish");
        self.check()?;
        // One end-of-pass structural/account check, not a replacement for
        // independent full-history checkpoint validation or native-owner save.
        let saved:Book=serde_json::from_value(self.world["society"]["food_aid"].clone()).map_err(|_|Error::Book)?;
        if saved!=*self.book{return Err(Error::Book);}
        self.book.accounts.as_ref().ok_or(Error::Book)?.check(self.world).map_err(|_|Error::Book)?;
        transactions::check_counters(self.world,&self.book)
    }
}
/// Execute one already recorded, positive-weight aid choice immediately after
/// its actual meal. Offer execution claims/publishes real work itself. This cold
/// entry point is not the full scheduler or an activation path, and must not be
/// called per actor by the future hot loop (which needs one shared session).
pub fn execute_selected(world:&mut Value,action:&str,day:i64)->Result<i64,Error>{
    let mut session=Session::begin(world,day)?;
    let id=session.execute(action)?;session.finish()?;Ok(id)
}
/// Expire all due communicated offers in deterministic donor order, validating
/// the world once and updating only affected entries. Expiry grants no action,
/// resource, refund or new decision, and does not execute the daily simulation.
pub fn expire_due(world:&mut Value,day:i64)->Result<Vec<i64>,Error>{
    let mut session=Session::begin(world,day)?;
    let donors:Vec<_>=session.book.active.iter().filter(|(_,a)|day>a.opening.evidence.terms.expires_day).map(|(id,_)|id.clone()).collect();
    let mut receipts=Vec::with_capacity(donors.len());
    for donor in donors{receipts.push(session.expire(&donor)?);}
    session.finish()?;Ok(receipts)
}

#[path="daily.rs"]
mod daily;
pub use daily::{advance_frontier,advance_frontier_with_requests};
pub(crate) use daily::DailyPass;
pub(super) use daily::attempt_valid;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::residents::food_aid::{choices,choices::tests as choice};
    fn manual_offer(w:&mut Value,action:&str){
        let t:Terms=serde_json::from_value(w["society"]["decisions"][action]["food_aid_context"]["terms"].clone()).unwrap();
        crate::actions::claim_action(&mut w["regional_graph"],action,t.offered_day).unwrap();
        assert!(crate::residents::reserve_labor_in_state(&mut w["society"],t.offered_day,action,"food_aid_offer",&t.donor,&[t.author.clone()]));
        let id=crate::history::record(w,"frontier","food_aid_offered",&t.donor,
            json!({"action_id":action,"effects":{"outcome":"food_aid_offered","terms":t,"labor":1,"food_transferred":0}}),
            t.offered_day,&format!("decision/{action}"),json!(t.chunk));
        crate::actions::complete_action(&mut w["regional_graph"],action,id);publish_open(w,&t,action).unwrap();
        let p=&mut w["society"]["frontier"]["parties"][&t.donor];
        p["ledger"]["labor"]=json!(i(&p["ledger"]["labor"])+1);p["fatigue"]=json!((i(&p["fatigue"])+1).min(6));
    }
    pub(crate) fn selected_offer()->(Value,String){
        let mut w=choice::world();let c=choice::choose_only(&mut w,"donor","food_aid_offer");
        let a=choice::remember_and_eat(&mut w,"donor",&c);(w,a)
    }
    fn local_choice(session:&Session<'_>,id:&str)->Value{
        // Invoke the actual shared chooser, with a local identity index and
        // session-owned book, without the public cold-preview replay.
        let state=&session.world["society"];let graph=&session.world["regional_graph"];
        let index=choices::Index::new(state,graph,&session.book,session.day).unwrap();
        let rules=choice::rules();let query=choices::Query{index:&index,book:&session.book,rules:&rules,requests:None};
        let own=super::super::super::household(state,graph,id,session.day).unwrap();
        let adults=super::super::super::adults(&own.members,session.day);
        let p=&state["frontier"]["parties"][id];let mut forecast=p.clone();
        forecast["food"]=json!(own.food.saturating_sub(own.members.len()as i64).max(0));
        let key=format!("{},{}",own.chunk[0],own.chunk[1]);
        crate::residents::frontier_day::choose_with_aid_query(state,&session.world["regional_plan"],graph,&forecast,
            &state["frontier"]["patches"][key],own.members.len()as i64,&adults,session.day,&query).unwrap()
    }
    #[test]fn one_exclusive_session_pays_offer_work_accepts_once_and_matches_cold_transactions(){
        let(mut warm,a)=selected_offer();
        warm["society"]["people"]["recipient/adult"]["weights"]=json!({"food_aid_accept":1,"work":0,"wait":0,"travel":0,"construction":0,"settle":0});
        let mut cold=warm.clone();
        let profile=crate::profiling::Session::start().unwrap();
        let mut pass=Session::begin(&mut warm,10).unwrap();pass.execute(&a).unwrap();
        assert_eq!(pass.world["society"]["frontier"]["parties"]["donor"]["ledger"]["labor"],1);
        let c=local_choice(&pass,"recipient");assert_eq!(c["chosen"],"food_aid_accept");
        let b=choice::remember_and_eat(pass.world,"recipient",&c);pass.execute(&b).unwrap();
        let before=pass.world.clone();let book=pass.book.clone();
        assert_eq!(pass.execute(&b),Err(Error::Unknown));assert_eq!(*pass.world,before);assert_eq!(pass.book,book);
        pass.finish().unwrap();let report=profile.finish();
        assert_eq!(report["counters"]["food_aid.load.calls"],1);
        assert_eq!(report["counters"]["food_aid.session.begins"],1);
        assert_eq!(report["counters"]["food_aid.session.incremental_writes"],2);
        manual_offer(&mut cold,&a);let cc=choices::preview(&cold,"recipient",10,&choice::rules()).unwrap();assert_eq!(c,cc);
        let cb=choice::remember_and_eat(&mut cold,"recipient",&cc);assert_eq!(b,cb);accept(&mut cold,"donor",&cb,10).unwrap();
        assert_eq!(warm,cold);assert_eq!(load(&warm,10).unwrap(),book);
        // The accepted stock supports only the later actual meal.
        assert_eq!(warm["society"]["people"]["recipient/adult"]["reproductive"]["food"]["score"],0);
        warm["regional_graph"]["simulation_day"]=json!(10);warm["regional_graph"]["day_work"]["day"]=json!(11);
        warm["society"]["frontier"]["parties"]["recipient"]["last_day"]=json!(11);
        crate::residents::frontier_day::consume_meal_for_aid_test(&mut warm,"recipient",11,"later_meal");
        assert_eq!(warm["society"]["people"]["recipient/adult"]["reproductive"]["food"]["score"],100);
        load(&warm,11).unwrap();
    }
    #[test]fn selected_offer_api_matches_manual_real_work_and_cold_publication(){
        let(mut w,a)=selected_offer();let mut expected=w.clone();manual_offer(&mut expected,&a);
        execute_selected(&mut w,&a,10).unwrap();assert_eq!(w,expected);load(&w,10).unwrap();
    }
    #[test]fn declined_invalid_claimed_or_unaffordable_offers_do_not_spend_work(){
        for kind in ["declined","weight","changed_positive_choice","missing_published_choice","meal","labor","lease","overflow","stock","travel","foreign_terms","wrong_day"]{
            let(mut w,a)=selected_offer();let d=&mut w["society"]["decisions"][&a];
            match kind{
                "declined"=>d["accepted"]=json!(false),"weight"=>d["options"]["food_aid_offer"]=json!(0),
                "changed_positive_choice"=>d["options"]["food_aid_offer"]=json!(i(&d["options"]["food_aid_offer"])+1),
                "missing_published_choice"=>w["setting_history"]["events"].as_array_mut().unwrap().retain(|row|row["domain"]!="decision"),
                "meal"=>w["society"]["frontier"]["parties"]["donor"]["hunger"]=json!(1),
                "labor"=>w["society"]["labor"]=json!({"day":10,"claims":{"donor/adult":"other"},"actions":{}}),
                "lease"=>{w["regional_graph"]["action_day"]=json!(10);w["regional_graph"]["committed_actions"][&a]=json!(0);}
                "overflow"=>w["society"]["frontier"]["parties"]["donor"]["ledger"]["labor"]=json!(i64::MAX),
                "stock"=>{let p=&mut w["society"]["frontier"]["parties"]["donor"];p["food"]=json!(4);p["ledger"]["transferred_food"]=json!(14);}
                "travel"=>w["society"]["frontier"]["parties"]["donor"]["travel"]=json!({"remaining":2}),
                "foreign_terms"=>d["food_aid_context"]["terms"]["world"]=json!("foreign"),
                _=>d["day"]=json!(11),
            }
            let before=w.clone();assert!(execute_selected(&mut w,&a,10).is_err(),"{kind}");assert_eq!(w,before,"{kind}");
        }
    }
    #[test]fn refused_lease_can_retry_in_the_same_session_without_losing_consent(){
        let(mut w,a)=selected_offer();w["regional_graph"]["action_day"]=json!(10);w["regional_graph"]["committed_actions"][&a]=json!(0);
        let mut pass=Session::begin(&mut w,10).unwrap();let old=pass.world.clone();let book=pass.book.clone();
        assert_eq!(pass.execute(&a),Err(Error::Action("duplicate_action".into())));assert_eq!(*pass.world,old);assert_eq!(pass.book,book);
        // White-box removal models an expected-refusal retry; there is no
        // mutable world accessor on the production session API.
        pass.world["regional_graph"]["committed_actions"].as_object_mut().unwrap().remove(&a);
        pass.execute(&a).unwrap();pass.finish().unwrap();load(&w,10).unwrap();
    }
    #[test]fn bulk_expiry_matches_cold_expiry_and_is_idempotent_without_replaying_per_offer(){
        let mut w=choice::opened();w["regional_graph"]["simulation_day"]=json!(11);w["regional_graph"]["day_work"]["day"]=json!(12);
        let mut cold=w.clone();let id=expire(&mut cold,"donor",12).unwrap();
        let p=crate::profiling::Session::start().unwrap();assert_eq!(expire_due(&mut w,12).unwrap(),vec![id]);let report=p.finish();
        assert_eq!(report["counters"]["food_aid.load.calls"],1);assert_eq!(w,cold);load(&w,12).unwrap();
        let old=w.clone();assert!(expire_due(&mut w,12).unwrap().is_empty());assert_eq!(w,old);
    }
    #[test]fn expired_and_newly_opened_consent_remain_distinct(){
        let mut w=choice::opened();let old=w.clone();assert!(expire_due(&mut w,10).unwrap().is_empty());assert_eq!(w,old);
        let mut pass=Session::begin(&mut w,10).unwrap();assert_eq!(pass.expire("donor"),Err(Error::NotExpired));pass.finish().unwrap();assert_eq!(w,old);
    }
    #[test]fn malformed_history_baseline_and_unanchored_or_foreign_worlds_fail_before_execution(){
        for kind in ["history","baseline","unanchored","foreign","error","frame"]{
            let(mut w,a)=selected_offer();match kind{
                "history"=>w["setting_history"]["sequence"]=json!(-1),
                "baseline"=>w["society"]["food_aid"]["accounts"]["accounts"]["donor"]["food"]=json!(100),
                "unanchored"=>{w["society"]["food_aid"].as_object_mut().unwrap().remove("accounts");}
                "foreign"=>w["society"]["world"]=json!("other"),"error"=>w["rust_execution"]=json!({"error":"existing failure"}),
                _=>w["regional_graph"]["day_work"]["stage"]=json!(21),
            }
            let old=w.clone();assert!(execute_selected(&mut w,&a,10).is_err(),"{kind}");assert_eq!(w,old,"{kind}");
        }
    }
    #[test]fn current_frame_and_accounts_are_rechecked_inside_the_private_session(){
        let(mut w,a)=selected_offer();let mut pass=Session::begin(&mut w,10).unwrap();
        pass.world["regional_graph"]["day_work"]["day"]=json!(11);let old=pass.world.clone();assert_eq!(pass.execute(&a),Err(Error::Frame));assert_eq!(*pass.world,old);
        pass.world["regional_graph"]["day_work"]["day"]=json!(10);
        pass.world["society"]["frontier"]["parties"]["donor"]["food"]=json!(99);let old=pass.world.clone();
        assert_eq!(pass.execute(&a),Err(Error::Book));assert_eq!(*pass.world,old);
        assert_eq!(pass.finish(),Err(Error::Book));
    }
    #[test]fn revocation_session_matches_independent_cold_replay_without_recipient_presence(){
        let mut warm=choice::opened();warm["regional_graph"]["simulation_day"]=json!(10);warm["regional_graph"]["day_work"]["day"]=json!(11);
        warm["society"]["frontier"]["patches"]["1,1"]["last_day"]=json!(11);
        warm["society"]["frontier"]["parties"]["donor"]["last_day"]=json!(11);
        let c=choice::choose_only_at(&mut warm,"donor","food_aid_revoke",11,&choice::rules());
        let a=choice::remember_and_eat_at(&mut warm,"donor",&c,11);
        warm["society"]["people"]["recipient/adult"]["alive"]=json!(false);
        warm["society"]["frontier"]["parties"]["recipient"]["chunk"]=json!([3,3]);
        let mut cold=warm.clone();revoke(&mut cold,"donor",&a,11).unwrap();
        execute_selected(&mut warm,&a,11).unwrap();assert_eq!(warm,cold);load(&warm,11).unwrap();
    }
    #[test]fn archive_only_integer_and_floating_index_sessions_preserve_expiry_meaning(){
        let mut w=choice::opened();
        // The collector also includes unarchived ring diagnostics. Repack
        // exactly the existing durable rows, preserving count and evidence.
        let rows:Vec<_>=crate::chronicle::rows(&w["setting_history"]).unwrap().into_iter()
            .filter(|row|w["setting_history"]["chronicle"]["index"].get(i(&row["id"]).to_string()).is_some()).collect();
        assert_eq!(rows.len(),i(&w["setting_history"]["chronicle"]["count"])as usize);assert!(rows.len()<=64);
        for floating in [false,true]{
            let mut cold=w.clone();let arc=&mut cold["setting_history"]["chronicle"];
            arc["blocks"]=json!([crate::codec::pack(&rows).unwrap()]);arc["tail"]=json!([]);arc["tail_bytes"]=json!(0);arc["index"]=json!({});
            for row in &rows{arc["index"][i(&row["id"]).to_string()]=if floating{json!(0.0)}else{json!(0)};}
            cold["setting_history"]["events"]=json!([]);cold["society"]["decisions"]=json!({});
            cold["regional_graph"]["simulation_day"]=json!(11);cold["regional_graph"]["day_work"]["day"]=json!(12);
            assert_eq!(crate::history::validate(&cold["setting_history"],12*crate::DAY),Vec::<String>::new(),"floating={floating}");
            let mut reference=cold.clone();let id=expire(&mut reference,"donor",12).unwrap();
            assert_eq!(expire_due(&mut cold,12).unwrap(),vec![id]);assert_eq!(cold,reference);load(&cold,12).unwrap();
        }
        // A separate loaded world must execute from its own full validation.
        w["society"]["food_aid"]["active"]["donor"]["journal_id"]=json!(999);
        let old=w.clone();assert!(expire_due(&mut w,10).is_err());assert_eq!(w,old);
    }
    #[test]fn internal_writer_failure_poisoning_survives_error_field_removal(){
        let(mut w,a)=selected_offer();let mut pass=Session::begin(&mut w,10).unwrap();
        // White-box fault injection after validation; production exposes no
        // way to mutate history behind the exclusive session's borrow.
        pass.world["setting_history"]["chronicle"]["tail"]=json!({});
        assert_eq!(pass.execute(&a),Err(Error::History));assert!(pass.failed);
        assert!(pass.world["rust_execution"].get("error").is_some());assert!(pass.book.active.is_empty());
        let food=pass.world["society"]["frontier"]["parties"]["donor"]["food"].clone();assert_eq!(food,18);
        pass.world["rust_execution"].as_object_mut().unwrap().remove("error");
        assert_eq!(pass.execute(&a),Err(Error::History));assert_eq!(pass.finish(),Err(Error::History));
    }

    #[test]fn multiple_real_household_offers_expire_with_one_load_and_two_local_writes(){
        let mut w=choice::world();w["society"].as_object_mut().unwrap().remove("food_aid");
        w["regional_graph"].as_object_mut().unwrap().remove("day_work");
        for h in ["donor","recipient"]{
            let id=format!("{h}2");let mut p=w["society"]["frontier"]["parties"][h].clone();
            let mut ids=Vec::new();
            for role in ["adult","child"]{
                let old=format!("{h}/{role}");let new=format!("{id}/{role}");let mut person=w["society"]["people"][&old].clone();
                person["id"]=json!(new);person["name"]=json!(new);person["household_id"]=json!(id);person["location"]=json!(id);
                w["society"]["people"][&new]=person;ids.push(new);
            }
            p["id"]=json!(id);p["name"]=json!(format!("{id} household"));p["household_members"]=json!(ids);p["chunk"]=json!([2,2]);
            p["known"]=json!({"2,2":{"observed_day":10,"viable":true,"water":true,"ruin":{}}});
            w["society"]["frontier"]["parties"][&id]=p;
        }
        for h in ["donor","recipient","donor2","recipient2"]{w["society"]["frontier"]["parties"][h]["last_day"]=json!(9);}
        let b=Book::at_boundary(&w).unwrap();w["society"]["food_aid"]=json!(b);
        w["regional_graph"]["day_work"]=json!({"version":15,"day":10,"stage":20});
        for h in ["donor","recipient","donor2","recipient2"]{w["society"]["frontier"]["parties"][h]["last_day"]=json!(10);}
        w["society"]["frontier"]["patches"]["2,2"]=w["society"]["frontier"]["patches"]["1,1"].clone();
        for h in ["donor","donor2"]{
            let c=choice::choose_only(&mut w,h,"food_aid_offer");let a=choice::remember_and_eat(&mut w,h,&c);
            execute_selected(&mut w,&a,10).unwrap();
        }
        assert_eq!(load(&w,10).unwrap().active.len(),2);
        w["regional_graph"]["simulation_day"]=json!(11);w["regional_graph"]["day_work"]["day"]=json!(12);
        let mut cold=w.clone();let ids=vec![expire(&mut cold,"donor",12).unwrap(),expire(&mut cold,"donor2",12).unwrap()];
        let profile=crate::profiling::Session::start().unwrap();assert_eq!(expire_due(&mut w,12).unwrap(),ids);let r=profile.finish();
        assert_eq!(r["counters"]["food_aid.load.calls"],1);assert_eq!(r["counters"]["food_aid.session.begins"],1);
        assert_eq!(r["counters"]["food_aid.session.incremental_writes"],2);assert_eq!(w,cold);load(&w,12).unwrap();
    }

}
