//! Daily action receipts are finite, persisted leases. Refusal still consumes a
//! proposal ID, matching the original graph-level transaction boundary.
use crate::{
    util::{i, s},
    Result,
};
use serde_json::{json, Value};
pub const MAX_ACTION_RECEIPTS: usize = 2048;
/// Missing policy retains the source engine's fixed journal capacity.
pub fn receipt_limit(graph: &Value) -> usize {
    graph["action_budget"]["limit"]
        .as_u64()
        .map_or(MAX_ACTION_RECEIPTS, |n| n as usize)
}
pub fn budget_errors(graph: &Value) -> Vec<String> {
    let Some(policy) = graph.get("action_budget") else {
        return Vec::new();
    };
    if policy.as_object().map_or(0, |m| m.len()) != 3
        || policy["version"] != 1
        || policy["per_resident"] != 8
        || !crate::util::whole(&policy["limit"], 2048, 800_000)
        || i(&policy["limit"]) % 8 != 0
    {
        return vec!["Invalid resident-scaled action budget".into()];
    }
    Vec::new()
}
pub fn enable_resident_budget(world: &mut Value) {
    world["regional_graph"]["action_budget"] = json!({"version":1,"per_resident":8,"limit":2048});
    refresh_resident_budget(world);
}
/// Refresh only at an unopened day boundary; partial jobs retain their budget.
pub fn refresh_resident_budget(world: &mut Value) {
    if world["regional_graph"].get("action_budget").is_none() {
        return;
    }
    let residents = world["society"]["people"]
        .as_object()
        .map_or(0, |m| m.values().filter(|p| p["alive"] == true).count());
    world["regional_graph"]["action_budget"]["limit"] =
        json!((residents * 8).max(MAX_ACTION_RECEIPTS));
}

/// Expected claim outcomes are failed transactions, not scheduler failures.
/// Parser, persistence and invariant errors must continue to propagate.
pub fn is_refusal(reason: &str) -> bool {
    matches!(
        reason,
        "decision_declined"
            | "workers_unavailable"
            | "participants_changed"
            | "duplicate_action"
            | "action_capacity"
            | "insufficient_adults"
    )
}
pub fn claim_action(graph: &mut Value, action_id: &str, day: i64) -> Result<()> {
    crate::profiling::counts(|| [("action_lease.attempts", 1)]);
    if i(&graph["action_day"]) != day {
        graph["action_day"] = json!(day);
        graph["committed_actions"] = json!({});
    }
    if graph.get("committed_actions").is_none() {
        graph["committed_actions"] = json!({});
    }
    let capacity = receipt_limit(graph);
    let Some(receipts) = graph["committed_actions"].as_object_mut() else {
        crate::profiling::counts(|| [("action_lease.invalid_index", 1)]);
        return Err("Invalid action receipt index".into());
    };
    if receipts.contains_key(action_id) {
        crate::profiling::counts(|| [("action_lease.duplicate_refusals", 1)]);
        return Err("duplicate_action".into());
    }
    if receipts.len() >= capacity {
        crate::profiling::counts(|| [("action_lease.capacity_refusals", 1)]);
        return Err("action_capacity".into());
    }
    receipts.insert(action_id.into(), json!(0));
    crate::profiling::counts(|| [("action_lease.granted", 1)]);
    Ok(())
}
pub fn complete_action(graph: &mut Value, action_id: &str, receipt: i64) {
    if graph["committed_actions"].get(action_id).is_some() {
        graph["committed_actions"][action_id] = json!(receipt);
    }
}
pub fn proposal_identity(proposal: &Value) -> Result<(&str, i64)> {
    let id = s(&proposal["action_id"]);
    if id.is_empty() || !crate::util::whole(&proposal["day"], 0, 1_000_000) {
        return Err("invalid_proposal".into());
    }
    Ok((id, i(&proposal["day"])))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resident_budget_preserves_more_than_legacy_capacity_across_restore() {
        let people: serde_json::Map<String, Value> = (0..300)
            .map(|n| (format!("person/{n}"), json!({"alive":true})))
            .collect();
        let mut world = json!({"society":{"people":people},"regional_graph":{}});
        enable_resident_budget(&mut world);
        assert_eq!(receipt_limit(&world["regional_graph"]), 2400);
        for n in 0..2300 {
            claim_action(&mut world["regional_graph"], &format!("a/{n}"), 1).unwrap();
        }
        let mut restored: Value = serde_json::from_str(&world.to_string()).unwrap();
        assert!(budget_errors(&restored["regional_graph"]).is_empty());
        assert_eq!(
            restored["regional_graph"]["committed_actions"]
                .as_object()
                .unwrap()
                .len(),
            2300
        );
        assert_eq!(
            claim_action(&mut restored["regional_graph"], "a/1", 1).unwrap_err(),
            "duplicate_action"
        );
        claim_action(&mut restored["regional_graph"], "next-day", 2).unwrap();
        assert_eq!(
            restored["regional_graph"]["committed_actions"]
                .as_object()
                .unwrap()
                .len(),
            1
        );
        restored["regional_graph"]["action_budget"]["limit"] = json!(799999);
        assert!(!budget_errors(&restored["regional_graph"]).is_empty());
    }
    #[test]
    fn leases_survive_json_and_roll_over_only_on_a_new_day() {
        let mut graph = json!({"action_day":1,"committed_actions":{}});
        claim_action(&mut graph, "a", 1).unwrap();
        assert!(claim_action(&mut graph, "a", 1).is_err());
        complete_action(&mut graph, "a", 17);
        let mut restored: Value = serde_json::from_str(&graph.to_string()).unwrap();
        assert_eq!(restored["committed_actions"]["a"], 17);
        assert!(claim_action(&mut restored, "a", 1).is_err());
        claim_action(&mut restored, "a", 2).unwrap();
        assert_eq!(restored["committed_actions"]["a"], 0);
    }
    #[test]
    fn action_bound_rejects_a_new_claim_without_erasing_existing_receipts() {
        let mut graph = json!({"action_day":1,"committed_actions":{}});
        for n in 0..MAX_ACTION_RECEIPTS {
            claim_action(&mut graph, &n.to_string(), 1).unwrap();
        }
        assert_eq!(
            claim_action(&mut graph, "overflow", 1).unwrap_err(),
            "action_capacity"
        );
        assert_eq!(
            graph["committed_actions"].as_object().unwrap().len(),
            MAX_ACTION_RECEIPTS
        );
    }
    #[test]
    fn diagnostic_lease_outcomes_count_refusals_and_invalid_indices() {
        let mut graph = json!({"action_day":4,"committed_actions":{}});
        let run = crate::profiling::Session::start().unwrap();
        claim_action(&mut graph, "first", 4).unwrap();
        assert_eq!(
            claim_action(&mut graph, "first", 4).unwrap_err(),
            "duplicate_action"
        );
        graph["committed_actions"] = Value::Object(
            (0..MAX_ACTION_RECEIPTS)
                .map(|n| (format!("old/{n}"), json!(0)))
                .collect(),
        );
        assert_eq!(
            claim_action(&mut graph, "next", 4).unwrap_err(),
            "action_capacity"
        );
        graph["committed_actions"] = json!([]);
        assert_eq!(
            claim_action(&mut graph, "next", 4).unwrap_err(),
            "Invalid action receipt index"
        );
        let report = run.finish();
        for (key, expected) in [
            ("attempts", 4),
            ("granted", 1),
            ("duplicate_refusals", 1),
            ("capacity_refusals", 1),
            ("invalid_index", 1),
        ] {
            assert_eq!(report["counters"][format!("action_lease.{key}")], expected);
        }
    }
}

pub fn claim(world: &mut Value, proposal: &Value) -> Result<()> {
    let (id, day) = proposal_identity(proposal)?;
    claim_action(&mut world["regional_graph"], id, day)?;
    crate::residents::begin(world, proposal)
}
pub fn complete(world: &mut Value, action_id: &str, receipt: i64) -> Result<()> {
    complete_action(&mut world["regional_graph"], action_id, receipt);
    crate::residents::complete(world, action_id, receipt)
}

/// Finish one atomic settlement food job with its complete physical identities.
/// This transient hint is never stored in an action, receipt or save.
pub(crate) fn complete_with_food_roster(
    world: &mut Value,
    action_id: &str,
    receipt: i64,
    physical: Option<&[String]>,
) -> Result<()> {
    complete_action(&mut world["regional_graph"], action_id, receipt);
    crate::residents::complete_with_food_roster(world, action_id, receipt, physical)
}

/// Claim the durable action lease before consulting an operation-local complete
/// physical roster. The caller must keep resident addresses/identities current.
pub(crate) fn claim_with_physical_roster(
    world: &mut Value,
    proposal: &Value,
    physical: &[String],
) -> Result<()> {
    let (id, day) = proposal_identity(proposal)?;
    claim_action(&mut world["regional_graph"], id, day)?;
    crate::residents::begin_with_physical_roster(world, proposal, Some(physical))
}
