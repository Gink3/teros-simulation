//! Candidate addresses for one municipal institution pass. Institution actions
//! change consent, claims and public resources, but not resident locations or
//! identities. This index must never survive that pass or a persisted job.
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) struct ResidentsByLocation {
    locations: BTreeMap<String, Vec<String>>,
}

impl ResidentsByLocation {
    pub(super) fn new(state: &Value) -> Self {
        let _profile_scope = crate::profiling::scope("government.index_locations");
        let mut locations: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (id, person) in state["people"].as_object().into_iter().flatten() {
            locations
                .entry(crate::util::s(&person["location"]).to_owned())
                .or_default()
                .push(id.clone());
        }
        Self { locations }
    }

    pub(super) fn available_at(
        &self,
        state: &Value,
        graph: &Value,
        place: &str,
        day: i64,
    ) -> Vec<String> {
        let _profile_scope = crate::profiling::scope("government.available_at");
        let mut out = Vec::new();
        self.extend_available(&mut out, state, place, day);
        for group in crate::util::array(&graph["groups"]) {
            if group["status"] != "dissolved" && crate::util::s(&group["location"]) == place {
                self.extend_available(&mut out, state, crate::util::s(&group["id"]), day);
            }
        }
        out.sort();
        out.dedup();
        out
    }

    fn extend_available(&self, out: &mut Vec<String>, state: &Value, location: &str, day: i64) {
        for id in self.locations.get(location).into_iter().flatten() {
            // Recheck all workday facts at the time of the query. In particular,
            // a claim made for an earlier settlement must affect later offers.
            if crate::residents::worker_available_in_state(state, id, location, day, "") {
                out.push(id.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn compare(index: &ResidentsByLocation, state: &Value, graph: &Value) {
        for day in [0, 4, 5, 365] {
            for place in ["town", "elsewhere", "family", "", "unknown"] {
                assert_eq!(
                    index.available_at(state, graph, place, day),
                    crate::residents::organizations::available_at(state, graph, place, day),
                    "{place} {day} {state} {graph}"
                );
            }
        }
    }

    #[test]
    fn indexed_institution_actors_recheck_current_workday_and_household_facts() {
        let mut state = json!({"people":{
            "a":{"id":"different-inner-id","alive":true,"location":"town","born_day":-7300},
            "b":{"alive":true,"location":"family","born_day":-7300},
            "visitor":{"alive":true,"location":"family","born_day":-7300},
            "child":{"alive":true,"location":"town","born_day":-5000},
            "boundary":{"alive":true,"location":"town","born_day":-5840},
            "dead":{"alive":false,"location":"town","born_day":-7300},
            "elsewhere":{"alive":true,"location":"elsewhere","born_day":-7300},
            "unknown-location":{"alive":true,"born_day":-7300}},
            "frontier":{"parties":{"family":{"household_members":["b","b","missing","dead"]}}}});
        let mut graph = json!({"groups":[
            {"id":"family","location":"town","status":"traveling"},
            {"id":"family","location":"town"},
            {"id":"elsewhere","location":"town","status":"dissolved"}]});
        let index = ResidentsByLocation::new(&state);
        compare(&index, &state, &graph);
        assert_eq!(
            index.available_at(&state, &graph, "town", 4),
            ["a", "b", "boundary"]
        );
        state["labor"] = json!({"day":4,"claims":{"a":"earlier-civic-action"}});
        compare(&index, &state, &graph);
        assert_eq!(
            index.available_at(&state, &graph, "town", 4),
            ["b", "boundary"]
        );
        state["labor"]["day"] = json!(5);
        compare(&index, &state, &graph);
        assert!(index.available_at(&state, &graph, "town", 4).is_empty());
        state["labor"]["day"] = json!(3);
        state["militia"] = json!({"assignments":{"b":"unit/b"},"records":{"unit/b":{"person_id":"b","status":"enlisted"}}});
        compare(&index, &state, &graph);
        assert_eq!(
            index.available_at(&state, &graph, "town", 4),
            ["a", "boundary"]
        );
        state["frontier"]["parties"]["family"]["household_members"] = json!(["visitor"]);
        state["people"]["a"]["alive"] = json!(false);
        state["people"]["boundary"]["born_day"] = json!(-5000);
        compare(&index, &state, &graph);
        assert_eq!(index.available_at(&state, &graph, "town", 4), ["visitor"]);
        graph["groups"][0]["status"] = json!("dissolved");
        graph["groups"][1]["location"] = json!("elsewhere");
        compare(&index, &state, &graph);
    }

    #[test]
    fn new_institution_pass_rebuilds_addresses_and_preserves_sparse_inputs() {
        let mut state = json!({"people":{"a":{"alive":true,"location":"town","born_day":-7300}}});
        let graph = json!({"groups":[]});
        compare(&ResidentsByLocation::new(&state), &state, &graph);
        state["people"]["a"]["location"] = json!("elsewhere");
        state["people"]["new-adult"] = json!({"alive":true,"location":"town","born_day":-7300});
        state["people"]["newborn"] = json!({"alive":true,"location":"town","born_day":4});
        let index = ResidentsByLocation::new(&state);
        compare(&index, &state, &graph);
        assert_eq!(index.available_at(&state, &graph, "town", 4), ["new-adult"]);
        for state in [Value::Null, json!({}), json!({"people":{}})] {
            compare(&ResidentsByLocation::new(&state), &state, &Value::Null);
        }
    }
}
