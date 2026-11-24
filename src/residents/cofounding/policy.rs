//! Explicit V4 resident-directed proposal/consent/camp policy.
use super::{daily::Offer, registry::{self, Registry, Status}, Proposal, FOUND_TERMS};
use crate::util::{i,s,array};
use serde_json::{json,Value};
use std::collections::BTreeMap;

pub const MODEL:&str="cofounding_v4";
pub fn enabled(state:&Value)->bool {state["frontier"].get("cofounding_policy").is_some()}

/// Activation is an explicit completed-boundary operation, never a load repair.
pub fn enable(world:&mut Value)->Result<(),String> {
    if world["regional_graph"].get("day_work").is_some(){return Err("cofounding_policy:partial_day_activation".into());}
    if enabled(&world["society"]) {
        let bad=errors(world);return if bad.is_empty(){Ok(())}else{Err(bad.join("; "))};
    }
    if !world["society"]["frontier"]["parties"].is_object()
        || !crate::economy::food_support::enabled(&world["society"])
        || world["society"]["frontier"].get("cooperation").is_some()
    {return Err("cofounding_policy:requires_households_food_support_and_unmixed_policy".into());}
    // Verify any existing draft book without granting old signatures new rights.
    if world["society"]["frontier"].get("cofounding_drafts").is_some() {
        let book=registry::load(&world["society"],&world["regional_graph"],i(&world["regional_graph"]["simulation_day"]))?;
        if book.records.values().any(|e|e.agreement.proposal.terms!=FOUND_TERMS || !invitation_valid(&e.opening.decision,&e.agreement.proposal)) {
            return Err("cofounding_policy:unsupported_terms_or_invitation_trace".into());
        }
    }
    registry::initialize_drafts(world)?;
    let day=i(&world["regional_graph"]["simulation_day"]);
    world["society"]["frontier"]["cofounding_policy"]=json!({"version":4,"enabled_day":day});
    world["generation_settings"]["founding_communities"]=json!(MODEL);
    // Retain every same-day deferred decision at the maximum household count.
    crate::actions::enable_resident_budget(world);
    Ok(())
}

pub fn errors(world:&Value)->Vec<String> {
    let state=&world["society"];let row=&state["frontier"]["cofounding_policy"];
    let requested=world["generation_settings"]["founding_communities"]==MODEL;
    if !enabled(state) {return if requested{vec!["cofounding_policy:missing_policy".into()]}else{vec![]};}
    let book=&state["frontier"]["cofounding_drafts"];
    if !requested || row.as_object().map_or(0,|o|o.len())!=2 || row["version"]!=4
        || !crate::util::whole(&row["enabled_day"],0,i(&world["regional_graph"]["simulation_day"]))
        || !state["frontier"]["parties"].is_object() || state["frontier"].get("cooperation").is_some()
        || !crate::economy::food_support::enabled(state) || world["regional_graph"].get("action_budget").is_none()
        || book["version"]!=1 || book["world"]!=world["regional_graph"]["world"] || book["seed"]!=state["seed"]
        || !book["records"].is_object() || !book["commitments"].is_object()
    {return vec!["cofounding_policy:invalid_policy_or_capability".into()];}
    if book["records"].as_object().unwrap().values().any(|entry|entry["agreement"]["proposal"]["terms"]!=FOUND_TERMS
        || serde_json::from_value::<Proposal>(entry["agreement"]["proposal"].clone()).map_or(true,|p|!invitation_valid(&entry["opening"]["decision"],&p))) {
        return vec!["cofounding_policy:unsupported_terms_or_invitation_trace".into()];
    }
    vec![]
}

fn open(status:Status)->bool {matches!(status,Status::Pending|Status::Consented)}
fn adults(state:&Value,party:&Value,workers:&[String],day:i64)->Vec<String> {
    let mut result:Vec<_>=workers.iter().filter(|id|{
        let person=&state["people"][*id];
        person["alive"]==true && person["location"]==party["id"] && person["household_id"]==party["id"]
            && day.saturating_sub(i(&person["born_day"]))>=18*365
            && crate::residents::worker_available_in_state(state,id,s(&party["id"]),day,"cofounding_consent")
    }).cloned().collect();result.sort();result.dedup();result
}
fn refused_pair(book:&Registry,a:&str,b:&str,day:i64)->bool {
    book.records.values().any(|e|e.agreement.proposal.households.contains_key(a)
        && e.agreement.proposal.households.contains_key(b) && e.agreement.responses.iter().any(|(household,r)|
            (household==a || household==b) && day.saturating_sub(r.day)<14 && r.votes.iter().any(|v|!v.accepts)))
}

/// Candidate lists are observations of physically present co-arrivals. They
/// neither enroll invited families nor reserve their work or capital.
pub fn offers(state:&Value,graph:&Value,party:&Value,workers:&[String],day:i64)->Result<BTreeMap<String,Offer>,String> {
    let mut out=BTreeMap::new();
    if !enabled(state) || party["status"]!="searching" || party.get("cofounding_camp").is_some()
        || i(&party["fatigue"])>=6 {return Ok(out);}
    let crew=adults(state,party,workers,day);
    if crew.is_empty(){return Ok(out);}
    registry::with_read(state,graph,day,|book| {
    let h=s(&party["id"]);
    let mut add=|kind:&str,weight,p:&Proposal,crew:Vec<String>| {
        out.insert(kind.to_owned(),Offer{weight,crew,context:json!({"proposal":p})});
    };
    // Stable invitation ordering does not consume a random draw or delegate a
    // family ballot to the proposing household.
    if let Some(entry)=book.records.values().find(|e|open(e.status()) && e.camp.is_none()
        && e.agreement.proposal.households.contains_key(h)
        && book.commitments.get(h).map_or(true,|id|*id==e.agreement.proposal.id)) {
        let p=&entry.agreement.proposal;let original=&p.households[h].adults;
        let eligible:Vec<_>=crew.iter().filter(|id|original.contains(id)).cloned().collect();
        if eligible.is_empty(){return Ok(out);}
        if !p.current(state,graph,day) {add("cofounding_reconsider",30,p,eligible);return Ok(out);}
        if let Some(response)=entry.agreement.responses.get(h) {
            if response.votes.iter().all(|v|v.accepts) {add("cofounding_withdraw",1,p,eligible.clone());}
        } else if crew==*original {add("cofounding_consent",40,p,crew.clone());}
        if h==p.proposer {add("cofounding_cancel",1,p,eligible.clone());}
        if entry.agreement.consent_complete(){add("cofounding_camp",40,p,eligible);}
        return Ok(out);
    }
    if book.commitments.contains_key(h) || party["travel"].as_object().is_some_and(|o|!o.is_empty()) {
        return Ok(out);
    }
    let mut participants=vec![];
    for (id,peer) in state["frontier"]["parties"].as_object().into_iter().flat_map(|o|o.iter()) {
        if peer["chunk"]!=party["chunk"] || peer["arrival_group"]!=party["arrival_group"]
            || book.commitments.contains_key(id) || refused_pair(book,h,id,day)
            || book.records.values().any(|e|open(e.status()) && e.agreement.proposal.households.contains_key(id)) {continue;}
        // A failed local observation is a normal unavailable candidate; malformed
        // identity/roster data is a model error rather than silently omitted.
        match super::local_household(state,id,day) {
            Ok(_)=>{
                let key=format!("{},{}",i(&party["chunk"][0]),i(&party["chunk"][1]));let known=&peer["known"][key];
                if known["viable"]==true && known["water"]==true && known["observed_day"].as_i64().is_some_and(|n|n>=0 && n<=day && day-n<=7){participants.push(id.clone());}
            },
            Err(e) if ["cofounding:household_unavailable","cofounding:household_separated","cofounding:no_current_adults"].contains(&e.as_str())=>{},
            Err(e)=>return Err(e),
        }
    }
    if participants.len()<2 || !participants.iter().any(|id|id==h){return Ok(out);}
    let id=format!("{}/cofounding/{h}/day/{day}",s(&graph["world"]));
    match Proposal::local(state,graph,&id,h,&participants,day) {
        Ok(mut p)=>{p.terms=FOUND_TERMS.into();add("cofounding_propose",20,&p,crew);},
        Err(e) if ["cofounding:competing_claim","cofounding:occupied_site","cofounding:site_unobserved","cofounding:no_local_relationship"].contains(&e.as_str())=>{},
        Err(e)=>return Err(e),
    }
    Ok(out)
    })
}

pub fn coordinate_options(state:&Value,graph:&Value,party:&Value,workers:&[String],day:i64,options:&mut Value)->Result<(),String> {
    coordinate_options_prepared(state,graph,party,workers,day,options).map(|_| ())
}

/// Keep the offers used for these weights within this one immutable query.
/// They are decision context, never authorization for a later transaction.
pub(crate) fn coordinate_options_prepared(state:&Value,graph:&Value,party:&Value,workers:&[String],day:i64,options:&mut Value)->Result<BTreeMap<String,Offer>,String> {
    if !enabled(state) || party.get("cofounding_camp").is_some(){return Ok(BTreeMap::new());}
    let offers=offers(state,graph,party,workers,day)?;
    if offers.keys().any(|k|["cofounding_propose","cofounding_consent","cofounding_camp"].contains(&k.as_str()))
        || state["frontier"]["cofounding_drafts"]["commitments"].get(s(&party["id"])).is_some() {
        // Individuals can decline, withdraw or leave; they cannot simultaneously
        // promise the same household to a pact and claim an individual town.
        options.as_object_mut().unwrap().remove("claim");
        options.as_object_mut().unwrap().remove("claim_ruin");
    }
    for (kind,offer) in &offers {options[kind]=json!(offer.weight);}
    Ok(offers)
}

/// Translate only enumerated stale/authority refusals. Invalid books, counters,
/// identity schemas, history and action receipts must remain fatal errors.
pub fn expected_refusal(error:&str)->bool {
    ["cofounding_registry:stale_proposal","cofounding_registry:household_committed",
        "cofounding_registry:closed_proposal","cofounding_registry:missing_proposal",
        "cofounding_registry:ending_not_authorized","cofounding_registry:not_proposer",
        "cofounding:stale_proposal","cofounding:already_responded","cofounding:not_invited",
        "cofounding_registry:missing_named_work_decision"].contains(&error)
}

pub fn execute(world:&mut Value,action:&str,day:i64)->Result<Value,String> {
    let d=world["society"]["decisions"][action].clone();let kind=s(&d["chosen"]);let household=s(&d["group_id"]);
    let p:Proposal=serde_json::from_value(d["cofounding_context"]["proposal"].clone()).map_err(|e|format!("cofounding_policy:invalid_proposal:{e}"))?;
    let book=registry::ready(world,day)?;
    let has_camp=book.records.get(&p.id).is_some_and(|e|e.camp.is_some());
    let proof=registry::current_proof(&world["society"],&world["regional_graph"],&p,kind,action,day);
    let proof=match proof{Ok(p)=>p,Err(e) if expected_refusal(&e)=>return Ok(super::camp::unavailable(&e)),Err(e)=>return Err(e)};
    let Some(labor)=super::camp::labor(&world["society"],&proof)? else{return Ok(super::camp::unavailable("fatigued"));};
    let result=match kind {
        "cofounding_propose"=>registry::register_draft(world,p.clone(),action,day),
        "cofounding_consent"=>registry::respond_draft(world,&p.id,household,action,day),
        "cofounding_camp"=>super::camp::start(world,&p.id,action,day),
        "cofounding_cancel"=>registry::end_draft(world,&p.id,registry::EndReason::Cancelled,action,day),
        "cofounding_withdraw" if !has_camp=>registry::end_draft(world,&p.id,registry::EndReason::Withdrawal,action,day),
        "cofounding_reconsider" if !has_camp=>registry::end_draft(world,&p.id,registry::EndReason::Stale,action,day),
        _=>return Err("cofounding_policy:unsupported_action".into()),
    };
    match result {
        Ok(mut effect)=>{
            if effect.get("outcome").is_none(){effect["outcome"]=json!(kind);}
            // Camp creation already charges its retained labor transaction.
            if kind!="cofounding_camp" && effect.get("history_id").is_some(){
                super::camp::apply_labor(&mut world["society"],&proof,&labor);
                effect["service_labor"]=json!(labor);effect["labor"]=json!(array(&proof.work["workers"]).len());
            }
            Ok(effect)
        },
        Err(e) if expected_refusal(&e)=>Ok(super::camp::unavailable(&e)),
        Err(e)=>Err(e),
    }
}

fn invitation_members(full:&Proposal,speaker:&str,counter:i64,day:i64)->Vec<String> {
    let mut peers:Vec<_>=full.households.keys().filter(|id|**id!=full.proposer).cloned().collect();
    let count=crate::geography::roll(full.seed,speaker,&format!("cofounding_count/{day}/{counter}"),peers.len())+1;
    for n in (1..peers.len()).rev() {
        let other=crate::geography::roll(full.seed,speaker,&format!("cofounding_invite/{day}/{counter}/{n}"),n+1);
        peers.swap(n,other);
    }
    peers.truncate(count);peers.push(full.proposer.clone());peers.sort();peers
}
fn subset(mut full:Proposal,members:&[String])->Proposal {
    full.households.retain(|id,_|members.contains(id));
    full.planned_places=full.households.values().map(|h|h.members.len() as i64+h.reserved_births).sum();
    full.structures=(full.planned_places+3)/4;full.timber=full.structures*4;full.person_days=full.structures*8;full
}

/// Choosing to propose includes a named, retained choice of whom to invite.
/// Each possible group size has equal initial weight; every subset remains
/// possible, rather than requiring every co-arrival to agree to one large pact.
/// This consumes the same daily decision slot with distinct documented purposes.
pub fn select_invitees(choice:&mut Value,state:&Value,day:i64)->Result<(),String> {
    if choice["chosen"]!="cofounding_propose" {return Ok(());}
    let full:Proposal=serde_json::from_value(choice["cofounding_context"]["proposal"].clone()).map_err(|e|format!("cofounding_policy:invalid_candidates:{e}"))?;
    let speaker=s(&choice["speaker"]);let counter=i(&state["people"][speaker]["decision_counter"]);
    if !full.valid() || full.issued_day!=day || counter<0
        || !full.households[&full.proposer].adults.iter().any(|id|id==speaker){return Err("cofounding_policy:invalid_invitation_actor".into());}
    let members=invitation_members(&full,speaker,counter,day);
    let proposal=subset(full.clone(),&members);
    choice["cofounding_context"]["proposal"]=json!(proposal);
    choice["cofounding_context"]["invitation_choice"]=json!({"rule":"local_coalitions_v1","candidates":full,"counter":counter,"members":members});
    Ok(())
}

/// Independent persisted-evidence replay of the invitation draw and quote.
pub fn invitation_valid(decision:&Value,proposal:&Proposal)->bool {
    let detail=&decision["cofounding_context"]["invitation_choice"];
    let Ok(full)=serde_json::from_value::<Proposal>(detail["candidates"].clone()) else{return false;};
    let Some(counter)=detail["counter"].as_i64().filter(|n|*n>=0 && *n<i64::MAX) else{return false;};
    let speaker=s(&decision["actor_id"]);let day=i(&decision["day"]);
    if detail["rule"]!="local_coalitions_v1" || !full.valid() || full.terms!=FOUND_TERMS || full.issued_day!=day
        || decision["group_id"]!=full.proposer || !full.households[&full.proposer].adults.iter().any(|id|id==speaker){return false;}
    let members=invitation_members(&full,speaker,counter,day);
    detail["members"]==json!(members) && subset(full,&members)==*proposal
}
