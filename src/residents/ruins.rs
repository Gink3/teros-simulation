//! Reoccupation and finite resource access for abandoned/ruined settlements.
use super::{integer, strv};
use serde_json::{json, Value};

pub fn site_index(graph: &Value, chunk: &Value) -> Option<usize> {
    let _profile_scope = crate::profiling::scope("ruins.site_lookup");
    graph["sites"]
        .as_array()?
        .iter()
        .position(|s| s["kind"] == "settlement" && s["chunk"] == *chunk)
}
pub fn eligible(state: &Value, graph: &Value, party: &Value, site: &Value) -> bool {
    if !site.is_object()
        || site["chunk"] != party["chunk"]
        || !["abandoned", "ruined"].contains(&strv(&site["status"]))
        || integer(&site["population"], -1) != 0
        || !strv(&site["controller"]).is_empty()
        || !strv(&site["occupant_group"]).is_empty()
    {
        return false;
    }
    let claim = strv(&site["frontier_claim"]);
    if !claim.is_empty() && claim != strv(&party["id"]) {
        return false;
    }
    let mut owners = site["founder_ids"].as_array().cloned().unwrap_or_default();
    if site["ownership_history"]
        .as_array()
        .is_some_and(|a| !a.is_empty())
    {
        owners = site["ownership_history"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["residents"]
            .as_array()
            .cloned()
            .unwrap_or_default();
    }
    for id in owners {
        let person = &state["people"][strv(&id)];
        if person["alive"] == true && strv(&person["location"]) != strv(&party["id"]) {
            return false;
        }
    }
    if graph["groups"].as_array().is_some_and(|groups| {
        groups
            .iter()
            .any(|g| g["status"] != "dissolved" && g["destination"] == site["id"])
    }) {
        return false;
    }
    if state["frontier"]["parties"]
        .as_object()
        .is_some_and(|parties| {
            parties.values().any(|other| {
                other["id"] != party["id"]
                    && other["status"] == "camped"
                    && other["chunk"] == party["chunk"]
            })
        })
    {
        return false;
    }
    true
}
pub fn quote(site: &Value, population: i64) -> Value {
    if let Some(structures) = site["structures"].as_array() {
        for (index, building) in structures.iter().enumerate() {
            if integer(&building["capacity"], 0) >= population
                && integer(&building["condition"], integer(&site["condition"], 0))
                    .min(integer(&site["condition"], 0))
                    >= 20
            {
                return json!({"kind":"repair","required_timber":1,"required_labor":4,"structure_index":index});
            }
        }
    }
    json!({"kind":"rebuild","required_timber":4,"required_labor":8,"structure_index":-1})
}
pub fn project_valid(state: &Value, graph: &Value, party: &Value, population: i64) -> bool {
    project_valid_at(
        state,
        graph,
        party,
        population,
        site_index(graph, &party["chunk"]).map(|i| &graph["sites"][i]),
    )
}

pub(super) fn project_valid_at(
    state: &Value,
    graph: &Value,
    party: &Value,
    population: i64,
    site: Option<&Value>,
) -> bool {
    let Some(site) = site else {
        return false;
    };
    if strv(&party["project"]["site_id"]) != strv(&site["id"])
        || !eligible(state, graph, party, site)
        || strv(&site["frontier_claim"]) != strv(&party["id"])
    {
        return false;
    }
    let current = quote(site, population);
    [
        "kind",
        "required_timber",
        "required_labor",
        "structure_index",
    ]
    .iter()
    .all(|k| party["project"][*k] == current[*k])
}
pub fn claim(
    state: &mut Value,
    graph: &mut Value,
    party_id: &str,
    day: i64,
) -> Result<Value, String> {
    let party = state["frontier"]["parties"][party_id].clone();
    let Some(index) = site_index(graph, &party["chunk"]) else {
        return Ok(json!({"outcome":"ruin_claim_refused"}));
    };
    let site = &graph["sites"][index];
    if !eligible(state, graph, &party, site) {
        return Ok(json!({"outcome":"ruin_claim_refused"}));
    }
    let population = party["household_members"].as_array().map_or(0, |ids| {
        ids.iter()
            .filter(|id| state["people"][strv(id)]["alive"] == true)
            .count() as i64
    });
    let mut project = quote(site, population);
    project["site_id"] = site["id"].clone();
    project["site_name"] = site["name"].clone();
    project["reserved_timber"] = json!(0);
    project["labor"] = json!(0);
    project["completed"] = json!(false);
    let site_id = site["id"].clone();
    let site_name = site["name"].clone();
    state["frontier"]["parties"][party_id]["status"] = json!("camped");
    state["frontier"]["parties"][party_id]["camp_day"] = json!(day);
    state["frontier"]["parties"][party_id]["project"] = project.clone();
    graph["sites"][index]["frontier_claim"] = json!(party_id);
    Ok(
        json!({"outcome":"ruin_camp_established","site_id":site_id,"site_name":site_name,"project":project}),
    )
}
pub fn observed(graph: &Value, chunk: &Value) -> Value {
    let Some(i) = site_index(graph, chunk) else {
        return json!({});
    };
    let site = &graph["sites"][i];
    json!({"id":site["id"],"name":site["name"],"status":site["status"],"population":site["population"],"condition":site["condition"],"controller":site["controller"],"food":site["forage_stock"]})
}
pub fn complete(
    state: &mut Value,
    graph: &mut Value,
    party_id: &str,
    roster: &[String],
    day: i64,
    action_id: &str,
) -> Result<Value, String> {
    let party = state["frontier"]["parties"][party_id].clone();
    let site_id = strv(&party["project"]["site_id"]).to_owned();
    let i = graph["sites"]
        .as_array()
        .and_then(|a| a.iter().position(|s| strv(&s["id"]) == site_id))
        .ok_or("ruin site missing")?;
    let repair = strv(&party["project"]["kind"]) == "repair";
    let project = party["project"].clone();
    let original_condition = integer(&graph["sites"][i]["condition"], 0);
    if let Some(structures) = graph["sites"][i]["structures"].as_array_mut() {
        for building in structures {
            building["condition"] =
                json!(integer(&building["condition"], original_condition).min(original_condition));
        }
    }
    let building_index = integer(&project["structure_index"], -1);
    if repair {
        if building_index < 0
            || graph["sites"][i]["structures"]
                .get(building_index as usize)
                .is_none()
        {
            return Err("ruin repair structure missing".into());
        }
        let b = &mut graph["sites"][i]["structures"][building_index as usize];
        b["condition"] = json!(60);
        b["last_repaired_day"] = json!(day);
        b["repair_timber"] =
            json!(integer(&b["repair_timber"], 0) + integer(&project["required_timber"], 0));
        b["repair_labor"] =
            json!(integer(&b["repair_labor"], 0) + integer(&project["required_labor"], 0));
    } else {
        if !graph["sites"][i]["structures"].is_array() {
            graph["sites"][i]["structures"] = json!([]);
        }
        let idx = graph["sites"][i]["structures"].as_array().unwrap().len();
        graph["sites"][i]["structures"].as_array_mut().unwrap().push(json!({"id":format!("{site_id}/shelter/{idx}"),"kind":"lean_to","capacity":roster.len(),"labor":integer(&project["required_labor"],0),"timber":integer(&project["required_timber"],0),"condition":60,"built_day":day}));
    }
    let site = &mut graph["sites"][i];
    if !site["suspended_services"].is_array() {
        site["suspended_services"] = site["services"].clone();
    }
    let structure_capacity = if repair {
        integer(&site["structures"][building_index as usize]["capacity"], 0)
    } else {
        roster.len() as i64
    };
    site["services"] = json!([]);
    site["population"] = json!(roster.len());
    site["housing_capacity"] = json!(structure_capacity);
    site["condition"] = json!(60);
    site["status"] = json!("founded");
    for k in [
        "stress_days",
        "surplus_days",
        "growth_days",
        "abandoned_days",
    ] {
        site[k] = json!(0);
    }
    for k in ["ruin_since_day", "last_ruin_decay_day"] {
        site[k] = json!(-1);
    }
    site["ruin_event_id"] = json!(0);
    site["frontier_claim"] = json!("");
    let party_food = integer(&party["food"], 0);
    site["food_reserve"] = json!(integer(&site["food_reserve"], 0) + party_food);
    if integer(&site["ledger_period"], -1) >= 0 {
        site["ledger_received"] = json!(integer(&site["ledger_received"], 0) + party_food);
    }
    if !site["ownership_history"].is_array() {
        site["ownership_history"] = json!([]);
    }
    site["ownership_history"].as_array_mut().unwrap().push(json!({"day":day,"household_id":party_id,"residents":roster,"action_id":action_id,"kind":"reoccupation"}));
    site["owner_household"] = json!(party_id);
    site["refounded_day"] = json!(day);
    site["resident_forage_buffer"] = json!(true);
    let meta_name = site["name"].clone();
    let meta_theme = crate::geography::names::theme(site).to_owned();
    let old = state["sites"][&site_id].clone();
    let mut meta = if old.is_object() {
        old
    } else {
        json!({"name":meta_name,"theme":meta_theme})
    };
    let mut tools = meta["tools"].as_object().cloned().unwrap_or_default();
    tools.insert(
        "axe".into(),
        json!(integer(&meta["tools"]["axe"], 0) + integer(&party["tools"]["axe"], 0)),
    );
    meta["tools"] = Value::Object(tools);
    meta["tool_uses"] = json!(integer(&meta["tool_uses"], 0) + integer(&party["tool_uses"], 0));
    meta["timber"] = json!(integer(&meta["timber"], 0) + integer(&party["timber"], 0));
    state["sites"][&site_id] = meta;
    Ok(
        json!({"outcome":"ruin_refounded","site_id":site_id,"site_name":site["name"],"work_kind":if repair{"repair"}else{"rebuild"},"repair_timber":project["required_timber"],"repair_labor":project["required_labor"],"founder_ids":roster,"food_received":party_food}),
    )
}
pub fn food_available(state: &Value, graph: &Value, party: &Value, patch: &Value) -> i64 {
    food_available_at(
        state,
        graph,
        party,
        patch,
        site_index(graph, &party["chunk"]).map(|i| &graph["sites"][i]),
    )
}

pub(super) fn food_available_at(
    state: &Value,
    graph: &Value,
    party: &Value,
    patch: &Value,
    site: Option<&Value>,
) -> i64 {
    let Some(site) = site else {
        return integer(&patch["food"], 0);
    };
    if eligible(state, graph, party, site) || super::survival::common_food(state, graph, site) {
        integer(&site["forage_stock"], 0)
    } else {
        0
    }
}
pub fn take_food(state: &mut Value, graph: &mut Value, party_id: &str, requested: i64) -> Value {
    let party = state["frontier"]["parties"][party_id].clone();
    let key = format!(
        "{},{}",
        integer(&party["chunk"][0], 0),
        integer(&party["chunk"][1], 0)
    );
    let patch = state["frontier"]["patches"][&key].clone();
    let available = food_available(state, graph, &party, &patch);
    let amount = requested.max(0).min(available);
    let Some(i) = site_index(graph, &party["chunk"]) else {
        state["frontier"]["patches"][&key]["food"] = json!(integer(&patch["food"], 0) - amount);
        state["frontier"]["patches"][&key]["gathered_food"] =
            json!(integer(&patch["gathered_food"], 0) + amount);
        return json!({"quantity":amount,"source":format!("habitat/{},{}",integer(&party["chunk"][0],0),integer(&party["chunk"][1],0))});
    };
    graph["sites"][i]["forage_stock"] =
        json!(integer(&graph["sites"][i]["forage_stock"], 0) - amount);
    if integer(&graph["sites"][i]["forage_ledger_period"], -1) >= 0 {
        graph["sites"][i]["forage_ledger_gathered"] =
            json!(integer(&graph["sites"][i]["forage_ledger_gathered"], 0) + amount);
    }
    json!({"quantity":amount,"source":graph["sites"][i]["id"],"source_name":graph["sites"][i]["name"]})
}
pub fn timber_available(state: &Value, graph: &Value, party: &Value, patch: &Value) -> i64 {
    timber_available_at(
        state,
        graph,
        party,
        patch,
        site_index(graph, &party["chunk"]).map(|i| &graph["sites"][i]),
    )
}

pub(super) fn timber_available_at(
    state: &Value,
    graph: &Value,
    party: &Value,
    patch: &Value,
    site: Option<&Value>,
) -> i64 {
    let Some(site) = site else {
        return integer(&patch["timber"], 0);
    };
    if strv(&site["frontier_claim"]) != strv(&party["id"]) || !eligible(state, graph, party, site) {
        return 0;
    }
    integer(&state["sites"][strv(&site["id"])]["standing_timber"], 0)
}
pub fn take_timber(state: &mut Value, graph: &Value, party_id: &str, requested: i64) -> Value {
    let party = state["frontier"]["parties"][party_id].clone();
    let key = format!(
        "{},{}",
        integer(&party["chunk"][0], 0),
        integer(&party["chunk"][1], 0)
    );
    let patch = state["frontier"]["patches"][&key].clone();
    let amount = requested
        .max(0)
        .min(timber_available(state, graph, &party, &patch));
    let Some(i) = site_index(graph, &party["chunk"]) else {
        state["frontier"]["patches"][&key]["timber"] = json!(integer(&patch["timber"], 0) - amount);
        state["frontier"]["patches"][&key]["gathered_timber"] =
            json!(integer(&patch["gathered_timber"], 0) + amount);
        return json!({"quantity":amount,"source":format!("habitat/{},{}",integer(&party["chunk"][0],0),integer(&party["chunk"][1],0))});
    };
    let site_id = strv(&graph["sites"][i]["id"]).to_owned();
    if state["sites"][&site_id]
        .get("standing_timber_opening")
        .is_none()
    {
        state["sites"][&site_id]["standing_timber_opening"] =
            json!(integer(&state["sites"][&site_id]["standing_timber"], 0));
        state["sites"][&site_id]["standing_timber_gathered"] = json!(0);
    }
    state["sites"][&site_id]["standing_timber"] =
        json!(integer(&state["sites"][&site_id]["standing_timber"], 0) - amount);
    state["sites"][&site_id]["standing_timber_gathered"] =
        json!(integer(&state["sites"][&site_id]["standing_timber_gathered"], 0) + amount);
    json!({"quantity":amount,"source":graph["sites"][i]["id"],"source_name":graph["sites"][i]["name"]})
}
pub fn reassess(party: &mut Value, site: &Value, population: i64) -> Value {
    let previous = party["project"].clone();
    let recovered = integer(&previous["reserved_timber"], 0);
    party["timber"] = json!(integer(&party["timber"], 0) + recovered);
    let mut project = quote(site, population);
    project["site_id"] = site["id"].clone();
    project["site_name"] = site["name"].clone();
    project["reserved_timber"] = json!(0);
    project["labor"] = json!(0);
    project["completed"] = json!(false);
    party["project"] = project.clone();
    json!({"outcome":"repair_replanned","previous_project":previous,"project":project,"recovered_timber":recovered})
}
pub fn abandon(state: &mut Value, graph: &mut Value, party_id: &str, day: i64) -> Value {
    let party = state["frontier"]["parties"][party_id].clone();
    let previous = party["project"].clone();
    let site_id = strv(&previous["site_id"]).to_owned();
    if let Some(i) = graph["sites"]
        .as_array()
        .and_then(|sites| sites.iter().position(|s| strv(&s["id"]) == site_id))
    {
        if strv(&graph["sites"][i]["frontier_claim"]) == party_id {
            graph["sites"][i]["frontier_claim"] = json!("");
        }
    }
    let recovered = integer(&previous["reserved_timber"], 0);
    state["frontier"]["parties"][party_id]["timber"] =
        json!(integer(&party["timber"], 0) + recovered);
    if !state["frontier"]["parties"][party_id]["abandoned_projects"].is_array() {
        state["frontier"]["parties"][party_id]["abandoned_projects"] = json!([]);
    }
    state["frontier"]["parties"][party_id]["abandoned_projects"].as_array_mut().unwrap().push(json!({"chunk":party["chunk"],"day":day,"project":previous,"recovered_timber":recovered}));
    state["frontier"]["parties"][party_id]["project"] =
        json!({"reserved_timber":0,"labor":0,"completed":false});
    state["frontier"]["parties"][party_id]["status"] = json!("searching");
    state["frontier"]["parties"][party_id]["camp_day"] = json!(-1);
    state["frontier"]["parties"][party_id]["avoid_until"] = json!(day + 14);
    state["frontier"]["parties"][party_id]["avoid_chunk"] = party["chunk"].clone();
    json!({"outcome":"camp_abandoned","previous_project":previous,"recovered_timber":recovered})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ruin_quote_uses_existing_usable_capacity_only() {
        let site = json!({"condition":40,"structures":[{"capacity":5,"condition":20},{"capacity":8,"condition":60}]});
        assert_eq!(
            quote(&site, 6),
            json!({"kind":"repair","required_timber":1,"required_labor":4,"structure_index":1})
        );
        assert_eq!(
            quote(&json!({"condition":80}), 4),
            json!({"kind":"rebuild","required_timber":4,"required_labor":8,"structure_index":-1})
        );
    }
    fn query_fixture() -> (Value, Value, Value) {
        let state = json!({"people":{
            "worker":{"alive":true,"location":"party","skills":{"foraging":1,"woodcutting":1,"building":1}},
            "owner":{"alive":false,"location":"elsewhere"}},
            "sites":{"first":{"standing_timber":9},"second":{"standing_timber":9}},
            "frontier":{"parties":{"party":{"id":"party","status":"camped","chunk":[1,1]}}}});
        let site = json!({"id":"first","kind":"settlement","chunk":[1,1],"status":"ruined",
            "population":0,"condition":40,"controller":"","occupant_group":"","frontier_claim":"party",
            "founder_ids":["owner"],"forage_stock":7,"structures":[{"capacity":2,"condition":40}]});
        let graph =
            json!({"sites":[{"id":"ore","kind":"resource","chunk":[1,1]},site],"groups":[]});
        let party = json!({"id":"party","status":"camped","chunk":[1,1],"food":2,"fatigue":0,
            "tools":{"axe":1},"tool_uses":10,"timber":0,"known":{"1,1":{"observed_day":10}},
            "project":{"site_id":"first","kind":"repair","required_timber":1,"required_labor":4,
                "structure_index":0,"reserved_timber":0}});
        (state, graph, party)
    }

    fn options_once(state: &Value, graph: &Value, party: &Value) -> Value {
        let session = crate::profiling::Session::start().unwrap();
        let result = crate::residents::frontier_day::options(
            state,
            &json!({}),
            graph,
            party,
            &json!({"food":13,"timber":11}),
            1,
            &["worker".to_owned()],
            10,
        )
        .unwrap();
        let profile = session.finish();
        assert_eq!(profile["components"]["ruins.site_lookup"]["calls"], 1);
        result
    }

    #[test]
    fn immutable_option_query_shares_lookup_but_rechecks_stock_and_ownership_next_call() {
        let (mut state, mut graph, party) = query_fixture();
        let before = (state.clone(), graph.clone(), party.clone());
        assert_eq!(
            options_once(&state, &graph, &party),
            json!({"rest":1,"forage":30,"timber":20})
        );
        assert_eq!((state.clone(), graph.clone(), party.clone()), before);
        graph["sites"][1]["forage_stock"] = json!(0);
        state["sites"]["first"]["standing_timber"] = json!(0);
        assert_eq!(
            options_once(&state, &graph, &party),
            json!({"rest":1,"abandon":10})
        );
        graph["sites"][1]["forage_stock"] = json!(7);
        state["sites"]["first"]["standing_timber"] = json!(9);
        state["people"]["owner"]["alive"] = json!(true);
        assert_eq!(
            options_once(&state, &graph, &party),
            json!({"rest":1,"abandon":10})
        );
        state["people"]["owner"]["location"] = json!("party");
        assert_eq!(
            options_once(&state, &graph, &party),
            json!({"rest":1,"forage":30,"timber":20})
        );
    }

    #[test]
    fn option_query_keeps_first_exact_chunk_match_separate_from_project_id() {
        let (state, mut graph, mut party) = query_fixture();
        let mut second = graph["sites"][1].clone();
        second["id"] = json!("second");
        graph["sites"].as_array_mut().unwrap().push(second);
        graph["sites"][1]["status"] = json!("stable");
        graph["sites"][1]["population"] = json!(4);
        graph["sites"][1]["frontier_claim"] = json!("other");
        party["project"]["site_id"] = json!("second");
        // The project ID points to the second eligible ruin, but the physical
        // query still selects the first settlement at this exact chunk.
        assert_eq!(
            options_once(&state, &graph, &party),
            json!({"rest":1,"reassess":30,"abandon":10})
        );
        graph["sites"][1]["chunk"] = json!([1.0, 1.0]);
        // Keep the source's exact Value equality, without broadening the lookup
        // to canonical numeric equality or selecting an arbitrary eligible row.
        assert_eq!(site_index(&graph, &party["chunk"]), Some(2));
        assert_eq!(
            options_once(&state, &graph, &party),
            json!({"rest":1,"forage":30,"timber":20})
        );
        graph["sites"].as_array_mut().unwrap().reverse();
        assert_eq!(site_index(&graph, &party["chunk"]), Some(0));
        assert_eq!(
            options_once(&state, &graph, &party),
            json!({"rest":1,"forage":30,"timber":20})
        );
    }
}
