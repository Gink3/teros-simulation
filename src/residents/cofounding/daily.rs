//! Daily weighted work for an already signed shared camp.
//!
//! The opt-in policy supplies proposal/ballot/camp choices. Draft storage alone
//! remains guarded; standalone transaction APIs never activate a saved world.
use super::{camp, construction, foundation, registry::{self, EndReason}, FOUND_TERMS};
use crate::util::{i, s};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Offer {
    pub weight: i64,
    pub crew: Vec<String>,
    pub context: Value,
}

pub fn resident_offers(state: &Value, graph: &Value, party: &Value, workers: &[String], day: i64)
    -> Result<BTreeMap<String, Offer>, String>
{
    if has_camp(party) { offers(state, graph, party, workers, day) }
    else { super::policy::offers(state, graph, party, workers, day) }
}

pub fn has_camp(party: &Value) -> bool {
    party.get("cofounding_camp").is_some()
}

fn active_entry<'a>(book: &'a registry::Registry, party: &Value) -> Result<&'a registry::Entry, String> {
    let id = s(&party["cofounding_camp"]);
    let entry = book.records.get(id).ok_or("cofounding_daily:unknown_camp")?;
    if !entry.agreement.proposal.households.contains_key(s(&party["id"])) {
        return Err("cofounding_daily:foreign_camp".into());
    }
    if entry.camp.is_none() { return Err("cofounding_daily:missing_camp".into()); }
    if entry.ending.is_some() || entry.foundation.is_some() {
        return Err("cofounding_daily:closed_camp_pointer".into());
    }
    if entry.agreement.proposal.terms != FOUND_TERMS {
        return Err("cofounding_daily:unsupported_execution_terms".into());
    }
    Ok(entry)
}

/// Reject malformed/unsupported camp storage before the first household's meal,
/// last-day cursor, decision counter or resource stock can change.
pub fn validate_camps(state: &Value, graph: &Value, day: i64) -> Result<(), String> {
    let parties: Vec<_> = state["frontier"]["parties"].as_object().into_iter()
        .flat_map(|rows| rows.values()).filter(|party| has_camp(party)).collect();
    if parties.is_empty() { return Ok(()); }
    registry::with_read(state, graph, day, |book| {
        for party in parties { active_entry(book, party)?; }
        Ok(())
    })
}

/// Rebuild available work from signed terms, actual stock and current people.
/// Shared participants never compete with each other's individual claim.
pub fn offers(state: &Value, graph: &Value, party: &Value, workers: &[String], day: i64)
    -> Result<BTreeMap<String, Offer>, String>
{
    let mut offers = BTreeMap::new();
    if !has_camp(party) { return Ok(offers); }
    registry::with_read(state, graph, day, |book| {
    let entry = active_entry(book, party)?;
    let p = &entry.agreement.proposal;
    let h = s(&party["id"]);
    let roster = &p.households[h];
    let c = entry.camp.as_ref().unwrap();
    if i(&party["fatigue"]) >= 6 { return Ok(offers); }
    let free = |id: &String| {
        let person = &state["people"][id];
        person["alive"] == true && person["location"] == h && person["household_id"] == h
            && (i(&state["labor"]["day"]) != day || state["labor"]["claims"].get(id).is_none())
    };
    let adults: Vec<_> = roster.adults.iter().filter(|id| workers.contains(id) && free(id)
        && day.saturating_sub(i(&state["people"][*id]["born_day"])) >= 18 * 365).cloned().collect();
    if adults.is_empty() { return Ok(offers); }
    let mut add = |kind: &str, weight, crew: Vec<String>, extra: Value| {
        let mut context = json!({"proposal":p});
        context.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        offers.insert(kind.to_owned(), Offer { weight, crew, context });
    };
    if !camp::present(state, entry) {
        add("cofounding_reconsider", 30, adults, json!({}));
        return Ok(offers);
    }
    // Withdrawal remains an individual choice even when construction is viable.
    add("cofounding_withdraw", 1, adults.clone(), json!({}));
    let progress = construction::replay(c, p, day)?;
    let remaining = p.timber - c.deposits.iter().map(|d| d.quantity).sum::<i64>();
    let quantity = remaining.min(i(&party["timber"]));
    if quantity > 0 {
        add("cofounding_supply", 20, adults.clone(), json!({"quantity":quantity}));
    }
    if progress.finished.len() as i64 == p.structures {
        // Recheck provisions, population and competing claims at commit, after
        // all households' meals. This offer is not a cached authorization.
        add("cofounding_found", 40, adults, json!({}));
    } else if (progress.labor > 0 || progress.escrow.values().sum::<i64>() >= 4)
        && i(&party["tools"]["axe"]) > 0 && i(&party["tool_uses"]) > 0
    {
        let crew: Vec<_> = roster.members.iter().filter(|id| workers.contains(id) && free(id)
            && day.saturating_sub(i(&state["people"][*id]["born_day"])) >= 16 * 365
            && i(&state["people"][*id]["skills"]["building"]) >= 1)
            .take((8 - progress.labor) as usize).cloned().collect();
        if !crew.is_empty() {
            add("cofounding_build", 25, crew, json!({"unit":progress.finished.len()}));
        }
    }
    Ok(offers)
    })
}

/// Reserve the selecting household's actual work immediately. The ordinary
/// action lease remains unfinished while a founding waits for the other meals.
pub fn prepare(world: &mut Value, action: &str, day: i64) -> Result<Option<Value>, String> {
    let d = &world["society"]["decisions"][action];
    let kind = s(&d["chosen"]).to_owned();
    let household = s(&d["group_id"]).to_owned();
    let workers: Vec<_> = crate::util::array(&d["member_ids"]).iter().map(|v| s(v).to_owned()).collect();
    if !["cofounding_build", "cofounding_supply", "cofounding_found", "cofounding_withdraw", "cofounding_reconsider", "cofounding_propose", "cofounding_consent", "cofounding_camp", "cofounding_cancel"].contains(&kind.as_str()) {
        return Err("cofounding_daily:unsupported_action".into());
    }
    if let Err(e) = crate::actions::claim_action(&mut world["regional_graph"], action, day) {
        return if crate::actions::is_refusal(&e) { Ok(Some(camp::unavailable(&e))) } else { Err(e) };
    }
    if !crate::residents::reserve_labor_in_state(&mut world["society"], day, action, &kind, &household, &workers) {
        return Ok(Some(camp::unavailable("workers_unavailable")));
    }
    Ok(None)
}

/// Expected refusals become receipts; malformed books and invariants are errors.
pub fn execute(world: &mut Value, action: &str, day: i64) -> Result<Value, String> {
    if let Some(refusal) = prepare(world, action, day)? { return Ok(refusal); }
    execute_reserved(world, action, day)
}

/// Execute an already reserved decision without taking a second action lease.
pub fn execute_reserved(world: &mut Value, action: &str, day: i64) -> Result<Value, String> {
    let d = &world["society"]["decisions"][action];
    let kind = s(&d["chosen"]).to_owned();
    let id = s(&d["cofounding_context"]["proposal"]["id"]).to_owned();
    let quantity = i(&d["cofounding_context"]["quantity"]);
    if world["regional_graph"]["action_day"] != day
        || world["regional_graph"]["committed_actions"].get(action) != Some(&json!(0))
    { return Ok(camp::unavailable("action_not_reserved")); }
    let existing_camp = world["society"]["frontier"]["cofounding_drafts"]["records"][&id]["camp"].is_object();
    if ["cofounding_propose", "cofounding_consent", "cofounding_camp", "cofounding_cancel"].contains(&kind.as_str())
        || (!existing_camp && ["cofounding_withdraw", "cofounding_reconsider"].contains(&kind.as_str())) {
        return super::policy::execute(world, action, day);
    }
    let mut effect = match kind.as_str() {
        "cofounding_build" => construction::build(world, &id, action, day),
        "cofounding_supply" => camp::supply(world, &id, action, quantity, day),
        "cofounding_found" => foundation::found(world, &id, action, day),
        "cofounding_withdraw" => camp::release(world, &id, EndReason::Withdrawal, action, day),
        "cofounding_reconsider" => camp::release(world, &id, EndReason::Stale, action, day),
        _ => return Err("cofounding_daily:unsupported_action".into()),
    }?;
    // Transaction APIs publish their own detailed action history; the frontier
    // caller also retains its ordinary daily effects/action-lease receipt.
    if effect.get("outcome").is_none() { effect["outcome"] = json!(kind); }
    Ok(effect)
}
