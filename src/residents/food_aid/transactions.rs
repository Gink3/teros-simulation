//! Explicit recipient transaction. Choices must already exist at the actual
//! post-meal boundary; this module never invents a choice or performs a meal.
use super::*;
use crate::residents::food_aid::Balances;

#[derive(Clone,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Totals {pub received:i64,pub given:i64}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transfer {
    pub opening_journal:i64,pub decision_receipt:i64,pub terms:Terms,pub decision:Value,pub meal:PostMeal,pub work:Value,
    pub balances:Balances,pub donor_before:Totals,pub donor_after:Totals,
    pub recipient_before:Totals,pub recipient_after:Totals,
    pub labor_before:i64,pub labor_after:i64,pub fatigue_after:i64,
}
impl Totals {
    fn give(&self,n:i64)->Result<Self,Error>{
        if self.received<0||self.given<0||n<=0{return Err(Error::Proof);}
        Ok(Self{received:self.received,given:self.given.checked_add(n).ok_or(Error::Overflow)?})
    }
    fn receive(&self,n:i64)->Result<Self,Error>{
        if self.received<0||self.given<0||n<=0{return Err(Error::Proof);}
        Ok(Self{received:self.received.checked_add(n).ok_or(Error::Overflow)?,given:self.given})
    }
}
impl Transfer {
    pub(super) fn check(&self)->Result<(),Error>{
        let t=&self.terms;let b=&self.balances;let d=&self.decision;let m=&self.meal;
        t.check_shape().map_err(Error::Refused)?;m.check_retained().map_err(|_|Error::Meal)?;
        if self.opening_journal<=0 || self.decision_receipt<=self.opening_journal || b.day<t.offered_day || b.day>t.expires_day
            || b.donor_before<0 || b.recipient_before<0
            || b.donor_before.checked_sub(t.quantity)!=Some(b.donor_after)
            || b.recipient_before.checked_add(t.quantity)!=Some(b.recipient_after)
            || i64::try_from(t.donor_members.len()).ok().and_then(|n|n.checked_mul(t.retained_meals))!=Some(b.donor_buffer)
            || b.donor_after<b.donor_buffer || self.donor_before.give(t.quantity)?!=self.donor_after
            || self.recipient_before.receive(t.quantity)?!=self.recipient_after {return Err(Error::Proof);}
        if m.before.world!=t.world || m.before.household!=t.recipient || m.before.day!=b.day
            || m.before.members!=t.recipient_members || m.closing_food!=b.recipient_before
            || m.decision_id!=d["id"] || m.actor_id!=d["actor_id"] || m.actor_name!=d["actor_name"]
            || !t.recipient_contacts.contains(&m.actor_id) || d["day"]!=b.day || d["accepted"]!=true
            || d["action"]!="food_aid_accept" || d["chosen"]!="food_aid_accept" || d["group_id"]!=t.recipient
            || s(&d["group_name"]).is_empty() || d["member_ids"]!=json!([m.actor_id])
            || !d["options"].as_object().is_some_and(|o|!o.is_empty()&&o.iter().all(|(k,v)|!k.is_empty()&&v.as_i64().is_some_and(|n|n>=0)))
            || !d["options"]["food_aid_accept"].as_i64().is_some_and(|n|n>0)
            || d["food_aid_context"]["terms"]!=json!(t) || d["food_aid_context"]["opening_journal"]!=self.opening_journal
            || canonical(&d["food_aid_context"]["before_meal"])!=canonical(&json!(m.before)) {return Err(Error::Decision);}
        let p=&d["survival_priority"];
        if !crate::residents::survival::decision_errors(p).is_empty() || p["day"]!=b.day
            || p["people"]!=m.before.members.len() || p["meal_due"]!=m.before.members.len()
            || p["carried_food"]!=m.before.carried_food || p["fatigue"]!=m.before.fatigue
            || p["underfed_days"]!=m.before.underfed_days || p["work_before_meal"]!=false{return Err(Error::Meal);}
        if self.work!=json!({"kind":"food_aid_accept","location":t.recipient,"workers":[m.actor_id]})
            || self.labor_before<0 || self.labor_before.checked_add(1)!=Some(self.labor_after)
            || m.before.fatigue>=6 || self.fatigue_after!=(m.before.fatigue+1).min(6){return Err(Error::Work);}
        Ok(())
    }
}
fn decision_matches(row:&Value,transfer:&Transfer)->bool {
    row["id"]==transfer.decision_receipt && row["domain"]=="decision" && row["kind"]=="food_aid_accept"
        && row["subject"]==transfer.terms.recipient && row["at"].as_i64()==transfer.balances.day.checked_mul(crate::DAY)
        && row["data"]["action_id"]==transfer.decision["id"]
        && canonical(&row["data"]["decision"])==canonical(&transfer.decision)
}
pub(super) fn check_source(history:&Value,transfer:&Transfer)->Result<(),Error>{
    let row=durable_row(history,transfer.decision_receipt)?;
    if !decision_matches(&row,transfer){return Err(Error::Proof);}Ok(())
}
impl Book {
    pub(super) fn consume(&mut self,t:&Transfer)->Result<(),Error>{
        self.check_consumption(t)?;self.commit_consumption(t);Ok(())
    }
    fn check_consumption(&self,t:&Transfer)->Result<(),Error>{
        t.check()?;let a=self.active.get(&t.terms.donor).ok_or(Error::Unknown)?;
        if a.journal_id!=t.opening_journal || a.opening.evidence.terms!=t.terms
            || self.transfers.get(&t.terms.donor).cloned().unwrap_or_default()!=t.donor_before
            || self.transfers.get(&t.terms.recipient).cloned().unwrap_or_default()!=t.recipient_before{return Err(Error::Proof);}
        Ok(())
    }
    // Called only after read-only preflight and successful durable publication.
    fn commit_consumption(&mut self,t:&Transfer){
        self.transfers.insert(t.terms.donor.clone(),t.donor_after.clone());
        self.transfers.insert(t.terms.recipient.clone(),t.recipient_after.clone());
        self.active.remove(&t.terms.donor);
    }
}
pub(super) fn counters(party:&Value)->Result<Totals,Error>{
    let number=|name:&str|->Result<i64,Error>{match party["ledger"].get(name){None=>Ok(0),Some(v)=>v.as_i64().filter(|n|*n>=0).ok_or(Error::Book)}};
    Ok(Totals{received:number("aid_received_food")?,given:number("aid_given_food")?})
}
pub(super) fn check_counters(world:&Value,book:&Book)->Result<(),Error>{
    let parties=world["society"]["frontier"]["parties"].as_object().ok_or(Error::Book)?;
    for(id,p)in parties{if counters(p)?!=book.transfers.get(id).cloned().unwrap_or_default(){return Err(Error::Book);}}
    if book.transfers.keys().any(|id|!parties.contains_key(id)){return Err(Error::Book);}
    Ok(())
}
// Read-only match for the real daily action lease. This transaction refuses a
// future or malformed lease clock rather than resetting it to hide old work.
pub(super) fn lease_available(graph:&Value,action:&str,day:i64)->Result<(),Error>{
    if !crate::actions::budget_errors(graph).is_empty(){return Err(Error::Action("invalid_action_budget".into()));}
    if graph.get("action_day").is_some_and(|v|v.as_i64().map_or(true,|n|n<0||n>day)){return Err(Error::Frame);}
    let receipts=if graph["action_day"]==day{graph.get("committed_actions")}else{None};
    let size=if let Some(rows)=receipts {
        let rows=rows.as_object().ok_or_else(||Error::Action("Invalid action receipt index".into()))?;
        if rows.contains_key(action){return Err(Error::Action("duplicate_action".into()));}rows.len()
    }else{0};
    if size>=crate::actions::receipt_limit(graph){return Err(Error::Action("action_capacity".into()));}Ok(())
}
// Both acceptance and revocation use the same real daily lease/labor commit.
// Callers must complete read-only checks under the same exclusive world borrow.
pub(super) fn claim_work(world:&mut Value,action:&str,day:i64,kind:&str,household:&str,actor:&str)->Result<(),Error>{
    crate::actions::claim_action(&mut world["regional_graph"],action,day).map_err(Error::Action)?;
    if !crate::residents::reserve_labor_in_state(&mut world["society"],day,action,kind,household,&[actor.into()]){
        world["rust_execution"]["error"]=json!("Food aid labor changed after preflight");return Err(Error::Work);
    }
    Ok(())
}
/// Spend only the recipient's current available action. Offers never reserve
/// food; both fresh balances and the original independent consent are binding.
pub fn accept(world:&mut Value,donor:&str,action:&str,day:i64)->Result<i64,Error>{
    let mut book=load(world,day)?;
    let id=accept_in(world,&mut book,donor,action,day)?;
    world["society"]["food_aid"]=json!(book);Ok(id)
}
// Private execution core: the caller owns a validated book under the same
// exclusive world borrow. Expected refusals must not mutate that book.
pub(super) fn accept_in(world:&mut Value,book:&mut Book,donor:&str,action:&str,day:i64)->Result<i64,Error>{
    let a=book.active.get(donor).ok_or(Error::Unknown)?;
    let terms=a.opening.evidence.terms.clone();let opening_journal=a.journal_id;
    let state=&world["society"];let graph=&world["regional_graph"];let decision=state["decisions"][action].clone();
    let actor=s(&decision["actor_id"]);
    let balances=terms.recheck(state,graph,actor,day).map_err(Error::Refused)?;
    if decision["id"]!=action || decision["group_name"]!=state["frontier"]["parties"][&terms.recipient]["name"]{return Err(Error::Decision);}
    let before:BeforeMeal=serde_json::from_value(decision["food_aid_context"]["before_meal"].clone()).map_err(|_|Error::Meal)?;
    let meal=PostMeal::capture(state,graph,action,&before).map_err(|_|Error::Meal)?;
    for id in [&terms.donor,&terms.recipient]{if !state["frontier"]["parties"][id]["ledger"].is_object(){return Err(Error::Book);}}
    if state["labor"]["day"]==day && (!state["labor"]["claims"].is_object()||!state["labor"]["actions"].is_object()
        ||state["labor"]["actions"].get(action).is_some()){return Err(Error::Work);}
    let labor_before=state["frontier"]["parties"][&terms.recipient]["ledger"]["labor"].as_i64().filter(|n|*n>=0).ok_or(Error::Work)?;
    let labor_after=labor_before.checked_add(1).ok_or(Error::Overflow)?;
    let fatigue_after=(meal.before.fatigue+1).min(6);
    let donor_before=book.transfers.get(donor).cloned().unwrap_or_default();
    let recipient_before=book.transfers.get(&terms.recipient).cloned().unwrap_or_default();
    let decision_receipt=array(&world["setting_history"]["events"]).iter().rev().find(|r|
        r["domain"]=="decision" && r["data"]["action_id"]==action).map(|r|i(&r["id"])).ok_or(Error::Decision)?;
    let transfer=Transfer{opening_journal,decision_receipt,donor_after:donor_before.give(terms.quantity)?,recipient_after:recipient_before.receive(terms.quantity)?,
        donor_before,recipient_before,labor_before,labor_after,fatigue_after,work:json!({"kind":"food_aid_accept","location":terms.recipient,"workers":[actor]}),terms,decision,meal,balances};
    let transfer:Transfer=serde_json::from_value(canonical(&json!(transfer))).map_err(|_|Error::Proof)?;
    transfer.check()?;
    let recorded=array(&world["setting_history"]["events"]).iter().find(|r|r["id"]==decision_receipt).ok_or(Error::Decision)?;
    if !decision_matches(recorded,&transfer){return Err(Error::Decision);}
    book.check_consumption(&transfer)?;lease_available(graph,action,day)?;
    let next=world["setting_history"]["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    let t=&transfer.terms;let actor=transfer.meal.actor_id.clone();
    // All expected refusals precede claims and publication. The exclusive world
    // borrow prevents intervening inventory or permission changes.
    claim_work(world,action,day,"food_aid_accept",&t.recipient,&actor)?;
    let envelope=Envelope{version:1,world:book.world.clone(),change:Change::Accept(transfer.clone())};
    let id=crate::history::record(world,"household_aid","food_aid_accepted",&t.recipient,
        json!({"action_id":action,"household_food_aid":MODEL,"aid_event":envelope}),day,&format!("history/{decision_receipt}"),json!(t.chunk));
    if id!=next{return Err(Error::History);}
    // Publication succeeded. Both physical writes and all counters now commit
    // with no further fallible operation; no reader can observe half a transfer.
    let parties=&mut world["society"]["frontier"]["parties"];
    parties[&t.donor]["food"]=json!(transfer.balances.donor_after);
    parties[&t.recipient]["food"]=json!(transfer.balances.recipient_after);
    parties[&t.recipient]["ledger"]["labor"]=json!(transfer.labor_after);
    parties[&t.recipient]["fatigue"]=json!(transfer.fatigue_after);
    for (household,total)in [(&t.donor,&transfer.donor_after),(&t.recipient,&transfer.recipient_after)]{
        parties[household]["ledger"]["aid_received_food"]=json!(total.received);
        parties[household]["ledger"]["aid_given_food"]=json!(total.given);
    }
    book.commit_consumption(&transfer);
    crate::actions::complete_action(&mut world["regional_graph"],action,id);Ok(id)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    // Controlled aid decisions, not natural weighted production. The offer
    // fixture spends real work and publishes it; the meal fixture models the
    // source debit and uses the public reproductive-support observer.
    pub(crate) fn prepared()->(Value,Terms,String){prepared_from(super::super::tests::fixture())}
    pub(crate) fn prepared_with_accounts()->(Value,Terms,String){prepared_from(super::super::tests::fixture_with_accounts())}
    fn prepared_from((mut w,t,a):(Value,Terms,String))->(Value,Terms,String){
        let opening=publish_open(&mut w,&t,&a).unwrap();
        let p=&mut w["society"]["frontier"]["parties"]["recipient"];
        p["name"]=json!("Birch household");p["ledger"]=json!({"initial_food":0,"consumed_food":0,"labor":0});p["hunger"]=json!(0);
        let before=BeforeMeal::observe(&w["society"],&w["regional_graph"],"recipient",10).unwrap();
        let priority=crate::residents::survival::observe(&w["society"],&w["regional_graph"],&w["society"]["frontier"]["parties"]["recipient"],&Value::Null,2,2,false);
        let d=json!({"id":"world/frontier/recipient/day/10","day":10,"action":"food_aid_accept","chosen":"food_aid_accept","accepted":true,
            "actor_id":"recipient/adult","actor_name":"recipient/adult","group_id":"recipient","group_name":"Birch household","member_ids":["recipient/adult"],
            "options":{"food_aid_accept":8,"rest":3},"survival_priority":priority,
            "food_aid_context":{"terms":t,"opening_journal":opening,"before_meal":before}});
        crate::history::record(&mut w,"decision","food_aid_accept","recipient",json!({"action_id":d["id"],"decision":d}),10,"frontier_needs",json!([1,1]));
        let graph=w["regional_graph"].clone();crate::residents::food_aid::meal::tests::apply(&mut w["society"],&graph,&before,&d);
        (w,t,s(&d["id"]).into())
    }
    #[test]fn shared_acceptance_core_preserves_book_on_refusal_and_matches_cold_commit(){
        let(mut warm,t,a)=prepared();let mut cold=warm.clone();
        let mut book=load(&warm,10).unwrap();let original=book.clone();
        warm["regional_graph"]["committed_actions"][&a]=json!(0);
        let refused=warm.clone();
        assert_eq!(accept_in(&mut warm,&mut book,&t.donor,&a,10),Err(Error::Action("duplicate_action".into())));
        assert_eq!(warm,refused);assert_eq!(book,original);
        warm["regional_graph"]["committed_actions"].as_object_mut().unwrap().remove(&a);
        let id=accept_in(&mut warm,&mut book,&t.donor,&a,10).unwrap();
        // Execution core leaves persistence to its exclusive caller.
        assert_eq!(warm["society"]["food_aid"],json!(original));
        warm["society"]["food_aid"]=json!(book);
        assert_eq!(id,accept(&mut cold,&t.donor,&a,10).unwrap());assert_eq!(warm,cold);
        assert_eq!(load(&warm,10).unwrap(),book);
    }
    #[test]fn independent_recipient_spends_one_action_and_moves_exact_conserved_food(){
        let(mut w,t,a)=prepared();let meal=w["society"]["people"]["recipient/adult"]["reproductive"]["food"].clone();
        // Complete initial-food annotations for this deliberately minimal fixture;
        // these counters describe its pre-existing physical food, not a grant.
        w["society"]["frontier"]["parties"][&t.donor]["ledger"]["initial_food"]=json!(25);
        w["society"]["frontier"]["parties"][&t.recipient]["ledger"]["initial_food"]=json!(0);
        let donor_account=crate::residents::food_aid::accounts::Account::observe(&w["society"],&t.donor).unwrap();
        let recipient_account=crate::residents::food_aid::accounts::Account::observe(&w["society"],&t.recipient).unwrap();
        let old_donor_claim=w["society"]["labor"]["claims"][&t.author].clone();let id=accept(&mut w,&t.donor,&a,10).unwrap();
        let p=&w["society"]["frontier"]["parties"];assert_eq!(p[&t.donor]["food"],14);assert_eq!(p[&t.recipient]["food"],4);
        assert_eq!(i(&p[&t.donor]["food"])+i(&p[&t.recipient]["food"]),18);
        assert_eq!(p[&t.recipient]["ledger"]["labor"],1);assert_eq!(p[&t.recipient]["fatigue"],1);
        assert_eq!(p[&t.donor]["ledger"]["consumed_food"],7);assert_eq!(p[&t.recipient]["ledger"]["consumed_food"],0);
        assert_eq!(w["society"]["people"]["recipient/adult"]["reproductive"]["food"],meal);assert_eq!(meal["score"],0);
        assert_eq!(w["society"]["labor"]["claims"][&t.author],old_donor_claim);
        assert_eq!(w["society"]["labor"]["claims"]["recipient/adult"],a);assert_eq!(w["regional_graph"]["committed_actions"][&a],id);
        for opening in [&donor_account,&recipient_account]{
            let closing=crate::residents::food_aid::accounts::Account::observe(&w["society"],&opening.household).unwrap();
            assert_eq!(closing.unexplained_food(),0);assert!(closing.check_change(opening).is_ok());
        }
        let book=load(&w,10).unwrap();assert!(book.active.is_empty());assert_eq!(book.transfers[&t.donor],Totals{given:4,received:0});assert_eq!(book.transfers[&t.recipient],Totals{given:0,received:4});
    }
    #[test]fn anchored_actual_transfer_balances_against_the_pre_meal_opening(){
        let(mut w,t,a)=prepared_from(super::super::tests::fixture_with_accounts());accept(&mut w,&t.donor,&a,10).unwrap();
        let book=load(&w,10).unwrap();assert!(book.accounts.as_ref().unwrap().check(&w).is_ok());
        w["society"]["frontier"]["parties"][&t.recipient]["food"]=json!(5);let old=w.clone();
        assert_eq!(load(&w,10),Err(Error::Book));assert_eq!(w,old);
    }
    #[test]fn cold_anchored_transfer_checks_all_accounts_and_its_original_digest(){
        let(mut w,t,a)=prepared_from(super::super::tests::fixture_with_accounts());accept(&mut w,&t.donor,&a,10).unwrap();let expected=load(&w,10).unwrap();
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let arc=&mut w["setting_history"]["chronicle"];
        arc["blocks"]=json!([crate::codec::pack(&rows).unwrap()]);arc["tail"]=json!([]);arc["tail_bytes"]=json!(0);arc["index"]=json!({});
        for row in &rows{arc["index"][i(&row["id"]).to_string()]=json!(0);}
        w["setting_history"]["events"]=json!([]);w["society"]["decisions"]=json!({});
        let restored:Value=serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();assert_eq!(load(&restored,10).unwrap(),expected);
    }
    #[test]fn completed_acceptance_cannot_transfer_twice(){
        let(mut w,t,a)=prepared();accept(&mut w,&t.donor,&a,10).unwrap();let old=w.clone();assert_eq!(accept(&mut w,&t.donor,&a,10),Err(Error::Unknown));assert_eq!(w,old);
    }
    #[test]fn declined_missing_or_changed_choices_never_spend_work_or_move_food(){
        for field in ["accepted","chosen","options","opening_journal","terms","actor"]{
            let(mut w,t,a)=prepared();let d=&mut w["society"]["decisions"][&a];
            match field{"accepted"=>d["accepted"]=json!(false),"chosen"=>d["chosen"]=json!("rest"),"options"=>d["options"]["food_aid_accept"]=json!(0),
                "opening_journal"=>d["food_aid_context"]["opening_journal"]=json!(999),"terms"=>d["food_aid_context"]["terms"]["quantity"]=json!(3),
                _=>d["actor_id"]=json!("recipient/child")};
            let before=w.clone();assert!(accept(&mut w,&t.donor,&a,10).is_err(),"{field}");assert_eq!(w,before,"{field}");
        }
        let(mut w,t,a)=prepared();w["society"]["decisions"].as_object_mut().unwrap().remove(&a);let old=w.clone();assert!(accept(&mut w,&t.donor,&a,10).is_err());assert_eq!(w,old);
    }
    #[test]fn a_copied_current_choice_cannot_replace_the_published_recipient_decision(){
        let(mut w,t,a)=prepared();
        let row=w["setting_history"]["events"].as_array_mut().unwrap().iter_mut().find(|r|r["domain"]=="decision").unwrap();
        row["data"]["decision"]["options"]["rest"]=json!(9);
        let old=w.clone();assert_eq!(accept(&mut w,&t.donor,&a,10),Err(Error::Decision));assert_eq!(w,old);
    }
    #[test]fn carried_food_is_rechecked_and_outside_reserves_cannot_cover_a_shortfall(){
        let(mut w,t,a)=prepared();w["society"]["frontier"]["parties"][&t.donor]["food"]=json!(10);
        accept(&mut w,&t.donor,&a,10).unwrap();assert_eq!(w["society"]["frontier"]["parties"][&t.donor]["food"],6);
        let(mut w,t,a)=prepared();w["society"]["frontier"]["parties"][&t.donor]["food"]=json!(7);
        w["society"]["sites"]["granary"]=json!({"food_reserve":9999});let old=w.clone();
        assert_eq!(accept(&mut w,&t.donor,&a,10),Err(Error::Refused(super::super::super::Refusal::Food)));assert_eq!(w,old);
    }
    #[test]fn changed_rosters_locations_and_expiry_preserve_physical_stock(){
        for kind in ["dead_author","moving","new_dependent","expired"]{
            let(mut w,t,a)=prepared();match kind{
                "dead_author"=>w["society"]["people"][&t.author]["alive"]=json!(false),
                "moving"=>w["society"]["frontier"]["parties"][&t.donor]["travel"]=json!({"remaining":2}),
                "new_dependent"=>{w["society"]["people"]["baby"]=json!({"id":"baby","name":"Baby","alive":true,"born_day":10,"household_id":t.donor,"location":t.donor});w["society"]["frontier"]["parties"][&t.donor]["household_members"].as_array_mut().unwrap().push(json!("baby"));}
                _=>{w["regional_graph"]["simulation_day"]=json!(11);w["regional_graph"]["day_work"]["day"]=json!(12);}
            }
            let old=w.clone();assert!(accept(&mut w,&t.donor,&a,if kind=="expired"{12}else{10}).is_err(),"{kind}");assert_eq!(w,old,"{kind}");
        }
    }
    #[test]fn labor_and_lease_collisions_refuse_before_any_mutation(){
        for kind in ["worker","work_action","duplicate","capacity","future_clock","bad_index","labor_overflow"]{
            let(mut w,t,a)=prepared();match kind{
                "worker"=>w["society"]["labor"]["claims"]["recipient/adult"]=json!("other"),
                "work_action"=>w["society"]["labor"]["actions"][&a]=json!({"kind":"other"}),
                "duplicate"=>w["regional_graph"]["committed_actions"][&a]=json!(0),
                "capacity"=>w["regional_graph"]["committed_actions"]=Value::Object((0..crate::actions::MAX_ACTION_RECEIPTS).map(|n|(format!("lease/{n}"),json!(0))).collect()),
                "future_clock"=>w["regional_graph"]["action_day"]=json!(11),
                "labor_overflow"=>w["society"]["frontier"]["parties"][&t.recipient]["ledger"]["labor"]=json!(i64::MAX),
                _=>w["regional_graph"]["committed_actions"]=json!([]),
            }
            let old=w.clone();assert!(accept(&mut w,&t.donor,&a,10).is_err(),"{kind}");assert_eq!(w,old,"{kind}");
        }
    }
    #[test]fn accepting_after_a_different_or_unperformed_meal_is_not_allowed(){
        let(mut w,t,a)=prepared();w["society"]["frontier"]["parties"][&t.recipient]["hunger"]=json!(0);let old=w.clone();
        assert_eq!(accept(&mut w,&t.donor,&a,10),Err(Error::Meal));assert_eq!(w,old);
    }
    #[test]fn cold_codec_replay_retains_both_decisions_transfers_and_counters(){
        let(mut w,t,a)=prepared();accept(&mut w,&t.donor,&a,10).unwrap();let expected=load(&w,10).unwrap();
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();assert!(rows.len()<=64);
        for floating in [false,true]{
            let mut cold=w.clone();let arc=&mut cold["setting_history"]["chronicle"];
            arc["blocks"]=json!([crate::codec::pack(&rows).unwrap()]);arc["tail"]=json!([]);arc["tail_bytes"]=json!(0);arc["index"]=json!({});
            for row in &rows{arc["index"][i(&row["id"]).to_string()]=if floating{json!(0.0)}else{json!(0)};}
            cold["setting_history"]["events"]=json!([]);cold["society"]["decisions"]=json!({});cold["society"]["labor"]=json!({"day":11,"claims":{},"actions":{}});
            let restored:Value=serde_json::from_slice(&serde_json::to_vec(&cold).unwrap()).unwrap();assert_eq!(load(&restored,10).unwrap_err(),Error::Frame);
            cold["society"]["labor"]["day"]=json!(10);let restored:Value=serde_json::from_slice(&serde_json::to_vec(&cold).unwrap()).unwrap();assert_eq!(load(&restored,10).unwrap(),expected);
        }
    }
    #[test]fn forged_transfer_totals_and_party_counters_do_not_pass_replay(){
        for field in ["book","party","unrecorded_party"]{
            let(mut w,t,a)=prepared();accept(&mut w,&t.donor,&a,10).unwrap();match field{
                "book"=>w["society"]["food_aid"]["transfers"][&t.donor]["given"]=json!(99),
                "party"=>w["society"]["frontier"]["parties"][&t.recipient]["ledger"]["aid_received_food"]=json!(99),
                _=>w["society"]["frontier"]["parties"]["stranger"]=json!({"ledger":{"aid_received_food":99}}),
            }
            assert_eq!(load(&w,10),Err(Error::Book),"{field}");
        }
    }
}
