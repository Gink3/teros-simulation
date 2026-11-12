//! Restrict a current workday query to declared candidate identities.
use super::{available_workers_in_state, strv, worker_available_in_state};
use serde_json::Value;

/// Complete registry identities at a physical address, including dead records.
/// The caller may share this only while no person arrives or is created there.
pub(crate) fn physical_members(state: &Value, location: &str) -> Vec<String> {
    let _profile_scope = crate::profiling::scope("residents.physical_members");
    let mut ids: Vec<_> = state["people"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, person)| strv(&person["location"]) == location)
        .map(|(id, _)| id.clone())
        .collect();
    ids.sort();
    ids
}

/// Derive the ordinary member query from a complete physical-address roster.
/// Household authority and duplicate multiplicity still take precedence.
pub(crate) fn members_from_physical_roster(
    state: &Value,
    location: &str,
    physical: &[String],
) -> Vec<String> {
    let _profile_scope = crate::profiling::scope("residents.members_from_physical_roster");
    if state["frontier"]["parties"][location]["household_members"].is_array() {
        return super::members_in_state(state, location);
    }
    let mut ids: Vec<_> = physical
        .iter()
        .filter(|id| {
            let person = &state["people"][*id];
            person["alive"] == true && strv(&person["location"]) == location
        })
        .cloned()
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// Match the full location query followed by a candidate-roster filter, without
/// scanning the entire population when the candidate identities are known.
/// Eligibility remains current; this function neither reserves nor caches labor.
pub(crate) fn available_workers_from_roster(
    state: &Value,
    location: &str,
    day: i64,
    kind: &str,
    roster: &Value,
) -> Vec<String> {
    let _profile_scope = crate::profiling::scope("residents.workers_from_roster");
    let Some(candidates) = roster.as_array() else {
        return Vec::new();
    };
    if candidates.is_empty() {
        return Vec::new();
    }
    if state["frontier"]["parties"][location]["household_members"].is_array() {
        // A location's authoritative roster can contain repeated legacy IDs.
        // Keep its exact multiplicity rather than deduplicating the candidates.
        return available_workers_in_state(state, location, day, kind)
            .into_iter()
            .filter(|id| candidates.iter().any(|candidate| strv(candidate) == id))
            .collect();
    }
    // A full population scan visits each registry key once, even when the
    // declared candidate list repeats it. Preserve that order and uniqueness.
    let mut ids: Vec<_> = candidates.iter().map(|id| strv(id).to_owned()).collect();
    ids.sort();
    ids.dedup();
    ids.into_iter()
        .filter(|id| worker_available_in_state(state, id, location, day, kind))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn compare(state: &Value, roster: &Value) {
        for location in ["town", "family", "away", ""] {
            for day in [0, 1, 4, 5, 365] {
                for kind in [
                    "",
                    "settlement_build",
                    "tool_repair",
                    "connection_survey",
                    "militia_duty",
                    "institution_vote",
                ] {
                    let expected: Vec<_> = available_workers_in_state(state, location, day, kind)
                        .into_iter()
                        .filter(|id| {
                            roster
                                .as_array()
                                .is_some_and(|a| a.iter().any(|v| strv(v) == id))
                        })
                        .collect();
                    assert_eq!(
                        available_workers_from_roster(state, location, day, kind, roster),
                        expected,
                        "{location} {day} {kind} {state} {roster}"
                    );
                }
            }
        }
    }

    #[test]
    fn roster_workers_preserve_order_and_current_eligibility_between_queries() {
        let mut state = json!({"people":{
            "a":{"id":"different-inner-id","alive":true,"location":"town","born_day":-7300},
            "b":{"alive":true,"location":"town","born_day":-7300},
            "boundary":{"alive":true,"location":"town","born_day":-5840},
            "child":{"alive":true,"location":"town","born_day":-5000},
            "dead":{"alive":false,"location":"town","born_day":-7300},
            "visitor":{"alive":true,"location":"town","born_day":-7300},
            "elsewhere":{"alive":true,"location":"away","born_day":-7300}},
            "frontier":{"parties":{"family":{"household_members":["a","b"]}}}});
        let roster = json!([
            "b",
            "a",
            "a",
            "boundary",
            "child",
            "dead",
            "elsewhere",
            "missing"
        ]);
        compare(&state, &roster);
        assert_eq!(
            available_workers_from_roster(&state, "town", 4, "", &roster),
            ["a", "b", "boundary"]
        );
        state["labor"] = json!({"day":4,"claims":{"a":"earlier-work"}});
        compare(&state, &roster);
        assert_eq!(
            available_workers_from_roster(&state, "town", 4, "", &roster),
            ["b", "boundary"]
        );
        state["labor"]["day"] = json!(5);
        compare(&state, &roster);
        assert!(available_workers_from_roster(&state, "town", 4, "", &roster).is_empty());
        state["labor"]["day"] = json!(3);
        state["people"]["a"]["location"] = json!("family");
        state["people"]["b"]["alive"] = json!(false);
        state["people"]["boundary"]["born_day"] = json!(-5000);
        compare(&state, &roster);
        state["people"]["b"]["alive"] = json!(true);
        state["militia"] = json!({"assignments":{"b":"unit/b"},"records":{"unit/b":{"person_id":"b","status":"enlisted"}}});
        compare(&state, &roster);
        assert!(
            !available_workers_from_roster(&state, "town", 4, "tool_repair", &roster)
                .contains(&"b".to_owned())
        );
        assert!(
            available_workers_from_roster(&state, "town", 4, "militia_duty", &roster)
                .contains(&"b".to_owned())
        );
        state["people"]["new-adult"] = json!({"alive":true,"location":"town","born_day":-7300});
        state["people"]["newborn"] = json!({"alive":true,"location":"town","born_day":4});
        let next = json!(["newborn", "new-adult", "a", "b"]);
        compare(&state, &next);
        assert_eq!(
            available_workers_from_roster(&state, "town", 4, "tool_repair", &next),
            ["new-adult"]
        );
    }

    #[test]
    fn authoritative_duplicates_and_sparse_legacy_candidates_keep_full_scan_semantics() {
        let mut state = json!({"people":{
            "a":{"alive":true,"location":"town","born_day":-7300},
            "b":{"alive":true,"location":"town","born_day":-7300},
            "":{"alive":true,"born_day":-7300}},
            "frontier":{"parties":{"town":{"household_members":["b","b","a","missing"]},"":{"household_members":[null,7,""]}}}});
        let candidates = json!(["b", "b", "a", null, 7, ""]);
        compare(&state, &candidates);
        assert_eq!(
            available_workers_from_roster(&state, "town", 4, "", &candidates),
            ["a", "b", "b"]
        );
        assert_eq!(
            available_workers_from_roster(&state, "", 4, "", &candidates),
            ["", "", ""]
        );
        state["frontier"]["parties"]["town"]["household_members"] = json!([]);
        compare(&state, &candidates);
        state["frontier"]["parties"] = json!({});
        compare(&state, &candidates);
        assert_eq!(
            available_workers_from_roster(&state, "town", 4, "", &candidates),
            ["a", "b"]
        );
        for state in [state, Value::Null, json!({}), json!({"people":{}})] {
            for candidates in [
                Value::Null,
                json!({}),
                json!([]),
                json!([null, 7, "a", "missing"]),
            ] {
                compare(&state, &candidates);
            }
        }
    }
}
