//! Receipt-replayed request messages. This low-level component is not policy
//! activation or scheduler dispatch. Callers own and must persist the updated
//! book together with the complete world; no donor learns a request by replay.
use super::{communication::{self,Communication,HeardNeed},meal::{self,MealEvidence},public_need::PublicNeed,Intent,ACTION};
use crate::util::{array,canonical,s};
use serde::{Serialize,Deserialize};
use serde_json::{json,Value};
use std::collections::BTreeMap;
pub const MODEL:&str="household_food_requests_v1";
#[path="pass.rs"]
mod pass;
pub(crate) use pass::Pass;
#[path="responses.rs"]
mod responses;
pub use responses::{ResponseLink,OfferedResponse,RESPOND,RESPONSE_MODEL};
#[path="revocations.rs"]
mod revocations;
pub use revocations::revoke_in;
use revocations::Revocation;
#[path="withdrawal_pass.rs"]
mod withdrawal_pass;
use withdrawal_pass::RetractionAttempt;
pub(in crate::residents::food_aid) use responses::response_current_from_history;
pub(crate) use responses::{check_response_choice,check_response_source,is_response_row,is_response_attempt,check_response_attempt_source};
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Error{Frame,Book,Proof,Source,AlreadyOpen,Repeated,NotOpen,Meal(meal::Error),Retraction(super::retraction::meal::Error),Work,Overflow,History,AlreadyHeard,Contact(communication::Error),Action(String)}
/// Only ordinary changed availability or finite lease refusals may be handled
/// as an unsuccessful chosen action. Corrupt proof/history/frame/arithmetic
/// remains a scheduler/validation failure, never a silently skipped request.
pub fn is_refusal(error:&Error)->bool{
    match error{
        Error::AlreadyOpen|Error::Repeated|Error::NotOpen|Error::Retraction(super::retraction::meal::Error::ChangedHousehold|super::retraction::meal::Error::Unavailable)|Error::AlreadyHeard|Error::Contact(communication::Error::Unavailable)|Error::Meal(meal::Error::ChangedHousehold|meal::Error::Unavailable)=>true,
        Error::Action(reason)=>["duplicate_action","action_capacity"].contains(&reason.as_str()),
        _=>false,
    }
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Baseline{pub version:u32,pub world:String,pub day:i64,pub sequence:i64}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opening{
    pub evidence:MealEvidence,pub need:PublicNeed,pub work:Value,
    pub labor_before:i64,pub labor_after:i64,pub fatigue_after:i64,
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Active{receipt:i64,opening:Opening}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Knowledge{receipt:i64,communication:Communication}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublishedNeed{pub receipt:i64,pub need:PublicNeed}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book{
    baseline:Baseline,last_sequence:i64,last_day:i64,
    active:BTreeMap<String,Active>,last_request_day:BTreeMap<String,i64>,
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]
    heard:BTreeMap<String,BTreeMap<i64,Knowledge>>,
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]
    offered:BTreeMap<i64,OfferedResponse>,
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(tag="kind",content="value",rename_all="snake_case",deny_unknown_fields)]
enum Change{Open(Opening),Hear(Communication),Unavailable(Attempt),Revoke(Revocation),RevokeUnavailable(RetractionAttempt),Expire{household:String,opening_receipt:i64,day:i64}}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
enum Reason{ChangedHousehold,Unavailable,DuplicateAction,ActionCapacity}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Attempt{intent:Intent,decision_receipt:Value,reason:Reason}
impl Attempt{
    fn check(&self)->Result<(),Error>{
        meal::check_source(&self.intent,&self.decision_receipt).map_err(Error::Meal)?;
        let contact:communication::Contact=serde_json::from_value(self.intent.decision["food_request_context"]["contact"].clone()).map_err(|_|Error::Proof)?;
        contact.check_shape().map_err(Error::Contact)?;let r=&self.intent.request;
        if contact.world!=r.world||contact.day!=r.observed_day||contact.chunk!=r.chunk||contact.household==r.household{return Err(Error::Proof);}Ok(())
    }
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope{version:u32,world:String,change:Change}
impl Opening{
    fn check(&self)->Result<(),Error>{
        self.evidence.check_retained().map_err(Error::Meal)?;
        self.need.check_against(&self.evidence).map_err(|_|Error::Proof)?;
        let r=&self.evidence.intent.request;
        if self.work!=json!({"kind":ACTION,"location":r.household,"workers":[r.author]})
            ||self.labor_before<0||self.labor_before.checked_add(1)!=Some(self.labor_after)
            ||r.before_meal.fatigue>=6||self.fatigue_after!=r.before_meal.fatigue+1{return Err(Error::Work);}
        Ok(())
    }
}
impl Baseline{
    fn check(&self)->Result<(),Error>{
        if self.version!=1||self.world.is_empty()||self.day<0||self.sequence<0{return Err(Error::Book);}Ok(())
    }
    /// Read a completed boundary; does not install a policy or mutate a world.
    pub fn observe(world:&Value)->Result<Self,Error>{
        let graph=&world["regional_graph"];let history=&world["setting_history"];
        let baseline=Self{version:1,world:s(&graph["world"]).into(),day:graph["simulation_day"].as_i64().ok_or(Error::Frame)?,sequence:history["sequence"].as_i64().ok_or(Error::Frame)?};
        baseline.check()?;
        if graph.get("day_work").is_some()||history["world"]!=baseline.world||world["society"]["world"]!=baseline.world{return Err(Error::Frame);}Ok(baseline)
    }
}
impl Book{
    pub fn empty(baseline:Baseline)->Result<Self,Error>{
        baseline.check()?;Ok(Self{last_sequence:baseline.sequence,last_day:baseline.day,baseline,active:BTreeMap::new(),last_request_day:BTreeMap::new(),heard:BTreeMap::new(),offered:BTreeMap::new()})
    }
    /// Published information only; not proof of a communicated encounter or
    /// current stock/access. Expired entries never become current messages.
    pub fn public_needs(&self,world:&Value,day:i64)->Result<Vec<PublishedNeed>,Error>{
        self.check_current(world,day)?;
        Ok(self.active.values().filter(|a|day<=a.opening.need.expires_day)
            .map(|a|PublishedNeed{receipt:a.receipt,need:a.opening.need.clone()}).collect())
    }
    fn check_current(&self,world:&Value,day:i64)->Result<(),Error>{
        if world.get("rust_execution").is_some_and(|v|!v.is_null()&&!v.is_object())||world["rust_execution"].get("error").is_some(){return Err(Error::Book);}
        let graph=&world["regional_graph"];
        let observed=if let Some(work)=graph.get("day_work"){work["day"].as_i64()}else{graph["simulation_day"].as_i64()};
        if graph["world"]!=self.baseline.world||world["society"]["world"]!=self.baseline.world||observed!=Some(day)||day<self.last_day{return Err(Error::Frame);}
        if replay(&world["setting_history"],&self.baseline,day)?!=*self{return Err(Error::Book);}Ok(())
    }
    /// A living named recipient's actual retained observations. Published but
    /// unheard messages and a different/new publication are never inherited.
    pub fn known_needs(&self,world:&Value,listener:&str,day:i64)->Result<Vec<HeardNeed>,Error>{
        self.check_current(world,day)?;let person=&world["society"]["people"][listener];
        if person["id"]!=listener||s(&person["name"]).is_empty(){return Err(Error::Frame);}
        let alive=person["alive"].as_bool().ok_or(Error::Frame)?;if !alive{return Ok(vec![]);}
        Ok(self.heard.get(listener).into_iter().flat_map(|rows|rows.values()).filter(|known|{
            let p=&known.communication.publication;
            day<=p.need.expires_day&&self.active.get(&p.need.household).is_some_and(|a|a.receipt==p.receipt)
        }).map(|known|known.communication.public_view(known.receipt)).collect())
    }
    pub(super) fn may_request(&self,world:&str,household:&str,day:i64)->Result<bool,Error>{
        if self.baseline.world!=world||day<=self.baseline.day||day<self.last_day{return Err(Error::Frame);}
        Ok(!self.active.contains_key(household)&&!self.last_request_day.get(household).is_some_and(|d|*d>=day))
    }
    fn preflight_open(&self,opening:&Opening)->Result<(),Error>{
        opening.check()?;let r=&opening.evidence.intent.request;
        if r.world!=self.baseline.world||r.observed_day<=self.baseline.day||r.observed_day<self.last_day{return Err(Error::Book);}
        if self.active.contains_key(&r.household){return Err(Error::AlreadyOpen);}
        if self.last_request_day.get(&r.household).is_some_and(|day|*day>=r.observed_day){return Err(Error::Repeated);}Ok(())
    }
    fn apply(&mut self,row:&Value,envelope:&Envelope)->Result<(),Error>{
        let id=row["id"].as_i64().ok_or(Error::Proof)?;let at=row["at"].as_i64().ok_or(Error::Proof)?;
        if envelope.version!=1||envelope.world!=self.baseline.world||id<=self.last_sequence||at%crate::DAY!=0{return Err(Error::Proof);}
        let day=at/crate::DAY;if day<self.last_day{return Err(Error::Proof);}
        match &envelope.change{
            Change::Open(opening)=>{
                self.preflight_open(opening)?;let household=opening.need.household.clone();
                self.last_request_day.insert(household.clone(),day);self.active.insert(household,Active{receipt:id,opening:opening.clone()});
            }
            Change::Hear(communication)=>{
                communication.check_shape().map_err(Error::Contact)?;let p=&communication.publication;let c=&communication.contact;
                let active=self.active.get(&p.need.household).ok_or(Error::Proof)?;
                if active.receipt!=p.receipt||active.opening.need!=p.need||c.day!=day{return Err(Error::Proof);}
                let selected:communication::Contact=serde_json::from_value(active.opening.evidence.intent.decision["food_request_context"]["contact"].clone()).map_err(|_|Error::Proof)?;
                if selected!=*c{return Err(Error::Proof);}
                let known=self.heard.entry(c.member.id.clone()).or_default();
                if known.contains_key(&p.receipt){return Err(Error::AlreadyHeard);}
                known.insert(p.receipt,Knowledge{receipt:id,communication:communication.clone()});
            }
            Change::Unavailable(attempt)=>{
                attempt.check()?;let r=&attempt.intent.request;
                if r.observed_day!=day||!self.may_request(&r.world,&r.household,day)?{return Err(Error::Proof);}
                self.last_request_day.insert(r.household.clone(),day);
            }
            Change::Revoke(revocation)=>self.apply_revocation(revocation,day)?,
            Change::RevokeUnavailable(attempt)=>{attempt.check()?;self.check_retraction(&attempt.intent.draft)?;},
            Change::Expire{household,opening_receipt,day:expired_day}=>{
                let old=self.active.get(household).ok_or(Error::Proof)?;
                if expired_day!=&day||old.receipt!=*opening_receipt||day<=old.opening.need.expires_day{return Err(Error::Proof);}
                // Only the originally addressed individual can have heard
                // this publication. Keep expired encounters in history, not
                // in the current knowledge map of a long-running world.
                let listener=old.opening.evidence.intent.decision["food_request_context"]["contact"]["member"]["id"].as_str().map(str::to_owned);
                self.active.remove(household);self.offered.remove(opening_receipt);
                if let Some(listener)=listener{
                    if let Some(known)=self.heard.get_mut(&listener){known.remove(opening_receipt);if known.is_empty(){self.heard.remove(&listener);}}
                }
            }
        }
        self.last_sequence=id;self.last_day=day;Ok(())
    }
}
fn envelope(row:&Value)->Result<Envelope,Error>{
    if row["data"]["household_food_requests"]!=MODEL||row["domain"]!="household_requests"
        ||!["food_requested","food_request_heard","food_request_expired","food_request_unavailable","food_request_revoked","food_request_retraction_unavailable"].contains(&s(&row["kind"])){return Err(Error::Proof);}
    let e:Envelope=serde_json::from_value(row["data"]["request_event"].clone()).map_err(|_|Error::Proof)?;
    if e.version!=1||e.world.is_empty(){return Err(Error::Proof);}
    match &e.change{
        Change::Open(opening)=>{
            opening.check()?;let r=&opening.evidence.intent.request;let d=&opening.evidence.intent.decision;
            let parent=opening.evidence.decision_receipt["id"].as_i64().ok_or(Error::Proof)?;
            if row["kind"]!="food_requested"||r.world!=e.world||row["subject"]!=r.household
                ||row["at"].as_i64()!=r.observed_day.checked_mul(crate::DAY)||row["location"]!=json!(r.chunk)
                ||row["data"]["action_id"]!=d["id"]||row["cause"]!=format!("history/{parent}")
                ||row["id"].as_i64().map_or(true,|id|id<=parent)
                ||row["data"]["effects"]!=json!({"outcome":"food_requested","labor":1,"food_transferred":0})
                ||row["data"]["attribution"]!=json!({"actor_id":d["actor_id"],"actor_name":d["actor_name"],"group_id":d["group_id"],"group_name":d["group_name"]}){return Err(Error::Proof);}
        }
        Change::Hear(communication)=>{
            communication.check_shape().map_err(Error::Contact)?;let p=&communication.publication;let n=&p.need;let c=&communication.contact;
            if row["kind"]!="food_request_heard"||n.world!=e.world||row["subject"]!=c.household||row["data"]["action_id"]!=n.decision_id
                ||row["at"].as_i64()!=c.day.checked_mul(crate::DAY)||row["location"]!=json!(c.chunk)||row["cause"]!=format!("history/{}",p.receipt)
                ||row["id"].as_i64().map_or(true,|id|id<=p.receipt)
                ||row["data"]["effects"]!=json!({"outcome":"food_request_heard","labor":0,"food_transferred":0})
                ||row["data"]["attribution"]!=json!({"actor_id":n.author,"actor_name":n.author_name,"group_id":n.household,"group_name":n.household_name}){return Err(Error::Proof);}
        }
        Change::Unavailable(attempt)=>{
            attempt.check()?;let r=&attempt.intent.request;let d=&attempt.intent.decision;let parent=attempt.decision_receipt["id"].as_i64().ok_or(Error::Proof)?;
            if row["kind"]!="food_request_unavailable"||r.world!=e.world||row["subject"]!=r.household
                ||row["at"].as_i64()!=r.observed_day.checked_mul(crate::DAY)||row["location"]!=json!(r.chunk)
                ||row["data"]["action_id"]!=d["id"]||row["cause"]!=format!("history/{parent}")||row["id"].as_i64().map_or(true,|id|id<=parent)
                ||row["data"]["effects"]!=json!({"outcome":"food_request_unavailable","reason":attempt.reason,"labor":0,"food_transferred":0})
                ||row["data"]["attribution"]!=json!({"actor_id":d["actor_id"],"actor_name":d["actor_name"],"group_id":d["group_id"],"group_name":d["group_name"]}){return Err(Error::Proof);}
        }
        Change::Revoke(revocation)=>revocation.check_row(row,&e.world)?,
        Change::RevokeUnavailable(attempt)=>attempt.check_row(row,&e.world)?,
        Change::Expire{household,opening_receipt,day}=>{
            if household.is_empty()||*opening_receipt<=0||*day<1||row["kind"]!="food_request_expired"||row["subject"]!=*household
                ||row["cause"]!=format!("history/{opening_receipt}")||row["at"].as_i64()!=day.checked_mul(crate::DAY)
                ||row["data"].get("action_id").is_some()||row["data"]["effects"]!=json!({"outcome":"food_request_expired","labor":0,"food_transferred":0}){return Err(Error::Proof);}
        }
    }
    Ok(e)
}
/// Static event consistency only; replay also binds the actual retained parent
/// source, world/activation baseline, previous active message and expiry.
pub fn event_valid(row:&Value)->bool{
    if row["data"].get("household_food_requests").is_none(){return true;}
    envelope(row).is_ok()
}
fn source_equal(a:&Value,b:&Value)->bool{
    let mut a=a.clone();let mut b=b.clone();
    // Durable retention annotates the original row, without changing its source
    // decision. Bind all other captured fields, including unknown extensions.
    for row in [&mut a,&mut b]{if let Some(data)=row["data"].as_object_mut(){data.remove("archive_evidence");}}
    canonical(&a)==canonical(&b)
}
/// Decode actual retained receipts, never trust a serialized active map or a
/// cached valid flag. This cold reader is not a per-resident hot-loop query.
pub fn replay(history:&Value,baseline:&Baseline,now:i64)->Result<Book,Error>{replay_until(history,baseline,now,None)}
fn replay_until(history:&Value,baseline:&Baseline,now:i64,before:Option<i64>)->Result<Book,Error>{
    let _scope=crate::profiling::scope("food_request.replay");crate::profiling::counts(||[("food_request.book_replays",1)]);baseline.check()?;
    let sequence=history["sequence"].as_i64().ok_or(Error::Book)?;
    if history["world"]!=baseline.world||now<baseline.day||sequence<baseline.sequence{return Err(Error::Frame);}
    let clock=now.checked_mul(crate::DAY).ok_or(Error::Overflow)?;
    if !crate::chronicle::validate(history,clock).is_empty(){return Err(Error::History);}
    let rows=crate::chronicle::rows(history).map_err(|_|Error::History)?;
    let sources:BTreeMap<_,_>=rows.iter().filter_map(|r|r["id"].as_i64().map(|id|(id,r))).collect();
    if sources.len()!=rows.len(){return Err(Error::History);}
    let rules:Option<super::choices::Rules>=history.get("food_requests_model").map(|d|serde_json::from_value(d["policy"]["rules"].clone()).map_err(|_|Error::Proof)).transpose()?;
    let mut book=Book::empty(baseline.clone())?;
    for row in &rows{
        if before.is_some_and(|id|row["id"].as_i64().map_or(true,|n|n>=id)){break;}
        if is_response_attempt(row){check_response_attempt_source(history,row)?;}
        if is_response_row(row){
            let opening=crate::residents::food_aid::offers::response_opening(row).map_err(|_|Error::Proof)?;
            crate::residents::food_aid::offers::check_response_opening_source(history,&opening).map_err(|_|Error::Source)?;
            book.apply_response(row,&opening)?;continue;
        }
        if row["data"].get("household_food_requests").is_none(){continue;}
        if !crate::history::valid_event(row,clock,sequence){return Err(Error::Proof);}
        let e=envelope(row)?;
        let contact=match &e.change{Change::Open(o)=>Some(&o.evidence.intent.decision),Change::Unavailable(a)=>Some(&a.intent.decision),_=>None};
        if contact.is_some_and(|d|d["food_request_context"]["contact"]["rule"]==communication::STORE_RULE){
            let a=&history["food_aid_model"]["store_food"]["automatic"];
            if a["model"]!=crate::residents::food_aid::stores::policy::MODEL||a["sequence"].as_i64().map_or(true,|n|n>=row["id"].as_i64().unwrap_or(0))||a["started_day"].as_i64().map_or(true,|n|n>=row["at"].as_i64().unwrap_or(0)/crate::DAY){return Err(Error::Proof);}
        }
        let civic=contact.is_some_and(|d|d["food_request_context"]["contact"]["rule"]==communication::CIVIC_RULE)
            ||match &e.change{
                Change::Hear(h)=>h.contact.rule==communication::CIVIC_RULE,
                Change::Revoke(r)=>r.evidence.intent.draft.contact.rule==communication::CIVIC_RULE,
                Change::RevokeUnavailable(a)=>a.intent.draft.contact.rule==communication::CIVIC_RULE,
                _=>false,
            };
        if civic&&!rules.as_ref().is_some_and(|r|r.contact_scope.is_some()){return Err(Error::Proof);}
        if let Some(rules)=&rules{
            let intent=match &e.change{Change::Open(o)=>Some(&o.evidence.intent),Change::Unavailable(a)=>Some(&a.intent),_=>None};
            if let Some(intent)=intent{let r=&intent.request;
                if r.observed_day.checked_add(rules.request_days)!=Some(r.expires_day)||intent.decision["food_request_context"]["opportunity_rule"]!=json!(rules){return Err(Error::Proof);}
            }
        }
        let captured=match &e.change{Change::Open(o)=>Some(&o.evidence.decision_receipt),Change::Unavailable(a)=>Some(&a.decision_receipt),Change::Revoke(r)=>Some(&r.evidence.decision_receipt),Change::RevokeUnavailable(a)=>Some(&a.decision_receipt),_=>None};
        if let Some(captured)=captured{
            let parent=captured["id"].as_i64().ok_or(Error::Source)?;
            let actual=sources.get(&parent).ok_or(Error::Source)?;
            if !source_equal(actual,captured){return Err(Error::Source);}
        }
        book.apply(row,&e)?;
    }
    Ok(book)
}
fn frame(world:&Value,book:&Book,day:i64)->Result<(),Error>{
    super::super::frame(&world["society"],&world["regional_graph"],day).map_err(|_|Error::Frame)?;
    if world.get("rust_execution").is_some_and(|v|!v.is_null()&&!v.is_object())||world["rust_execution"].get("error").is_some()||world["setting_history"]["world"]!=book.baseline.world
        ||replay(&world["setting_history"],&book.baseline,day)?!=*book{return Err(Error::Book);}Ok(())
}
/// Explicit low-level entered transaction, not an enabled daily policy. Caller
/// owns the book and must persist it with the whole native document. Expected
/// refusals precede all writes; publication failures poison execution instead
/// of allowing the scheduler to continue with a partial claim.
pub fn publish_in(world:&mut Value,book:&mut Book,intent:&Intent,decision_receipt:i64)->Result<i64,Error>{
    frame(world,book,intent.request.observed_day)?;publish_entered(world,book,intent,decision_receipt)
}
fn publish_entered(world:&mut Value,book:&mut Book,intent:&Intent,decision_receipt:i64)->Result<i64,Error>{
    let _scope=crate::profiling::scope("food_request.publish");let r=&intent.request;let day=r.observed_day;
    if let Some(rules)=super::policy::saved_rules(world).map_err(|_|Error::Proof)?{
        if r.observed_day.checked_add(rules.request_days)!=Some(r.expires_day)||intent.decision["food_request_context"]["opportunity_rule"]!=json!(rules){return Err(Error::Proof);}
    }
    let evidence=meal::capture(world,intent,decision_receipt).map_err(Error::Meal)?;
    let need=PublicNeed::prepare(&evidence).map_err(|_|Error::Proof)?;let action=s(&intent.decision["id"]);
    let state=&world["society"];let p=&state["frontier"]["parties"][&r.household];
    let before=p["ledger"]["labor"].as_i64().filter(|n|*n>=0).ok_or(Error::Work)?;
    let after=before.checked_add(1).ok_or(Error::Overflow)?;
    let work=json!({"kind":ACTION,"location":r.household,"workers":[r.author]});
    let opening=Opening{evidence,need,work,labor_before:before,labor_after:after,fatigue_after:r.before_meal.fatigue+1};
    // Match the existing history recorder's canonical journal representation.
    let opening:Opening=serde_json::from_value(canonical(&json!(opening))).map_err(|_|Error::Proof)?;
    book.preflight_open(&opening)?;
    let labor=&state["labor"];
    if labor["day"]==day&&(!labor["claims"].is_object()||!labor["actions"].is_object()||labor["actions"].get(action).is_some()){return Err(Error::Work);}
    super::super::offers::request_lease_preflight(&world["regional_graph"],action,day).map_err(|e|match e{
        super::super::offers::Error::Action(reason)=>Error::Action(reason),
        super::super::offers::Error::Frame=>Error::Frame,_=>Error::Book,
    })?;
    let next=world["setting_history"]["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    crate::actions::claim_action(&mut world["regional_graph"],action,day).map_err(Error::Action)?;
    if !crate::residents::reserve_labor_in_state(&mut world["society"],day,action,ACTION,&r.household,&[r.author.clone()]){
        world["rust_execution"]["error"]=json!("Food request labor changed after preflight");return Err(Error::Work);
    }
    let e=Envelope{version:1,world:book.baseline.world.clone(),change:Change::Open(opening)};
    let id=crate::history::record(world,"household_requests","food_requested",&r.household,
        json!({"action_id":action,"household_food_requests":MODEL,"request_event":e,"effects":{"outcome":"food_requested","labor":1,"food_transferred":0}}),
        day,&format!("history/{decision_receipt}"),json!(r.chunk));
    if id!=next||world["rust_execution"].get("error").is_some(){world["rust_execution"]["error"]=json!("Food request publication failed");return Err(Error::History);}
    let Change::Open(opening)=&e.change else{unreachable!()};
    let p=&mut world["society"]["frontier"]["parties"][&r.household];p["ledger"]["labor"]=json!(opening.labor_after);p["fatigue"]=json!(opening.fatigue_after);
    crate::actions::complete_action(&mut world["regional_graph"],action,id);
    let row=array(&world["setting_history"]["events"]).iter().find(|r|r["id"]==id).expect("Just published request");
    if book.apply(row,&e).is_err(){world["rust_execution"]["error"]=json!("Food request book publication failed");return Err(Error::History);}Ok(id)
}
/// Immediate continuation of the same selected, already-paid targeted ask.
/// No new listener choice/work/action or food is created. Later couriers or
/// general broadcasts need their own decision/authority and are not this API.
pub fn communicate_in(world:&mut Value,book:&mut Book,publication:i64,listener:&str,day:i64)->Result<i64,Error>{
    frame(world,book,day)?;communicate_entered(world,book,publication,listener,day)
}
fn communicate_entered(world:&mut Value,book:&mut Book,publication:i64,listener:&str,day:i64)->Result<i64,Error>{
    let _scope=crate::profiling::scope("food_request.communicate");
    let active=book.active.values().find(|a|a.receipt==publication).ok_or(Error::Proof)?;
    let selected:communication::Contact=serde_json::from_value(active.opening.evidence.intent.decision["food_request_context"]["contact"].clone()).map_err(|_|Error::Proof)?;
    selected.check_shape().map_err(Error::Contact)?;
    let need=&active.opening.need;
    if selected.member.id!=listener||selected.day!=day||need.observed_day!=day{return Err(Error::Proof);}
    if book.heard.get(listener).is_some_and(|rows|rows.contains_key(&publication)){return Err(Error::AlreadyHeard);}
    let contact=communication::observe(world,&need.household,&need.author,listener,day).map_err(Error::Contact)?;
    if contact!=selected||world["society"]["people"][&need.author]["name"]!=need.author_name{return Err(Error::Contact(communication::Error::Unavailable));}
    let action=&need.decision_id;
    if canonical(&world["society"]["decisions"][action])!=canonical(&active.opening.evidence.intent.decision){return Err(Error::Proof);}
    if world["regional_graph"]["action_day"]!=day||world["regional_graph"]["committed_actions"][action]!=publication
        ||world["society"]["labor"]["day"]!=day||world["society"]["labor"]["claims"][&need.author]!=*action
        ||world["society"]["labor"]["actions"][action]!=active.opening.work{return Err(Error::Work);}
    let communication=Communication{publication:PublishedNeed{receipt:publication,need:need.clone()},contact};communication.check_shape().map_err(Error::Contact)?;
    let action=action.clone();let subject=communication.contact.household.clone();let chunk=communication.contact.chunk;
    let e=Envelope{version:1,world:book.baseline.world.clone(),change:Change::Hear(communication)};
    let next=world["setting_history"]["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    let id=crate::history::record(world,"household_requests","food_request_heard",&subject,
        json!({"action_id":action,"household_food_requests":MODEL,"request_event":e,"effects":{"outcome":"food_request_heard","labor":0,"food_transferred":0}}),
        day,&format!("history/{publication}"),json!(chunk));
    if id!=next||world["rust_execution"].get("error").is_some(){world["rust_execution"]["error"]=json!("Food request communication failed");return Err(Error::History);}
    let row=array(&world["setting_history"]["events"]).iter().find(|r|r["id"]==id).expect("Just published hearing");
    if book.apply(row,&e).is_err(){world["rust_execution"]["error"]=json!("Food request knowledge publication failed");return Err(Error::History);}Ok(id)
}
/// Expiration is a consequence of a real earlier message, not a new fabricated
/// character choice. No work, food, refund, action slot or recipient is created.
pub fn expire_due_in(world:&mut Value,book:&mut Book,day:i64)->Result<Vec<i64>,Error>{
    frame(world,book,day)?;expire_entered(world,book,day)
}
fn expire_entered(world:&mut Value,book:&mut Book,day:i64)->Result<Vec<i64>,Error>{
    let due:Vec<_>=book.active.iter().filter(|(_,a)|day>a.opening.need.expires_day).map(|(h,a)|(h.clone(),a.receipt)).collect();
    let count=i64::try_from(due.len()).map_err(|_|Error::Overflow)?;
    world["setting_history"]["sequence"].as_i64().and_then(|n|n.checked_add(count)).ok_or(Error::Overflow)?;
    let mut receipts=Vec::new();
    for(household,opening_receipt)in due{
        let e=Envelope{version:1,world:book.baseline.world.clone(),change:Change::Expire{household:household.clone(),opening_receipt,day}};
        let id=crate::history::record(world,"household_requests","food_request_expired",&household,
            json!({"household_food_requests":MODEL,"request_event":e,"effects":{"outcome":"food_request_expired","labor":0,"food_transferred":0}}),day,&format!("history/{opening_receipt}"),json!([]));
        if id<=0||world["rust_execution"].get("error").is_some(){world["rust_execution"]["error"]=json!("Food request expiry publication failed");return Err(Error::History);}
        let row=array(&world["setting_history"]["events"]).iter().find(|r|r["id"]==id).expect("Just published expiry");
        if book.apply(row,&e).is_err(){world["rust_execution"]["error"]=json!("Food request expiry book failed");return Err(Error::History);}receipts.push(id);
    }
    Ok(receipts)
}

#[cfg(test)]mod tests{
    use super::*;
    fn ready()->(Value,Intent,i64,Book){
        let(mut w,intent,receipt)=super::super::meal::tests::prepared();
        super::super::meal::tests::eat(&mut w);
        w["society"]["frontier"]["parties"]["h"]["ledger"]["labor"]=json!(0);
        let book=Book::empty(Baseline{version:1,world:"world".into(),day:9,sequence:0}).unwrap();
        (w,intent,receipt,book)
    }
    #[test]fn publication_spends_real_work_and_retains_a_request_without_food_credit(){
        let(mut w,intent,receipt,mut book)=ready();let original=w.clone();
        let id=publish_in(&mut w,&mut book,&intent,receipt).unwrap();
        let p=&w["society"]["frontier"]["parties"]["h"];
        assert_eq!(p["food"],original["society"]["frontier"]["parties"]["h"]["food"]);
        assert_eq!(p["ledger"]["consumed_food"],1);assert_eq!(p["ledger"]["labor"],1);assert_eq!(p["fatigue"],1);
        assert_eq!(w["society"]["people"],original["society"]["people"]);
        assert_eq!(w["society"]["labor"]["claims"]["adult"],intent.decision["id"]);
        assert_eq!(w["regional_graph"]["committed_actions"][s(&intent.decision["id"])],id);
        let messages=book.public_needs(&w,10).unwrap();assert_eq!(messages.len(),1);assert_eq!(messages[0].receipt,id);assert_eq!(messages[0].need.quantity,1);
        assert_eq!(replay(&w["setting_history"],&book.baseline,10).unwrap(),book);
        assert!(crate::chronicle::rows(&w["setting_history"]).unwrap().iter().any(|r|r["id"]==id&&r["kind"]=="food_requested"));
        let old=(w.clone(),book.clone());assert!(publish_in(&mut w,&mut book,&intent,receipt).is_err());assert_eq!((w,book),old);
    }
    #[test]fn preflight_failures_do_not_publish_claim_work_or_change_the_book(){
        for kind in ["duplicate","capacity","worker","meal","counter","forged_book"]{
            let(mut w,intent,receipt,mut book)=ready();let action=s(&intent.decision["id"]);
            match kind{
                "duplicate"=>{w["regional_graph"]["action_day"]=json!(10);w["regional_graph"]["committed_actions"][action]=json!(0);},
                "capacity"=>{w["regional_graph"]["action_day"]=json!(10);w["regional_graph"]["committed_actions"]=json!((0..2048).map(|n|(format!("other/{n}"),json!(0))).collect::<BTreeMap<_,_>>());},
                "worker"=>{w["society"]["labor"]["day"]=json!(10);w["society"]["labor"]["claims"]["adult"]=json!("other");},
                "meal"=>w["society"]["frontier"]["parties"]["h"]["food"]=json!(1),
                "counter"=>w["society"]["frontier"]["parties"]["h"]["ledger"]["labor"]=json!(i64::MAX),
                _=>{book.last_request_day.insert("h".into(),10);},
            }
            let old=(w.clone(),book.clone());let error=publish_in(&mut w,&mut book,&intent,receipt).unwrap_err();
            assert_eq!(is_refusal(&error),["duplicate","capacity","worker"].contains(&kind),"{kind}: {error:?}");assert_eq!((w,book),old,"{kind}");
        }
    }
    #[test]fn expiry_follows_its_opening_and_spends_no_food_work_or_action_slot(){
        let(mut w,intent,receipt,mut book)=ready();let opened=publish_in(&mut w,&mut book,&intent,receipt).unwrap();
        w["regional_graph"]["simulation_day"]=json!(11);w["regional_graph"]["day_work"]["day"]=json!(12);
        let soc=w["society"].clone();let graph=w["regional_graph"].clone();
        assert!(book.public_needs(&w,12).unwrap().is_empty());
        let ids=expire_due_in(&mut w,&mut book,12).unwrap();assert_eq!(ids.len(),1);
        assert_eq!(w["society"],soc);assert_eq!(w["regional_graph"],graph);
        let row=crate::chronicle::rows(&w["setting_history"]).unwrap().into_iter().find(|r|r["id"]==ids[0]).unwrap();
        assert_eq!(row["cause"],format!("history/{opened}"));assert!(row["data"].get("action_id").is_none());
        assert_eq!(replay(&w["setting_history"],&book.baseline,12).unwrap(),book);
        let old=(w.clone(),book.clone());assert!(expire_due_in(&mut w,&mut book,12).unwrap().is_empty());assert_eq!((w,book),old);
    }
    #[test]fn cold_replay_uses_real_archived_parent_receipts_not_current_registry_or_book_flags(){
        let(mut w,intent,receipt,mut book)=ready();publish_in(&mut w,&mut book,&intent,receipt).unwrap();
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();
        let arc=&mut w["setting_history"]["chronicle"];arc["blocks"]=json!([crate::codec::pack(&rows).unwrap()]);arc["tail"]=json!([]);arc["tail_bytes"]=json!(0);arc["index"]=json!({});
        for row in &rows{arc["index"][row["id"].as_i64().unwrap().to_string()]=json!(0);}
        w["setting_history"]["events"]=json!([]);w["society"]["decisions"]=json!({});
        let restored:Value=serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();assert_eq!(replay(&restored["setting_history"],&book.baseline,10).unwrap(),book);
        let mut forged=book.clone();forged.active.get_mut("h").unwrap().opening.need.quantity+=1;assert!(forged.public_needs(&restored,10).is_err());
        let mut owner=crate::native_document::NativeDocument::from_value(restored);let before=serde_json::to_vec(&owner).unwrap();
        assert_eq!(owner.with_world(|w|book.public_needs(w,10)).unwrap().unwrap().len(),1);assert_eq!(serde_json::to_vec(&owner).unwrap(),before);
    }
    #[test]fn zero_food_meals_replay_the_source_journal_without_creating_food(){
        let(mut w,intent,receipt)=super::super::meal::tests::prepared_with_food(0,8);super::super::meal::tests::eat(&mut w);
        w["society"]["frontier"]["parties"]["h"]["ledger"]["labor"]=json!(0);
        let mut book=Book::empty(Baseline{version:1,world:"world".into(),day:9,sequence:0}).unwrap();
        publish_in(&mut w,&mut book,&intent,receipt).unwrap();
        assert_eq!(w["society"]["frontier"]["parties"]["h"]["food"],0);assert_eq!(w["society"]["frontier"]["parties"]["h"]["ledger"]["consumed_food"],8);
        assert_eq!(book.public_needs(&w,10).unwrap()[0].need.quantity,2);
        assert_eq!(replay(&w["setting_history"],&book.baseline,10).unwrap(),book);
    }
    #[test]fn corrupted_archive_is_a_failure_and_preserves_prepublication_state(){
        let(mut w,intent,receipt,mut book)=ready();w["setting_history"]["chronicle"]["blocks"]=json!([{"invalid":true}]);
        let old=(w.clone(),book.clone());let error=publish_in(&mut w,&mut book,&intent,receipt).unwrap_err();assert_eq!(error,Error::History);assert!(!is_refusal(&error));assert_eq!((w,book),old);
    }
    #[test]fn tampered_event_parent_and_world_cannot_become_published_knowledge(){
        let(mut w,intent,receipt,mut book)=ready();let id=publish_in(&mut w,&mut book,&intent,receipt).unwrap();
        let mut row=crate::chronicle::rows(&w["setting_history"]).unwrap().into_iter().find(|r|r["id"]==id).unwrap();
        assert!(event_valid(&row));row["data"]["request_event"]["value"]=json!("wrong");assert!(!event_valid(&row));
        let mut foreign=w.clone();foreign["setting_history"]["world"]=json!("other");assert!(book.public_needs(&foreign,10).is_err());
        let(same_id_other_history,_,_,_)=ready();assert!(book.public_needs(&same_id_other_history,10).is_err());
        assert!(book.public_needs(&w,11).is_err());
        // Replacing the real retained decision source must fail even if the
        // request's separately copied structural proof still looks consistent.
        let mut rows=crate::chronicle::rows(&w["setting_history"]).unwrap();rows.iter_mut().find(|r|r["id"]==receipt).unwrap()["data"]["decision"]["actor_name"]=json!("Other");
        let history=&mut w["setting_history"];history["chronicle"]["blocks"]=json!([]);history["chronicle"]["tail"]=json!(rows);history["events"]=json!([]);
        assert!(replay(history,&book.baseline,10).is_err());
    }
}

pub(in crate::residents::food_aid) fn known_before(history:&Value,h:&HeardNeed,before:i64,day:i64,now:i64)->Result<bool,Error>{
    let baseline:Baseline=serde_json::from_value(history["food_requests_model"]["baseline"].clone()).map_err(|_|Error::Proof)?;
    let b=replay_until(history,&baseline,now,Some(before))?;b.response_current(&h.publication.need.world,&ResponseLink::new(h.clone()),day)
}
impl Book{
    pub(in crate::residents::food_aid) fn listeners(&self)->Vec<String>{self.heard.keys().cloned().collect()}
}
