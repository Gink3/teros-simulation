//! Entered paid local reading/ballots. No consent map supplied by input is used.
use super::*;
#[derive(Clone,Debug,PartialEq)]struct Agenda{proposal:Proposal,opening:i64,before:i64,votes:BTreeMap<String,Prior>,ending:Option<(i64,i64)>}
#[derive(Clone,Debug,PartialEq,Default)]pub(in crate::government::food_stores) struct Book{agendas:BTreeMap<String,Agenda>}
impl Book{
    pub(super) fn context(&self,p:&Proposal,actor:&str)->Result<(Option<i64>,Option<Prior>),Error>{
        match self.agendas.get(&p.id){None=>Ok((None,None)),Some(a)=>{if a.ending.is_some(){return Err(Error::Unavailable);}if a.proposal!=*p{return Err(Error::Source);}Ok((Some(a.opening),a.votes.get(actor).cloned()))}}
    }
    pub(super) fn complete(&self,id:&str)->bool{self.agendas.get(id).is_some_and(|a|a.proposal.owners.adults().iter().all(|p|a.votes.get(&p.id).is_some_and(|v|v.chosen=="give")))}
    pub(super) fn deposit_context(&self,id:&str)->Result<(Proposal,i64,BTreeMap<String,Prior>),Error>{
        let a=self.agendas.get(id).ok_or(Error::Unavailable)?;if a.ending.is_some()||!self.complete(id){return Err(Error::Unavailable);}Ok((a.proposal.clone(),a.opening,a.votes.clone()))
    }
    pub(in crate::government::food_stores) fn close(&mut self,id:&str,receipt:i64,actor:&str,q:i64)->Result<(),Error>{
        let a=self.agendas.get_mut(id).ok_or(Error::Source)?;if a.ending.is_some(){return Err(Error::Source);}a.ending=Some((receipt,q));
        if q==0{a.votes.insert(actor.into(),Prior{receipt,chosen:"keep".into()});}Ok(())
    }
    pub(in crate::government::food_stores) fn record(&mut self,w:&Value,rows:&[Value],before:i64,receipt:i64,i:&VoteIntent)->Result<(),Error>{
        let d=i.check()?;
        if i.proposal.owners.authority.world!=w["society"]["world"]||i.decision["collective_context"]["seed"]!=w["society"]["seed"]||self.context(&i.proposal,&i.actor.id)?!=(i.opening,i.prior.clone()){return Err(Error::Source);}
        let anchor=self.agendas.get(&i.proposal.id).map_or(before,|a|a.before);
        if i.opening.is_none()&&d!=i.proposal.issued_day{return Err(Error::Source);}
        i.proposal.owners.bind(w,rows,anchor)?;
        let a=self.agendas.entry(i.proposal.id.clone()).or_insert_with(||Agenda{proposal:i.proposal.clone(),opening:receipt,before,votes:BTreeMap::new(),ending:None});
        a.votes.insert(i.actor.id.clone(),Prior{receipt,chosen:s(&i.decision["chosen"]).into()});Ok(())
    }
}
fn live_at(w:&Value,rows:&[Value],id:&str,d:i64,before:i64,initial:bool)->Result<bool,Error>{
    let p=&w["society"]["people"][id];if p["id"]!=id{return Err(Error::Proof);}let born=p["born_day"].as_i64().ok_or(Error::Proof)?;
    if born>d{return Ok(false);}
    if !initial&&born>=0{
        let births:Vec<_>=rows.iter().filter(|r|r["domain"]=="population"&&r["at"].as_i64()==born.checked_mul(crate::DAY)&&
            ((r["kind"]=="birth"&&array(&r["data"]["offspring"]).iter().any(|p|p["id"]==id))||
             (r["kind"]=="people_changed"&&["settlement_birth","group_growth_birth"].contains(&s(&r["data"]["process"]))&&array(&r["data"]["people"]).iter().any(|p|p==id)))).collect();
        if births.len()!=1{return Err(Error::Source);}if births[0]["id"].as_i64().ok_or(Error::Proof)?>=before{return Ok(false);}
    }
    if p["alive"]==true{return Ok(true);}if p["alive"]!=false{return Err(Error::Proof);}
    let died=number(&p["died_day"])?;
    let deaths:Vec<_>=rows.iter().filter(|r|r["domain"]=="population"&&r["at"].as_i64()==died.checked_mul(crate::DAY)&&
        ((r["kind"]=="frontier_starvation"&&r["data"]["person_id"]==id)||
         (r["kind"]=="people_changed"&&["famine_death","group_starvation"].contains(&s(&r["data"]["process"]))&&array(&r["data"]["people"]).iter().any(|p|p==id)))).collect();
    if deaths.len()!=1{return Err(Error::Source);}if died<d{return Ok(false);}if died>d{return Ok(true);}Ok(deaths[0]["id"].as_i64().ok_or(Error::Proof)?>=before)
}
fn initial_members(w:&Value,members:&Value,household:&str,all:&mut BTreeMap<String,String>)->Result<(),Error>{
    let ids=members.as_array().filter(|p|!p.is_empty()).ok_or(Error::Source)?;
    for id in ids{let id=id.as_str().ok_or(Error::Source)?;
        if w["society"]["people"][id]["household_id"]!=household||all.insert(id.into(),household.into()).is_some(){return Err(Error::Source);}
    }Ok(())
}
impl Owners{
    pub(super) fn bind(&self,w:&Value,rows:&[Value],before:i64)->Result<(),Error>{
        self.authority.check_history(&w["setting_history"],rows,before-1).map_err(Error::Authority)?;
        let expected:Vec<_>=rows.iter().filter(|r|r["id"].as_i64().is_some_and(|id|id<before)&&
            ((r["domain"]=="frontier"&&["settlement_founded","household_admitted"].contains(&s(&r["kind"]))&&r["data"]["effects"]["site_id"]==self.authority.settlement)||
             (r["domain"]=="action"&&r["kind"]=="cofounding_settlement_founded"&&r["data"]["detail"]["foundation"]["site"]["id"]==self.authority.settlement))).map(title).collect();
        if expected!=self.titles{return Err(Error::Source);}
        let mut families=BTreeSet::new();let mut foundations=0;let mut initial=BTreeMap::<String,String>::new();
        for recorded in &self.titles{
            let id=number(&recorded["id"])?;if id<1||id>=before||recorded["at"].as_i64().map_or(true,|at|at<0||at>self.authority.observed_day*crate::DAY){return Err(Error::Source);}
            let mut matches=rows.iter().filter(|r|r["id"]==id);let actual=matches.next().ok_or(Error::Source)?;
            if matches.next().is_some()||title(actual)!=*recorded{return Err(Error::Source);}
            let choice=original_decision(rows,actual)?;
            match s(&actual["kind"]){
                "settlement_founded"=>{foundations+=1;if actual["domain"]!="frontier"||choice["action"]!="build"||choice["chosen"]!="build"||choice["group_id"]!=actual["subject"]||actual["data"]["effects"]["outcome"]!="settlement_founded"||actual["data"]["effects"]["site_id"]!=self.authority.settlement{return Err(Error::Source);}families.insert(s(&actual["subject"]).to_owned());initial_members(w,&actual["data"]["effects"]["founder_ids"],s(&actual["subject"]),&mut initial)?;},
                "household_admitted"=>{admission(w,actual,&choice)?;if actual["data"]["effects"]["site_id"]!=self.authority.settlement||!families.insert(s(&actual["subject"]).to_owned()){return Err(Error::Source);}initial_members(w,&actual["data"]["effects"]["members"],s(&actual["subject"]),&mut initial)?;},
                "cofounding_settlement_founded"=>{
                    foundations+=1;let registry=crate::residents::cofounding::registry::load(&w["society"],&w["regional_graph"],day(w)?).map_err(|_|Error::Source)?;
                    let pact=s(&actual["data"]["proposal_id"]);let f=registry.records.get(pact).and_then(|r|r.foundation.as_ref()).ok_or(Error::Source)?;
                    if actual["domain"]!="action"||choice!=f.evidence.decision||json!(f)!=actual["data"]["detail"]["foundation"]||f.site["id"]!=self.authority.settlement{return Err(Error::Source);}families.extend(f.transfers.keys().cloned());for(h,t)in &f.transfers{initial_members(w,&json!(t.members),h,&mut initial)?;}
                },_=>return Err(Error::Source),
            }
        }
        if foundations!=1||families!=self.households.keys().cloned().collect(){return Err(Error::Source);}
        let mut expected:BTreeMap<String,Vec<String>>=families.iter().map(|f|(f.clone(),vec![])).collect();
        for(id,p)in w["society"]["people"].as_object().ok_or(Error::Frame)?{
            let h=s(&p["household_id"]);if !families.contains(h){continue;}
            if live_at(w,rows,id,self.authority.observed_day,before,initial.contains_key(id))?{expected.get_mut(h).unwrap().push(id.clone());}
        }
        for(h,household)in &self.households{
            let ids:Vec<_>=household.members.iter().map(|p|p.id.clone()).collect();if expected[h]!=ids{return Err(Error::Source);}
            for person in &household.members{if w["society"]["people"][&person.id]["born_day"]!=person.born_day||w["society"]["people"][&person.id]["name"]!=person.name{return Err(Error::Source);}}
        }Ok(())
    }
}
impl Proposal{
    pub(super) fn check(&self)->Result<(),Error>{
        let a=&self.owners.authority;
        if self.issued_day<1||a.observed_day!=self.issued_day||self.expires<self.issued_day||self.expires>a.term_end||self.quantity<1||self.retained_meals<1
            ||self.owners.households.len()<2||a.constitution["economy"]["ownership"]!="private_household"{return Err(Error::Proof);}
        self.issued_day.checked_mul(crate::DAY).ok_or(Error::Overflow)?;let mut all=BTreeSet::new();
        for(h,household)in &self.owners.households{
            if h.is_empty()||household.name.is_empty()||household.members.is_empty()||!household.members.windows(2).all(|p|p[0].id<p[1].id)
                ||!household.members.iter().any(|p|self.issued_day.checked_sub(p.born_day).is_some_and(|age|age>=18*365)){return Err(Error::Proof);}
            for person in &household.members{if person.id.is_empty()||person.name.is_empty()||person.born_day>self.issued_day||!all.insert(&person.id){return Err(Error::Proof);}}
        }
        let expected=self.expected_id();
        if self.id!=expected{return Err(Error::Proof);}Ok(())
    }
}
impl VoteIntent{
    pub(in crate::government::food_stores) fn storage(&self)->&storage::Activation{&self.storage}
    pub(super) fn check(&self)->Result<i64,Error>{
        self.proposal.check()?;self.storage.check()?;let d=number(&self.decision["day"])?;let a=&self.proposal.owners.authority;let ctx=&self.decision["collective_context"];
        if d<self.proposal.issued_day||d>self.proposal.expires||self.storage.started_day>d||self.chunk.iter().any(|n|*n<0)||!self.proposal.owners.adults().contains(&&self.actor)
            ||self.opening.is_some_and(|n|n<1)||self.prior.as_ref().is_some_and(|p|p.receipt<1||!["give","keep"].contains(&p.chosen.as_str())){return Err(Error::Proof);}
        let counter=number(&ctx["counter"])?;let seed=ctx["seed"].as_i64().ok_or(Error::Proof)?;let(draw,chosen)=journal::draw(seed,&self.actor.id,&self.proposal.id,d,counter,&self.decision["options"])?;
        let expected=json!({"id":format!("{}/{}/{d}",self.proposal.id,self.actor.id),"day":d,"action":ACTION,"accepted":true,"chosen":chosen,
            "actor_id":self.actor.id,"actor_name":self.actor.name,"group_id":a.polity,"group_name":a.polity_name,"member_ids":[self.actor.id],"options":self.decision["options"],
            "collective_context":{"model":MODEL,"proposal":self.proposal.id,"opening":self.opening,"prior":self.prior,"seed":seed,"counter":counter,"draw":draw,"quantity":self.proposal.quantity,"retained_meals":self.proposal.retained_meals}});
        if self.decision!=expected{return Err(Error::Proof);}Ok(d)
    }
    fn effects(&self)->Value{json!({"labor":1,"food_transferred":0,"published":self.opening.is_none(),"proposal":self.proposal.id,"individual_consent":self.decision["chosen"]=="give","withdrawal":self.prior.as_ref().is_some_and(|p|p.chosen=="give")&&self.decision["chosen"]=="keep",
        "local_reading":{"publication":self.opening,"reader":self.actor.id,"location":self.proposal.owners.authority.settlement}})}
}
pub(in crate::government::food_stores) fn validate_event(row:&Value,e:&journal::Envelope,i:&VoteIntent)->Result<(),Error>{
    let d=i.check()?;let at=d.checked_mul(crate::DAY).ok_or(Error::Overflow)?;let parent=number(&e.source["id"])?;let a=&i.proposal.owners.authority;
    if e.world!=a.world||!crate::history::valid_event(&e.source,at,parent)||e.source["domain"]!="decision"||e.source["kind"]!=ACTION||e.source["at"]!=at||e.source["cause"]!="collective_food_vote_choice"
        ||e.source["subject"]!=a.polity||e.source["location"]!=json!(i.chunk)||e.source["data"]["decision"]!=i.decision||e.source["data"]["action_id"]!=i.decision["id"]||e.source["data"]["public_food_commitment"]!=hash(&json!(e.change))
        ||row["id"].as_i64().map_or(true,|n|n<=parent)||row["at"]!=at||row["kind"]!=ACTION||row["subject"]!=a.polity||row["location"]!=json!(i.chunk)||row["cause"]!=format!("history/{parent}")||row["data"]["action_id"]!=i.decision["id"]||row["data"]["effects"]!=i.effects()
        ||row["data"]["work"]!=json!({"kind":ACTION,"location":a.settlement,"workers":[i.actor.id]})||row["data"]["attribution"]!=e.source["data"]["attribution"]
        ||row["data"]["attribution"]!=json!({"actor_id":i.actor.id,"actor_name":i.actor.name,"group_id":a.polity,"group_name":a.polity_name}){return Err(Error::Proof);}Ok(())
}
/// The first paid ballot publishes a local proposal. Later owners spend actual
/// work to read that same publication and vote; bystanders gain no consent.
pub fn cast(w:&mut Value,i:&VoteIntent)->Result<i64,Error>{
    let _profile=crate::profiling::scope("public_food.collective.cast");
    if prepare_vote(w,&i.proposal,&i.actor.id)?!=*i{return Err(Error::Stale);}
    let d=i.check()?;let action=s(&i.decision["id"]).to_owned();
    let sequence=number(&w["setting_history"]["sequence"])?;let parent=sequence.checked_add(1).ok_or(Error::Overflow)?;let receipt=sequence.checked_add(2).ok_or(Error::Overflow)?;
    let counter=number(&i.decision["collective_context"]["counter"])?.checked_add(1).ok_or(Error::Overflow)?;
    crate::residents::food_aid::offers::request_lease_preflight(&w["regional_graph"],&action,d).map_err(|e|match e{crate::residents::food_aid::offers::Error::Action(e)=>Error::Action(e),_=>Error::Frame})?;
    if !w["society"]["decision_order"].is_array(){return Err(Error::Proof);}
    let change=journal::Change::CollectiveBallot{intent:i.clone()};let authority=&i.proposal.owners.authority;
    crate::actions::claim_action(&mut w["regional_graph"],&action,d).map_err(|e|poison(w,Error::Action(e)))?;
    if !crate::residents::reserve_labor_in_state(&mut w["society"],d,&action,ACTION,&authority.settlement,&[i.actor.id.clone()]){return Err(poison(w,Error::Work));}
    w["society"]["people"][&i.actor.id]["decision_counter"]=json!(counter);
    let limit=crate::actions::receipt_limit(&w["regional_graph"]);crate::residents::remember_decision_with_limit(&mut w["society"],&i.decision,limit);
    let recorded=crate::history::record(w,"decision",ACTION,&authority.polity,json!({"action_id":action,"decision":i.decision,"public_food_commitment":hash(&json!(change))}),d,"collective_food_vote_choice",json!(i.chunk));
    if recorded!=parent||w["rust_execution"].get("error").is_some(){return Err(poison(w,Error::History));}
    let source=array(&w["setting_history"]["events"]).iter().find(|r|r["id"]==parent).cloned().ok_or_else(||poison(w,Error::History))?;
    journal::declare(w,d,receipt,Some(i.storage.clone())).map_err(|e|poison(w,e))?;
    if w["setting_history"]["municipal_food_grants_model"][FIELD].get("collective").is_none(){w["setting_history"]["municipal_food_grants_model"][FIELD]["collective"]=json!(Declaration{version:1,model:MODEL.into(),world:authority.world.clone(),started_day:d,first_sequence:receipt});}
    let envelope=journal::Envelope{version:1,world:authority.world.clone(),change,source};
    let recorded=crate::history::record(w,"public_food",ACTION,&authority.polity,json!({"action_id":action,(MARKER):super::super::MODEL,"public_food_event":envelope,"effects":i.effects(),"work":{"kind":ACTION,"location":authority.settlement,"workers":[i.actor.id]}}),d,&format!("history/{parent}"),json!(i.chunk));
    if recorded!=receipt||w["rust_execution"].get("error").is_some(){return Err(poison(w,Error::History));}
    if w["society"]["institutions"].get("food_stores").is_none(){w["society"]["institutions"]["food_stores"]=json!({});}
    crate::actions::complete_action(&mut w["regional_graph"],&action,receipt);load(w).map_err(|e|poison(w,e))?;
    crate::profiling::counts(||[("public_food.collective.ballots_cast",1)]);Ok(receipt)
}

/// Historical public notice and named ballots, for inspection. Recorded
/// unanimity is not current stock, withdrawal authority or a physical transfer.
pub fn inspect(w:&Value,id:&str)->Result<Value,Error>{
    let b=load(w)?;let a=b.collective.agendas.get(id).ok_or(Error::Unavailable)?;
    let voters:Vec<_>=a.proposal.owners.adults().iter().map(|p|json!({"id":p.id,"name":p.name,"latest_consent":a.votes.get(&p.id)})).collect();
    Ok(json!({"proposal":a.proposal.id,"publication":a.opening,"settlement":a.proposal.owners.authority.settlement,"quantity":a.proposal.quantity,"issued_day":a.proposal.issued_day,"expires":a.proposal.expires,
        "expired":day(w)?>a.proposal.expires,"voters":voters,"recorded_unanimity":b.collective.complete(id),"closed":a.ending.is_some(),"closing_receipt":a.ending.map(|p|p.0),"food_transferred":a.ending.map_or(0,|p|p.1)}))
}

impl Book {
    pub(in crate::government::food_stores) fn ready(&self, day:i64) -> Vec<Proposal> {
        self.agendas.iter().filter(|(id,a)| a.ending.is_none() && a.proposal.expires>=day && self.complete(id))
            .map(|(_,a)|a.proposal.clone()).collect()
    }
}
