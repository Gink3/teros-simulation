//! Candidate identities for one uninterrupted association pass. Association jobs
//! change claims and memberships, not resident addresses or registry keys.
use serde_json::Value;
use std::{cell::OnceCell, collections::BTreeMap};

#[derive(Default)]
pub(crate) struct AssociationResidentIndex {
    locations: OnceCell<BTreeMap<String, Vec<String>>>,
}
impl AssociationResidentIndex {
    pub(crate) fn available_at(
        &self,
        state: &Value,
        graph: &Value,
        place: &str,
        day: i64,
    ) -> Vec<String> {
        let _scope = crate::profiling::scope("organizations.available_from_address_index");
        let locations = self.locations.get_or_init(|| {
            let _scope = crate::profiling::scope("organizations.index_resident_addresses");
            let mut locations: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for (id, person) in state["people"].as_object().into_iter().flatten() {
                // Keep dead identities and children; current eligibility is not cached.
                locations
                    .entry(crate::util::s(&person["location"]).to_owned())
                    .or_default()
                    .push(id.clone());
            }
            locations
        });
        let mut out = Vec::new();
        let mut append = |address: &str| {
            for id in locations.get(address).into_iter().flatten() {
                if super::worker_available_in_state(state, id, address, day, "") {
                    out.push(id.clone());
                }
            }
        };
        append(place);
        for group in crate::util::array(&graph["groups"]) {
            if group["status"] != "dissolved" && crate::util::s(&group["location"]) == place {
                append(crate::util::s(&group["id"]));
            }
        }
        out.sort();
        out.dedup();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn compare(index: &AssociationResidentIndex, state: &Value, graph: &Value, day: i64) {
        for place in ["town", "family", "far", "", "missing"] {
            assert_eq!(
                index.available_at(state, graph, place, day),
                super::super::organizations::available_at(state, graph, place, day)
            );
        }
    }
    #[test]
    fn address_candidates_preserve_current_authority_life_age_work_and_group_access() {
        let mut state = json!({"people":{
            "a":{"id":"inner-id-is-not-registry-key","alive":true,"location":"town","born_day":-7000},
            "b":{"alive":false,"location":"town","born_day":-7000},
            "child":{"alive":true,"location":"town","born_day":0},
            "visitor":{"alive":true,"location":"family","born_day":-7000},
            "outsider":{"alive":true,"location":"family","born_day":-7000},
            "unlocated":{"alive":true,"born_day":-7000}},
            "frontier":{"parties":{"family":{"household_members":["visitor","visitor","a","missing"]}}}});
        let mut graph = json!({"groups":[{"id":"family","location":"town","status":"active"},{"id":"family","location":"town","status":"active"},{"id":"gone","location":"town","status":"dissolved"}]});
        let index = AssociationResidentIndex::default();
        assert!(index.locations.get().is_none());
        compare(&index, &state, &graph, 1);
        state["people"]["a"]["alive"] = json!(false);
        state["people"]["b"]["alive"] = json!(true);
        state["people"]["child"]["born_day"] = json!(-7000);
        state["frontier"]["parties"]["family"]["household_members"] = json!(["outsider"]);
        state["labor"] = json!({"day":1,"claims":{"outsider":"previous job"}});
        compare(&index, &state, &graph, 1);
        state["labor"]["day"] = json!(2);
        compare(&index, &state, &graph, 1);
        state["labor"]["day"] = json!(0);
        graph["groups"][0]["location"] = json!("far");
        compare(&index, &state, &graph, 1);
        state["militia"] =
            json!({"assignments":{"b":"held"},"records":{"held":{"status":"enlisted"}}});
        compare(&index, &state, &graph, 1);
        assert!(!index
            .available_at(&state, &graph, "town", 1)
            .contains(&"b".to_owned()));
        state["militia"]["records"]["held"]["status"] = json!("released");
        compare(&index, &state, &graph, 1);
        state["people"]["new"] = json!({"alive":true,"location":"town","born_day":-7000});
        state["people"]["b"]["location"] = json!("far");
        compare(&AssociationResidentIndex::default(), &state, &graph, 1);
    }
}
