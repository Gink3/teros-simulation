//! Daily action receipts are finite, persisted leases. Refusal still consumes a
//! proposal ID, matching the original graph-level transaction boundary.
use crate::{
    util::{i, s},
    Result,
};
use serde_json::{json, Value};
pub const MAX_ACTION_RECEIPTS: usize = 2048;
pub fn claim_action(graph: &mut Value, action_id: &str, day: i64) -> Result<()> {
    if i(&graph["action_day"]) != day {
        graph["action_day"] = json!(day);
        graph["committed_actions"] = json!({});
    }
    if graph.get("committed_actions").is_none() {
        graph["committed_actions"] = json!({});
    }
    let receipts = graph["committed_actions"]
        .as_object_mut()
        .ok_or("Invalid action receipt index")?;
    if receipts.contains_key(action_id) {
        return Err("duplicate_action".into());
    }
    if receipts.len() >= MAX_ACTION_RECEIPTS {
        return Err("action_capacity".into());
    }
    receipts.insert(action_id.into(), json!(0));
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
