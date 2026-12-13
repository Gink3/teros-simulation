//! Voluntary, physically funded municipal food accounts. A charter or allowance
//! never appropriates a household's existing stores. Withdrawals remain separate.
use crate::{residents::food_aid::{Member,stores::Owner},util::{array,canonical,s}};
use super::{food_authority::{self,Authority},food_grants};
use serde::{Serialize,Deserialize};use serde_json::{json,Value};use std::collections::{BTreeMap,BTreeSet};
#[path="food_stores/journal.rs"]mod journal;
#[path="food_stores/storage.rs"]pub mod storage;
#[path="food_stores/incoming.rs"]mod incoming;
#[path="food_stores/delivery.rs"]pub mod delivery;
#[path="food_stores/collective.rs"]pub mod collective;
pub(crate) mod sequence;
pub const MODEL:&str="municipal_food_stores_v1";
pub const MARKER:&str="municipal_food_stores";
const FIELD:&str="public_food";
#[derive(Clone,Debug,PartialEq,Eq)]pub enum Error{Grant(food_grants::Error),Notice(super::food_notices::Error),Frame,History,Proof,Source,Unavailable,Stale,NoPreference,Work,Overflow,Owner(crate::residents::food_aid::stores::Error),Authority(food_authority::Error),Action(String)}
pub fn is_refusal(e:&Error)->bool{match e{Error::Grant(e)=>food_grants::is_refusal(e),Error::Notice(e)=>super::food_notices::is_refusal(e),Error::Unavailable|Error::Stale|Error::NoPreference=>true,Error::Owner(e)=>crate::residents::food_aid::stores::is_refusal(e),Error::Authority(food_authority::Error::Unavailable|food_authority::Error::Stale)=>true,Error::Action(e)=>["duplicate_action","action_capacity"].contains(&e.as_str()),_=>false}}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub struct Declaration{version:u32,model:String,world:String,started_day:i64,first_sequence:i64,#[serde(default,skip_serializing_if="Option::is_none")]storage:Option<storage::Activation>,#[serde(default,skip_serializing_if="Option::is_none")]delivery:Option<delivery::Declaration>,#[serde(default,skip_serializing_if="Option::is_none")]collective:Option<collective::Declaration>}
fn declaration(history:&Value)->Option<Declaration>{
    let d:Declaration=serde_json::from_value(history["municipal_food_grants_model"][FIELD].clone()).ok()?;
    let sequence=history["sequence"].as_i64()?;
    if d.version!=1||d.model!=MODEL||d.world.is_empty()||history["world"]!=d.world||d.started_day<0||d.first_sequence<1||d.first_sequence>sequence
        ||d.storage.as_ref().is_some_and(|a|a.check().is_err()||a.started_day<d.started_day||a.after_sequence>sequence)||d.delivery.as_ref().is_some_and(|a|!a.valid(&d,sequence))||d.collective.as_ref().is_some_and(|a|!a.valid(&d,sequence)){return None;}Some(d)
}
pub(crate) fn declaration_valid(history:&Value,now:i64)->bool{
    if history["municipal_food_grants_model"].get(FIELD).is_none(){return true;}
    declaration(history).is_some_and(|d|d.started_day<=now/crate::DAY&&d.storage.as_ref().map_or(true,|a|a.started_day<=now/crate::DAY)&&d.delivery.as_ref().map_or(true,|a|a.started_day<=now/crate::DAY)&&d.collective.as_ref().map_or(true,|a|a.started_day<=now/crate::DAY))
}
pub(crate) fn event_declared(row:&Value,h:&Value)->bool{
    if row["data"].get(MARKER).is_none(){return true;}
    let Some(at)=row["at"].as_i64()else{return false;};let Some(d)=declaration(h)else{return false;};
    // A completed-boundary storage upgrade must not invalidate older receipts.
    at/crate::DAY>=d.started_day&&row["id"].as_i64().is_some_and(|id|id>=d.first_sequence)
        &&(row["kind"]!=delivery::ACTION||d.delivery.as_ref().is_some_and(|a|at/crate::DAY>=a.started_day&&row["id"].as_i64().is_some_and(|id|id>=a.first_sequence)))
        &&((row["kind"]!=collective::ACTION&&row["kind"]!=collective::deposits::ACTION)||d.collective.as_ref().is_some_and(|a|at/crate::DAY>=a.started_day&&row["id"].as_i64().is_some_and(|id|id>=a.first_sequence)))
}
pub(crate) fn errors(world:&Value)->Vec<String>{
    if world["setting_history"]["municipal_food_grants_model"].get(FIELD).is_none()&&world["society"]["institutions"].get("food_stores").is_none(){
        if array(&world["regional_graph"]["sites"]).iter().any(|t|t.get("public_food_given").is_some()||t.get("public_food_received").is_some())
            ||world["society"]["frontier"]["parties"].as_object().into_iter().flat_map(|p|p.values()).any(|p|p["ledger"].get("public_food_received").is_some()){return vec!["Public food marker without declaration".into()];}return vec![];
    }load(world).err().map(|e|format!("Invalid public food stores: {e:?}")).into_iter().collect()
}
fn day(w:&Value)->Result<i64,Error>{food_authority::clock(w).map_err(Error::Authority)}
fn number(v:&Value)->Result<i64,Error>{v.as_i64().filter(|n|*n>=0).ok_or(Error::Proof)}
fn count(v:&Value,k:&str)->Result<i64,Error>{v.get(k).map_or(Ok(0),number)}
fn hash(v:&Value)->String{crate::codec::digest(crate::codec::text(&canonical(v)).as_bytes())}
fn town<'a>(w:&'a Value,id:&str)->Result<&'a Value,Error>{let mut found=array(&w["regional_graph"]["sites"]).iter().filter(|t|t["id"]==id);let t=found.next().ok_or(Error::Unavailable)?;if found.next().is_some(){return Err(Error::Proof);}Ok(t)}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub struct Pool{pub world:String,pub polity:String,pub location:String,pub food:i64,pub donated:i64,pub released:i64,pub spoiled:i64,pub remainder:i64,pub last_day:i64}
impl Pool{
    fn empty(world:&str,polity:&str,location:&str,day:i64)->Self{Self{world:world.into(),polity:polity.into(),location:location.into(),food:0,donated:0,released:0,spoiled:0,remainder:0,last_day:day}}
    fn check(&self)->Result<(),Error>{if self.world.is_empty()||self.polity.is_empty()||self.location.is_empty()||[self.food,self.donated,self.released,self.spoiled,self.last_day,self.remainder].iter().any(|n|*n<0)||self.remainder>=10000||self.food==0&&self.remainder!=0||self.donated.checked_sub(self.released).and_then(|n|n.checked_sub(self.spoiled))!=Some(self.food){return Err(Error::Proof);}Ok(())}
    fn deposit(&self,q:i64,d:i64)->Result<Self,Error>{self.check()?;if self.last_day>d||self.food>0&&self.last_day!=d{return Err(Error::Frame);}let mut p=self.clone();if q>0{p.last_day=d;}p.food=p.food.checked_add(q).ok_or(Error::Overflow)?;p.donated=p.donated.checked_add(q).ok_or(Error::Overflow)?;p.check()?;Ok(p)}
    fn decay(&self,d:i64)->Result<Self,Error>{
        self.check()?;if self.last_day.checked_add(1)!=Some(d){return Err(Error::Frame);}
        let rules:Value=serde_json::from_str(crate::economy::food_support::RULES).map_err(|_|Error::Proof)?;let rate=number(&rules["decay_bps"])?;
        let budget=self.food.checked_mul(rate).and_then(|n|n.checked_add(self.remainder)).ok_or(Error::Overflow)?;let lost=(budget/10000).min(self.food);let mut p=self.clone();p.food-=lost;p.spoiled=p.spoiled.checked_add(lost).ok_or(Error::Overflow)?;p.remainder=if p.food==0{0}else{budget%10000};p.last_day=d;p.check()?;Ok(p)
    }
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
struct Stock{food:i64,population:i64,period:i64,opening:i64,harvested:i64,received:i64,consumed:i64,spoiled:i64,transferred:i64,given:i64,meal:Value}
impl Stock{
    fn observe(w:&Value,id:&str,d:i64,rows:&[Value])->Result<Self,Error>{
        let t=town(w,id)?;let pop=number(&t["population"])?;let meal=crate::residents::food_aid::stores::own_meal(w,id,d,pop,rows).map_err(Error::Owner)?;
        let p=Self{food:number(&t["food_reserve"])? ,population:pop,period:number(&t["ledger_period"])? ,opening:number(&t["ledger_opening_reserve"])? ,harvested:number(&t["ledger_harvested"])? ,received:count(t,"ledger_received")? ,consumed:number(&t["ledger_consumed"])? ,spoiled:number(&t["ledger_spoiled"])? ,transferred:number(&t["ledger_transferred"])? ,given:count(t,"public_food_given")?,meal};p.check(d)?;Ok(p)
    }
    fn check(&self,d:i64)->Result<(),Error>{if self.population<1||self.period!=(d-1).div_euclid(30)||[self.food,self.opening,self.harvested,self.received,self.consumed,self.spoiled,self.transferred,self.given].iter().any(|n|*n<0)||self.opening as i128+self.harvested as i128+self.received as i128-self.consumed as i128-self.spoiled as i128-self.transferred as i128!=self.food as i128||self.meal["day"]!=d||self.meal["population"]!=self.population||self.meal["food_consumed"]!=self.population{return Err(Error::Proof);}Ok(())}
    fn release(&self,q:i64,retained:i64)->Result<Self,Error>{if q<0||retained<1{return Err(Error::Proof);}let buffer=self.population.checked_mul(retained).ok_or(Error::Overflow)?;let mut p=self.clone();p.food=p.food.checked_sub(q).filter(|n|*n>=buffer).ok_or(Error::Unavailable)?;p.transferred=p.transferred.checked_add(q).ok_or(Error::Overflow)?;p.given=p.given.checked_add(q).ok_or(Error::Overflow)?;Ok(p)}
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub struct Intent{pub owner:Owner,pub authority:Authority,pub actor:Member,pub quantity:i64,pub retained_meals:i64,pub decision:Value,stock:Stock,pool:Option<Pool>,#[serde(default,skip_serializing_if="Option::is_none")]storage:Option<storage::Activation>}
#[derive(Clone,Debug,PartialEq)]pub struct Book{world:String,pools:BTreeMap<String,Pool>,given:BTreeMap<String,i64>,actions:BTreeSet<String>,used:BTreeMap<String,i64>,received:BTreeMap<String,i64>,collective:collective::BallotBook}
fn choose(w:&Value,a:&Authority,p:&Member,q:i64,retained:i64)->Result<Value,Error>{
    let d=day(w)?;let person=&w["society"]["people"][&p.id];let options=json!({"give":person["weights"].get("public_food_give").cloned().unwrap_or(json!(0)),"keep":person["weights"].get("public_food_keep").cloned().unwrap_or(json!(0))});
    let seed=w["society"]["seed"].as_i64().ok_or(Error::Proof)?;let counter=person["decision_counter"].as_i64().ok_or(Error::Proof)?;let(draw,chosen)=journal::draw(seed,&p.id,&a.polity,d,counter,&options)?;
    Ok(json!({"id":format!("{}/public-food/{}/{}/{d}",a.world,a.polity,p.id),"day":d,"action":"public_food_contribution","chosen":chosen,"accepted":true,"actor_id":p.id,"actor_name":p.name,"group_id":a.polity,"group_name":a.polity_name,"member_ids":[p.id],"options":options,
        "public_food_context":{"model":MODEL,"polity":a.polity,"location":a.settlement,"quantity_cap":q,"retained_meals":retained,"seed":seed,"counter":counter,"draw":draw}}))
}
pub fn prepare(w:&Value,site:&str,actor:&str,quantity:i64,retained_meals:i64)->Result<Intent,Error>{
    let b=load(w)?;let d=day(w)?;let work=&w["regional_graph"]["day_work"];
    if !work.is_object()||work["day"]!=d||!work["stage"].as_i64().is_some_and(|n|(1..25).contains(&n)){return Err(Error::Frame);}
    if quantity<1||retained_meals<1{return Err(Error::Proof);}let authority=food_authority::observe(w,site).map_err(Error::Authority)?;
    let rows=crate::chronicle::rows(&w["setting_history"]).map_err(|_|Error::History)?;let owner=Owner::for_contribution(w,site,&rows,&authority).map_err(Error::Owner)?;
    let parent=w["setting_history"]["sequence"].as_i64().ok_or(Error::Overflow)?;owner.bind(&w["setting_history"],&rows,parent).map_err(Error::Owner)?;
    let actor=owner.members.iter().find(|m|m.id==actor).ok_or(Error::Unavailable)?.clone();
    if d.checked_sub(actor.born_day).map_or(true,|n|n<16*365)||!crate::residents::worker_available_in_state(&w["society"],&actor.id,site,d,"public_food_contribution"){return Err(Error::Unavailable);}
    let stock=Stock::observe(w,site,d,&rows)?;stock.release(quantity,retained_meals)?;
    let pool=b.pools.get(&authority.polity).cloned();if pool.as_ref().is_some_and(|p|(p.food>0&&p.last_day!=d)||p.last_day>d||p.location!=site){return Err(Error::Frame);}
    let opening=pool.clone().unwrap_or_else(||Pool::empty(&authority.world,&authority.polity,site,d));opening.deposit(quantity,d)?;
    let decision=choose(w,&authority,&actor,quantity,retained_meals)?;
    if b.actions.contains(s(&decision["id"]))||w["society"]["decisions"].get(s(&decision["id"])).is_some(){return Err(Error::Action("duplicate_action".into()));}
    Ok(Intent{owner,authority,actor,quantity,retained_meals,decision,stock,pool,storage:storage::preview(w)?})
}
pub fn load(w:&Value)->Result<Book,Error>{sequence::load(w,||crate::native_document::with_aid_history_proofs(w,||journal::load(w)))}
fn poison(w:&mut Value,e:Error)->Error{w["rust_execution"]["error"]=json!(format!("Public food store failed after mutation: {e:?}"));e}
pub fn contribute(w:&mut Value,intent:&Intent)->Result<i64,Error>{
    let fresh=prepare(w,&intent.owner.store,&intent.actor.id,intent.quantity,intent.retained_meals)?;if canonical(&json!(fresh))!=canonical(&json!(intent)){return Err(Error::Stale);}
    let d=day(w)?;let action=s(&intent.decision["id"]).to_owned();let q=if intent.decision["chosen"]=="give"{intent.quantity}else{0};let after=intent.stock.release(q,intent.retained_meals)?;
    let opening=intent.pool.clone().unwrap_or_else(||Pool::empty(&intent.authority.world,&intent.authority.polity,&intent.owner.store,d));let pool=opening.deposit(q,d)?;
    let change=journal::Change::Deposit{intent:intent.clone(),after,pool_after:if q>0||intent.pool.is_some(){Some(pool)}else{None}};
    let seq=w["setting_history"]["sequence"].as_i64().ok_or(Error::History)?;let parent=seq.checked_add(1).ok_or(Error::Overflow)?;let effect=seq.checked_add(2).ok_or(Error::Overflow)?;
    crate::residents::food_aid::offers::request_lease_preflight(&w["regional_graph"],&action,d).map_err(|e|match e{crate::residents::food_aid::offers::Error::Action(a)=>Error::Action(a),_=>Error::Frame})?;
    let counter=intent.decision["public_food_context"]["counter"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    if !w["society"]["decision_order"].is_array(){return Err(Error::Proof);}
    let index=array(&w["regional_graph"]["sites"]).iter().position(|t|t["id"]==intent.owner.store).ok_or(Error::Unavailable)?;
    crate::actions::claim_action(&mut w["regional_graph"],&action,d).map_err(|e|poison(w,Error::Action(e)))?;
    if !crate::residents::reserve_labor_in_state(&mut w["society"],d,&action,"public_food_contribution",&intent.owner.store,&[intent.actor.id.clone()]){return Err(poison(w,Error::Work));}
    w["society"]["people"][&intent.actor.id]["decision_counter"]=json!(counter);let limit=crate::actions::receipt_limit(&w["regional_graph"]);crate::residents::remember_decision_with_limit(&mut w["society"],&intent.decision,limit);
    let id=crate::history::record(w,"decision","public_food_contribution",&intent.authority.polity,json!({"action_id":action,"decision":intent.decision,"public_food_commitment":hash(&json!(change))}),d,"public_food_choice",json!(intent.owner.chunk));
    if id!=parent{return Err(poison(w,Error::History));}let source=array(&w["setting_history"]["events"]).iter().find(|r|r["id"]==id).cloned().ok_or_else(||poison(w,Error::History))?;
    journal::declare(w,d,effect,intent.storage.clone()).map_err(|e|poison(w,e))?;let e=journal::Envelope{version:1,world:intent.authority.world.clone(),change,source};
    let id=crate::history::record(w,"public_food","public_food_contribution",&intent.authority.polity,json!({"action_id":action,(MARKER):MODEL,"public_food_event":e,"effects":{"labor":1,"food_transferred":q}}),d,&format!("history/{parent}"),json!(intent.owner.chunk));
    if id!=effect||w["rust_execution"].get("error").is_some(){return Err(poison(w,Error::History));}
    let journal::Change::Deposit{after,pool_after,..}=&e.change else{unreachable!()};
    if q>0{let t=&mut w["regional_graph"]["sites"][index];t["food_reserve"]=json!(after.food);t["ledger_transferred"]=json!(after.transferred);t["public_food_given"]=json!(after.given);}
    if w["society"]["institutions"].get("food_stores").is_none(){w["society"]["institutions"]["food_stores"]=json!({});}
    if let Some(p)=pool_after{w["society"]["institutions"]["food_stores"][&p.polity]=json!(p);}
    crate::actions::complete_action(&mut w["regional_graph"],&action,id);load(w).map_err(|e|poison(w,e))?;Ok(id)
}
pub(crate) fn advance(w:&mut Value,d:i64)->Result<(),String>{
    if w["setting_history"]["municipal_food_grants_model"].get(FIELD).is_none()&&w["society"]["institutions"].get("food_stores").is_none(){return Ok(());}
    journal::advance(w,d).map_err(|e|{w["rust_execution"]["error"]=json!(format!("Public food decay: {e:?}"));format!("Public food decay: {e:?}")})
}
pub(crate) fn event_valid(row:&Value)->bool{journal::event_valid(row)}

#[cfg(test)]#[path="food_stores/tests.rs"]mod tests;
pub(crate) mod rounds;
