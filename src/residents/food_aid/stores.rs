//! Explicit owner-authorized releases from privately founded settlement stores.
//! Conditional permission is not escrow. Only a named recipient's paid reply
//! can move food, with current source stock and resident buffers checked again.
use super::{Member,accounts::Account};
use crate::util::{array,canonical,s};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use std::collections::{BTreeMap,BTreeSet};
#[path="stores/ownership.rs"]mod ownership;
pub use ownership::Owner;
#[path="stores/policy.rs"]pub mod policy;
#[path="stores/pass.rs"]mod pass;
#[path="stores/journal.rs"]mod journal;
pub const MODEL:&str="settlement_food_delivery_v1";
const FIELD:&str="store_food";
const MARKER:&str="settlement_food_delivery";
#[derive(Clone,Debug,PartialEq,Eq)]pub enum Error{Disabled,Frame,History,Proof,Source,Overflow,Work,Unavailable,Stale,NoPreference,Unknown,Closed,Expired,Action(String)}
pub fn is_refusal(e:&Error)->bool{match e{Error::Disabled|Error::Unavailable|Error::Stale|Error::NoPreference|Error::Unknown|Error::Closed|Error::Expired=>true,Error::Action(e)=>["duplicate_action","action_capacity"].contains(&e.as_str()),_=>false}}
/// Passive explicit-transaction declaration. Old engines reject this additional
/// field in the aid book/header rather than silently ignoring its food flows.
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub struct Declaration{version:u32,model:String,mode:String,world:String,started_day:i64,first_sequence:i64,
    #[serde(default,skip_serializing_if="Option::is_none")]automatic:Option<policy::Activation>}
pub(crate) fn declaration_valid(history:&Value,now:i64)->bool{
    let Some(v)=history["food_aid_model"].get(FIELD)else{return true;};
    let Ok(d)=serde_json::from_value::<Declaration>(v.clone())else{return false;};
    d.version==1&&d.model==MODEL&&d.mode=="explicit"&&!d.world.is_empty()&&history["world"]==d.world&&history["food_aid_model"]["world"]==d.world
        &&history["food_aid_model"]["policy"]["model"]==super::MODEL&&d.started_day>=0&&d.started_day<=now/crate::DAY
        &&d.first_sequence>=0&&history["sequence"].as_i64().is_some_and(|n|d.first_sequence<=n)
        &&d.automatic.as_ref().map_or(d.first_sequence>0,|a|a.valid(history,now)&& (d.first_sequence>0||d.started_day==a.started_day))
}
pub(crate) fn metadata_valid(world:&Value)->bool{
    let a=world["society"]["food_aid"].get(FIELD);let b=world["setting_history"]["food_aid_model"].get(FIELD);
    match(a,b){(None,None)=>world["generation_settings"].get("store_food_responses").is_none(),(Some(a),Some(b))=>a==b&&policy::metadata_valid(world)&&day(world).ok().and_then(|d|d.checked_mul(crate::DAY)).is_some_and(|now|declaration_valid(&world["setting_history"],now)),_=>false}
}
pub(crate) fn event_declared(row:&Value,history:&Value)->bool{
    if row["data"].get(MARKER).is_none(){return true;}
    let Some(at)=row["at"].as_i64()else{return false;};
    // A later automatic activation must not invalidate older explicit gifts.
    // Full header validation independently checks activation against the actual
    // current clock; this per-row check retains the original physical anchor.
    let declared=&history["food_aid_model"][FIELD];
    let horizon=declared["automatic"]["started_day"].as_i64().and_then(|d|d.checked_mul(crate::DAY)).map_or(at,|a|a.max(at));
    declaration_valid(history,horizon)&&declared["started_day"].as_i64().and_then(|d|d.checked_mul(crate::DAY)).is_some_and(|d|d<=at)&&history["food_aid_model"].get(FIELD).is_some()
        &&row["id"].as_i64().zip(history["food_aid_model"][FIELD]["first_sequence"].as_i64()).is_some_and(|(a,b)|b>0&&a>=b)
}
pub(crate) fn errors(world:&Value)->Vec<String>{
    if world["society"]["food_aid"].get(FIELD).is_none()&&world["setting_history"]["food_aid_model"].get(FIELD).is_none(){return Vec::new();}
    load(world).err().map(|e|format!("Invalid settlement food delivery: {e:?}")).into_iter().collect()
}
fn day(world:&Value)->Result<i64,Error>{let d=crate::government::food_authority::clock(world).map_err(|_|Error::Frame)?;d.checked_mul(crate::DAY).ok_or(Error::Overflow)?;Ok(d)}
// Transactions belong to an actual unfinished day. In particular, a transfer
// after monthly_ledgers would alter a period whose closing report is immutable.
fn action_day(world:&Value,physical:bool)->Result<i64,Error>{
    let d=day(world)?;let work=&world["regional_graph"]["day_work"];
    if !work.is_object()||!crate::scheduler::cursor_errors(world).is_empty(){return Err(Error::Frame);}
    if physical&&work["stage"].as_i64().map_or(true,|n|n>=25){return Err(Error::Unavailable);}
    Ok(d)
}
fn number(v:&Value)->Result<i64,Error>{v.as_i64().filter(|n|*n>=0).ok_or(Error::Proof)}
fn counter(v:&Value,key:&str)->Result<i64,Error>{v.get(key).map_or(Ok(0),number)}
fn digest(v:&Value)->String{crate::codec::digest(crate::codec::text(&canonical(v)).as_bytes())}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub struct Terms{pub id:String,pub owner:Owner,pub giver:Member,pub recipient:String,pub recipient_name:String,pub holder:Member,pub members:Vec<Member>,pub day:i64,pub expires:i64,pub quantity:i64,pub retained_meals:i64,
    #[serde(default,skip_serializing_if="Option::is_none")]pub request:Option<super::requests::communication::HeardNeed>}
impl Terms{
    fn identity(&self)->String{let mut v=json!(self);v.as_object_mut().unwrap().remove("id");digest(&v)}
    fn check(&self)->Result<(),Error>{
        self.owner.check()?;
        if self.owner.municipality().is_some(){return Err(Error::Proof);}
        if self.id!=self.identity()||self.day<0||self.expires<self.day||self.quantity<1||self.retained_meals<1||self.recipient.is_empty()||self.recipient==self.owner.household||self.recipient_name.is_empty()
            ||self.members.is_empty()||!self.members.windows(2).all(|m|m[0].id<m[1].id)||!self.members.contains(&self.holder)||!self.owner.members.contains(&self.giver)
            ||[&self.giver,&self.holder].into_iter().any(|m|self.day.checked_sub(m.born_day).map_or(true,|n|n<16*365))
            ||self.members.iter().chain(&self.owner.members).any(|m|m.id.is_empty()||m.name.is_empty()||self.day.checked_sub(m.born_day).map_or(true,|n|n<0)){return Err(Error::Proof);}
        if let Some(h)=&self.request{h.check_shape().map_err(|_|Error::Proof)?;let n=&h.publication.need;
            if h.listener!=self.giver.id||h.listener_name!=self.giver.name||n.author!=self.holder.id||n.author_name!=self.holder.name||n.household!=self.recipient||n.world!=self.owner.world||n.chunk!=self.owner.chunk||self.day<h.heard_day||self.expires>n.expires_day||self.quantity>n.quantity{return Err(Error::Proof);}}
        self.expires.checked_mul(crate::DAY).ok_or(Error::Overflow)?;Ok(())
    }
    pub fn public_view(&self)->Value{let mut value=json!({"id":self.id,"store":self.owner.store,"store_name":self.owner.store_name,"giver":self.giver.id,"giver_name":self.giver.name,"recipient":self.recipient,"recipient_name":self.recipient_name,"holder":self.holder.id,"holder_name":self.holder.name,"quantity_cap":self.quantity,"day":self.day,"expires":self.expires,"conditional":true});if let Some(h)=&self.request{value["request"]=json!({"publication":h.publication.receipt,"hearing":h.receipt});}value}
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
struct Stock{food:i64,population:i64,period:i64,opening:i64,harvested:i64,received:i64,consumed:i64,spoiled:i64,transferred:i64,given:i64,meal:Value}
impl Stock{
    fn observe(world:&Value,t:&Terms,day:i64,rows:&[Value])->Result<Self,Error>{
        let a=ownership::site(world,&t.owner.store)?;let population=number(&a["population"])?;
        let value=Self{food:number(&a["food_reserve"])? ,population,period:number(&a["ledger_period"])? ,opening:number(&a["ledger_opening_reserve"])? ,harvested:number(&a["ledger_harvested"])? ,received:counter(a,"ledger_received")?,consumed:number(&a["ledger_consumed"])? ,spoiled:number(&a["ledger_spoiled"])? ,transferred:number(&a["ledger_transferred"])? ,given:counter(a,"store_aid_given_food")?,meal:ownership::meal(world,&t.owner.store,day,population,rows)?};
        value.check(day)?;Ok(value)
    }
    fn check(&self,day:i64)->Result<(),Error>{
        if [self.food,self.population,self.period,self.opening,self.harvested,self.received,self.consumed,self.spoiled,self.transferred,self.given].iter().any(|n|*n<0)
            ||self.population<1||self.period!=(day-1).div_euclid(30)||self.meal["day"]!=day||self.meal["population"]!=self.population||self.meal["food_consumed"]!=self.population{return Err(Error::Proof);}Ok(())
    }
    fn release(&self,t:&Terms)->Result<Option<Self>,Error>{
        let buffer=self.population.checked_mul(t.retained_meals).ok_or(Error::Overflow)?;
        if self.food.checked_sub(t.quantity).map_or(true,|n|n<buffer){return Ok(None);}
        let mut after=self.clone();after.food-=t.quantity;after.transferred=after.transferred.checked_add(t.quantity).ok_or(Error::Overflow)?;after.given=after.given.checked_add(t.quantity).ok_or(Error::Overflow)?;Ok(Some(after))
    }
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
struct Receiver{account:Account,members:Vec<Member>,chunk:[i64;2],fatigue:i64,hunger:i64,labor:i64,received:i64}
fn recipient(world:&Value,id:&str,date:i64)->Result<super::Household,Error>{
    let state=&world["society"];let p=&state["frontier"]["parties"][id];
    if !["searching","camped"].contains(&s(&p["status"])){return Err(Error::Unavailable);}
    if !p["travel"].is_object()||p["last_day"].as_i64().map_or(true,|n|n<0||n>date)||p["fatigue"].as_i64().map_or(true,|n|!(0..=6).contains(&n)){return Err(Error::Proof);}
    let h=super::household(state,&world["regional_graph"],id,date).map_err(|e|if e==super::Refusal::Roster{Error::Proof}else{Error::Unavailable})?;
    if h.members.iter().any(|m|state["people"][&m.id]["household_id"]!=id||!array(&p["household_members"]).iter().any(|v|*v==m.id)){return Err(Error::Proof);}Ok(h)
}
impl Receiver{
    fn observe(world:&Value,household:&str,day:i64)->Result<Self,Error>{
        let h=recipient(world,household,day)?;let p=&world["society"]["frontier"]["parties"][household];
        let account=Account::observe(&world["society"],household).map_err(|_|Error::Proof)?;if account.unexplained_food()!=0{return Err(Error::Proof);}
        Ok(Self{account,members:h.members,chunk:h.chunk,fatigue:h.fatigue,hunger:number(&p["hunger"])? ,labor:number(&p["ledger"]["labor"])? ,received:counter(&p["ledger"],"store_aid_received_food")?})
    }
    fn worked(&self,q:i64)->Result<Self,Error>{
        if self.fatigue<0||self.fatigue>6||self.hunger<0||self.labor<0||self.received<0||self.received>self.account.received_food||self.account.unexplained_food()!=0{return Err(Error::Proof);}
        self.account.check_change(&self.account).map_err(|_|Error::Proof)?;
        let mut a=self.clone();a.labor=a.labor.checked_add(1).ok_or(Error::Overflow)?;
        if a.fatigue>=6{return Err(Error::Unavailable);}a.fatigue+=1;
        a.account.food=a.account.food.checked_add(q).ok_or(Error::Overflow)?;a.account.received_food=a.account.received_food.checked_add(q).ok_or(Error::Overflow)?;a.received=a.received.checked_add(q).ok_or(Error::Overflow)?;
        a.account.check_change(&self.account).map_err(|_|Error::Proof)?;Ok(a)
    }
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub struct OfferIntent{pub terms:Terms,pub decision:Value,stock:Stock}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub struct ReplyIntent{pub offer:String,pub opening:i64,pub actor:Member,pub decision:Value,receiver:Receiver}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub struct RevokeIntent{pub offer:String,pub opening:i64,pub actor:Member,pub decision:Value}
#[derive(Clone,Debug,PartialEq)]struct Gift{terms:Terms,opening:i64,closed:Option<i64>,attempts:BTreeSet<i64>}
#[derive(Clone,Debug,PartialEq)]pub struct Book{world:String,gifts:BTreeMap<String,Gift>,given:BTreeMap<String,i64>,received:BTreeMap<String,i64>,actions:BTreeSet<String>}
struct Read{aid:super::offers::Book,book:Book,rows:Vec<Value>}
fn read(world:&Value)->Result<Read,Error>{
    crate::native_document::with_aid_history_proofs(world,||read_current(world))
}
fn read_current(world:&Value)->Result<Read,Error>{
    let _scope=crate::profiling::scope("store_food.read");
    let d=day(world)?;if !super::policy::capability_errors(world).is_empty(){return Err(Error::Frame);}if !super::policy::enabled(world){return Err(Error::Disabled);}
    let aid=super::offers::read_book(world,d).map_err(|_|Error::History)?;
    let rows=crate::chronicle::rows(&world["setting_history"]).map_err(|_|Error::History)?;
    let book=journal::replay(world,&rows)?;Ok(Read{aid,book,rows})
}
pub fn load(world:&Value)->Result<Book,Error>{Ok(read(world)?.book)}
pub fn offers_for(world:&Value,person:&str)->Result<Vec<Value>,Error>{
    let r=read(world)?;let d=day(world)?;let mut result=Vec::new();
    for g in r.book.gifts.values(){if g.closed.is_some()||d>g.terms.expires||g.terms.holder.id!=person{continue;}
        match current(world,&g.terms,&r.rows,d){Ok(())=>result.push(json!({"terms":g.terms.public_view(),"opening":g.opening})),Err(e)if is_refusal(&e)=>{},Err(e)=>return Err(e)}
    }Ok(result)
}
fn rules(world:&Value)->Result<super::choices::Rules,Error>{super::policy::saved_rules(world).map_err(|_|Error::Proof)?.ok_or(Error::Disabled)}
fn current(world:&Value,t:&Terms,rows:&[Value],d:i64)->Result<(),Error>{
    t.check()?;if d<t.day{return Err(Error::Frame);}if d>t.expires{return Err(Error::Expired);}t.owner.recheck(world,rows)?;
    let p=&world["society"]["people"][&t.holder.id];if p["household_id"]!=t.recipient||p["location"]!=t.recipient||ownership::named(&world["society"],&t.holder.id)?!=t.holder{return Err(Error::Unavailable);}
    let h=recipient(world,&t.recipient,d)?;
    if h.members!=t.members||h.chunk!=t.owner.chunk{return Err(Error::Stale);}Ok(())
}
fn work_available(world:&Value,actor:&Member,location:&str,d:i64,kind:&str)->Result<(),Error>{
    if d.checked_sub(actor.born_day).map_or(true,|n|n<16*365)||!crate::residents::worker_available_in_state(&world["society"],&actor.id,location,d,kind){return Err(Error::Unavailable);}
    if let Some(l)=world["society"].get("labor"){if !l.is_object()||l["version"]!=1||l["day"].as_i64().map_or(true,|n|n<0||n>d)||!l["claims"].is_object()||!l["actions"].is_object(){return Err(Error::Work);}}
    if !world["society"]["decisions"].is_object()||!world["society"]["decision_order"].is_array(){return Err(Error::Proof);}Ok(())
}
fn choose(world:&Value,t:&Terms,actor:&Member,kind:&str,opening:Option<i64>)->Result<Value,Error>{
    let d=day(world)?;let p=&world["society"]["people"][&actor.id];let mut options=json!({});let names=match kind{"offer"=>["keep","offer"],"reply"=>["accept","decline"],"revoke"=>["keep","revoke"],_=>return Err(Error::Proof)};
    for k in names{options[k]=policy::weight(world,p,kind,k);}
    let seed=world["society"]["seed"].as_i64().ok_or(Error::Proof)?;let count=p["decision_counter"].as_i64().ok_or(Error::Proof)?;
    let(draw,chosen)=journal::draw(seed,&actor.id,&t.id,d,count,kind,&options)?;
    let(group,name)=if kind=="reply"{(&t.recipient,&t.recipient_name)}else{(&t.owner.household,&t.owner.household_name)};
    Ok(json!({"id":format!("{}/store-food/{kind}/{}/{}/{d}",t.owner.world,t.id,actor.id),"day":d,"action":format!("store_food_{kind}"),"chosen":chosen,"accepted":true,"actor_id":actor.id,"actor_name":actor.name,"group_id":group,"group_name":name,"member_ids":[actor.id],"options":options,
        "store_food_context":{"model":MODEL,"offer":t.id,"opening":opening,"seed":seed,"counter":count,"draw":draw}}))
}
fn offer_in(world:&Value,store:&str,giver:&str,holder:&str,r:&Read)->Result<OfferIntent,Error>{
    let d=action_day(world,true)?;let owner=Owner::capture(world,store,&r.rows)?;let giver=ownership::named(&world["society"],giver)?;
    if !owner.members.contains(&giver){return Err(Error::Unavailable);}work_available(world,&giver,store,d,"store_food_offer")?;
    let holder=ownership::named(&world["society"],holder)?;let person=&world["society"]["people"][&holder.id];let recipient=s(&person["household_id"]).to_owned();
    if person["location"]!=recipient||d.checked_sub(holder.born_day).map_or(true,|n|n<16*365){return Err(Error::Unavailable);}
    let h=self::recipient(world,&recipient,d)?;
    if h.chunk!=owner.chunk||!h.members.contains(&holder){return Err(Error::Unavailable);}
    let rule=rules(world)?;let mut t=Terms{id:String::new(),owner,giver,recipient:recipient.clone(),recipient_name:s(&world["society"]["frontier"]["parties"][&recipient]["name"]).into(),holder,members:h.members,day:d,expires:d.checked_add(rule.offer_days).ok_or(Error::Overflow)?,quantity:1,retained_meals:rule.retained_meals,request:None};
    let stock=Stock::observe(world,&t,d,&r.rows)?;let surplus=stock.food.checked_sub(stock.population.checked_mul(rule.retained_meals).ok_or(Error::Overflow)?).ok_or(Error::Unavailable)?;
    t.quantity=surplus.min(i64::try_from(t.members.len()).ok().and_then(|n|n.checked_mul(rule.offered_meals)).ok_or(Error::Overflow)?);if t.quantity<1{return Err(Error::Unavailable);}t.id=t.identity();t.check()?;
    let decision=choose(world,&t,&t.giver,"offer",None)?;
    if r.book.gifts.contains_key(&t.id)||r.book.actions.contains(s(&decision["id"])){return Err(Error::Closed);}Ok(OfferIntent{terms:t,decision,stock})
}
/// Prepare an offer linked to an actual current addressed request. The public
/// view supplied by a caller is rechecked against the whole world's request book.
pub fn prepare_response(world:&Value,store:&str,giver:&str,heard:&super::requests::communication::HeardNeed)->Result<OfferIntent,Error>{let r=read(world)?;pass::prepare_response(world,store,giver,heard,&r)}
pub fn prepare_offer(world:&Value,store:&str,giver:&str,holder:&str)->Result<OfferIntent,Error>{let r=read(world)?;offer_in(world,store,giver,holder,&r)}
fn gift<'a>(r:&'a Read,id:&str,d:i64)->Result<&'a Gift,Error>{let g=r.book.gifts.get(id).ok_or(Error::Unknown)?;if g.closed.is_some(){return Err(Error::Closed);}if d>g.terms.expires{return Err(Error::Expired);}Ok(g)}
fn reply_in(world:&Value,id:&str,actor:&str,r:&Read)->Result<ReplyIntent,Error>{
    let d=action_day(world,true)?;let g=gift(r,id,d)?;let t=&g.terms;if actor!=t.holder.id||g.attempts.contains(&d){return Err(Error::Unavailable);}current(world,t,&r.rows,d)?;
    work_available(world,&t.holder,&t.recipient,d,"store_food_reply")?;let receiver=Receiver::observe(world,&t.recipient,d)?;receiver.worked(0)?;
    Ok(ReplyIntent{offer:id.into(),opening:g.opening,actor:t.holder.clone(),decision:choose(world,t,&t.holder,"reply",Some(g.opening))?,receiver})
}
pub fn prepare_reply(world:&Value,id:&str,actor:&str)->Result<ReplyIntent,Error>{let r=read(world)?;reply_in(world,id,actor,&r)}
fn revoke_in(world:&Value,id:&str,actor:&str,r:&Read)->Result<RevokeIntent,Error>{
    let d=action_day(world,false)?;let g=gift(r,id,d)?;let t=&g.terms;if actor!=t.giver.id{return Err(Error::Unavailable);}t.owner.recheck(world,&r.rows)?;work_available(world,&t.giver,&t.owner.store,d,"store_food_revoke")?;
    Ok(RevokeIntent{offer:id.into(),opening:g.opening,actor:t.giver.clone(),decision:choose(world,t,&t.giver,"revoke",Some(g.opening))?})
}
pub fn prepare_revoke(world:&Value,id:&str,actor:&str)->Result<RevokeIntent,Error>{let r=read(world)?;revoke_in(world,id,actor,&r)}
fn poison(world:&mut Value,e:Error)->Error{world["rust_execution"]["error"]=json!(format!("Settlement food operation failed after mutation: {e:?}"));e}
fn write(world:&mut Value,r:&mut Read,change:journal::Change)->Result<i64,Error>{
    let d=change.decision();let date=day(world)?;let action=s(&d["id"]).to_owned();let actor=s(&d["actor_id"]).to_owned();
    let terms=match &change{journal::Change::Offer{intent}=>intent.terms.clone(),_=>r.book.gifts.get(change.key()).ok_or(Error::Source)?.terms.clone()};
    let location=if change.kind()=="reply"{terms.recipient.clone()}else{terms.owner.store.clone()};
    let sequence=world["setting_history"]["sequence"].as_i64().ok_or(Error::History)?;let source=sequence.checked_add(1).ok_or(Error::Overflow)?;let effect=sequence.checked_add(2).ok_or(Error::Overflow)?;
    let next_counter=d["store_food_context"]["counter"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    if world["society"]["decisions"].get(&action).is_some(){return Err(Error::Action("duplicate_action".into()));}
    super::offers::request_lease_preflight(&world["regional_graph"],&action,date).map_err(|e|match e{super::offers::Error::Action(s)=>Error::Action(s),_=>Error::Frame})?;
    let before_source=json!({"action_id":action,"decision":d,"store_food_commitment":digest(&json!(change))});
    let work=change.work(&terms);let effects=change.effects();let kind=change.kind().to_owned();let group=s(&d["group_id"]).to_owned();let decision=d.clone();
    // Validate aggregate consequences before claiming real work. Historical
    // source-row binding is checked after the actual parent has been recorded.
    let preview=journal::Envelope{version:1,world:r.book.world.clone(),change:change.clone(),source:Value::Null};r.book.apply(&preview,effect)?;
    let store_index=array(&world["regional_graph"]["sites"]).iter().position(|t|t["id"]==terms.owner.store).ok_or(Error::Unavailable)?;
    crate::actions::claim_action(&mut world["regional_graph"],&action,date).map_err(|s|poison(world,Error::Action(s)))?;
    if !crate::residents::reserve_labor_in_state(&mut world["society"],date,&action,&format!("store_food_{kind}"),&location,&[actor.clone()]){return Err(poison(world,Error::Work));}
    world["society"]["people"][&actor]["decision_counter"]=json!(next_counter);
    let limit=crate::actions::receipt_limit(&world["regional_graph"]);crate::residents::remember_decision_with_limit(&mut world["society"],&decision,limit);
    let id=crate::history::record(world,"decision",&format!("store_food_{kind}"),&group,before_source,date,"store_food_choice",json!(terms.owner.chunk));
    if id!=source||world["rust_execution"].get("error").is_some(){return Err(poison(world,Error::History));}
    let actual=match array(&world["setting_history"]["events"]).iter().find(|v|v["id"]==id){Some(v)=>v.clone(),None=>return Err(poison(world,Error::History))};
    if r.aid.store_food.is_none(){r.aid.store_food=Some(Declaration{version:1,model:MODEL.into(),mode:"explicit".into(),world:r.book.world.clone(),started_day:date,first_sequence:effect,automatic:None});
        world["setting_history"]["food_aid_model"]=r.aid.declaration();world["society"]["food_aid"]=json!(r.aid);}
    if r.aid.store_food.as_ref().is_some_and(|d|d.first_sequence==0){let d=r.aid.store_food.as_mut().unwrap();d.first_sequence=effect;d.started_day=date;
        world["setting_history"]["food_aid_model"]=r.aid.declaration();world["society"]["food_aid"]=json!(r.aid);}
    let envelope=journal::Envelope{version:1,world:r.book.world.clone(),change:change.clone(),source:actual};
    let id=crate::history::record(world,"household_store",&format!("store_food_{kind}"),&group,
        json!({"action_id":action,(MARKER):MODEL,"store_food_event":envelope,"work":work,"effects":effects}),date,&format!("history/{source}"),json!(terms.owner.chunk));
    if id!=effect||world["rust_execution"].get("error").is_some(){return Err(poison(world,Error::History));}
    let Some(row)=array(&world["setting_history"]["events"]).iter().find(|v|v["id"]==id)else{return Err(poison(world,Error::History));};
    if !journal::event_valid(row){return Err(poison(world,Error::Proof));}
    r.rows.push(envelope.source.clone());r.rows.push(row.clone());
    if let journal::Change::Reply{source_after,after,..}=change{
        let store=&mut world["regional_graph"]["sites"][store_index];store["food_reserve"]=json!(source_after.food);store["ledger_transferred"]=json!(source_after.transferred);
        // Markers are lifetime SUBSETS of existing flows, not new counted food.
        store["store_aid_given_food"]=json!(source_after.given);
        let party=&mut world["society"]["frontier"]["parties"][&terms.recipient];party["food"]=json!(after.account.food);party["ledger"]["received_food"]=json!(after.account.received_food);
        party["ledger"]["store_aid_received_food"]=json!(after.received);party["ledger"]["labor"]=json!(after.labor);party["fatigue"]=json!(after.fatigue);
    }
    crate::actions::complete_action(&mut world["regional_graph"],&action,id);crate::profiling::counts(||[("store_food.actions_committed",1)]);Ok(id)
}
pub fn publish(world:&mut Value,intent:&OfferIntent)->Result<i64,Error>{
    let mut r=read(world)?;let fresh=if let Some(h)=&intent.terms.request{pass::prepare_response(world,&intent.terms.owner.store,&intent.terms.giver.id,h,&r)?}else{offer_in(world,&intent.terms.owner.store,&intent.terms.giver.id,&intent.terms.holder.id,&r)?};
    if canonical(&json!(fresh))!=canonical(&json!(intent)){return Err(Error::Stale);}write(world,&mut r,journal::Change::Offer{intent:intent.clone()})
}
pub fn reply(world:&mut Value,intent:&ReplyIntent)->Result<i64,Error>{
    let mut r=read(world)?;let fresh=reply_in(world,&intent.offer,&intent.actor.id,&r)?;if canonical(&json!(fresh))!=canonical(&json!(intent)){return Err(Error::Stale);}
    let t=&gift(&r,&intent.offer,day(world)?)?.terms;let before=Stock::observe(world,t,day(world)?,&r.rows)?;
    let release=before.release(t)?;let(outcome,source_after,q)=if intent.decision["chosen"]=="decline"{("declined",before.clone(),0)}else if let Some(after)=release{("transferred",after,t.quantity)}else{("unavailable",before.clone(),0)};
    let after=intent.receiver.worked(q)?;write(world,&mut r,journal::Change::Reply{intent:intent.clone(),source_before:before,source_after,after,outcome:outcome.into()})
}
pub fn revoke(world:&mut Value,intent:&RevokeIntent)->Result<i64,Error>{
    let mut r=read(world)?;let fresh=revoke_in(world,&intent.offer,&intent.actor.id,&r)?;if canonical(&json!(fresh))!=canonical(&json!(intent)){return Err(Error::Stale);}write(world,&mut r,journal::Change::Revoke{intent:intent.clone()})
}
pub(crate) fn event_valid(row:&Value)->bool{journal::event_valid(row)}

/// Developer-facing aggregate results; permission counts are not funded stock.
pub fn summary(world:&Value)->Result<Value,Error>{
    let r=read(world)?;let d=day(world)?;let offers:Vec<_>=r.book.gifts.values().filter(|g|g.terms.request.is_some()).collect();
    let ids:BTreeSet<_>=offers.iter().map(|g|g.terms.id.as_str()).collect();let mut delivered=0_i64;
    for row in &r.rows{if row["data"].get(MARKER).is_none(){continue;}let e:journal::Envelope=serde_json::from_value(row["data"]["store_food_event"].clone()).map_err(|_|Error::Proof)?;
        if let journal::Change::Reply{intent,after,..}=e.change{if ids.contains(intent.offer.as_str()){delivered=delivered.checked_add(after.account.food.checked_sub(intent.receiver.account.food).ok_or(Error::Overflow)?).ok_or(Error::Overflow)?;}}
    }
    Ok(json!({"model":policy::MODEL,"offers_made":offers.len(),"open_permissions":offers.iter().filter(|g|g.closed.is_none()&&d<=g.terms.expires).count(),"food_delivered":delivered}))
}

pub(crate) use ownership::{meal as own_meal,bind_meal as bind_own_meal};
