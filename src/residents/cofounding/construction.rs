//! Shared shelter work from owned tools, escrow and claimed person-days.
use super::{camp::{self,Camp,Labor},registry::{self,Evidence},Proposal,BUILD_TERMS,FOUND_TERMS};
use crate::util::{array,i,s};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Builder {pub id:String,pub name:String,pub born_day:i64,pub skill:i64}

#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tools {
    pub axes:i64,pub before:i64,pub after:i64,
    pub total_before:i64,pub total_after:i64,pub camp_before:i64,pub camp_after:i64,
}

#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spend {
    pub household:String,pub quantity:i64,
    pub before:i64,pub after:i64,pub total_before:i64,pub total_after:i64,
}

#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Work {
    pub sequence:u64,pub evidence:Evidence,pub labor:Labor,pub builders:Vec<Builder>,
    pub unit:i64,pub funding:BTreeMap<String,i64>,pub progress_before:i64,pub progress_after:i64,
    pub tools:Tools,pub build_labor_before:i64,pub build_labor_after:i64,pub spent:Vec<Spend>,
}

#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shelter {
    pub id:String,pub completed_day:i64,pub owners:Vec<String>,
    pub material_sources:BTreeMap<String,i64>,pub person_days:BTreeMap<String,i64>,
}

#[derive(Clone,Debug,PartialEq)]
pub struct Progress {
    /// Unspent stock before any camp-release refund, including current escrow.
    pub escrow:BTreeMap<String,i64>,pub finished:Vec<Shelter>,
    pub labor:i64,pub funding:BTreeMap<String,i64>,pub person_days:BTreeMap<String,i64>,pub last_day:i64,
}
impl Progress {pub fn capacity(&self)->i64 {self.finished.len() as i64*4}}

fn err(reason:&str)->String {format!("cofounding_construction:{reason}")}
fn allocation(stock:&BTreeMap<String,i64>)->Option<BTreeMap<String,i64>> {
    let mut need=4;let mut result=BTreeMap::new();
    for (owner,available) in stock {let n=need.min(*available);if n>0{result.insert(owner.clone(),n);need-=n;}if need==0{return Some(result);}}
    None
}
fn delta(before:i64,after:i64,amount:i64)->bool {before>=0 && before.checked_add(amount)==Some(after)}

fn proof_valid(w:&Work,p:&Proposal)->bool {
    proof_valid_with(w,p,&super::proposal_json::Expected::new(p))
}
fn proof_valid_with(w:&Work,p:&Proposal,expected:&super::proposal_json::Expected<'_>)->bool {
    let d=&w.evidence.decision;let h=s(&d["group_id"]);
    let Some(roster)=p.households.get(h) else{return false;};
    let workers:Vec<_>=w.builders.iter().map(|b|b.id.as_str()).collect();
    !workers.is_empty() && workers.windows(2).all(|pair|pair[0]<pair[1])
        && w.builders.iter().all(|b| !b.name.is_empty() && b.skill>=1
            && w.evidence.day.saturating_sub(b.born_day)>=16*365 && roster.members.contains(&b.id))
        && d["id"].as_str().is_some_and(|id|!id.is_empty()) && d["day"]==w.evidence.day
        && d["accepted"]==true && d["action"]=="cofounding_build" && d["chosen"]=="cofounding_build"
        && expected.matches(p,&d["cofounding_context"]["proposal"]) && d["cofounding_context"]["unit"]==w.unit
        && super::string_arrays::strs_equal(&d["member_ids"], &workers) && w.evidence.work["workers"]==d["member_ids"]
        && w.evidence.work["kind"]=="cofounding_build" && w.evidence.work["location"]==h
        && w.builders.iter().any(|b| d["actor_id"]==b.id && d["actor_name"]==b.name)
}

/// Rebuild exact material allocation and finished structures from ordered
/// receipt evidence; no persisted progress/capacity cache is trusted.
pub fn replay(camp:&Camp,p:&Proposal,through:i64)->Result<Progress,String> {
    replay_with(camp,p,through,&super::proposal_json::Expected::new(p))
}
pub(super) fn replay_with(camp:&Camp,p:&Proposal,through:i64,
    expected:&super::proposal_json::Expected<'_>)->Result<Progress,String> {
    if !p.valid() || ![BUILD_TERMS,FOUND_TERMS].contains(&p.terms.as_str()){return Err(err("terms_not_signed"));}
    if camp.started.day>through || !registry::proof_valid_with(&camp.started,p,"cofounding_camp",expected)
        || !camp.start_labor.valid(&camp.started) {return Err(err("invalid_camp_origin"));}
    enum Event<'a>{Deposit(&'a super::camp::Deposit),Work(&'a Work)}
    let mut events=Vec::new();
    for d in &camp.deposits {events.push((d.sequence.ok_or_else(||err("missing_sequence"))?,Event::Deposit(d)));}
    for w in &camp.construction {events.push((w.sequence,Event::Work(w)));}
    events.sort_by_key(|(sequence,_)|*sequence);
    let mut r=Progress{escrow:BTreeMap::new(),finished:vec![],labor:0,funding:BTreeMap::new(),person_days:BTreeMap::new(),last_day:camp.started.day};
    let mut supplied=0i64;
    for (index,(sequence,event)) in events.into_iter().enumerate() {
        if sequence!=index as u64+1{return Err(err("invalid_sequence"));}
        let day=match &event {Event::Deposit(d)=>d.evidence.day,Event::Work(w)=>w.evidence.day};
        if day<r.last_day || day>through{return Err(err("invalid_work_day"));}r.last_day=day;
        match event {
            Event::Deposit(d)=>{
                if !d.valid_with(p,expected){return Err(err("invalid_deposit"));}
                supplied=supplied.checked_add(d.quantity).filter(|n|*n<=p.timber).ok_or_else(||err("material_budget_exceeded"))?;
                let n=r.escrow.entry(s(&d.evidence.decision["group_id"]).into()).or_default();
                *n=n.checked_add(d.quantity).ok_or_else(||err("stock_overflow"))?;
            },
            Event::Work(w)=>{
                let n=w.builders.len() as i64;let h=s(&w.evidence.decision["group_id"]);
                if !proof_valid_with(w,p,expected) || !w.labor.valid(&w.evidence) || w.unit!=r.finished.len() as i64
                    || w.unit>=p.structures || w.progress_before!=r.labor || n>8-r.labor
                    || w.progress_after!=r.labor+n || !delta(w.build_labor_before,w.build_labor_after,n)
                    || w.tools.axes<1 || w.tools.before<1 || w.tools.after!=w.tools.before-1
                    || !delta(w.tools.total_before,w.tools.total_after,1) || !delta(w.tools.camp_before,w.tools.camp_after,1)
                {return Err(err("invalid_work_receipt"));}
                if r.labor==0 {r.funding=allocation(&r.escrow).ok_or_else(||err("unfunded_shelter"))?;}
                if w.funding!=r.funding{return Err(err("changed_escrow"));}
                r.labor+=n;*r.person_days.entry(h.into()).or_default()+=n;
                if r.labor==8 {
                    let expected:Vec<_>=r.funding.iter().collect();
                    if w.spent.len()!=expected.len(){return Err(err("invalid_material_spend"));}
                    for (spend,(owner,quantity)) in w.spent.iter().zip(expected) {
                        if &spend.household!=owner || spend.quantity!=*quantity
                            || !delta(spend.before,spend.after,*quantity) || !delta(spend.total_before,spend.total_after,*quantity)
                        {return Err(err("invalid_material_spend"));}
                        let stock=r.escrow.get_mut(owner).ok_or_else(||err("missing_material_owner"))?;
                        *stock=stock.checked_sub(*quantity).filter(|v|*v>=0).ok_or_else(||err("material_overdraw"))?;
                    }
                    r.finished.push(Shelter{id:format!("{}/shelter/{}",p.id,w.unit),completed_day:day,
                        owners:p.households.keys().cloned().collect(),material_sources:r.funding.clone(),person_days:r.person_days.clone()});
                    r.labor=0;r.funding.clear();r.person_days.clear();
                } else if !w.spent.is_empty(){return Err(err("premature_material_spend"));}
            },
        }
    }
    r.escrow.retain(|_,n|*n!=0);Ok(r)
}

pub fn build(world:&mut Value,id:&str,action:&str,day:i64)->Result<Value,String> {
    let mut book=registry::ready(world,day)?;
    let Some(entry)=book.records.get(id) else{return Ok(camp::unavailable("missing_agreement"));};
    if book.action_used(action){return Ok(camp::unavailable("already_executed"));}
    let p=&entry.agreement.proposal;
    if ![BUILD_TERMS,FOUND_TERMS].contains(&p.terms.as_str()){return Ok(camp::unavailable("construction_terms_not_signed"));}
    let Some(c)=&entry.camp else{return Ok(camp::unavailable("no_camp"));};
    if entry.ending.is_some() || entry.foundation.is_some() || !camp::present(&world["society"],entry){return Ok(camp::unavailable("camp_authority_changed"));}
    let progress=replay(c,p,day)?;
    if progress.finished.len() as i64>=p.structures{return Ok(camp::unavailable("housing_complete"));}
    let funding=if progress.labor==0 {allocation(&progress.escrow)} else {Some(progress.funding.clone())};
    let Some(funding)=funding else{return Ok(camp::unavailable("owned_timber_unavailable"));};
    let d=&world["society"]["decisions"][action];
    if !d.is_object(){return Err(err("missing_named_decision"));}
    if d["cofounding_context"]["unit"]!=progress.finished.len() as i64{return Ok(camp::unavailable("work_order_changed"));}
    let state=&world["society"];let h=s(&d["group_id"]);
    let Some(roster)=p.households.get(h) else{return Ok(camp::unavailable("not_a_member"));};
    let mut builders=vec![];let mut seen=BTreeSet::new();
    for worker in array(&d["member_ids"]) {
        let pid=s(worker);let person=&state["people"][pid];
        if !seen.insert(pid) || !roster.members.iter().any(|id|id==pid) || person["alive"]!=true
            || person["location"]!=h || person["household_id"]!=h || day.saturating_sub(i(&person["born_day"]))<16*365
            || i(&person["skills"]["building"])<1 || state["labor"]["claims"][pid]!=action
        {return Ok(camp::unavailable("workers_unavailable"));}
        builders.push(Builder{id:pid.into(),name:s(&person["name"]).into(),born_day:i(&person["born_day"]),skill:i(&person["skills"]["building"])});
    }
    if builders.is_empty() || builders.len() as i64>8-progress.labor{return Ok(camp::unavailable("worker_count_changed"));}
    let party=&state["frontier"]["parties"][h];
    let axes=camp::nonnegative(&party["tools"]["axe"])?;let uses=camp::nonnegative(&party["tool_uses"])?;
    if axes<1 || uses<1{return Ok(camp::unavailable("owned_tool_unavailable"));}
    let tool_total=camp::nonnegative(&party["ledger"]["tool_uses"])?;
    let tool_camp=camp::nonnegative(&party["ledger"]["cofounding_build_tool_uses"])?;
    let labor_before=camp::nonnegative(&party["ledger"]["cofounding_build_labor"])?;
    let evidence=Evidence{day,decision:d.clone(),work:state["labor"]["actions"][action].clone()};
    let Some(work)=camp::labor(state,&evidence)? else{return Ok(camp::unavailable("fatigued"));};
    let n=builders.len() as i64;
    let add=|v:i64,n:i64|v.checked_add(n).ok_or_else(||err("ledger_overflow"));
    let mut row=Work{sequence:(c.deposits.len()+c.construction.len()+1) as u64,evidence,labor:work,builders,
        unit:progress.finished.len() as i64,funding,progress_before:progress.labor,progress_after:progress.labor+n,
        tools:Tools{axes,before:uses,after:uses-1,total_before:tool_total,total_after:add(tool_total,1)?,camp_before:tool_camp,camp_after:add(tool_camp,1)?},
        build_labor_before:labor_before,build_labor_after:add(labor_before,n)?,spent:vec![]};
    if i(&world["regional_graph"]["simulation_day"])!=day-1 || state["labor"]["day"]!=day || !proof_valid(&row,p)
        {return Ok(camp::unavailable("work_authority_changed"));}
    if row.progress_after==8 {
        for (owner,quantity) in &row.funding {
            let party=&state["frontier"]["parties"][owner];
            let before=camp::nonnegative(&party["ledger"]["cofounding_spent_timber"])?;
            let total=camp::nonnegative(&party["ledger"]["construction_timber"])?;
            row.spent.push(Spend{household:owner.clone(),quantity:*quantity,before,after:add(before,*quantity)?,total_before:total,total_after:add(total,*quantity)?});
        }
    }
    let household=h.to_owned();
    let state=&mut world["society"];let party=&mut state["frontier"]["parties"][&household];
    party["tool_uses"]=json!(row.tools.after);party["ledger"]["tool_uses"]=json!(row.tools.total_after);
    party["ledger"]["cofounding_build_tool_uses"]=json!(row.tools.camp_after);
    party["ledger"]["cofounding_build_labor"]=json!(row.build_labor_after);
    for spend in &row.spent {
        let owner=&mut state["frontier"]["parties"][&spend.household];
        owner["ledger"]["cofounding_spent_timber"]=json!(spend.after);owner["ledger"]["construction_timber"]=json!(spend.total_after);
    }
    camp::apply_labor(state,&row.evidence,&row.labor);
    let mut compact=row.evidence.decision.as_object_mut().unwrap().clone();compact.remove("known");row.evidence.decision=Value::Object(compact);
    book.records.get_mut(id).unwrap().camp.as_mut().unwrap().construction.push(row.clone());
    registry::publish(world,book,id,action,if row.progress_after==8 {"cofounding_shelter_completed"} else {"cofounding_shelter_work"},day,json!({"work":row}))
}
