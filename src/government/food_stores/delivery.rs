//! Explicit receiving decisions against finite public food and actual allowances.
use super::*;
use super::incoming::Incoming;
use crate::government::food_notices;

pub const MODEL:&str="municipal_food_delivery_v1";
pub const ACTION:&str="public_food_delivery";
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declaration{version:u32,model:String,world:String,pub(super) started_day:i64,pub(super) first_sequence:i64}
impl Declaration{
    pub(super) fn valid(&self,parent:&super::Declaration,sequence:i64)->bool{
        self.version==1&&self.model==MODEL&&self.world==parent.world&&parent.storage.is_some()
            &&self.started_day>=parent.started_day&&self.first_sequence>=parent.first_sequence&&self.first_sequence<=sequence
    }
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent{
    pub grant:String,pub proposal:food_grants::Proposal,pub authority:Authority,
    pub approval:i64,pub knowledge:i64,pub actor:Member,pub quantity:i64,pub decision:Value,
    pub(super) pool:Pool,pub(super) used:i64,pub(super) receiver:Incoming,
    storage:storage::Activation,capacity:Option<storage::Capacity>,public_held:i64,
}
fn beneficiary(p:&food_grants::Proposal)->Result<(&food_grants::Beneficiary,i64),Error>{
    match &p.purpose{food_grants::Purpose::Issue{beneficiary,quantity}=>Ok((beneficiary,*quantity)),_=>Err(Error::Proof)}
}
fn draw(seed:i64,actor:&str,grant:&str,d:i64,counter:i64,options:&Value)->Result<(usize,&'static str),Error>{
    if counter<0{return Err(Error::Proof);}counter.checked_add(1).ok_or(Error::Overflow)?;
    let opts=options.as_object().ok_or(Error::Proof)?;if opts.len()!=2{return Err(Error::Proof);}
    let accept=number(&options["accept"])?;let decline=number(&options["decline"])?;
    let total=accept.checked_add(decline).ok_or(Error::Overflow)?;if total==0{return Err(Error::NoPreference);}
    let roll=crate::geography::roll(seed,actor,&format!("public-food-delivery/{grant}/{d}/{counter}"),usize::try_from(total).map_err(|_|Error::Overflow)?);
    Ok((roll,if i64::try_from(roll).map_err(|_|Error::Overflow)?<accept{"accept"}else{"decline"}))
}
fn choose(w:&Value,a:&food_grants::Approval,d:i64,q:i64,used:i64,knowledge:i64)->Result<Value,Error>{
    let(b,_)=beneficiary(&a.proposal)?;let person=&w["society"]["people"][&b.person.id];
    let options=json!({"accept":person["weights"].get("public_food_accept").cloned().unwrap_or(json!(0)),"decline":person["weights"].get("public_food_decline").cloned().unwrap_or(json!(0))});
    let seed=w["society"]["seed"].as_i64().ok_or(Error::Proof)?;let counter=person["decision_counter"].as_i64().ok_or(Error::Proof)?;
    let(roll,chosen)=draw(seed,&b.person.id,&a.proposal.id,d,counter,&options)?;
    Ok(json!({"id":format!("{}/public-food-delivery/{}/{}/{d}",a.proposal.authority.world,a.proposal.id,b.person.id),
        "day":d,"action":ACTION,"chosen":chosen,"accepted":true,"actor_id":b.person.id,"actor_name":b.person.name,
        "group_id":a.proposal.authority.polity,"group_name":a.proposal.authority.polity_name,"member_ids":[b.person.id],"options":options,
        "public_food_delivery_context":{"model":MODEL,"grant":a.proposal.id,"approval":a.receipt,"knowledge":knowledge,"quantity":q,"previously_used":used,"seed":seed,"counter":counter,"draw":roll}}))
}
fn total_at(book:&Book,site:&str)->Result<i64,Error>{
    book.pools.values().filter(|p|p.location==site).try_fold(0_i64,|n,p|n.checked_add(p.food).ok_or(Error::Overflow))
}
pub fn prepare(w:&Value,grant:&str,quantity:i64)->Result<Intent,Error>{
    let _profile=crate::profiling::scope("public_food.delivery.prepare");
    let book=load(w)?;let d=day(w)?;
    if !w["regional_graph"]["day_work"].is_object()||!w["regional_graph"]["day_work"]["stage"].as_i64().is_some_and(|n|(1..25).contains(&n)){return Err(Error::Frame);}
    if quantity<1{return Err(Error::Proof);}
    let storage=storage::current(w)?.ok_or(Error::Unavailable)?;
    let grants=food_grants::load(w).map_err(Error::Grant)?;let a=grants.current_approval(w,grant).map_err(Error::Grant)?;
    let(b,cap)=beneficiary(&a.proposal)?;
    let before=w["setting_history"]["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    let notices=food_notices::load_in(w,&grants).map_err(Error::Notice)?;
    let knowledge=notices.known_before(&a,&b.person.id,before).map_err(Error::Notice)?.ok_or(Error::Unavailable)?;
    let authority=food_authority::observe(w,&a.proposal.authority.settlement).map_err(Error::Authority)?;
    let used=*book.used.get(grant).unwrap_or(&0);
    if used.checked_add(quantity).map_or(true,|n|n>cap){return Err(Error::Unavailable);}
    let pool=book.pools.get(&authority.polity).cloned().ok_or(Error::Unavailable)?;
    if pool.location!=authority.settlement||pool.last_day!=d||pool.food<quantity{return Err(Error::Unavailable);}
    if !crate::residents::worker_available_in_state(&w["society"],&b.person.id,&b.location,d,ACTION){return Err(Error::Unavailable);}
    if let Ok(t)=town(w,&b.location){
        // Never reopen a previously closed period. An already-open current
        // period can receive before today's ordinary meal, without meal credit.
        if t["ledger_period"]!=(d-1).div_euclid(30){return Err(Error::Unavailable);}
    }
    let receiver=Incoming::observe(w,b,d)?;
    if receiver.chunk()!=a.proposal.chunk{return Err(Error::Unavailable);}
    let(capacity,public_held)=match &receiver{
        Incoming::Settlement{site,food,population,..}=>{
            let held=total_at(&book,site)?;
            let rule=if crate::economy::food_support::enabled(&w["society"]){storage::Capacity::Housing{places:number(&town(w,site)?["housing_capacity"])?}}
                else{storage::Capacity::Legacy{population:*population,private_food:*food,public_food:held}};
            (Some(rule),held)
        },_ =>(None,0),
    };
    let decision=choose(w,&a,d,quantity,used,knowledge)?;
    if book.actions.contains(s(&decision["id"]))||w["society"]["decisions"].get(s(&decision["id"])).is_some(){return Err(Error::Action("duplicate_action".into()));}
    let intent=Intent{grant:grant.into(),proposal:a.proposal.clone(),authority,approval:a.receipt,knowledge,actor:b.person.clone(),quantity,decision,pool,used,receiver,storage,capacity,public_held};
    intent.check()?;Ok(intent)
}
impl Intent{
    pub(super) fn storage(&self)->&storage::Activation{&self.storage}
    pub(super) fn check(&self)->Result<i64,Error>{
        let(b,cap)=beneficiary(&self.proposal)?;let d=number(&self.decision["day"])?;
        let ctx=&self.decision["public_food_delivery_context"];
        let seed=ctx["seed"].as_i64().ok_or(Error::Proof)?;let counter=number(&ctx["counter"])?;
        let(roll,chosen)=draw(seed,&self.actor.id,&self.grant,d,counter,&self.decision["options"])?;
        self.storage.check()?;self.pool.check()?;self.receiver.check()?;
        let mut authority=self.proposal.authority.clone();authority.observed_day=d;
        if self.authority!=authority||self.grant!=self.proposal.id||self.actor!=b.person||self.approval<1||self.knowledge<1||self.knowledge<self.approval
            ||d<self.proposal.created_day||d>self.proposal.expires_day||d>self.authority.term_end||self.storage.started_day>d
            ||self.quantity<1||self.used<0||self.used.checked_add(self.quantity).map_or(true,|n|n>cap)
            ||self.pool.world!=self.authority.world||self.pool.polity!=self.authority.polity||self.pool.location!=self.authority.settlement||self.pool.last_day!=d||self.pool.food<self.quantity
            ||self.receiver.chunk()!=self.proposal.chunk||self.decision["id"]!=format!("{}/public-food-delivery/{}/{}/{d}",self.authority.world,self.grant,self.actor.id)
            ||self.decision["action"]!=ACTION||self.decision["chosen"]!=chosen||self.decision["accepted"]!=true||self.decision["actor_id"]!=self.actor.id||self.decision["actor_name"]!=self.actor.name
            ||self.decision["group_id"]!=self.authority.polity||self.decision["group_name"]!=self.authority.polity_name||self.decision["member_ids"]!=json!([self.actor.id])
            ||ctx["model"]!=MODEL||ctx["grant"]!=self.grant||ctx["approval"]!=self.approval||ctx["knowledge"]!=self.knowledge||ctx["quantity"]!=self.quantity||ctx["previously_used"]!=self.used||ctx["draw"]!=json!(roll){return Err(Error::Proof);}
        let(members,date)=match &self.receiver{Incoming::Settlement{site,members,day,..}=>{
            if *site!=b.location{return Err(Error::Proof);}(members,*day)
        },Incoming::Household{account,members,day,..}=>{
            if account.world!=self.authority.world||account.household!=b.household||account.household!=b.location{return Err(Error::Proof);}(members,*day)
        }};
        if date!=d||!members.contains(&self.actor)||d.checked_sub(self.actor.born_day).map_or(true,|n|n<16*365){return Err(Error::Proof);}
        self.capacity_check(self.quantity)?;self.receiver.credited(self.quantity)?;Ok(d)
    }
    fn capacity_check(&self,q:i64)->Result<(),Error>{
        if self.public_held<0{return Err(Error::Proof);}
        match (&self.receiver,&self.capacity){
            (Incoming::Settlement{site,food,population,..},Some(rule))=>{
                if let storage::Capacity::Legacy{population:p,private_food:f,public_food:h}=rule{if p!=population||f!=food||*h!=self.public_held{return Err(Error::Proof);}}
                let held=if *site==self.pool.location{self.public_held.checked_sub(q).filter(|n|*n>=0).ok_or(Error::Proof)?}else{self.public_held};
                if food.checked_add(q).and_then(|n|n.checked_add(held)).ok_or(Error::Overflow)?>rule.limit()?{return Err(Error::Unavailable);}
            },(Incoming::Household{..},None)=>{if self.public_held!=0{return Err(Error::Proof);}},_=>return Err(Error::Proof),
        }Ok(())
    }
    pub(super) fn transition(&self)->Result<(Pool,Incoming,i64),Error>{
        self.check()?;let q=if self.decision["chosen"]=="accept"{self.quantity}else{0};
        let mut after=self.pool.clone();after.food=after.food.checked_sub(q).ok_or(Error::Overflow)?;after.released=after.released.checked_add(q).ok_or(Error::Overflow)?;if after.food==0{after.remainder=0;}after.check()?;
        Ok((after,self.receiver.credited(q)?,self.used.checked_add(q).ok_or(Error::Overflow)?))
    }
    pub(super) fn effects(&self)->Result<Value,Error>{
        let(_,_,used)=self.transition()?;let q=used-self.used;
        Ok(json!({"labor":1,"food_transferred":q,"grant":self.grant,"allowance_used":used,"receiver":self.receiver.key()}))
    }
    pub(super) fn bind(&self,w:&Value,rows:&[Value],before:i64,grants:&food_grants::Book,notices:&food_notices::Book,book:&Book)->Result<(),Error>{
        let d=self.check()?;
        // A saved draw must use this world's actual seed, not merely agree
        // with a rewritten copy of its own decision context.
        if self.decision["public_food_delivery_context"]["seed"]!=w["society"]["seed"]{return Err(Error::Source);}
        let a=grants.approved_before(&self.grant,before).map_err(Error::Grant)?;
        if a.proposal!=self.proposal||a.receipt!=self.approval||notices.known_before(&a,&self.actor.id,before).map_err(Error::Notice)?!=Some(self.knowledge)
            ||book.pools.get(&self.pool.polity)!=Some(&self.pool)||*book.used.get(&self.grant).unwrap_or(&0)!=self.used
            ||*book.received.get(&self.receiver.key()).unwrap_or(&0)!=self.receiver.received(){return Err(Error::Source);}
        self.authority.check_history(&w["setting_history"],rows,before-1).map_err(Error::Authority)?;
        if let Incoming::Settlement{site,..}=&self.receiver{
            if total_at(book,site)?!=self.public_held{return Err(Error::Source);}
            if day(w)?==d&&w["regional_graph"]["day_work"]["stage"].as_i64().is_some_and(|s|s<=8){
                if let Some(storage::Capacity::Housing{places})=&self.capacity{if town(w,site)?["housing_capacity"]!=*places{return Err(Error::Source);}}
            }
        }Ok(())
    }
}
pub(super) fn validate_event(row:&Value,e:&journal::Envelope,intent:&Intent,pool:&Pool,receiver:&Incoming)->Result<(),Error>{
    let d=intent.check()?;let at=d.checked_mul(crate::DAY).ok_or(Error::Overflow)?;let parent=e.source["id"].as_i64().ok_or(Error::Proof)?;
    let(after,received,_)=intent.transition()?;
    if *pool!=after||*receiver!=received||e.world!=intent.authority.world
        ||!crate::history::valid_event(&e.source,at,parent)||e.source["domain"]!="decision"||e.source["kind"]!=ACTION||e.source["cause"]!="public_food_delivery_choice"
        ||e.source["at"]!=at||e.source["subject"]!=intent.authority.polity||e.source["location"]!=json!(intent.proposal.chunk)
        ||e.source["data"]["action_id"]!=intent.decision["id"]||e.source["data"]["decision"]!=intent.decision||e.source["data"]["public_food_commitment"]!=hash(&json!(e.change))
        ||e.source["data"]["attribution"]!=row["data"]["attribution"]||row["kind"]!=ACTION||row["subject"]!=intent.authority.polity||row["at"]!=at||row["location"]!=json!(intent.proposal.chunk)
        ||row["id"].as_i64().map_or(true,|id|id<=parent)||row["cause"]!=format!("history/{parent}")||row["data"]["action_id"]!=intent.decision["id"]
        ||row["data"]["effects"]!=intent.effects()?||row["data"]["work"]!=json!({"kind":ACTION,"location":beneficiary(&intent.proposal)?.0.location,"workers":[intent.actor.id]})
        ||row["data"]["attribution"]!=json!({"actor_id":intent.actor.id,"actor_name":intent.actor.name,"group_id":intent.authority.polity,"group_name":intent.authority.polity_name}){return Err(Error::Proof);}Ok(())
}
/// Commit the exact independently selected accept/decline choice. Food moves
/// only on acceptance; both real choices consume the recipient's work.
pub fn receive(w:&mut Value,intent:&Intent)->Result<i64,Error>{
    let _profile=crate::profiling::scope("public_food.delivery.commit");
    let fresh=prepare(w,&intent.grant,intent.quantity)?;
    if fresh!=*intent{return Err(Error::Stale);}
    let d=intent.check()?;let action=s(&intent.decision["id"]).to_owned();
    let seq=w["setting_history"]["sequence"].as_i64().ok_or(Error::History)?;
    let parent=seq.checked_add(1).ok_or(Error::Overflow)?;let effect=seq.checked_add(2).ok_or(Error::Overflow)?;
    let counter=number(&intent.decision["public_food_delivery_context"]["counter"])?.checked_add(1).ok_or(Error::Overflow)?;
    crate::residents::food_aid::offers::request_lease_preflight(&w["regional_graph"],&action,d).map_err(|e|match e{crate::residents::food_aid::offers::Error::Action(e)=>Error::Action(e),_=>Error::Frame})?;
    if !w["society"]["decision_order"].is_array(){return Err(Error::Proof);}
    let(pool,receiver,_)=intent.transition()?;let effects=intent.effects()?;
    let location=beneficiary(&intent.proposal)?.0.location.clone();
    let work=json!({"kind":ACTION,"location":location,"workers":[intent.actor.id]});
    let change=journal::Change::Delivery{intent:intent.clone(),after:pool.clone(),receiver:receiver.clone()};
    crate::actions::claim_action(&mut w["regional_graph"],&action,d).map_err(|e|poison(w,Error::Action(e)))?;
    if !crate::residents::reserve_labor_in_state(&mut w["society"],d,&action,ACTION,&location,&[intent.actor.id.clone()]){return Err(poison(w,Error::Work));}
    w["society"]["people"][&intent.actor.id]["decision_counter"]=json!(counter);
    let limit=crate::actions::receipt_limit(&w["regional_graph"]);crate::residents::remember_decision_with_limit(&mut w["society"],&intent.decision,limit);
    let recorded=crate::history::record(w,"decision",ACTION,&intent.authority.polity,json!({"action_id":action,"decision":intent.decision,"public_food_commitment":hash(&json!(change))}),d,"public_food_delivery_choice",json!(intent.proposal.chunk));
    if recorded!=parent||w["rust_execution"].get("error").is_some(){return Err(poison(w,Error::History));}
    let source=array(&w["setting_history"]["events"]).iter().find(|r|r["id"]==parent).cloned().ok_or_else(||poison(w,Error::History))?;
    if w["setting_history"]["municipal_food_grants_model"][FIELD].get("delivery").is_none(){
        w["setting_history"]["municipal_food_grants_model"][FIELD]["delivery"]=json!(Declaration{version:1,model:MODEL.into(),world:intent.authority.world.clone(),started_day:d,first_sequence:effect});
    }
    let envelope=journal::Envelope{version:1,world:intent.authority.world.clone(),change,source};
    let id=crate::history::record(w,"public_food",ACTION,&intent.authority.polity,
        json!({"action_id":action,(MARKER):super::MODEL,"public_food_event":envelope,"effects":effects,"work":work}),d,&format!("history/{parent}"),json!(intent.proposal.chunk));
    if id!=effect||w["rust_execution"].get("error").is_some(){return Err(poison(w,Error::History));}
    receiver.write(w).map_err(|e|poison(w,e))?;w["society"]["institutions"]["food_stores"][&pool.polity]=json!(pool);
    crate::actions::complete_action(&mut w["regional_graph"],&action,id);load(w).map_err(|e|poison(w,e))?;
    crate::profiling::counts(||[("public_food.delivery.choices_executed",1),("public_food.delivery.units_received",if intent.decision["chosen"]=="accept"{intent.quantity as u64}else{0}),("public_food.delivery.declined",u64::from(intent.decision["chosen"]=="decline"))]);Ok(id)
}

#[cfg(test)]#[path="delivery/tests.rs"]mod tests;
