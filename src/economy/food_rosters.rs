//! Complete physical identities for one uninterrupted, address-stable food pass.
//! Never serialize this index or retain it between public job/day invocations.
use serde_json::Value;
use std::{cell::OnceCell, collections::BTreeMap};

#[derive(Default)]
pub(crate) struct FoodResidentIndex {
    locations: OnceCell<BTreeMap<String, Vec<String>>>,
}

impl FoodResidentIndex {
    pub(crate) fn at(&self, state: &Value, location: &str) -> &[String] {
        let _profile_scope = crate::profiling::scope("food_support.indexed_physical_members");
        let locations = self.locations.get_or_init(|| {
            let _profile_scope = crate::profiling::scope("food_support.index_resident_locations");
            let mut locations: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for (id, person) in state["people"].as_object().into_iter().flatten() {
                // Include dead records, children and visitors. All eligibility,
                // household authority and food facts are evaluated by callers.
                locations
                    .entry(crate::util::s(&person["location"]).to_owned())
                    .or_default()
                    .push(id.clone());
            }
            for ids in locations.values_mut() {
                ids.sort();
            }
            locations
        });
        locations.get(location).map(Vec::as_slice).unwrap_or(&[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn compare(index: &FoodResidentIndex, state: &Value) {
        for place in ["town", "family", "away", "", "missing"] {
            assert_eq!(
                index.at(state, place),
                crate::residents::physical_members(state, place)
            );
        }
    }

    #[test]
    fn food_index_keeps_complete_registry_keys_and_rebuilds_after_boundary_changes() {
        let mut state = json!({"people":{
            "a":{"id":"different-inner-id","alive":true,"location":"town","born_day":-7000},
            "b":{"alive":false,"location":"town","born_day":-7000},
            "child":{"alive":true,"location":"town","born_day":0},
            "visitor":{"alive":true,"location":"family","born_day":-7000},
            "unknown":{"alive":true}},
            "frontier":{"parties":{"family":{"household_members":["a","a","missing"]}}}});
        let index = FoodResidentIndex::default();
        assert!(index.locations.get().is_none());
        compare(&index, &state);
        state["people"]["a"]["alive"] = json!(false);
        state["people"]["b"]["alive"] = json!(true);
        state["people"]["child"]["born_day"] = json!(-7000);
        state["frontier"]["parties"]["family"]["household_members"] = json!(["visitor"]);
        state["labor"] = json!({"day":999,"claims":{"visitor":"earlier work"}});
        compare(&index, &state);
        // New identities/addresses belong to the next invocation and must be
        // discovered by a new index, not carried across a saved job boundary.
        state["people"]["a"]["location"] = json!("away");
        state["people"]["new"] = json!({"alive":true,"location":"town"});
        compare(&FoodResidentIndex::default(), &state);
        for sparse in [Value::Null, json!({}), json!({"people":{}})] {
            compare(&FoodResidentIndex::default(), &sparse);
        }
    }
}
