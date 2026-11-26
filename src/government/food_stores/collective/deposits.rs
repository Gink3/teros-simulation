//! One actual shared-private-store contribution after all current owners consent.
use super::*;
pub const ACTION:&str="public_food_collective_deposit";
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub struct Intent{pub proposal:Proposal,pub actor:Member,pub decision:Value,authority:Authority,opening:i64,ballots:BTreeMap<String,Prior>,stock:Stock,pool:Option<Pool>,storage:storage::Activation,chunk:[i64;2]}
fn choose(w:&Value,p:&Proposal,actor:&Member,opening:i64)->Result<Value,Error>{
    let d=day(w)?;let person=&w["society"]["people"][&actor.id];let seed=w["society"]["seed"].as_i64().ok_or(Error::Proof)?;let counter=number(&person["decision_counter"])?;
    decision(p,actor,opening,d,seed,counter,json!({"give":person["weights"].get("public_food_give").cloned().unwrap_or(json!(0)),"keep":person["weights"].get("public_food_keep").cloned().unwrap_or(json!(0))}))
}
fn decision(p:&Proposal,actor:&Member,opening:i64,d:i64,seed:i64,counter:i64,options:Value)->Result<Value,Error>{
    let(draw,chosen)=journal::draw(seed,&actor.id,&format!("collective-deposit/{}",p.id),d,counter,&options)?;let a=&p.owners.authority;
    Ok(json!({"id":format!("{}/deposit/{}/{d}",p.id,actor.id),"day":d,"action":ACTION,"accepted":true,"chosen":chosen,"actor_id":actor.id,"actor_name":actor.name,"group_id":a.polity,"group_name":a.polity_name,"member_ids":[actor.id],"options":options,
        "collective_deposit_context":{"model":MODEL,"proposal":p.id,"opening":opening,"seed":seed,"counter":counter,"draw":draw,"quantity":p.quantity,"retained_meals":p.retained_meals}}))
}
pub fn prepare(w:&Value,id:&str,actor:&str)->Result<Intent,Error>{
    let _profile=crate::profiling::scope("public_food.collective.prepare_deposit");
    let b=load(w)?;let d=day(w)?;if !w["regional_graph"]["day_work"]["stage"].as_i64().is_some_and(|s|(1..25).contains(&s)){return Err(Error::Frame);}
    let(p,opening,ballots)=b.collective.deposit_context(id)?;if d<p.issued_day||d>p.expires{return Err(Error::Unavailable);}
    let site=&p.owners.authority.settlement;let mut current=Owners::observe(w,site)?;let authority=current.authority.clone();
    if current.adults().iter().map(|p|&p.id).collect::<Vec<_>>()!=p.owners.adults().iter().map(|p|&p.id).collect::<Vec<_>>(){return Err(Error::Stale);}
    current.authority.observed_day=p.issued_day;if current!=p.owners{return Err(Error::Stale);}
    let actor=p.owners.adults().into_iter().find(|p|p.id==actor).ok_or(Error::Unavailable)?.clone();
    if !crate::residents::worker_available_in_state(&w["society"],&actor.id,site,d,ACTION){return Err(Error::Unavailable);}
    let rows=crate::chronicle::rows(&w["setting_history"]).map_err(|_|Error::History)?;
    let stock=Stock::observe(w,site,d,&rows)?;stock.release(p.quantity,p.retained_meals)?;
    let pool=b.pools.get(&authority.polity).cloned();if pool.as_ref().is_some_and(|p|p.location!=*site||p.last_day>d||p.food>0&&p.last_day!=d){return Err(Error::Frame);}
    let storage=storage::current(w)?.ok_or(Error::Unavailable)?;let chunk=food_grants::chunk(w,site).map_err(Error::Grant)?;
    let decision=choose(w,&p,&actor,opening)?;
    if b.actions.contains(s(&decision["id"]))||w["society"]["decisions"].get(s(&decision["id"])).is_some(){return Err(Error::Action("duplicate_action".into()));}
    let i=Intent{proposal:p,actor,decision,authority,opening,ballots,stock,pool,storage,chunk};i.check()?;Ok(i)
}
impl Intent{
    pub(in crate::government::food_stores) fn storage(&self)->&storage::Activation{&self.storage}
    fn check(&self)->Result<i64,Error>{
        self.proposal.check()?;self.storage.check()?;let d=number(&self.decision["day"])?;let p=&self.proposal;let ctx=&self.decision["collective_deposit_context"];
        let mut owners=p.owners.clone();owners.authority.observed_day=d;
        let expected:BTreeSet<_>=owners.adults().iter().map(|p|p.id.clone()).collect();
        let mut authority=p.owners.authority.clone();authority.observed_day=d;
        if self.authority!=authority||d<p.issued_day||d>p.expires||self.storage.started_day>d||self.opening<1||!owners.adults().contains(&&self.actor)||self.ballots.keys().cloned().collect::<BTreeSet<_>>()!=expected
            ||self.ballots.values().any(|b|b.receipt<1||b.chosen!="give")||self.chunk.iter().any(|n|*n<0){return Err(Error::Proof);}
        let seed=ctx["seed"].as_i64().ok_or(Error::Proof)?;let counter=number(&ctx["counter"])?;
        if self.decision!=decision(p,&self.actor,self.opening,d,seed,counter,self.decision["options"].clone())?{return Err(Error::Proof);}
        self.stock.check(d)?;self.stock.release(p.quantity,p.retained_meals)?;
        let count=p.owners.households.values().try_fold(0_i64,|n,h|n.checked_add(i64::try_from(h.members.len()).map_err(|_|Error::Overflow)?).ok_or(Error::Overflow))?;
        if self.stock.population!=count{return Err(Error::Proof);}
        if let Some(pool)=&self.pool{pool.check()?;if pool.world!=authority.world||pool.polity!=authority.polity||pool.location!=authority.settlement||pool.last_day>d||pool.food>0&&pool.last_day!=d{return Err(Error::Proof);}}
        Ok(d)
    }
    pub(in crate::government::food_stores) fn transition(&self)->Result<(Stock,Option<Pool>,i64),Error>{
        let d=self.check()?;let p=&self.proposal;let q=if self.decision["chosen"]=="give"{p.quantity}else{0};
        let after=self.stock.release(q,p.retained_meals)?;
        let pool=self.pool.clone().unwrap_or_else(||Pool::empty(&self.authority.world,&self.authority.polity,&self.authority.settlement,d)).deposit(q,d)?;
        Ok((after,if q>0||self.pool.is_some(){Some(pool)}else{None},q))
    }
    fn effects(&self)->Result<Value,Error>{let(_,_,q)=self.transition()?;Ok(json!({"labor":1,"food_transferred":q,"proposal":self.proposal.id,"outcome":if q>0{"funded"}else{"declined"},"owner_consents":self.ballots}))}
    pub(in crate::government::food_stores) fn bind(&self,w:&Value,rows:&[Value],before:i64,b:&super::super::Book)->Result<(),Error>{
        let d=self.check()?;let(p,opening,ballots)=b.collective.deposit_context(&self.proposal.id).map_err(|_|Error::Source)?;
        if p!=self.proposal||opening!=self.opening||ballots!=self.ballots||self.pool.as_ref()!=b.pools.get(&self.authority.polity)||self.stock.given!=*b.given.get(&self.authority.settlement).unwrap_or(&0)
            ||self.decision["collective_deposit_context"]["seed"]!=w["society"]["seed"]||self.ballots.values().any(|b|b.receipt>=before){return Err(Error::Source);}
        let mut owners=p.owners.clone();owners.authority=self.authority.clone();owners.bind(w,rows,before)?;
        if self.chunk!=food_grants::chunk(w,&self.authority.settlement).map_err(Error::Grant)?{return Err(Error::Source);}
        crate::residents::food_aid::stores::bind_own_meal(w,&self.authority.settlement,&self.stock.meal,rows).map_err(Error::Owner)?;
        if d>self.authority.term_end{return Err(Error::Source);}Ok(())
    }
}
pub(in crate::government::food_stores) fn validate_event(row:&Value,e:&journal::Envelope,i:&Intent,after:&Stock,pool:&Option<Pool>)->Result<(),Error>{
    let d=i.check()?;let at=d.checked_mul(crate::DAY).ok_or(Error::Overflow)?;let parent=number(&e.source["id"])?;let authority=&i.authority;let(expected,held,_)=i.transition()?;
    if expected!=*after||held!=*pool||e.world!=authority.world||!crate::history::valid_event(&e.source,at,parent)||e.source["at"]!=at||e.source["domain"]!="decision"||e.source["kind"]!=ACTION||e.source["cause"]!="collective_food_deposit_choice"
        ||e.source["subject"]!=authority.polity||e.source["location"]!=json!(i.chunk)||e.source["data"]["action_id"]!=i.decision["id"]||e.source["data"]["decision"]!=i.decision||e.source["data"]["public_food_commitment"]!=hash(&json!(e.change))
        ||row["id"].as_i64().map_or(true,|n|n<=parent)||row["at"]!=at||row["kind"]!=ACTION||row["subject"]!=authority.polity||row["location"]!=json!(i.chunk)||row["cause"]!=format!("history/{parent}")||row["data"]["action_id"]!=i.decision["id"]||row["data"]["effects"]!=i.effects()?
        ||row["data"]["work"]!=json!({"kind":ACTION,"location":authority.settlement,"workers":[i.actor.id]})||row["data"]["attribution"]!=e.source["data"]["attribution"]||row["data"]["attribution"]!=json!({"actor_id":i.actor.id,"actor_name":i.actor.name,"group_id":authority.polity,"group_name":authority.polity_name}){return Err(Error::Proof);}Ok(())
}
pub fn commit(w:&mut Value,i:&Intent)->Result<i64,Error>{
    let _profile=crate::profiling::scope("public_food.collective.deposit");if prepare(w,&i.proposal.id,&i.actor.id)?!=*i{return Err(Error::Stale);}
    let d=i.check()?;let action=s(&i.decision["id"]).to_owned();let sequence=number(&w["setting_history"]["sequence"])?;let parent=sequence.checked_add(1).ok_or(Error::Overflow)?;let receipt=sequence.checked_add(2).ok_or(Error::Overflow)?;
    let counter=number(&i.decision["collective_deposit_context"]["counter"])?.checked_add(1).ok_or(Error::Overflow)?;
    crate::residents::food_aid::offers::request_lease_preflight(&w["regional_graph"],&action,d).map_err(|e|match e{crate::residents::food_aid::offers::Error::Action(e)=>Error::Action(e),_=>Error::Frame})?;
    if !w["society"]["decision_order"].is_array(){return Err(Error::Proof);}let index=array(&w["regional_graph"]["sites"]).iter().position(|s|s["id"]==i.authority.settlement).ok_or(Error::Unavailable)?;
    let(after,pool,q)=i.transition()?;let effects=i.effects()?;let change=journal::Change::CollectiveDeposit{intent:i.clone(),after:after.clone(),pool_after:pool.clone()};
    crate::actions::claim_action(&mut w["regional_graph"],&action,d).map_err(|e|poison(w,Error::Action(e)))?;
    if !crate::residents::reserve_labor_in_state(&mut w["society"],d,&action,ACTION,&i.authority.settlement,&[i.actor.id.clone()]){return Err(poison(w,Error::Work));}
    w["society"]["people"][&i.actor.id]["decision_counter"]=json!(counter);let limit=crate::actions::receipt_limit(&w["regional_graph"]);crate::residents::remember_decision_with_limit(&mut w["society"],&i.decision,limit);
    let recorded=crate::history::record(w,"decision",ACTION,&i.authority.polity,json!({"action_id":action,"decision":i.decision,"public_food_commitment":hash(&json!(change))}),d,"collective_food_deposit_choice",json!(i.chunk));
    if recorded!=parent||w["rust_execution"].get("error").is_some(){return Err(poison(w,Error::History));}
    let source=array(&w["setting_history"]["events"]).iter().find(|r|r["id"]==parent).cloned().ok_or_else(||poison(w,Error::History))?;
    let e=journal::Envelope{version:1,world:i.authority.world.clone(),change,source};
    let recorded=crate::history::record(w,"public_food",ACTION,&i.authority.polity,json!({"action_id":action,(MARKER):super::super::MODEL,"public_food_event":e,"effects":effects,"work":{"kind":ACTION,"location":i.authority.settlement,"workers":[i.actor.id]}}),d,&format!("history/{parent}"),json!(i.chunk));
    if recorded!=receipt||w["rust_execution"].get("error").is_some(){return Err(poison(w,Error::History));}
    if q>0{let site=&mut w["regional_graph"]["sites"][index];site["food_reserve"]=json!(after.food);site["ledger_transferred"]=json!(after.transferred);site["public_food_given"]=json!(after.given);}
    if let Some(p)=pool{w["society"]["institutions"]["food_stores"][&p.polity]=json!(p);}
    crate::actions::complete_action(&mut w["regional_graph"],&action,receipt);load(w).map_err(|e|poison(w,e))?;Ok(receipt)
}

#[cfg(test)]#[path="deposit_tests.rs"]mod tests;
