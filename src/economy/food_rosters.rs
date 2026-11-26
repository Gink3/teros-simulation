//! Complete resident and topology addresses for one uninterrupted food pass.
//! Never serialize this index or retain it between public job/day invocations.
use serde_json::Value;
use std::{cell::OnceCell, collections::BTreeMap};

#[derive(Default)]
pub(crate) struct FoodResidentIndex {
    locations: OnceCell<BTreeMap<String, Vec<String>>>,
    topology: OnceCell<FoodTopology>,
    households: OnceCell<BTreeMap<String, Vec<String>>>,
    public_storage: OnceCell<Result<Option<BTreeMap<String, i64>>, String>>,
}

/// Addresses only. Food jobs can change supplies, condition, decisions and
/// reports; each query still reads those facts from the current world.
struct FoodTopology {
    sites: BTreeMap<String, usize>,
    settlements: BTreeMap<String, usize>,
    groups: BTreeMap<String, Vec<usize>>,
    roads: BTreeMap<String, Vec<usize>>,
}

impl FoodResidentIndex {
    pub(crate) fn public_storage(&self, world: &Value, site: &str) -> Result<Option<i64>, String> {
        match self.public_storage.get_or_init(|| crate::government::food_stores::storage::totals(world)) {
            Ok(Some(totals)) => Ok(Some(*totals.get(site).unwrap_or(&0))),
            Ok(None) => Ok(None),
            Err(error) => Err(error.clone()),
        }
    }

    fn topology(&self, graph: &Value) -> &FoodTopology {
        self.topology.get_or_init(|| {
            let _profile = crate::profiling::scope("food_support.index_topology");
            let mut index = FoodTopology {
                sites: BTreeMap::new(),
                settlements: BTreeMap::new(),
                groups: BTreeMap::new(),
                roads: BTreeMap::new(),
            };
            for (n, site) in crate::util::array(&graph["sites"]).iter().enumerate() {
                let id = crate::util::s(&site["id"]);
                // Match the reference's first global match, even for sparse or
                // duplicate IDs; selection separately counts settlement rows.
                index.sites.entry(id.to_owned()).or_insert(n);
                if site["kind"] == "settlement" {
                    *index.settlements.entry(id.to_owned()).or_default() += 1;
                }
            }
            for (n, group) in crate::util::array(&graph["groups"]).iter().enumerate() {
                index
                    .groups
                    .entry(crate::util::s(&group["source"]).to_owned())
                    .or_default()
                    .push(n);
            }
            for (n, road) in crate::util::array(&graph["roads"]).iter().enumerate() {
                let from = crate::util::s(&road["from"]);
                let to = crate::util::s(&road["to"]);
                index.roads.entry(from.to_owned()).or_default().push(n);
                if to != from {
                    index.roads.entry(to.to_owned()).or_default().push(n);
                }
            }
            index
        })
    }

    pub(crate) fn selected_sites(&self, graph: &Value, selected: Option<&str>) -> Vec<String> {
        let index = self.topology(graph);
        match selected {
            Some(id) => vec![id.to_owned(); index.settlements.get(id).copied().unwrap_or(0)],
            None => index
                .settlements
                .iter()
                .flat_map(|(id, count)| std::iter::repeat(id.clone()).take(*count))
                .collect(),
        }
    }

    pub(crate) fn site_index(&self, graph: &Value, id: &str) -> Option<usize> {
        self.topology(graph).sites.get(id).copied()
    }

    pub(crate) fn needs_contacts(
        &self,
        state: &Value,
        graph: &Value,
        home: &str,
        day: i64,
    ) -> bool {
        let households = self.households.get_or_init(|| {
            let _profile = crate::profiling::scope("food_support.index_household_addresses");
            let mut homes: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for (id, party) in state["frontier"]["parties"]
                .as_object()
                .into_iter()
                .flatten()
            {
                homes
                    .entry(crate::util::s(&party["settlement_id"]).to_owned())
                    .or_default()
                    .push(id.clone());
            }
            homes
        });
        let enabled = households.get(home).into_iter().flatten().any(|id| {
            let p = &state["frontier"]["parties"][id];
            p["connections_enabled"] == true
                && p["status"] == "established"
                && crate::util::s(&p["settlement_id"]) == home
        });
        if !enabled {
            return false;
        }
        let index = self.topology(graph);
        if index.groups.get(home).into_iter().flatten().any(|n| {
            let g = &graph["groups"][*n];
            g["kind"] == "scout"
                && crate::util::s(&g["source"]) == home
                && crate::util::s(&g["status"]) != "dissolved"
        }) {
            return false;
        }
        index.roads.get(home).into_iter().flatten().any(|n| {
            let road = &graph["roads"][*n];
            let other = if crate::util::s(&road["from"]) == home {
                crate::util::s(&road["to"])
            } else if crate::util::s(&road["to"]) == home {
                crate::util::s(&road["from"])
            } else {
                return false;
            };
            if crate::util::i(&road["condition"]) <= 0 {
                return false;
            }
            let target = index
                .sites
                .get(other)
                .and_then(|n| graph["sites"].get(*n))
                .unwrap_or(&Value::Null);
            target["kind"] == "settlement"
                && self
                    .report_for(state, home, other, day)
                    .as_object()
                    .map_or(true, |r| r.is_empty())
        })
    }

    fn report_for(&self, state: &Value, home: &str, site: &str, day: i64) -> Value {
        let _profile = crate::profiling::scope("food_support.indexed_contact_members");
        let members: Vec<String> = self
            .identities_at(state, home)
            .iter()
            .filter(|id| crate::util::s(&state["people"][*id]["location"]) == home)
            .cloned()
            .collect();
        crate::economy::knowledge::for_members(state, &members, site, day)
    }

    pub(crate) fn at(&self, state: &Value, location: &str) -> &[String] {
        let _profile_scope = crate::profiling::scope("food_support.indexed_physical_members");
        self.identities_at(state, location)
    }

    fn identities_at(&self, state: &Value, location: &str) -> &[String] {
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
    fn selection_preserves_sorted_duplicates_sparse_ids_and_first_global_match() {
        for graph in [
            Value::Null,
            json!({}),
            json!({"sites":[
            {"id":"z","kind":"settlement"},{"id":"a","kind":"camp"},
            {"id":"a","kind":"settlement"},{"id":"z","kind":"settlement"},
            null,{"kind":"settlement"},{"id":"b","kind":"settlement"}]}),
        ] {
            let index = FoodResidentIndex::default();
            for selected in [None, Some("a"), Some("z"), Some(""), Some("missing")] {
                let mut ids: Vec<_> = crate::util::array(&graph["sites"])
                    .iter()
                    .filter(|v| {
                        v["kind"] == "settlement"
                            && selected.map_or(true, |id| crate::util::s(&v["id"]) == id)
                    })
                    .map(|v| crate::util::s(&v["id"]).to_owned())
                    .collect();
                ids.sort();
                assert_eq!(index.selected_sites(&graph, selected), ids);
                for id in ids {
                    assert_eq!(
                        index.site_index(&graph, &id),
                        crate::util::array(&graph["sites"])
                            .iter()
                            .position(|v| crate::util::s(&v["id"]) == id)
                    );
                }
            }
        }
    }
    #[test]
    fn indexed_reports_keep_registry_ties_children_visitors_and_current_knowledge() {
        let mut state = json!({"people":{
            "a":{"id":"alias","alive":true,"location":"home","born_day":0,"knowledge":{"target":{"observed_day":9}}},
            "b":{"alive":true,"location":"home","household_id":"visitor","knowledge":{"target":{"observed_day":9}}},
            "c":{"alive":false,"location":"home","knowledge":{"target":{"observed_day":10}}},
            "d":{"alive":true,"location":"away","knowledge":{"target":{"observed_day":10}}}}});
        let index = FoodResidentIndex::default();
        for day in [8, 9, 39, 40] {
            assert_eq!(
                index.report_for(&state, "home", "target", day),
                crate::economy::knowledge::report_for(&state, "home", "target", day)
            );
        }
        assert_eq!(
            index.report_for(&state, "home", "target", 9)["holder_id"],
            "a"
        );
        state["people"]["a"]["alive"] = json!(false);
        state["people"]["b"]["knowledge"]["target"] = json!({"observed_day":12});
        for day in [11, 12, 42, 43] {
            assert_eq!(
                index.report_for(&state, "home", "target", day),
                crate::economy::knowledge::report_for(&state, "home", "target", day)
            );
        }
        // A public boundary rebuild must discover moves and new identities.
        state["people"]["new"] =
            json!({"alive":true,"location":"home","knowledge":{"target":{"observed_day":20}}});
        state["people"]["b"]["location"] = json!("away");
        assert_eq!(
            FoodResidentIndex::default().report_for(&state, "home", "target", 20),
            crate::economy::knowledge::report_for(&state, "home", "target", 20)
        );
    }
    #[test]
    fn topology_and_household_addresses_rebuild_for_new_public_invocations() {
        let state = json!({"frontier":{"parties":{"f":{"settlement_id":"home","status":"established","connections_enabled":true}}}});
        let graph = json!({"sites":[{"id":"a","kind":"settlement"}],"roads":[],"groups":[]});
        let index = FoodResidentIndex::default();
        assert_eq!(index.selected_sites(&graph, None), ["a"]);
        assert!(!index.needs_contacts(&state, &graph, "home", 1));
        let mut changed = graph.clone();
        changed["sites"][0]["id"] = json!("b");
        changed["roads"] = json!([{"from":"home","to":"b","condition":100}]);
        let next = FoodResidentIndex::default();
        assert_eq!(next.selected_sites(&changed, None), ["b"]);
        assert!(next.needs_contacts(&state, &changed, "home", 1));
        assert!(!FoodResidentIndex::default().needs_contacts(&Value::Null, &changed, "home", 1));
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
