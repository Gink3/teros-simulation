//! Addressed, paid communication of actual municipal allowances. Knowing about
//! an allowance neither accepts it nor moves food, and never spreads by proximity.
use super::{food_authority,food_grants::{self,Approval,Beneficiary,Purpose}};
use crate::{residents::food_aid::Member,util::{array,canonical,s}};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use std::collections::{BTreeMap,BTreeSet};
pub const MODEL:&str="municipal_food_notices_v1";
pub const ACTION:&str="municipal_food_grant_notice";
const DECLARATION:&str="municipal_food_notices_model";
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Error{Grant(food_grants::Error),Frame,History,Proof,Source,Stale,Unavailable,NoPreference,AlreadyKnown,Work,Overflow,Action(String)}
impl From<food_grants::Error> for Error{fn from(e:food_grants::Error)->Self{Self::Grant(e)}}
pub fn is_refusal(e:&Error)->bool{match e{
    Error::Grant(e)=>food_grants::is_refusal(e),Error::Stale|Error::Unavailable|Error::NoPreference|Error::AlreadyKnown=>true,
    Error::Action(e)=>["duplicate_action","action_capacity"].contains(&e.as_str()),_=>false,
}}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration{version:u32,model:String,world:String,started_day:i64,first_sequence:i64}
fn declaration(history:&Value,now:i64)->Result<Declaration,Error>{
    let d:Declaration=serde_json::from_value(history[DECLARATION].clone()).map_err(|_|Error::Proof)?;
    if d.version!=1||d.model!=MODEL||d.world.is_empty()||history["world"]!=d.world||d.started_day<0||d.started_day>now/crate::DAY
        ||d.first_sequence<1||history["sequence"].as_i64().map_or(true,|n|n<d.first_sequence)||history.get("municipal_food_grants_model").is_none(){return Err(Error::Proof);}Ok(d)
}
pub(crate) fn declaration_valid(history:&Value,now:i64)->bool{history.get(DECLARATION).is_none()||declaration(history,now).is_ok()}
pub(crate) fn proof_context(history:&Value)->Option<Value>{history.get(DECLARATION).cloned()}
pub(crate) fn event_declared(row:&Value,history:&Value)->bool{
    if row["data"].get("municipal_food_notices").is_none(){return true;}
    let Some(at)=row["at"].as_i64()else{return false;};let Ok(d)=declaration(history,at)else{return false;};
    row["id"].as_i64().is_some_and(|id|id>=d.first_sequence)&&at>=d.started_day*crate::DAY
}
pub(crate) fn errors(world:&Value)->Vec<String>{
    if world["setting_history"].get(DECLARATION).is_none(){return Vec::new();}
    match load(world){Ok(_)=>Vec::new(),Err(e)=>vec![format!("Invalid municipal food notices: {e:?}")]}
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent{pub grant:String,pub approval:i64,pub speaker:Member,pub recipient:Beneficiary,pub location:String,pub decision:Value}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope{version:u32,world:String,intent:Intent,source:Value}
/// Replay-derived addressed knowledge only. It cannot be deserialized as authority.
#[derive(Clone,Debug,PartialEq)]
pub struct Book{world:String,heard:BTreeMap<String,(String,i64)>,actions:BTreeSet<String>}
fn day(world:&Value)->Result<i64,Error>{food_authority::clock(world).map_err(|e|Error::Grant(e.into()))}
fn beneficiary(a:&Approval)->Result<&Beneficiary,Error>{match &a.proposal.purpose{Purpose::Issue{beneficiary,..}=>Ok(beneficiary),_=>Err(Error::Proof)}}
fn live_member(world:&Value,member:&Member,day:i64)->Result<(),Error>{
    let p=&world["society"]["people"][&member.id];
    if p["id"]!=member.id||p["name"]!=member.name||p["born_day"]!=member.born_day||p["alive"]!=true
        ||day.checked_sub(member.born_day).map_or(true,|n|n<16*365){return Err(Error::Unavailable);}Ok(())
}
fn selected(seed:i64,actor:&str,grant:&str,day:i64,counter:i64,options:&Value)->Result<(usize,&'static str),Error>{
    let options=options.as_object().ok_or(Error::Proof)?;if options.len()!=2||counter<0{return Err(Error::Proof);}counter.checked_add(1).ok_or(Error::Overflow)?;
    let mut total=0_i64;for k in ["tell","withhold"]{total=total.checked_add(options.get(k).and_then(Value::as_i64).filter(|n|*n>=0).ok_or(Error::Proof)?).ok_or(Error::Overflow)?;}
    if total==0{return Err(Error::NoPreference);}
    let draw=crate::geography::roll(seed,actor,&format!("municipal-food-notice/{grant}/{day}/{counter}"),usize::try_from(total).map_err(|_|Error::Overflow)?);
    Ok((draw,if i64::try_from(draw).map_err(|_|Error::Overflow)?<options["tell"].as_i64().unwrap(){"tell"}else{"withhold"}))
}
fn choose(world:&Value,a:&Approval,location:&str,day:i64)->Result<Value,Error>{
    let person=&world["society"]["people"][&a.closer.id];let mut options=json!({});
    for k in ["tell","withhold"]{options[k]=person["weights"].get(format!("food_grant_notice_{k}")).cloned().unwrap_or(json!(0));}
    let seed=world["society"]["seed"].as_i64().ok_or(Error::Proof)?;let counter=person["decision_counter"].as_i64().ok_or(Error::Proof)?;
    let(draw,chosen)=selected(seed,&a.closer.id,&a.proposal.id,day,counter,&options)?;
    Ok(json!({"id":format!("{}/food-grant-notice/{}/{}/{day}",a.proposal.authority.world,a.proposal.id,a.closer.id),
        "day":day,"action":ACTION,"chosen":chosen,"accepted":true,"actor_id":a.closer.id,"actor_name":a.closer.name,
        "group_id":a.proposal.authority.settlement,"group_name":a.proposal.authority.settlement_name,"member_ids":[a.closer.id],"options":options,
        "food_notice_context":{"model":MODEL,"grant":a.proposal.id,"approval":a.receipt,"recipient":beneficiary(a)?.person.id,"location":location,"seed":seed,"counter":counter,"draw":draw}}))
}
fn prepare_in(world:&Value,a:&Approval,book:&Book)->Result<Intent,Error>{
    let day=day(world)?;let recipient=beneficiary(a)?;
    if book.world!=a.proposal.authority.world{return Err(Error::Frame);}
    if recipient.person.id==a.closer.id||book.heard.contains_key(&a.proposal.id){return Err(Error::AlreadyKnown);}
    live_member(world,&a.closer,day)?;live_member(world,&recipient.person,day)?;
    let location=s(&world["society"]["people"][&a.closer.id]["location"]).to_owned();
    if food_grants::chunk(world,&location)?!=a.proposal.chunk||world["society"]["people"][&recipient.person.id]["location"]!=recipient.location
        ||!crate::residents::worker_available_in_state(&world["society"],&a.closer.id,&location,day,ACTION){return Err(Error::Unavailable);}
    if let Some(labor)=world["society"].get("labor"){
        if !labor.is_object()||labor["version"]!=1||labor["day"].as_i64().map_or(true,|n|n<0||n>day)||!labor["claims"].is_object()||!labor["actions"].is_object(){return Err(Error::Work);}
    }
    if !world["society"]["decisions"].is_object()||!world["society"]["decision_order"].is_array(){return Err(Error::Proof);}
    let decision=choose(world,a,&location,day)?;
    if world["society"]["decisions"].get(s(&decision["id"])).is_some()||book.actions.contains(s(&decision["id"])){return Err(Error::Action("duplicate_action".into()));}
    Ok(Intent{grant:a.proposal.id.clone(),approval:a.receipt,speaker:a.closer.clone(),recipient:recipient.clone(),location,decision})
}
/// The actor is the actual closing voter, never a synthetic clerk or bystander.
pub fn prepare(world:&Value,grant:&str)->Result<Intent,Error>{
    let grants=food_grants::load(world)?;let a=grants.current_approval(world,grant)?;let book=load_in(world,&grants)?;prepare_in(world,&a,&book)
}
impl Intent{
    fn check(&self,world_id:&str)->Result<(),Error>{
        let d=&self.decision;let c=&d["food_notice_context"];let day=d["day"].as_i64().filter(|n|*n>=0).ok_or(Error::Proof)?;
        let seed=c["seed"].as_i64().ok_or(Error::Proof)?;let counter=c["counter"].as_i64().ok_or(Error::Proof)?;
        let(draw,chosen)=selected(seed,&self.speaker.id,&self.grant,day,counter,&d["options"]).map_err(|e|if e==Error::NoPreference{Error::Proof}else{e})?;
        if self.grant.is_empty()||self.approval<1||self.location.is_empty()||self.speaker.id==self.recipient.person.id
            ||[&self.speaker,&self.recipient.person].into_iter().any(|p|p.id.is_empty()||p.name.is_empty()||day.checked_sub(p.born_day).map_or(true,|n|n<16*365))
            ||d["id"]!=format!("{world_id}/food-grant-notice/{}/{}/{day}",self.grant,self.speaker.id)||d["action"]!=ACTION||d["chosen"]!=chosen||d["accepted"]!=true
            ||d["actor_id"]!=self.speaker.id||d["actor_name"]!=self.speaker.name||d["member_ids"]!=json!([self.speaker.id])
            ||c["model"]!=MODEL||c["grant"]!=self.grant||c["approval"]!=self.approval||c["recipient"]!=self.recipient.person.id||c["location"]!=self.location||c["draw"]!=json!(draw){return Err(Error::Proof);}Ok(())
    }
    fn work(&self)->Value{json!({"kind":ACTION,"location":self.location,"workers":[self.speaker.id]})}
    fn effects(&self)->Value{json!({"heard":self.decision["chosen"]=="tell","listener":self.recipient.person.id,"labor":1,"food_transferred":0})}
}
fn envelope(row:&Value)->Result<Envelope,Error>{
    if row["domain"]!="government"||row["kind"]!=ACTION||row["data"]["municipal_food_notices"]!=MODEL{return Err(Error::Proof);}
    let e:Envelope=serde_json::from_value(row["data"]["food_notice_event"].clone()).map_err(|_|Error::Proof)?;
    if e.version!=1||e.world.is_empty(){return Err(Error::Proof);}e.intent.check(&e.world)?;
    let d=&e.intent.decision;let parent=e.source["id"].as_i64().ok_or(Error::Source)?;
    let at=d["day"].as_i64().and_then(|n|n.checked_mul(crate::DAY)).ok_or(Error::Overflow)?;
    if !crate::history::valid_event(&e.source,at,parent)||e.source["domain"]!="decision"||e.source["kind"]!=ACTION||e.source["subject"]!=d["group_id"]
        ||e.source["at"]!=at||e.source["cause"]!=ACTION||e.source["data"]["action_id"]!=d["id"]||e.source["data"]["decision"]!=*d
        ||parent<=e.intent.approval||row["id"].as_i64().map_or(true,|id|id<=parent)||row["at"]!=at||row["location"]!=e.source["location"]
        ||row["subject"]!=d["group_id"]||row["cause"]!=format!("history/{parent}")||row["data"]["action_id"]!=d["id"]
        ||row["data"]["work"]!=e.intent.work()||row["data"]["effects"]!=e.intent.effects()
        ||row["data"]["attribution"]!=json!({"actor_id":d["actor_id"],"actor_name":d["actor_name"],"group_id":d["group_id"],"group_name":d["group_name"]}){return Err(Error::Proof);}Ok(e)
}
pub fn event_valid(row:&Value)->bool{row["data"].get("municipal_food_notices").is_none()||envelope(row).is_ok()}
fn same_source(a:&Value,b:&Value)->bool{
    let mut a=a.clone();let mut b=b.clone();for r in [&mut a,&mut b]{if let Some(data)=r["data"].as_object_mut(){data.remove("archive_evidence");}}canonical(&a)==canonical(&b)
}
pub(super) fn load_in(world:&Value,grants:&food_grants::Book)->Result<Book,Error>{
    let _scope=crate::profiling::scope("food_notice.replay");crate::profiling::counts(||[("food_notice.book_replays",1)]);
    let day=day(world)?;let now=day.checked_mul(crate::DAY).ok_or(Error::Overflow)?;
    let history=&world["setting_history"];let world_id=s(&world["regional_graph"]["world"]);
    if world_id.is_empty()||history["world"]!=world_id||world["society"]["world"]!=world_id{return Err(Error::Frame);}
    if !crate::chronicle::validate(history,now).is_empty(){return Err(Error::History);}
    let rows=crate::chronicle::rows(history).map_err(|_|Error::History)?;
    let by_id:BTreeMap<_,_>=rows.iter().filter_map(|r|r["id"].as_i64().map(|id|(id,r))).collect();if by_id.len()!=rows.len(){return Err(Error::History);}
    let mut book=Book{world:world_id.into(),heard:BTreeMap::new(),actions:BTreeSet::new()};let mut first=true;
    for row in &rows{
        if row["data"].get("municipal_food_notices").is_none(){continue;}
        let e=envelope(row)?;let id=row["id"].as_i64().ok_or(Error::Proof)?;let parent=e.source["id"].as_i64().ok_or(Error::Proof)?;
        if first{let declared=declaration(history,now)?;if id!=declared.first_sequence||row["at"]!=declared.started_day*crate::DAY{return Err(Error::Proof);}first=false;}
        if e.world!=world_id||!event_declared(row,history)||!same_source(by_id.get(&parent).ok_or(Error::Source)?,&e.source){return Err(Error::Source);}
        let a=grants.approved_before(&e.intent.grant,parent).map_err(|_|Error::Source)?;let p=&a.proposal;let d=&e.intent.decision;
        let mut authority=p.authority.clone();authority.observed_day=d["day"].as_i64().ok_or(Error::Proof)?;
        authority.check_history(history,&rows,parent-1).map_err(|_|Error::Source)?;
        if a.receipt!=e.intent.approval||a.closer!=e.intent.speaker||beneficiary(&a)?!=&e.intent.recipient||d["group_id"]!=p.authority.settlement
            ||d["group_name"]!=p.authority.settlement_name||row["location"]!=json!(p.chunk)||d["day"].as_i64().map_or(true,|n|n<p.created_day||n>p.expires_day)
            ||book.heard.contains_key(&p.id)||!book.actions.insert(s(&d["id"]).into()){return Err(Error::Proof);}
        if d["chosen"]=="tell"{book.heard.insert(p.id.clone(),(e.intent.recipient.person.id.clone(),id));}
    }
    if first&&history.get(DECLARATION).is_some(){return Err(Error::Proof);}Ok(book)
}
impl Book{
    pub(super) fn known_before(&self,a:&Approval,person:&str,before:i64)->Result<Option<i64>,Error>{
        if self.world!=a.proposal.authority.world{return Err(Error::Frame);}
        if beneficiary(a)?.person.id!=person{return Ok(None);}
        let receipt=if a.closer.id==person{Some(a.receipt)}else{self.heard.get(&a.proposal.id).filter(|(id,_)|id==person).map(|(_,r)|*r)};
        Ok(receipt.filter(|id|*id<before))
    }
}
pub fn load(world:&Value)->Result<Book,Error>{let grants=food_grants::load(world)?;load_in(world,&grants)}
/// Current knowledge of a still-effective allowance. A closing voter already
/// knows their own outcome; everyone else needs an actual addressed hearing.
pub fn awareness(world:&Value,grant:&str,person:&str)->Result<Option<Value>,Error>{
    let grants=food_grants::load(world)?;let a=grants.current_approval(world,grant)?;let book=load_in(world,&grants)?;
    if beneficiary(&a)?.person.id!=person{return Ok(None);}
    let receipt=if a.closer.id==person{Some(a.receipt)}else{book.heard.get(grant).filter(|(id,_)|id==person).map(|(_,r)|*r)};
    Ok(receipt.map(|receipt|json!({"grant":a.proposal.public_view(),"approval":a.receipt,"knowledge_receipt":receipt})))
}
fn poison(world:&mut Value,error:Error)->Error{world["rust_execution"]["error"]=json!(format!("Municipal food notice failed after mutation: {error:?}"));error}
/// Execute the speaker's actual weighted tell/withhold choice. The listener
/// spends no labor and does not consent to or receive food by hearing a notice.
pub fn deliver(world:&mut Value,intent:&Intent)->Result<i64,Error>{
    let _scope=crate::profiling::scope("food_notice.deliver");
    let grants=food_grants::load(world)?;let a=grants.current_approval(world,&intent.grant)?;let book=load_in(world,&grants)?;
    let fresh=prepare_in(world,&a,&book)?;if canonical(&json!(fresh))!=canonical(&json!(intent)){return Err(Error::Stale);}
    let day=day(world)?;let action=s(&intent.decision["id"]);let actor=&intent.speaker.id;
    let seq=world["setting_history"]["sequence"].as_i64().ok_or(Error::History)?;let source_id=seq.checked_add(1).ok_or(Error::Overflow)?;let next=seq.checked_add(2).ok_or(Error::Overflow)?;
    crate::residents::food_aid::offers::request_lease_preflight(&world["regional_graph"],action,day).map_err(|e|match e{crate::residents::food_aid::offers::Error::Action(reason)=>Error::Action(reason),crate::residents::food_aid::offers::Error::Frame=>Error::Frame,_=>Error::Proof})?;
    let labor=&world["society"]["labor"];if labor["day"]==day&&labor["actions"].get(action).is_some(){return Err(Error::Work);}
    let counter=intent.decision["food_notice_context"]["counter"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    crate::actions::claim_action(&mut world["regional_graph"],action,day).map_err(|e|poison(world,Error::Action(e)))?;
    if !crate::residents::reserve_labor_in_state(&mut world["society"],day,action,ACTION,&intent.location,&[actor.clone()]){return Err(poison(world,Error::Work));}
    world["society"]["people"][actor]["decision_counter"]=json!(counter);
    let limit=crate::actions::receipt_limit(&world["regional_graph"]);crate::residents::remember_decision_with_limit(&mut world["society"],&intent.decision,limit);
    let recorded=crate::history::record(world,"decision",ACTION,&a.proposal.authority.settlement,json!({"action_id":action,"decision":intent.decision}),day,ACTION,json!(a.proposal.chunk));
    if recorded!=source_id||world["rust_execution"].get("error").is_some(){return Err(poison(world,Error::History));}
    let source=match array(&world["setting_history"]["events"]).iter().find(|r|r["id"]==recorded){Some(r)=>r.clone(),None=>return Err(poison(world,Error::History))};
    let e=Envelope{version:1,world:book.world.clone(),intent:intent.clone(),source};
    if world["setting_history"].get(DECLARATION).is_none(){world["setting_history"][DECLARATION]=json!(Declaration{version:1,model:MODEL.into(),world:book.world,started_day:day,first_sequence:next});}
    let id=crate::history::record(world,"government",ACTION,&a.proposal.authority.settlement,
        json!({"action_id":action,"municipal_food_notices":MODEL,"food_notice_event":e,"work":intent.work(),"effects":intent.effects()}),day,&format!("history/{recorded}"),json!(a.proposal.chunk));
    if id!=next||world["rust_execution"].get("error").is_some(){return Err(poison(world,Error::History));}
    crate::actions::complete_action(&mut world["regional_graph"],action,id);
    let Some(row)=array(&world["setting_history"]["events"]).iter().find(|r|r["id"]==id)else{return Err(poison(world,Error::History));};
    if !event_valid(row){return Err(poison(world,Error::Proof));}crate::profiling::counts(||[("food_notice.choices_executed",1)]);Ok(id)
}

#[cfg(test)]mod tests{
    use super::*;
    fn advance(w:&mut Value){let day=day(w).unwrap();w["regional_graph"]["simulation_day"]=json!(day);w["regional_graph"]["day_work"]=json!({"version":15,"day":day+1,"stage":20});}
    fn setup(self_recipient:bool)->(Value,food_grants::Proposal,String){
        let(mut w,town)=food_authority::tests::enacted("charter");advance(&mut w);
        let authority=food_authority::observe(&w,&town).unwrap();let voters:Vec<_>=authority.electorate.iter().map(|p|p.id.clone()).collect();
        let recipient=if self_recipient{&voters[authority.required-1]}else{&voters[0]};assert!(authority.required>1);
        for id in &voters{for prefix in ["food_grant","food_grant_revoke"]{for (choice,weight) in [("approve",1),("refuse",0),("abstain",0)]{w["society"]["people"][id]["weights"][format!("{prefix}_{choice}")]=json!(weight);}}}
        let p=food_grants::draft_issue(&w,&town,recipient,3,day(&w).unwrap()+4).unwrap();
        for id in voters.iter().take(authority.required){let intent=food_grants::prepare_vote(&w,&p,id).unwrap();food_grants::cast(&mut w,&intent).unwrap();}
        let closer=voters[authority.required-1].clone();advance(&mut w);
        for (choice,weight) in [("tell",1),("withhold",0)]{w["society"]["people"][&closer]["weights"][format!("food_grant_notice_{choice}")]=json!(weight);}
        (w,p,closer)
    }
    fn target(p:&food_grants::Proposal)->String{match &p.purpose{Purpose::Issue{beneficiary,..}=>beneficiary.person.id.clone(),_=>unreachable!()}}
    #[test]fn real_addressed_notice_spends_speakers_work_and_grants_only_individual_knowledge(){
        let(mut w,p,speaker)=setup(false);let recipient=target(&p);let before=w.clone();
        assert_eq!(awareness(&w,&p.id,&recipient).unwrap(),None);let intent=prepare(&w,&p.id).unwrap();assert!(w==before);
        let food:Vec<_>=array(&w["regional_graph"]["sites"]).iter().map(|s|s["food_reserve"].clone()).collect();
        let parties=w["society"]["frontier"]["parties"].clone();let counter=w["society"]["people"][&speaker]["decision_counter"].as_i64().unwrap();
        let receipt=deliver(&mut w,&intent).unwrap();let knowledge=awareness(&w,&p.id,&recipient).unwrap().unwrap();
        assert_eq!(knowledge["knowledge_receipt"],receipt);assert_eq!(knowledge["approval"],intent.approval);assert_eq!(w["society"]["people"][&speaker]["decision_counter"],counter+1);
        assert!(w["society"]["labor"]["claims"].get(&speaker).is_some());assert!(w["society"]["labor"]["claims"].get(&recipient).is_none());
        assert_eq!(array(&w["regional_graph"]["sites"]).iter().map(|s|s["food_reserve"].clone()).collect::<Vec<_>>(),food);assert_eq!(w["society"]["frontier"]["parties"],parties);
        assert_eq!(awareness(&w,&p.id,&speaker).unwrap(),None);assert_eq!(awareness(&w,&p.id,"bystander").unwrap(),None);
        let public=knowledge.to_string();for private in ["born_day","decision_counter","food_notice_context","sources","weights"]{assert!(!public.contains(private));}
        assert_eq!(prepare(&w,&p.id),Err(Error::AlreadyKnown));let before=w.clone();assert_eq!(deliver(&mut w,&intent),Err(Error::AlreadyKnown));assert!(w==before);
        assert!(crate::history::validate(&w["setting_history"],day(&w).unwrap()*crate::DAY).is_empty());assert!(load(&w).is_ok());
    }
    #[test]fn withholding_is_a_real_paid_choice_and_does_not_communicate(){
        let(mut w,p,speaker)=setup(false);w["society"]["people"][&speaker]["weights"]["food_grant_notice_tell"]=json!(0);w["society"]["people"][&speaker]["weights"]["food_grant_notice_withhold"]=json!(1);
        let intent=prepare(&w,&p.id).unwrap();assert_eq!(intent.decision["chosen"],"withhold");deliver(&mut w,&intent).unwrap();assert_eq!(awareness(&w,&p.id,&target(&p)).unwrap(),None);
        assert!(w["society"]["labor"]["claims"].get(&speaker).is_some());advance(&mut w);w["society"]["people"][&speaker]["weights"]["food_grant_notice_tell"]=json!(1);w["society"]["people"][&speaker]["weights"]["food_grant_notice_withhold"]=json!(0);
        let next=prepare(&w,&p.id).unwrap();deliver(&mut w,&next).unwrap();assert!(awareness(&w,&p.id,&target(&p)).unwrap().is_some());
    }
    #[test]fn a_recipient_who_cast_the_actual_closing_ballot_knows_their_own_outcome(){
        let(w,p,closer)=setup(true);assert_eq!(target(&p),closer);let known=awareness(&w,&p.id,&closer).unwrap().unwrap();assert_eq!(known["approval"],known["knowledge_receipt"]);assert_eq!(prepare(&w,&p.id),Err(Error::AlreadyKnown));assert!(w["setting_history"].get(DECLARATION).is_none());
    }
    #[test]fn no_default_notice_preferences_and_malformed_weights_do_not_mutate(){
        let(w,p,speaker)=setup(false);
        for value in [Value::Null,json!(0),json!(-1),json!("1"),json!(i64::MAX)]{
            let mut x=w.clone();let weights=x["society"]["people"][&speaker]["weights"].as_object_mut().unwrap();
            if value.is_null(){weights.remove("food_grant_notice_tell");}else{weights.insert("food_grant_notice_tell".into(),value.clone());}if value==json!(i64::MAX){weights.insert("food_grant_notice_withhold".into(),json!(1));}
            let before=x.clone();let err=prepare(&x,&p.id).unwrap_err();assert_eq!(err,if value.is_null()||value==json!(0){Error::NoPreference}else if value==json!(i64::MAX){Error::Overflow}else{Error::Proof});assert!(x==before);
        }
    }
    #[test]fn actual_presence_work_control_and_counter_are_rechecked_before_writes(){
        let(w,p,speaker)=setup(false);let intent=prepare(&w,&p.id).unwrap();let recipient=target(&p);
        for change in ["speaker_remote","recipient_remote","dead","busy","counter","weights","control","labor","frame"]{
            let mut x=w.clone();match change{
                "speaker_remote"=>x["society"]["people"][&speaker]["location"]=json!("away"),"recipient_remote"=>x["society"]["people"][&recipient]["location"]=json!("away"),
                "dead"=>x["society"]["people"][&speaker]["alive"]=json!(false),
                "busy"=>assert!(crate::residents::reserve_labor_in_state(&mut x["society"],day(&w).unwrap(),"other",ACTION,&intent.location,&[speaker.clone()])),
                "counter"=>x["society"]["people"][&speaker]["decision_counter"]=json!(i64::MAX),"weights"=>x["society"]["people"][&speaker]["weights"]["food_grant_notice_tell"]=json!(0),
                "control"=>x["regional_graph"]["sites"].as_array_mut().unwrap().iter_mut().find(|s|s["id"]==p.authority.settlement).unwrap()["controller"]=json!("other"),
                "labor"=>x["society"]["labor"]["day"]=json!("bad"),_=>x["society"]["world"]=json!("other"),
            }let before=x.clone();assert!(deliver(&mut x,&intent).is_err(),"{change}");assert!(x==before,"{change}");
        }
        let mut forged=intent.clone();forged.decision["chosen"]=json!("withhold");let mut x=w.clone();assert_eq!(deliver(&mut x,&forged),Err(Error::Stale));assert!(x==w);
    }
    #[test]fn action_capacity_and_duplicate_claims_refuse_before_spending_work(){
        let(w,p,_)=setup(false);let intent=prepare(&w,&p.id).unwrap();
        for duplicate in [true,false]{let mut x=w.clone();x["regional_graph"]["action_day"]=json!(day(&w).unwrap());x["regional_graph"]["committed_actions"]=json!({});
            if duplicate{x["regional_graph"]["committed_actions"][s(&intent.decision["id"])]=json!(77);}else{for n in 0..crate::actions::receipt_limit(&x["regional_graph"]){x["regional_graph"]["committed_actions"][format!("busy/{n}")]=json!(1);}}
            let before=x.clone();let err=deliver(&mut x,&intent).unwrap_err();assert!(is_refusal(&err));assert!(x==before);
        }
    }
    #[test]fn later_revocation_and_expiry_preserve_hearings_but_remove_current_access(){
        let(mut w,p,_)=setup(false);let intent=prepare(&w,&p.id).unwrap();deliver(&mut w,&intent).unwrap();let before=load(&w).unwrap();
        let mut expired=w.clone();expired["regional_graph"]["simulation_day"]=json!(p.expires_day);expired["regional_graph"]["day_work"]["day"]=json!(p.expires_day+1);
        assert_eq!(load(&expired).unwrap(),before);assert!(matches!(awareness(&expired,&p.id,&target(&p)),Err(Error::Grant(food_grants::Error::Expired))));
        advance(&mut w);let revoke=food_grants::draft_revoke(&w,&p.id,p.expires_day).unwrap();
        for member in revoke.authority.electorate.iter().take(revoke.authority.required){let vote=food_grants::prepare_vote(&w,&revoke,&member.id).unwrap();food_grants::cast(&mut w,&vote).unwrap();}
        assert_eq!(load(&w).unwrap(),before);assert!(matches!(awareness(&w,&p.id,&target(&p)),Err(Error::Grant(food_grants::Error::Closed))));
    }
    #[test]fn corrupt_historical_choices_and_missing_approval_sources_are_fatal_not_unavailable(){
        let(mut w,p,_)=setup(false);let intent=prepare(&w,&p.id).unwrap();deliver(&mut w,&intent).unwrap();
        let mut corrupt=intent.clone();corrupt.decision["options"]=json!({"tell":0,"withhold":0});assert_eq!(corrupt.check(s(&w["society"]["world"])),Err(Error::Proof));
        let(blank,_)=food_authority::tests::enacted("charter");let missing=food_grants::load(&blank).unwrap();let error=load_in(&w,&missing).unwrap_err();assert_eq!(error,Error::Source);assert!(!is_refusal(&error));
    }
    #[test]fn an_unapproved_or_different_allowance_cannot_inherit_a_hearing(){
        let(mut w,p,_)=setup(false);let intent=prepare(&w,&p.id).unwrap();deliver(&mut w,&intent).unwrap();
        let different=food_grants::draft_issue(&w,&p.authority.settlement,&target(&p),4,p.expires_day).unwrap();
        assert!(matches!(awareness(&w,&different.id,&target(&p)),Err(Error::Grant(food_grants::Error::Unknown))));
        advance(&mut w);let actor=&different.authority.electorate[0].id;let vote=food_grants::prepare_vote(&w,&different,actor).unwrap();food_grants::cast(&mut w,&vote).unwrap();
        assert!(matches!(prepare(&w,&different.id),Err(Error::Grant(food_grants::Error::Closed))));
        for member in different.authority.electorate.iter().take(different.authority.required).skip(1){let vote=food_grants::prepare_vote(&w,&different,&member.id).unwrap();food_grants::cast(&mut w,&vote).unwrap();}
        assert_eq!(awareness(&w,&different.id,&target(&p)).unwrap(),None);assert!(awareness(&w,&p.id,&target(&p)).unwrap().is_some());
    }
    #[test]fn a_recorded_later_office_vacancy_preserves_historical_communication(){
        let(mut w,p,_)=setup(false);let intent=prepare(&w,&p.id).unwrap();deliver(&mut w,&intent).unwrap();let prior=load(&w).unwrap();
        w["society"]["people"][&p.authority.leader.id]["alive"]=json!(false);let now=day(&w).unwrap();crate::government::reconcile(&mut w,now).unwrap();
        assert_eq!(load(&w).unwrap(),prior);assert!(awareness(&w,&p.id,&target(&p)).is_err());
    }
    #[test]fn archive_only_and_whole_native_owner_clone_reload_retain_addressed_knowledge(){
        use crate::native_document::NativeDocument;
        let(mut w,p,_)=setup(false);let now=day(&w).unwrap();crate::history::sample(&mut w,now-1);let intent=prepare(&w,&p.id).unwrap();deliver(&mut w,&intent).unwrap();crate::history::sample(&mut w,now);
        let expected=awareness(&w,&p.id,&target(&p)).unwrap();let book=load(&w).unwrap();w["setting_history"]["events"]=json!([]);assert_eq!(load(&w).unwrap(),book);let decoded=canonical(&w);
        let mut owner=NativeDocument::read(serde_json::to_vec(&w).unwrap().as_slice()).unwrap();let mut clone=owner.clone();
        for d in [&mut owner,&mut clone]{d.with_world(|v|{assert_eq!(load(v).unwrap(),book);assert_eq!(awareness(v,&p.id,&target(&p)).unwrap(),expected);}).unwrap();assert!(canonical(&serde_json::to_value(&*d).unwrap())==decoded);}
        let mut reload=NativeDocument::read(serde_json::to_vec(&owner).unwrap().as_slice()).unwrap();reload.with_world(|v|assert_eq!(load(v).unwrap(),book)).unwrap();assert!(canonical(&serde_json::to_value(&reload).unwrap())==decoded);
    }
    #[test]fn forged_notice_actor_address_work_source_and_effects_are_rejected(){
        let(mut w,p,_)=setup(false);let intent=prepare(&w,&p.id).unwrap();let id=deliver(&mut w,&intent).unwrap();let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let row=rows.iter().find(|r|r["id"]==id).unwrap();
        for change in ["actor","address","work","effect","source","choice"]{let mut bad=row.clone();match change{
            "actor"=>bad["data"]["food_notice_event"]["intent"]["speaker"]["id"]=json!("bystander"),"address"=>bad["data"]["food_notice_event"]["intent"]["recipient"]["person"]["id"]=json!("bystander"),
            "work"=>bad["data"]["work"]["workers"]=json!([]),"effect"=>bad["data"]["effects"]["food_transferred"]=json!(3),"source"=>bad["data"]["food_notice_event"]["source"]["data"]["extra"]=json!(true),
            _=>bad["data"]["food_notice_event"]["intent"]["decision"]["chosen"]=json!("withhold"),
        }if change=="source"{assert!(event_valid(&bad));}else{assert!(!event_valid(&bad),"{change}");}}
        w["setting_history"]["events"]=json!([]);w["setting_history"].as_object_mut().unwrap().remove(DECLARATION);assert!(load(&w).is_err());
    }
    #[test]fn warmed_proofs_do_not_hide_declaration_original_source_or_paid_hearing_changes(){
        use crate::{native_document::{NativeDocument,with_aid_history_proofs},validation_profile::{Report,Phase}};
        let(mut w,p,_)=setup(false);let intent=prepare(&w,&p.id).unwrap();let receipt=deliver(&mut w,&intent).unwrap();let row=crate::chronicle::rows(&w["setting_history"]).unwrap().into_iter().find(|r|r["id"]==receipt).unwrap();let source=row["data"]["food_notice_event"]["source"]["id"].as_i64().unwrap();w["setting_history"]["events"]=json!([]);
        // Seal real retained rows so this exercises actual block-proof reuse,
        // rather than an unsealed tail with no reusable blocks.
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let arc=&mut w["setting_history"]["chronicle"];
        arc["blocks"]=json!([]);arc["tail"]=json!([]);arc["tail_bytes"]=json!(0);arc["index"]=json!({});
        for (n,chunk) in rows.chunks(64).enumerate(){arc["blocks"].as_array_mut().unwrap().push(crate::codec::pack(chunk).unwrap());for row in chunk{arc["index"][row["id"].as_i64().unwrap().to_string()]=json!(n);}}
        for change in ["declaration","source","hearing"]{
            let mut owner=NativeDocument::read(serde_json::to_vec(&w).unwrap().as_slice()).unwrap();owner.with_world(|v|with_aid_history_proofs(v,||load(v))).unwrap().unwrap();
            let mut report=Report::new(true);owner.with_world(|v|report.measure(Phase::Checkpoint,||with_aid_history_proofs(v,||load(v)))).unwrap().unwrap().unwrap();
            assert!(crate::util::i(&report.finish()["phases"]["checkpoint"]["counters"]["archive.reused_blocks"])>0);
            owner.with_world(|v|{
                if change=="declaration"{v["setting_history"][DECLARATION]["first_sequence"]=json!(1);}else{
                    let mut changed=false;for block in v["setting_history"]["chronicle"]["blocks"].as_array_mut().unwrap(){let mut rows=crate::codec::decode(block,64).unwrap();let mut edited=false;
                        for row in &mut rows{if change=="source"&&row["id"]==source{row["data"]["extra"]=json!("changed");edited=true;}if change=="hearing"&&row["id"]==receipt{row["data"]["effects"]["heard"]=json!(false);edited=true;}}
                        if edited{*block=crate::codec::pack(&rows).unwrap();changed=true;}
                    }assert!(changed);
                }
            }).unwrap();
            if change=="declaration"{
                // Measure the first validation after editing the context. A
                // full load validates twice and can reuse the newly proved
                // context within that same call; that is not stale reuse.
                let mut report=Report::new(true);owner.with_world(|v|report.measure(Phase::Checkpoint,||with_aid_history_proofs(v,||Ok::<_,Error>(crate::chronicle::validate(&v["setting_history"],day(v).unwrap()*crate::DAY))))).unwrap().unwrap().unwrap();
                assert_eq!(crate::util::i(&report.finish()["phases"]["checkpoint"]["counters"]["archive.reused_blocks"]),0);
            }
            let result=owner.with_world(|v|with_aid_history_proofs(v,||load(v))).unwrap();assert!(result.is_err(),"{change}");assert!(!is_refusal(&result.unwrap_err()),"{change}");
        }
    }
    #[test]fn scheduler_checks_food_ledgers_on_the_saved_calendar_not_the_projection(){
        let(mut w,p,_)=setup(false);let intent=prepare(&w,&p.id).unwrap();deliver(&mut w,&intent).unwrap();
        assert!(crate::scheduler::validate_food_ledgers(&w).is_empty());let saved=w["regional_graph"]["simulation_day"].clone();
        w["regional_graph"]["simulation_day"]=w["regional_graph"]["day_work"]["day"].clone();
        // Public transaction clocks remain strict. The scheduler's state-only
        // validator can check institutional records in its projected calendar.
        assert_eq!(food_authority::clock(&w),Err(food_authority::Error::Frame));
        assert!(crate::government::validate_at(&w["society"],&w["regional_graph"],crate::util::i(&w["regional_graph"]["simulation_day"])).is_empty());
        w["regional_graph"]["simulation_day"]=saved;assert!(crate::scheduler::validate_food_ledgers(&w).is_empty());
    }

}
