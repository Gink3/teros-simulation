//! Complete physical candidates for one uninterrupted farming work operation.
//! Eligibility/household authority is never cached, nor are addresses saved.
use serde_json::Value;
use std::{cell::OnceCell, collections::BTreeMap};
#[derive(Default)]
pub(super) struct FarmingResidents {
    locations: OnceCell<BTreeMap<String, Vec<String>>>,
}
impl FarmingResidents {
    pub(super) fn at(&self, state: &Value, location: &str) -> &[String] {
        let _scope = crate::profiling::scope("farming.indexed_physical_members");
        let locations = self.locations.get_or_init(|| {
            let _scope = crate::profiling::scope("farming.index_resident_addresses");
            let mut locations: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for (id, person) in state["people"].as_object().into_iter().flatten() {
                // Include dead people, children, visitors and unknown addresses.
                // The shared decision preparation checks current facts later.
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
    fn check(index: &FarmingResidents, state: &Value) {
        for place in ["town", "family", "away", "", "missing"] {
            assert_eq!(
                index.at(state, place),
                crate::residents::physical_members(state, place)
            );
            assert_eq!(
                crate::residents::members_from_physical_roster(
                    state,
                    place,
                    index.at(state, place)
                ),
                crate::residents::members_in_state(state, place)
            );
        }
    }
    #[test]
    fn physical_candidates_keep_registry_keys_and_current_authority_with_fresh_boundaries() {
        let mut state = json!({"people":{"a":{"id":"different-inner-id","alive":true,"location":"town"},"b":{"alive":false,"location":"town"},"child":{"alive":true,"location":"town","born_day":0},"visitor":{"alive":true,"location":"family"},"unknown":{"alive":true}},"frontier":{"parties":{"family":{"household_members":["visitor","visitor","missing"]}}}});
        let index = FarmingResidents::default();
        assert!(index.locations.get().is_none());
        check(&index, &state);
        state["people"]["a"]["alive"] = json!(false);
        state["people"]["b"]["alive"] = json!(true);
        state["frontier"]["parties"]["family"]["household_members"] = json!([]);
        check(&index, &state);
        // Creation/arrivals are outside a farming pass. A new operation must build
        // from its new state instead of carrying the previous candidates forward.
        state["people"]["born"] = json!({"alive":true,"location":"town","born_day":10});
        state["people"]["visitor"]["location"] = json!("town");
        check(&FarmingResidents::default(), &state);
        for sparse in [Value::Null, json!({}), json!({"people":{}})] {
            check(&FarmingResidents::default(), &sparse);
        }
    }
}
