//! Receipt-replayed offers and independently accepted finite transfers. Native
//! entered reads may reuse content-bound sealed history proofs; current books,
//! accounts, source joins and action rights remain fresh. Ordinary/cold readers
//! stay independent. A private exclusive session shares one book per daily pass.
use super::{Terms,MODEL,evidence::{self,OfferEvidence},meal::{BeforeMeal,PostMeal}};
use crate::util::{array,s,i,canonical};
use serde::{Serialize,Deserialize};
use serde_json::{json,Value};
use std::collections::BTreeMap;
#[path="transactions.rs"]
mod transactions;
pub use transactions::{accept,Transfer,Totals};
// Shared read-only source action-lease preflight; keeps request publication on
// the same capacity/duplicate rules rather than maintaining a second journal.
pub(crate) fn request_lease_preflight(graph:&Value,action:&str,day:i64)->Result<(),Error>{
    transactions::lease_available(graph,action,day)
}
#[path="revocation.rs"]
mod revocation;
pub use revocation::{revoke,Revocation};
#[path="session.rs"]
mod session;
pub use session::{execute_selected,expire_due,advance_frontier,advance_frontier_with_requests};
pub(crate) use session::DailyPass;

#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Error { Disabled, Book, Frame, History, Proof, AlreadyOpen, Reopened, Unknown, NotExpired, RequestUnavailable, Overflow, Decision, Meal, Work, Action(String), Refused(super::Refusal) }
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opening { pub evidence:OfferEvidence,pub meal:PostMeal }
impl Opening {
    fn check(&self)->Result<(),Error> {
        self.evidence.check_retained().map_err(|_|Error::Proof)?;self.meal.check_retained().map_err(|_|Error::Proof)?;
        let t=&self.evidence.terms;let d=&self.evidence.decision;let m=&self.meal;
        if m.before.world!=t.world || m.before.household!=t.donor || m.before.day!=t.offered_day
            || m.before.members!=t.donor_members || m.decision_id!=d["id"]
            || m.actor_id!=t.author || m.actor_name!=t.author_name
            || canonical(&d["food_aid_context"]["before_meal"])!=canonical(&json!(m.before)) {return Err(Error::Proof);}
        let p=&d["survival_priority"];
        if !crate::residents::survival::decision_errors(p).is_empty() || p["day"]!=t.offered_day
            || p["people"]!=m.before.members.len() || p["meal_due"]!=m.before.members.len()
            || p["carried_food"]!=m.before.carried_food || p["fatigue"]!=m.before.fatigue
            || p["underfed_days"]!=m.before.underfed_days || p["work_before_meal"]!=false {return Err(Error::Proof);}
        Ok(())
    }
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Active { pub journal_id:i64,pub opening:Opening }
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    pub version:u32,pub world:String,pub started_day:i64,
    pub active:BTreeMap<String,Active>,pub last_offer_day:BTreeMap<String,i64>,
    pub transfers:BTreeMap<String,Totals>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub accounts:Option<super::accounts::Baseline>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub policy:Option<super::policy::Request>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub store_food:Option<super::stores::Declaration>,
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(tag="kind",content="facts",rename_all="snake_case",deny_unknown_fields)]
enum Change {
    Open(Opening),
    Accept(Transfer),
    Revoke(Revocation),
    Expire {donor:String,offer_action:String,opening_journal:i64,day:i64,author_id:String,author_name:String},
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {version:u32,world:String,change:Change}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    version:u32,world:String,started_day:i64,
    #[serde(default,skip_serializing_if="Option::is_none")]
    accounts_sha256:Option<String>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    policy:Option<super::policy::Request>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    store_food:Option<super::stores::Declaration>,
}
pub(crate) fn declaration_valid(history:&Value,now:i64)->bool {
    let Some(raw)=history.get("food_aid_model")else{return true;};
    serde_json::from_value::<Declaration>(raw.clone()).is_ok_and(|d|d.version==1 && !d.world.is_empty()
        && history["world"]==d.world && d.started_day>=0 && d.started_day<=now/crate::DAY && history["chronicle"].is_object()
        && d.policy.as_ref().map_or(true,|p|p.check().is_ok())
        &&super::stores::declaration_valid(history,now)
        && d.accounts_sha256.as_ref().map_or(true,|h|h.len()==64&&h.bytes().all(|c|c.is_ascii_digit()||(b'a'..=b'f').contains(&c))))
}
pub(crate) fn event_declared(row:&Value,history:&Value)->bool {
    let attempt=row["data"].get("food_aid_attempt").is_some();
    if !attempt && row["data"].get("household_food_aid").is_none(){return true;}
    let d=&history["food_aid_model"];
    let world=if attempt{&row["data"]["decision"]["food_aid_context"]["terms"]["world"]}else{&row["data"]["aid_event"]["world"]};
    d["version"]==1 && d["world"]==history["world"] && *world==d["world"]
        && d["started_day"].as_i64().and_then(|n|n.checked_mul(crate::DAY)).zip(row["at"].as_i64()).is_some_and(|(start,at)|start<at)
}
fn decode(row:&Value)->Result<Envelope,Error> {
    if row["data"]["household_food_aid"]!=MODEL || row["domain"]!="household_aid" {return Err(Error::Proof);}
    let e:Envelope=serde_json::from_value(row["data"]["aid_event"].clone()).map_err(|_|Error::Proof)?;
    if e.version!=1 || e.world.is_empty(){return Err(Error::Proof);}
    match &e.change {
        Change::Open(open)=>{
            open.check()?;let t=&open.evidence.terms;
            if e.world!=t.world || row["kind"]!="food_aid_opened" || row["subject"]!=t.donor
                || row["at"].as_i64()!=t.offered_day.checked_mul(crate::DAY)
                || i(&row["id"])<=i(&open.evidence.receipt["id"])
                || row["cause"]!=format!("history/{}",i(&open.evidence.receipt["id"]))
                || row["data"]["action_id"]!=open.evidence.decision["id"] {return Err(Error::Proof);}
        }
        Change::Accept(t)=>{
            t.check()?;
            if e.world!=t.terms.world || row["kind"]!="food_aid_accepted" || row["subject"]!=t.terms.recipient
                || row["at"].as_i64()!=t.balances.day.checked_mul(crate::DAY)
                || i(&row["id"])<=t.decision_receipt || row["cause"]!=format!("history/{}",t.decision_receipt)
                || row["data"]["action_id"]!=t.decision["id"]
                || row["data"]["attribution"]!=json!({"actor_id":t.decision["actor_id"],"actor_name":t.decision["actor_name"],"group_id":t.decision["group_id"],"group_name":t.decision["group_name"]}) {return Err(Error::Proof);}
        }
        Change::Revoke(r)=>{
            r.check()?;
            if e.world!=r.terms.world || row["kind"]!="food_aid_revoked" || row["subject"]!=r.terms.donor
                || row["at"].as_i64()!=r.meal.before.day.checked_mul(crate::DAY)
                || i(&row["id"])<=r.decision_receipt || row["cause"]!=format!("history/{}",r.decision_receipt)
                || row["data"]["action_id"]!=r.decision["id"] || row["location"]!=json!(r.chunk)
                || row["data"]["attribution"]!=json!({"actor_id":r.decision["actor_id"],"actor_name":r.decision["actor_name"],"group_id":r.decision["group_id"],"group_name":r.decision["group_name"]}){return Err(Error::Proof);}
        }
        Change::Expire{donor,offer_action,opening_journal,day,author_id,author_name}=>{
            if donor.is_empty()||offer_action.is_empty()||*opening_journal<=0||*day<1||author_id.is_empty()||author_name.is_empty()
                || row["kind"]!="food_aid_expired"||row["subject"]!=*donor||row["at"].as_i64()!=day.checked_mul(crate::DAY)
                || row["cause"]!=format!("history/{opening_journal}")||i(&row["id"])<=*opening_journal {return Err(Error::Proof);}
        }
    }
    Ok(e)
}
pub(crate) fn event_valid(row:&Value)->bool {
    if row["data"].get("food_aid_attempt").is_some(){return session::attempt_valid(row);}
    if row["data"].get("household_food_aid").is_none(){return true;}
    decode(row).is_ok()
}
impl Book {
    /// Empty typed book only; not a policy activation or a resource grant.
    pub fn new(world:&str,started_day:i64)->Result<Self,Error> {
        if world.is_empty()||started_day<0{return Err(Error::Book);}
        Ok(Self{version:1,world:world.into(),started_day,active:BTreeMap::new(),last_offer_day:BTreeMap::new(),transfers:BTreeMap::new(),accounts:None,policy:None,store_food:None})
    }
    /// Stage a physically balanced opening from a completed world. This returns
    /// data only: no policy activation, declaration, inventory or job mutation.
    pub fn at_boundary(world:&Value)->Result<Self,Error>{
        if world["generation_settings"].get("food_aid").is_some(){return Err(Error::AlreadyOpen);}
        Self::capture_boundary(world)
    }
    pub(crate) fn requested_boundary(world:&Value)->Result<Self,Error>{
        let request:super::policy::Request=serde_json::from_value(world["generation_settings"]["food_aid"].clone()).map_err(|_|Error::Book)?;
        request.check().map_err(|_|Error::Book)?;Self::capture_boundary(world)
    }
    fn capture_boundary(world:&Value)->Result<Self,Error>{
        if world["society"].get("food_aid").is_some() || world["setting_history"].get("food_aid_model").is_some(){return Err(Error::AlreadyOpen);}
        let baseline=super::accounts::Baseline::capture(world).map_err(|_|Error::Book)?;
        let now=baseline.day.checked_mul(crate::DAY).ok_or(Error::Overflow)?;
        if !crate::history::validate(&world["setting_history"],now).is_empty(){return Err(Error::History);}
        baseline.check_opening().map_err(|_|Error::Book)?;
        let mut book=Self::new(&baseline.world,baseline.day)?;book.accounts=Some(baseline);Ok(book)
    }
    pub(super) fn declaration(&self)->Value {
        json!(Declaration{version:1,world:self.world.clone(),started_day:self.started_day,
            accounts_sha256:self.accounts.as_ref().map(|a|a.digest()),policy:self.policy.clone(),store_food:self.store_food.clone()})
    }
    fn apply(&mut self,row:&Value)->Result<(),Error> {
        let e=decode(row)?;if e.world!=self.world{return Err(Error::Book);}
        match e.change {
            Change::Open(open)=>{
                if let Some(policy)=&self.policy{policy.check_opening(&open).map_err(|_|Error::Proof)?;}
                let t=&open.evidence.terms;
                if t.offered_day<=self.started_day{return Err(Error::Frame);}
                if self.active.contains_key(&t.donor){return Err(Error::AlreadyOpen);}
                if self.last_offer_day.get(&t.donor).is_some_and(|d|*d>=t.offered_day){return Err(Error::Reopened);}
                self.last_offer_day.insert(t.donor.clone(),t.offered_day);
                self.active.insert(t.donor.clone(),Active{journal_id:i(&row["id"]),opening:open});
            }
            Change::Accept(t)=>{self.consume(&t)?;}
            Change::Revoke(r)=>{self.withdraw(&r)?;}
            Change::Expire{donor,offer_action,opening_journal,day,author_id,author_name}=>{
                let active=self.active.get(&donor).ok_or(Error::Unknown)?;let t=&active.opening.evidence.terms;
                if active.opening.evidence.decision["id"]!=offer_action || active.journal_id!=opening_journal
                    || t.author!=author_id || t.author_name!=author_name {return Err(Error::Proof);}
                if day<=t.expires_day{return Err(Error::NotExpired);}
                self.active.remove(&donor);
            }
        }
        Ok(())
    }
}
// Check the independent durable work receipt and its archived decision, rather
// than trusting an internally consistent copy embedded in a later opening.
fn durable_row(history:&Value,id:i64)->Result<Value,Error> {
    let _profile=crate::profiling::scope("food_aid.source.receipt");
    let archive=&history["chronicle"];let index=&archive["index"][id.to_string()];let blocks=array(&archive["blocks"]);
    if !crate::util::whole(index,0,blocks.len()as i64){return Err(Error::Proof);}
    let position=i(index)as usize;
    let rows=if position<blocks.len(){crate::codec::decode(&blocks[position],64).map_err(|_|Error::History)?}
        else{array(&archive["tail"]).to_vec()};
    let mut matches=rows.into_iter().filter(|r|i(&r["id"])==id);
    let source=matches.next().ok_or(Error::Proof)?;if matches.next().is_some(){return Err(Error::Proof);}Ok(source)
}
pub(crate) fn request_source_row(history:&Value,id:i64)->Result<Value,Error>{durable_row(history,id)}
pub(crate) fn response_opening(row:&Value)->Result<Opening,Error>{
    match decode(row)?.change{Change::Open(o)=>Ok(o),_=>Err(Error::Proof)}
}
pub(crate) fn check_response_opening_source(history:&Value,open:&Opening)->Result<(),Error>{check_source(history,open)}
fn check_source(history:&Value,open:&Opening)->Result<(),Error> {
    let mut source=durable_row(history,i(&open.evidence.receipt["id"]))?;
    let action=s(&open.evidence.decision["id"]);
    if canonical(&source["data"]["archive_evidence"]["decisions"][action])!=canonical(&open.evidence.decision){return Err(Error::Proof);}
    source["data"].as_object_mut().ok_or(Error::Proof)?.remove("archive_evidence");
    if canonical(&source)!=canonical(&open.evidence.receipt){return Err(Error::Proof);}
    if let Some(link)=super::requests::book::check_response_choice(&open.evidence.terms,&open.evidence.decision).map_err(|_|Error::Proof)?{
        super::requests::book::check_response_source(history,&link).map_err(|_|Error::Proof)?;
    }
    Ok(())
}
/// Rebuild from all durable marked receipts, using the accepted block visitor
/// only AFTER complete history validation. No caller-owned trust flag/cache.
pub fn load(world:&Value,day:i64)->Result<Book,Error> {
    let _profile=crate::profiling::scope("food_aid.load");
    crate::profiling::counts(||[("food_aid.load.calls",1)]);
    crate::native_document::with_aid_history_proofs(world, || {
        if world["rust_execution"].get("error").is_some(){return Err(Error::History);}
        super::frame(&world["society"],&world["regional_graph"],day).map_err(|_|Error::Frame)?;
        read_book_at(world,day,true)
    })
}
pub(crate) fn read_book(world:&Value,day:i64)->Result<Book,Error>{read_book_at(world,day,false)}
fn read_book_at(world:&Value,day:i64,entered:bool)->Result<Book,Error>{
    let _profile=crate::profiling::scope("food_aid.book.read");
    if world["rust_execution"].get("error").is_some(){return Err(Error::History);}
    let stored=&world["society"]["food_aid"];if stored.is_null(){return Err(Error::Disabled);}
    let book:Book={
        let _parse=crate::profiling::scope("food_aid.book.parse");
        serde_json::from_value(stored.clone()).map_err(|_|Error::Book)?
    };
    if book.version!=1||book.world!=s(&world["society"]["world"])||book.started_day<0||book.started_day>day||(entered&&book.started_day==day)
        || world["setting_history"]["world"]!=book.world{return Err(Error::Book);}
    if let Some(policy)=&book.policy{
        policy.check().map_err(|_|Error::Book)?;
        if book.accounts.is_none()||world["generation_settings"]["food_aid"]!=json!(policy)
            ||world["setting_history"].get("food_aid_model").is_none(){return Err(Error::Book);}
    }else if world["generation_settings"].get("food_aid").is_some(){return Err(Error::Book);}
    if let Some(header)=world["setting_history"].get("food_aid_model") {
        if *header!=book.declaration()||!super::stores::metadata_valid(world){return Err(Error::Book);}
    }
    let now=day.checked_mul(crate::DAY).ok_or(Error::Overflow)?;
    {
        let _history=crate::profiling::scope("food_aid.book.history_validate");
        if !crate::history::validate(&world["setting_history"],now).is_empty(){return Err(Error::History);}
    }
    if let Some(accounts)=&book.accounts{
        let _accounts=crate::profiling::scope("food_aid.book.accounts_validate");
        if accounts.world!=book.world||accounts.day!=book.started_day{return Err(Error::Book);}
        accounts.check_opening().map_err(|_|Error::Book)?;
        accounts.check(world).map_err(|_|Error::Book)?;
    }
    let mut expected=Book::new(&book.world,book.started_day)?;
    expected.accounts=book.accounts.clone();expected.policy=book.policy.clone();expected.store_food=book.store_food.clone();
    {
        let _replay=crate::profiling::scope("food_aid.book.replay");
        crate::residents::recovery_intention::journal::visit_aid_replay_rows(&world["setting_history"],|row|{
            crate::profiling::counts(||[("food_aid.book.rows_seen",1)]);
            if super::requests::book::is_response_attempt(row){
                super::requests::book::check_response_attempt_source(&world["setting_history"],row).map_err(|e|format!("{e:?}"))?;
            }
            if row["data"].get("household_food_aid").is_some(){
                crate::profiling::counts(||[("food_aid.book.marked_rows",1)]);
                match decode(row).map_err(|e|format!("{e:?}"))?.change {
                    Change::Open(open)=>{
                        let _source=crate::profiling::scope("food_aid.source.open");
                        check_source(&world["setting_history"],&open).map_err(|e|format!("{e:?}"))?;
                    },
                    Change::Accept(t)=>{
                        let _source=crate::profiling::scope("food_aid.source.accept");
                        transactions::check_source(&world["setting_history"],&t).map_err(|e|format!("{e:?}"))?;
                    },
                    Change::Revoke(r)=>{
                        let _source=crate::profiling::scope("food_aid.source.revoke");
                        revocation::check_source(&world["setting_history"],&r).map_err(|e|format!("{e:?}"))?;
                    },
                    _=>{}
                }
                expected.apply(row).map_err(|e|format!("{e:?}"))?;
            }
            Ok(())
        }).map_err(|_|Error::History)?;
    }
    if expected!=book{return Err(Error::Book);}
    {
        let _counters=crate::profiling::scope("food_aid.book.counters_validate");
        transactions::check_counters(world,&book)?;
    }
    Ok(book)
}
pub fn publish_open(world:&mut Value,terms:&Terms,action:&str)->Result<i64,Error> {
    let mut book=load(world,terms.offered_day)?;
    opening_slot_available(&book,terms)?;
    let decision=&world["society"]["decisions"][action];
    if let Some(link)=super::requests::book::check_response_choice(terms,decision).map_err(|_|Error::Proof)?{
        if !super::requests::book::response_current_from_history(&world["setting_history"],&link,terms.offered_day).map_err(|_|Error::Proof)?{return Err(Error::RequestUnavailable);}
    }
    let id=publish_open_in(world,&mut book,terms,action)?;
    world["society"]["food_aid"]=json!(book);Ok(id)
}
fn opening_slot_available(book:&Book,terms:&Terms)->Result<(),Error>{
    if book.active.contains_key(&terms.donor){return Err(Error::AlreadyOpen);}
    if book.last_offer_day.get(&terms.donor).is_some_and(|d|*d>=terms.offered_day){return Err(Error::Reopened);}Ok(())
}
fn publish_open_in(world:&mut Value,book:&mut Book,terms:&Terms,action:&str)->Result<i64,Error>{
    let day=terms.offered_day;
    opening_slot_available(book,terms)?;
    let evidence=evidence::capture(world,terms,action).map_err(|_|Error::Proof)?;
    let before:BeforeMeal=serde_json::from_value(evidence.decision["food_aid_context"]["before_meal"].clone()).map_err(|_|Error::Proof)?;
    let meal=PostMeal::capture(&world["society"],&world["regional_graph"],action,&before).map_err(|_|Error::Proof)?;
    let open=Opening{evidence,meal};open.check()?;
    if let Some(policy)=&book.policy{policy.check_opening(&open).map_err(|_|Error::Proof)?;}
    let open:Opening=serde_json::from_value(canonical(&json!(open))).map_err(|_|Error::Proof)?;open.check()?;
    let parent=i(&open.evidence.receipt["id"]);let e=Envelope{version:1,world:book.world.clone(),change:Change::Open(open.clone())};
    // All expected refusals precede publication; the exclusive borrow keeps
    // the empty slot stable. A history writer failure is an execution error,
    // never permission to publish a book entry without its durable receipt.
    let next=world["setting_history"]["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    if world["setting_history"].get("food_aid_model").is_none(){world["setting_history"]["food_aid_model"]=book.declaration();}
    let id=crate::history::record(world,"household_aid","food_aid_opened",&terms.donor,
        json!({"action_id":action,"household_food_aid":MODEL,"aid_event":e}),day,&format!("history/{parent}"),json!(terms.chunk));
    if id!=next{return Err(Error::History);}
    book.last_offer_day.insert(terms.donor.clone(),day);book.active.insert(terms.donor.clone(),Active{journal_id:id,opening:open});
    Ok(id)
}
pub fn expire(world:&mut Value,donor:&str,day:i64)->Result<i64,Error> {
    let mut book=load(world,day)?;
    let id=expire_in(world,&mut book,donor,day)?;
    world["society"]["food_aid"]=json!(book);Ok(id)
}
fn expire_in(world:&mut Value,book:&mut Book,donor:&str,day:i64)->Result<i64,Error>{
    let active=book.active.get(donor).ok_or(Error::Unknown)?;
    let t=&active.opening.evidence.terms;if day<=t.expires_day{return Err(Error::NotExpired);}
    let parent=active.journal_id;
    let e=Envelope{version:1,world:book.world.clone(),change:Change::Expire{donor:donor.into(),offer_action:s(&active.opening.evidence.decision["id"]).into(),
        opening_journal:parent,day,author_id:t.author.clone(),author_name:t.author_name.clone()}};
    let next=world["setting_history"]["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    let id=crate::history::record(world,"household_aid","food_aid_expired",donor,json!({"household_food_aid":MODEL,"aid_event":e}),day,&format!("history/{parent}"),json!(t.chunk));
    if id!=next{return Err(Error::History);}
    book.active.remove(donor);Ok(id)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn fixture()->(Value,Terms,String) {fixture_impl(false)}
    pub(crate) fn fixture_with_accounts()->(Value,Terms,String) {fixture_impl(true)}
    fn fixture_impl(anchored:bool)->(Value,Terms,String) {
        let(mut state,graph,_,mut d)=super::super::meal::tests::fixture();
        crate::residents::reproduction::meal(&mut state,"donor",9,2,2,"yesterday");
        let before=BeforeMeal::observe(&state,&graph,"donor",10).unwrap();d["food_aid_context"]["before_meal"]=json!(before);
        state["frontier"]["parties"]["donor"]["name"]=json!("Alder household");
        let terms=super::super::draft(&state,&graph,"donor","recipient","donor/adult",10,4,2,11).unwrap();
        d["group_name"]=json!("Alder household");d["options"]=json!({"food_aid_offer":7,"rest":3});d["food_aid_context"]["terms"]=json!(terms);
        let book=if anchored{
            state["frontier"]["parties"]["donor"]["ledger"]["initial_food"]=json!(25);
            state["frontier"]["parties"]["recipient"]["ledger"]=json!({"initial_food":0,"consumed_food":0});
            // Small declared fixture opening on day9, before the actual day10
            // helper meal/work. No native execution Value is cloned here.
            let mut opening=json!({"society":state,"regional_graph":graph,"setting_history":crate::history::empty("world")});
            opening["regional_graph"].as_object_mut().unwrap().remove("day_work");
            for p in opening["society"]["frontier"]["parties"].as_object_mut().unwrap().values_mut(){p["last_day"]=json!(9);}
            opening["society"]["labor"]["day"]=json!(9);
            Book::at_boundary(&opening).unwrap()
        }else{Book::new("world",9).unwrap()};
        super::super::meal::tests::apply(&mut state,&graph,&before,&d);
        let action=s(&d["id"]).to_owned();let mut w=json!({"society":state,"regional_graph":graph,"setting_history":crate::history::empty("world")});
        w["society"]["food_aid"]=json!(book);
        assert!(crate::residents::reserve_labor_in_state(&mut w["society"],10,&action,"food_aid_offer","donor",&["donor/adult".into()]));
        crate::actions::claim_action(&mut w["regional_graph"],&action,10).unwrap();
        let id=crate::history::record(&mut w,"frontier","food_aid_offered","donor",json!({"action_id":action,"effects":{"outcome":"food_aid_offered","terms":terms,"labor":1,"food_transferred":0}}),10,&format!("decision/{action}"),json!([1,1]));
        crate::actions::complete_action(&mut w["regional_graph"],&action,id);(w,terms,action)
    }
    fn day(w:&mut Value,day:i64){w["regional_graph"]["simulation_day"]=json!(day-1);w["regional_graph"]["day_work"]["day"]=json!(day);}
    pub(crate) fn accepted_fixture()->Value {
        let(mut world,terms,action)=super::transactions::tests::prepared();
        accept(&mut world,&terms.donor,&action,10).unwrap();world
    }
    #[test]fn native_history_proofs_never_authorize_changed_current_people_travel_or_labor(){
        for variant in ["dead_author","travel","labor"]{
            let(mut w,t,action)=transactions::tests::prepared_with_accounts();
            // Repack the existing real helper receipts as one accepted sealed
            // block, without inventing events, choices, work or physical food.
            let mut rows=Vec::new();
            let archive=&mut w["setting_history"]["chronicle"];
            for block in array(&archive["blocks"]){rows.extend(crate::codec::decode(block,64).unwrap());}
            rows.extend(array(&archive["tail"]).iter().cloned());
            // Recent-only pending decisions remain recent, without falsely
            // granting them a durable archive-evidence declaration.
            archive["blocks"]=json!([crate::codec::pack(&rows).unwrap()]);archive["tail"]=json!([]);archive["tail_bytes"]=json!(0);archive["index"]=json!({});
            for row in &rows{archive["index"][i(&row["id"]).to_string()]=json!(0);}
            let change=|w:&mut Value|match variant{
                "dead_author"=>w["society"]["people"][&t.author]["alive"]=json!(false),
                "travel"=>w["society"]["frontier"]["parties"][&t.recipient]["travel"]=json!({"remaining":1}),
                _=>w["society"]["labor"]["claims"]["recipient/adult"]=json!("other actual work"),
            };
            let mut reference=w.clone();change(&mut reference);let expected=accept(&mut reference,&t.donor,&action,10);assert!(expected.is_err(),"{variant}");
            let mut native=crate::native_document::NativeDocument::from_value(w);
            native.with_world(|w|{load(w,10).unwrap();load(w,10).unwrap();}).unwrap();
            assert!(i(&native.storage_report()["aid_history_proofs"]["event_blocks"])>0);
            native.with_world(change).unwrap();let before=serde_json::to_vec(&native).unwrap();
            assert_eq!(native.with_world(|w|accept(w,&t.donor,&action,10)).unwrap(),expected,"{variant}");
            assert_eq!(serde_json::to_vec(&native).unwrap(),before,"{variant}");
        }
    }
    #[test]fn shared_open_and_expiry_cores_match_cold_public_transactions(){
        let(mut warm,t,a)=fixture();let mut cold=warm.clone();let mut book=load(&warm,10).unwrap();
        let id=publish_open_in(&mut warm,&mut book,&t,&a).unwrap();warm["society"]["food_aid"]=json!(book);
        assert_eq!(id,publish_open(&mut cold,&t,&a).unwrap());assert_eq!(warm,cold);
        let original=book.clone();let old=warm.clone();
        assert_eq!(expire_in(&mut warm,&mut book,&t.donor,10),Err(Error::NotExpired));assert_eq!(warm,old);assert_eq!(book,original);
        for w in [&mut warm,&mut cold]{w["regional_graph"]["simulation_day"]=json!(11);w["regional_graph"]["day_work"]["day"]=json!(12);}
        let id=expire_in(&mut warm,&mut book,&t.donor,12).unwrap();warm["society"]["food_aid"]=json!(book);
        assert_eq!(id,expire(&mut cold,&t.donor,12).unwrap());assert_eq!(warm,cold);assert_eq!(load(&warm,12).unwrap(),book);
    }
    #[test]fn account_opening_is_read_only_and_cannot_rebase_an_existing_model(){
        let(mut w,_,_)=fixture();w["society"].as_object_mut().unwrap().remove("food_aid");
        w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"].as_object_mut().unwrap().remove("day_work");
        w["society"]["frontier"]["parties"]["donor"]["ledger"]["initial_food"]=json!(25);
        w["society"]["frontier"]["parties"]["recipient"]["ledger"]=json!({"initial_food":0});
        let old=w.clone();let book=Book::at_boundary(&w).unwrap();assert_eq!(w,old);assert_eq!(book.accounts.as_ref().unwrap().accounts["donor"].food,18);
        w["society"]["food_aid"]=json!(book);let old=w.clone();assert_eq!(Book::at_boundary(&w),Err(Error::AlreadyOpen));assert_eq!(w,old);
    }
    #[test]fn deleting_a_declaration_cannot_rebase_existing_marked_history(){
        let(mut w,t,a)=fixture_with_accounts();publish_open(&mut w,&t,&a).unwrap();
        w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"].as_object_mut().unwrap().remove("day_work");
        w["society"].as_object_mut().unwrap().remove("food_aid");w["setting_history"].as_object_mut().unwrap().remove("food_aid_model");
        let old=w.clone();assert_eq!(Book::at_boundary(&w),Err(Error::History));assert_eq!(w,old);
    }
    #[test]fn unbalanced_or_partial_openings_do_not_grant_food_or_install_policy(){
        let(mut w,_,_)=fixture();w["society"].as_object_mut().unwrap().remove("food_aid");
        let old=w.clone();assert_eq!(Book::at_boundary(&w),Err(Error::Book));assert_eq!(w,old);
        w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"].as_object_mut().unwrap().remove("day_work");
        w["society"]["frontier"]["parties"]["donor"]["ledger"]["initial_food"]=json!(999);
        w["society"]["frontier"]["parties"]["recipient"]["ledger"]=json!({"initial_food":0});
        let old=w.clone();assert_eq!(Book::at_boundary(&w),Err(Error::Book));assert_eq!(w,old);
    }
    #[test]fn opening_digest_binds_the_saved_baseline_and_cannot_be_removed(){
        let(mut w,t,a)=fixture_with_accounts();publish_open(&mut w,&t,&a).unwrap();assert!(load(&w,10).is_ok());
        let digest=w["setting_history"]["food_aid_model"]["accounts_sha256"].as_str().unwrap();assert_eq!(digest.len(),64);
        for field in ["food","name","missing"]{
            let mut changed=w.clone();
            if field=="missing"{changed["society"]["food_aid"].as_object_mut().unwrap().remove("accounts");}
            else{changed["society"]["food_aid"]["accounts"]["accounts"]["donor"][field]=if field=="food"{json!(999)}else{json!("Other")};}
            assert_eq!(load(&changed,10),Err(Error::Book),"{field}");
        }
    }
    #[test]fn publishes_named_active_offer_without_moving_food_and_replays_it() {
        let(mut w,t,a)=fixture();let food=w["society"]["frontier"]["parties"].clone();let id=publish_open(&mut w,&t,&a).unwrap();
        assert!(id>0);let book=load(&w,10).unwrap();assert_eq!(book.active["donor"].journal_id,id);assert_eq!(book.last_offer_day["donor"],10);
        assert_eq!(w["society"]["frontier"]["parties"],food);
    }
    #[test]fn duplicate_offer_refuses_before_history_or_book_mutation() {
        let(mut w,t,a)=fixture();publish_open(&mut w,&t,&a).unwrap();let before=w.clone();assert_eq!(publish_open(&mut w,&t,&a),Err(Error::AlreadyOpen));assert_eq!(w,before);
    }
    #[test]fn expiry_preserves_original_author_and_does_not_refund_or_create_food() {
        let(mut w,t,a)=fixture();publish_open(&mut w,&t,&a).unwrap();day(&mut w,11);let before=w.clone();assert_eq!(expire(&mut w,"donor",11),Err(Error::NotExpired));assert_eq!(w,before);
        day(&mut w,12);let food=w["society"]["frontier"]["parties"].clone();expire(&mut w,"donor",12).unwrap();let book=load(&w,12).unwrap();assert!(book.active.is_empty());assert_eq!(book.last_offer_day["donor"],10);assert_eq!(w["society"]["frontier"]["parties"],food);
        let last=array(&w["setting_history"]["events"]).last().unwrap();assert_eq!(last["data"]["aid_event"]["change"]["facts"]["author_name"],"donor/adult");
    }
    #[test]fn active_flags_cannot_resurrect_an_expired_receipt() {
        let(mut w,t,a)=fixture();publish_open(&mut w,&t,&a).unwrap();let old=w["society"]["food_aid"].clone();day(&mut w,12);expire(&mut w,"donor",12).unwrap();w["society"]["food_aid"]=old;assert_eq!(load(&w,12),Err(Error::Book));
    }
    #[test]fn whole_archive_retains_offer_after_ring_loss_and_codec_roundtrip() {
        let(mut w,t,a)=fixture();publish_open(&mut w,&t,&a).unwrap();let expected=load(&w,10).unwrap();
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();assert!(rows.len()<=64);assert_eq!(i(&w["setting_history"]["chronicle"]["count"]),rows.len()as i64);
        for float_index in [false,true] {
            let mut stored=w.clone();let archive=&mut stored["setting_history"]["chronicle"];
            archive["blocks"]=json!([crate::codec::pack(&rows).unwrap()]);archive["tail"]=json!([]);archive["tail_bytes"]=json!(0);archive["index"]=json!({});
            for row in &rows{archive["index"][i(&row["id"]).to_string()]=if float_index{json!(0.0)}else{json!(0)};}
            stored["setting_history"]["events"]=json!([]);
            let restored:Value=serde_json::from_slice(&serde_json::to_vec(&stored).unwrap()).unwrap();assert_eq!(load(&restored,10).unwrap(),expected);
        }
    }
    #[test]fn absent_foreign_and_forged_books_never_mint_authority() {
        let(mut w,t,a)=fixture();w["society"]["food_aid"]=Value::Null;let before=w.clone();assert_eq!(publish_open(&mut w,&t,&a),Err(Error::Disabled));assert_eq!(w,before);
        let(mut w,t,a)=fixture();publish_open(&mut w,&t,&a).unwrap();w["society"]["food_aid"]["last_offer_day"]["donor"]=json!(0);assert_eq!(load(&w,10),Err(Error::Book));
        let(mut w,_,_)=fixture();w["society"]["food_aid"]["world"]=json!("elsewhere");assert_eq!(load(&w,10),Err(Error::Book));
    }

    #[test]fn embedded_offer_copy_cannot_replace_the_independent_archived_decision() {
        let(mut w,t,a)=fixture();publish_open(&mut w,&t,&a).unwrap();
        for row in w["setting_history"]["events"].as_array_mut().unwrap().iter_mut(){
            if row["kind"]=="food_aid_opened"{row["data"]["aid_event"]["change"]["facts"]["evidence"]["decision"]["options"]["rest"]=json!(9);}
        }
        for row in w["setting_history"]["chronicle"]["tail"].as_array_mut().unwrap().iter_mut(){
            if row["kind"]=="food_aid_opened"{row["data"]["aid_event"]["change"]["facts"]["evidence"]["decision"]["options"]["rest"]=json!(9);}
        }
        w["setting_history"]["chronicle"]["tail_bytes"]=json!(array(&w["setting_history"]["chronicle"]["tail"]).iter().map(|r|crate::codec::text(r).len()as i64).sum::<i64>());
        w["society"]["food_aid"]["active"]["donor"]["opening"]["evidence"]["decision"]["options"]["rest"]=json!(9);
        assert!(crate::history::validate(&w["setting_history"],10*crate::DAY).is_empty());
        assert_eq!(load(&w,10),Err(Error::History));
    }
    #[test]fn unfinished_execution_fails_before_clocks_stock_or_jobs_change() {
        let(mut w,_,_)=fixture();let before=w.clone();
        assert_eq!(crate::scheduler::initialize(&mut w).unwrap_err(),"Household food aid execution is not integrated");assert_eq!(w,before);
        assert_eq!(crate::scheduler::process_job(&mut w).unwrap_err(),"Household food aid execution is not integrated");assert_eq!(w,before);
        for declaration in [json!(MODEL),Value::Null]{
            let(mut w,_,_)=fixture();w["society"].as_object_mut().unwrap().remove("food_aid");
            w["generation_settings"]=json!({"food_aid":declaration});let before=w.clone();
            assert_eq!(crate::scheduler::initialize(&mut w).unwrap_err(),"Household food aid execution is not integrated");assert_eq!(w,before);
            assert_eq!(crate::scheduler::process_job(&mut w).unwrap_err(),"Household food aid execution is not integrated");assert_eq!(w,before);
        }
    }
    #[test]fn unmarked_names_keep_old_meaning_and_marked_history_requires_its_declaration() {
        let old=json!({"domain":"household_aid","kind":"food_aid_opened","data":{}});
        assert!(event_valid(&old));assert!(!crate::chronicle::major(&old));
        let mut bad=old;bad["data"]["household_food_aid"]=json!(MODEL);assert!(!event_valid(&bad));
        let(mut w,t,a)=fixture();publish_open(&mut w,&t,&a).unwrap();w["setting_history"].as_object_mut().unwrap().remove("food_aid_model");
        assert!(!crate::history::validate(&w["setting_history"],10*crate::DAY).is_empty());
    }
}
