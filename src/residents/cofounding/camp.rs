//! Shared camp claims and household-owned timber escrow. No free shelter.
use super::{registry::{self, Ending, EndReason, Entry, Evidence, Registry}, CAMP_TERMS, BUILD_TERMS, FOUND_TERMS, construction};
use crate::util::{array, i, s};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Labor {
    pub before: i64,
    pub after: i64,
    pub fatigue_before: i64,
    pub fatigue_after: i64,
}
impl Labor {
    pub(super) fn valid(&self, proof: &Evidence) -> bool {
        self.before >= 0 && self.before.checked_add(array(&proof.work["workers"]).len() as i64)==Some(self.after)
            && (0..6).contains(&self.fatigue_before) && self.fatigue_after==self.fatigue_before+1
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deposit {
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub sequence: Option<u64>,
    pub evidence: Evidence,
    pub labor: Labor,
    pub quantity: i64,
    pub carried_before: i64,
    pub carried_after: i64,
    pub ledger_before: i64,
    pub ledger_after: i64,
}
impl Deposit {
    pub(super) fn valid_with(&self,p:&super::Proposal,expected:&super::proposal_json::Expected<'_>)->bool {
        self.quantity>0 && registry::proof_valid_with(&self.evidence,p,"cofounding_supply",expected) && self.labor.valid(&self.evidence)
            && self.evidence.decision["cofounding_context"]["quantity"]==self.quantity
            && self.carried_before>=self.quantity && self.carried_before.checked_sub(self.quantity)==Some(self.carried_after)
            && self.ledger_before>=0 && self.ledger_before.checked_add(self.quantity)==Some(self.ledger_after)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refund {
    pub household: String,
    pub quantity: i64,
    pub carried_before: i64,
    pub carried_after: i64,
    pub ledger_before: i64,
    pub ledger_after: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub action: String,
    pub day: i64,
    pub labor: Labor,
    pub refunds: Vec<Refund>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camp {
    pub version: u32,
    pub started: Evidence,
    pub start_labor: Labor,
    pub deposits: Vec<Deposit>,
    pub release: Option<Release>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub construction: Vec<construction::Work>,
}

impl Camp {
    pub fn proofs(&self) -> Vec<&Evidence> {
        std::iter::once(&self.started).chain(self.deposits.iter().map(|d| &d.evidence))
            .chain(self.construction.iter().map(|w| &w.evidence)).collect()
    }

    /// Unspent stock stays at the camp, owned by its supplying household.
    /// Closed-camp estates are retained when their owners are elsewhere.
    pub fn escrow(&self) -> Result<BTreeMap<String,i64>,String> {
        let mut result=BTreeMap::new();
        for d in &self.deposits {
            if d.quantity<=0{return Err(error("invalid_deposit"));}
            let total=result.entry(s(&d.evidence.decision["group_id"]).into()).or_insert(0i64);
            *total=total.checked_add(d.quantity).ok_or_else(||error("escrow_overflow"))?;
        }
        for work in &self.construction {
            for spend in &work.spent {
                let total=result.entry(spend.household.clone()).or_insert(0);
                if spend.quantity<=0 || spend.quantity>*total{return Err(error("invalid_spend"));}
                *total-=spend.quantity;
            }
        }
        if let Some(release)=&self.release {
            for r in &release.refunds {
                let total=result.entry(r.household.clone()).or_insert(0);
                if r.quantity<=0 || r.quantity>*total{return Err(error("invalid_refund"));}
                *total-=r.quantity;
            }
        }
        result.retain(|_,n| *n!=0);Ok(result)
    }

    pub fn valid(&self, entry:&Entry, through:i64)->bool {
        self.valid_with(entry,through,&super::proposal_json::Expected::new(&entry.agreement.proposal))
    }
    pub(super) fn valid_with(&self,entry:&Entry,through:i64,expected:&super::proposal_json::Expected<'_>)->bool {
        let p=&entry.agreement.proposal;
        if self.version!=1 || ![CAMP_TERMS,BUILD_TERMS,FOUND_TERMS].contains(&p.terms.as_str()) || !entry.agreement.consent_complete_with(expected)
            || self.started.day>through || !registry::proof_valid_with(&self.started,p,"cofounding_camp",expected)
            || !self.start_labor.valid(&self.started)
        {return false;}
        let mut total:i64=0;let mut day=self.started.day;
        let mut escrow=BTreeMap::<String,i64>::new();
        for d in &self.deposits {
            if d.evidence.day<day || d.evidence.day>through || !d.valid_with(p,expected)
            {return false;}
            let Some(n)=total.checked_add(d.quantity) else{return false;};total=n;
            if total>p.timber{return false;}
            *escrow.entry(s(&d.evidence.decision["group_id"]).into()).or_default()+=d.quantity;
            day=d.evidence.day;
        }
        if [BUILD_TERMS,FOUND_TERMS].contains(&p.terms.as_str()) {
            let Ok(building)=construction::replay_with(self,p,through,expected) else{return false;};
            escrow=building.escrow;
            day=day.max(building.last_day);
        } else if !self.construction.is_empty() || self.deposits.iter().any(|d|d.sequence.is_some()) {return false;}
        match (&self.release,&entry.ending) {
            (None,None)=>true,
            (Some(release),Some(end))=>{
                if release.day<day || release.day!=end.evidence.day || release.action!=s(&end.evidence.decision["id"])
                    || !release.labor.valid(&end.evidence) {return false;}
                let mut seen=std::collections::BTreeSet::new();
                release.refunds.iter().all(|r| seen.insert(&r.household)
                    && r.quantity>0 && r.quantity<=escrow.get(&r.household).copied().unwrap_or(0)
                    && r.carried_before>=0 && r.carried_before.checked_add(r.quantity)==Some(r.carried_after)
                    && r.ledger_before>=0 && r.ledger_before.checked_add(r.quantity)==Some(r.ledger_after))
            },
            _=>false,
        }
    }
}

pub(super) fn unavailable(reason:&str)->Value {json!({"outcome":"cofounding_unavailable","reason":reason,"labor":0})}
pub(super) fn error(reason:&str)->String {format!("cofounding_camp:{reason}")}
pub(super) fn nonnegative(value:&Value)->Result<i64,String> {
    if value.is_null(){return Ok(0);}
    value.as_i64().filter(|n| *n>=0).ok_or_else(||error("invalid_stock_or_ledger"))
}
pub(super) fn labor(state:&Value,proof:&Evidence)->Result<Option<Labor>,String> {
    let party=&state["frontier"]["parties"][s(&proof.decision["group_id"])];
    let before=nonnegative(&party["ledger"]["labor"])?;
    let fatigue=nonnegative(&party["fatigue"])?;
    if fatigue>=6{return Ok(None);}
    Ok(Some(Labor{before,after:before.checked_add(array(&proof.work["workers"]).len() as i64)
        .ok_or_else(||error("labor_overflow"))?,fatigue_before:fatigue,fatigue_after:fatigue+1}))
}
pub(super) fn apply_labor(state:&mut Value,proof:&Evidence,work:&Labor) {
    let party=&mut state["frontier"]["parties"][s(&proof.decision["group_id"])];
    party["ledger"]["labor"]=json!(work.after);party["fatigue"]=json!(work.fatigue_after);
}
fn proof(world:&Value,p:&super::Proposal,kind:&str,action:&str,day:i64)->Result<Option<Evidence>,String> {
    if !world["society"]["decisions"][action].is_object(){return Err(error("missing_named_decision"));}
    match registry::current_proof(&world["society"],&world["regional_graph"],p,kind,action,day) {
        Ok(p)=>Ok(Some(p)),
        Err(e) if e=="cofounding_registry:missing_named_work_decision"=>Ok(None),
        Err(e)=>Err(e),
    }
}

pub fn present(state:&Value, entry:&Entry)->bool {
    let p=&entry.agreement.proposal;
    p.households.iter().all(|(id,roster)|{
        let party=&state["frontier"]["parties"][id];
        let mut members:Vec<_>=array(&party["household_members"]).iter()
            .filter(|person| state["people"][s(person)]["alive"]==true).map(|v|s(v).to_owned()).collect();
        members.sort();
        let mut births=0i64;
        for person in &members {
            let n=i(&state["people"][person]["reproductive"]["pregnancy"]["count"]);
            if !(0..=3).contains(&n){return false;} births+=n;
        }
        party["id"]==*id && party["status"]=="camped" && party["cofounding_camp"]==p.id
            && party["chunk"]==json!(p.chunk) && party["travel"].as_object().is_some_and(|m|m.is_empty())
            && i(&party["project"]["reserved_timber"])==0 && i(&party["project"]["labor"])==0
            && members==roster.members && births==roster.reserved_births
            && members.iter().all(|person| state["people"][person]["location"]==*id
                && state["people"][person]["household_id"]==*id)
    })
}

pub fn start(world:&mut Value,id:&str,action:&str,day:i64)->Result<Value,String> {
    let mut book=registry::ready(world,day)?;
    let Some(entry)=book.records.get(id) else{return Ok(unavailable("missing_agreement"));};
    if book.action_used(action){return Ok(unavailable("already_executed"));}
    let p=&entry.agreement.proposal;
    if ![CAMP_TERMS,BUILD_TERMS,FOUND_TERMS].contains(&p.terms.as_str()){return Ok(unavailable("camp_terms_not_signed"));}
    if entry.ending.is_some() || entry.camp.is_some() || !entry.agreement.consent_complete()
        || !p.current(&world["society"],&world["regional_graph"],day)
    {return Ok(unavailable("agreement_not_ready"));}
    let Some(evidence)=proof(world,p,"cofounding_camp",action,day)? else{return Ok(unavailable("workers_unavailable"));};
    let Some(work)=labor(&world["society"],&evidence)? else{return Ok(unavailable("fatigued"));};
    let members:Vec<_>=p.households.keys().cloned().collect();
    for household in members {
        let party=&mut world["society"]["frontier"]["parties"][&household];
        party["status"]=json!("camped");party["camp_day"]=json!(day);party["cofounding_camp"]=json!(id);
    }
    apply_labor(&mut world["society"],&evidence,&work);
    book.records.get_mut(id).unwrap().camp=Some(Camp{version:1,started:evidence,start_labor:work,deposits:vec![],release:None,construction:vec![]});
    registry::publish(world,book,id,action,"cofounding_camp_established",day,json!({"camp_id":id}))
}

pub fn supply(world:&mut Value,id:&str,action:&str,quantity:i64,day:i64)->Result<Value,String> {
    let mut book=registry::ready(world,day)?;
    let Some(entry)=book.records.get(id) else{return Ok(unavailable("missing_agreement"));};
    if book.action_used(action){return Ok(unavailable("already_executed"));}
    let Some(camp)=&entry.camp else{return Ok(unavailable("no_camp"));};
    if entry.ending.is_some() || entry.foundation.is_some() || !present(&world["society"],entry){return Ok(unavailable("camp_authority_changed"));}
    let Some(evidence)=proof(world,&entry.agreement.proposal,"cofounding_supply",action,day)?
        else{return Ok(unavailable("workers_unavailable"));};
    let household=s(&evidence.decision["group_id"]).to_owned();
    if quantity<=0 || evidence.decision["cofounding_context"]["quantity"]!=quantity
        || quantity>entry.agreement.proposal.timber-camp.deposits.iter().map(|d|d.quantity).sum::<i64>()
    {return Ok(unavailable("quantity_not_authorized"));}
    let party=&world["society"]["frontier"]["parties"][&household];
    let carried=nonnegative(&party["timber"])?;
    if carried<quantity{return Ok(unavailable("owned_timber_unavailable"));}
    let ledger=nonnegative(&party["ledger"]["cofounding_supplied_timber"])?;
    let after=ledger.checked_add(quantity).ok_or_else(||error("ledger_overflow"))?;
    let Some(work)=labor(&world["society"],&evidence)? else{return Ok(unavailable("fatigued"));};
    let sequence=([BUILD_TERMS,FOUND_TERMS].contains(&entry.agreement.proposal.terms.as_str()))
        .then_some((camp.deposits.len()+camp.construction.len()+1) as u64);
    let deposit=Deposit{sequence,evidence:evidence.clone(),labor:work.clone(),quantity,carried_before:carried,
        carried_after:carried-quantity,ledger_before:ledger,ledger_after:after};
    let party=&mut world["society"]["frontier"]["parties"][&household];
    party["timber"]=json!(carried-quantity);party["ledger"]["cofounding_supplied_timber"]=json!(after);
    apply_labor(&mut world["society"],&evidence,&work);
    book.records.get_mut(id).unwrap().camp.as_mut().unwrap().deposits.push(deposit.clone());
    registry::publish(world,book,id,action,"cofounding_timber_supplied",day,json!({"deposit":deposit}))
}

/// Release the pact and return only co-located owners' unspent timber. Stock
/// belonging to absent households remains at the camp as their owned estate.
pub fn release(world:&mut Value,id:&str,reason:EndReason,action:&str,day:i64)->Result<Value,String> {
    let mut book=registry::ready(world,day)?;
    let Some(entry)=book.records.get(id) else{return Ok(unavailable("missing_agreement"));};
    if book.action_used(action){return Ok(unavailable("already_executed"));}
    let Some(camp)=&entry.camp else{return Ok(unavailable("no_camp"));};
    if entry.ending.is_some() || entry.foundation.is_some(){return Ok(unavailable("closed_camp"));}
    let kind=match reason {EndReason::Withdrawal=>"cofounding_withdraw",EndReason::Cancelled=>"cofounding_cancel",EndReason::Stale=>"cofounding_reconsider"};
    let p=&entry.agreement.proposal;
    let Some(evidence)=proof(world,p,kind,action,day)? else{return Ok(unavailable("workers_unavailable"));};
    if (reason==EndReason::Cancelled && evidence.decision["group_id"]!=p.proposer)
        || (reason==EndReason::Stale && present(&world["society"],entry))
    {return Ok(unavailable("ending_not_authorized"));}
    let Some(work)=labor(&world["society"],&evidence)? else{return Ok(unavailable("fatigued"));};
    let mut refunds=vec![];
    for (household,quantity) in camp.escrow()? {
        let party=&world["society"]["frontier"]["parties"][&household];
        if party["id"]!=household || party["chunk"]!=json!(p.chunk)
            || !party["travel"].as_object().is_some_and(|m|m.is_empty()) {continue;}
        let carried=nonnegative(&party["timber"])?;
        let ledger=nonnegative(&party["ledger"]["cofounding_returned_timber"])?;
        refunds.push(Refund{household,quantity,carried_before:carried,
            carried_after:carried.checked_add(quantity).ok_or_else(||error("stock_overflow"))?,
            ledger_before:ledger,ledger_after:ledger.checked_add(quantity).ok_or_else(||error("ledger_overflow"))?});
    }
    let households:Vec<_>=p.households.keys().cloned().collect();
    for r in &refunds {
        let party=&mut world["society"]["frontier"]["parties"][&r.household];
        party["timber"]=json!(r.carried_after);party["ledger"]["cofounding_returned_timber"]=json!(r.ledger_after);
    }
    apply_labor(&mut world["society"],&evidence,&work);
    for household in households {
        let party=&mut world["society"]["frontier"]["parties"][&household];
        if party["cofounding_camp"]==id {
            party.as_object_mut().unwrap().remove("cofounding_camp");
            if party["status"]=="camped" {party["status"]=json!("searching");}
        }
    }
    let release=Release{action:action.into(),day,labor:work,refunds};
    let entry=book.records.get_mut(id).unwrap();entry.camp.as_mut().unwrap().release=Some(release.clone());
    entry.ending=Some(Ending{reason,evidence});book.commitments.retain(|_,pact|pact!=id);
    registry::publish(world,book,id,action,"cofounding_camp_released",day,json!({"release":release}))
}

pub(super) fn resource_errors(state:&Value,book:&Registry)->Vec<String> {
    let mut supplied=BTreeMap::<String,i64>::new();let mut returned=BTreeMap::<String,i64>::new();
    let mut spent=BTreeMap::<String,i64>::new();let mut tools=BTreeMap::<String,i64>::new();let mut build_labor=BTreeMap::<String,i64>::new();
    for (id,entry) in &book.records {
        let Some(camp)=&entry.camp else{continue;};
        for d in &camp.deposits {
            let total=supplied.entry(s(&d.evidence.decision["group_id"]).into()).or_default();
            let Some(after)=total.checked_add(d.quantity) else{return vec![error("ledger_overflow")];};*total=after;
        }
        for w in &camp.construction {
            for builder in &w.builders {
                if state["people"][&builder.id]["id"]!=builder.id || state["people"][&builder.id]["born_day"]!=builder.born_day {
                    return vec![error("builder_birth_record_mismatch")];
                }
            }
            let h=s(&w.evidence.decision["group_id"]).to_owned();
            for (map,quantity) in [(&mut tools,1),(&mut build_labor,w.builders.len() as i64)] {
                let total=map.entry(h.clone()).or_default();
                let Some(after)=total.checked_add(quantity) else{return vec![error("ledger_overflow")];};*total=after;
            }
            for material in &w.spent {
                let total=spent.entry(material.household.clone()).or_default();
                let Some(after)=total.checked_add(material.quantity) else{return vec![error("ledger_overflow")];};*total=after;
            }
        }
        if let Some(release)=&camp.release {
            for r in &release.refunds {
                let total=returned.entry(r.household.clone()).or_default();
                let Some(after)=total.checked_add(r.quantity) else{return vec![error("ledger_overflow")];};*total=after;
            }
        } else if entry.foundation.is_none() && entry.agreement.proposal.households.keys().any(|owner|
            state["frontier"]["parties"][owner]["cofounding_camp"]!=*id)
        {return vec![error("camp_claim_missing")];}
    }
    let mut owners=std::collections::BTreeSet::new();owners.extend(supplied.keys().cloned());owners.extend(returned.keys().cloned());
    owners.extend(spent.keys().cloned());owners.extend(tools.keys().cloned());owners.extend(build_labor.keys().cloned());
    if let Some(parties)=state["frontier"]["parties"].as_object(){
        owners.extend(parties.iter().filter(|(_,p)|p["ledger"].get("cofounding_supplied_timber").is_some()
            ||p["ledger"].get("cofounding_returned_timber").is_some()
            ||p["ledger"].get("cofounding_spent_timber").is_some()
            ||p["ledger"].get("cofounding_build_tool_uses").is_some()
            ||p["ledger"].get("cofounding_build_labor").is_some()).map(|(id,_)|id.clone()));
    }
    for owner in owners {
        let party=&state["frontier"]["parties"][&owner];
        if party["id"]!=owner
            || nonnegative(&party["ledger"]["cofounding_supplied_timber"]).ok()!=Some(supplied.get(&owner).copied().unwrap_or(0))
            || nonnegative(&party["ledger"]["cofounding_returned_timber"]).ok()!=Some(returned.get(&owner).copied().unwrap_or(0))
            || nonnegative(&party["ledger"]["cofounding_spent_timber"]).ok()!=Some(spent.get(&owner).copied().unwrap_or(0))
            || nonnegative(&party["ledger"]["cofounding_build_tool_uses"]).ok()!=Some(tools.get(&owner).copied().unwrap_or(0))
            || nonnegative(&party["ledger"]["cofounding_build_labor"]).ok()!=Some(build_labor.get(&owner).copied().unwrap_or(0))
        {return vec![error("household_escrow_ledger_mismatch")];}
    }
    vec![]
}
