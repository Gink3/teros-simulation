//! Approved visitors may help finish a host's already funded shelter.
use crate::{
    residents,
    util::{i, s, same},
};
use serde_json::{json, Value};

pub const TERMS: &str = "host_escrow_owned_tools_v1";

fn compact_decision(value: &Value) -> Value {
    let mut result = value.clone();
    if let Some(fields) = result.as_object_mut() {
        // Local permission and project evidence are retained in the work row.
        // Do not duplicate the household's entire exploration memory per job.
        fields.remove("known");
    }
    result
}

/// Historical work stays verifiable after the bounded daily decision log rolls
/// over, or the invitation expires. An expired invitation grants no future work.
pub fn valid_record(state: &Value, row: &Value) -> bool {
    let Some(work) = row.get("housing_work") else {
        return true;
    };
    let Some(work) = work.as_array() else {
        return false;
    };
    if row["terms"]["housing_work"] != TERMS || work.len() > 22 {
        return false;
    }
    let mut days = std::collections::BTreeSet::new();
    let mut actions = std::collections::BTreeSet::new();
    for r in work {
        let day = i(&r["day"]);
        let before = &r["project_before"];
        let after = &r["project_after"];
        if !before.is_object() || !after.is_object() {
            return false;
        }
        for v in [
            &r["day"],
            &r["construction_labor"],
            &r["own_tool_uses"],
            &r["housing_before"],
            &r["housing_after"],
            &r["tools_before"]["axe"],
            &r["tools_before"]["uses"],
            &r["tools_after"]["axe"],
            &r["tools_after"]["uses"],
            &before["reserved_timber"],
            &before["labor"],
            &before["labor_total"],
            &before["completed"],
            &before["built_timber"],
        ] {
            if !crate::util::whole(v, 0, 100_000_000) {
                return false;
            }
        }
        let Some(workers) = r["workers"].as_array() else {
            return false;
        };
        let unique: std::collections::BTreeSet<_> = workers.iter().map(s).collect();
        let labor = (workers.len() as i64).min(residents::development::LABOR - i(&before["labor"]));
        let completed = i(&before["labor"]) + labor == residents::development::LABOR;
        let mut expected = before.clone();
        expected["labor"] = json!(i(&before["labor"]) + labor);
        expected["labor_total"] = json!(i(&before["labor_total"]) + labor);
        expected["guest_labor_total"] = json!(i(&before["guest_labor_total"]) + labor);
        expected["last_day"] = json!(day);
        if completed {
            expected["labor"] = json!(0);
            expected["reserved_timber"] = json!(0);
            expected["completed"] = json!(i(&before["completed"]) + 1);
            expected["built_timber"] =
                json!(i(&before["built_timber"]) + residents::development::TIMBER);
        }
        let decision = &r["decision"];
        if let Some(live) = state["decisions"].get(s(&r["action_id"])) {
            if !same(&compact_decision(live), decision) {
                return false;
            }
        }
        if !days.insert(day)
            || !actions.insert(s(&r["action_id"]))
            || day < i(&row["issued_day"])
            || day > i(&row["expires"])
            || r["household"] != row["household"]
            || r["site"] != row["site"]
            || row["hosts"].get(s(&r["host_household"])).is_none()
            || workers.is_empty()
            || unique.len() != workers.len()
            || i(&before["reserved_timber"]) != residents::development::TIMBER
            || !(0..residents::development::LABOR).contains(&i(&before["labor"]))
            || i(&r["construction_labor"]) != labor
            || i(&r["own_tool_uses"]) != 1
            || i(&r["tools_before"]["axe"]) < 1
            || i(&r["tools_before"]["uses"]) < 1
            || r["tools_after"]["axe"] != r["tools_before"]["axe"]
            || i(&r["tools_after"]["uses"]) != i(&r["tools_before"]["uses"]) - 1
            || i(&after["labor_total"]) != i(&before["labor_total"]) + labor
            || i(&after["guest_labor_total"]) != i(&before["guest_labor_total"]) + labor
            || i(&after["completed"]) != i(&before["completed"]) + i64::from(completed)
            || i(&after["built_timber"])
                != i(&before["built_timber"])
                    + if completed {
                        residents::development::TIMBER
                    } else {
                        0
                    }
            || i(&after["reserved_timber"])
                != if completed {
                    0
                } else {
                    residents::development::TIMBER
                }
            || i(&after["labor"])
                != if completed {
                    0
                } else {
                    i(&before["labor"]) + labor
                }
            || i(&r["housing_after"]) != i(&r["housing_before"]) + if completed { 4 } else { 0 }
            || before["spent_uses"] != after["spent_uses"]
            || !same(&expected, after)
            || decision["id"] != r["action_id"]
            || decision["accepted"] != true
            || decision["action"] != "help_build"
            || decision["chosen"] != "help_build"
            || decision["group_id"] != row["household"]
            || i(&decision["day"]) != day
            || !same(&decision["member_ids"], &r["workers"])
            || !workers.iter().any(|p| *p == decision["actor_id"])
            || decision["actor_name"] != state["people"][s(&decision["actor_id"])]["name"]
        {
            return false;
        }
        for (host, _) in row["hosts"].as_object().into_iter().flatten() {
            let response = &row["responses"][host];
            if response["choice"] != "accept"
                || i(&response["day"]) > day
                || !same(
                    &response["decision"]["admission_context"]["terms"],
                    &row["terms"],
                )
            {
                return false;
            }
        }
        for id in workers {
            if !row["roster"]
                .as_array()
                .is_some_and(|roster| roster.contains(id))
                || day - i(&state["people"][s(id)]["born_day"]) < 16 * 365
            {
                return false;
            }
        }
    }
    true
}

pub fn quote(state: &Value, graph: &Value, household: &str, day: i64) -> Option<Value> {
    let party = &state["frontier"]["parties"][household];
    let row = super::admissions::pending(state, household);
    if !residents::communities::enabled(state)
        || row["status"] != "approved"
        || row["terms"]["housing_work"] != TERMS
        || !super::admissions::current(state, graph, &row, day)
        || i(&graph["simulation_day"]) != day - 1
        || i(&party["fatigue"]) >= 6
        || i(&party["tools"]["axe"]) < 1
        || i(&party["tool_uses"]) < 1
    {
        return None;
    }
    let site = graph["sites"]
        .as_array()?
        .iter()
        .find(|x| x["id"] == row["site"])?;
    if i(&site["housing_capacity"])
        >= i(&site["population"]) + row["roster"].as_array()?.len() as i64
        || site["structures"].as_array().map_or(0, |a| a.len()) >= 256
    {
        return None;
    }
    // Every actual host must have accepted these exact work terms. Admission
    // alone does not permit spending a stranger's depot or using their axe.
    for (host, _) in row["hosts"].as_object()? {
        if row["responses"][host]["choice"] != "accept"
            || !same(
                &row["responses"][host]["decision"]["admission_context"]["terms"],
                &row["terms"],
            )
        {
            return None;
        }
    }
    for (host, _) in row["hosts"].as_object()? {
        let project = &state["sites"][s(&site["id"])]["development"]["projects"][host];
        if i(&project["reserved_timber"]) == residents::development::TIMBER
            && (0..residents::development::LABOR).contains(&i(&project["labor"]))
        {
            return Some(
                json!({"admission":row["id"],"site":site["id"],"owner":host,"project":project,"housing":site["housing_capacity"]}),
            );
        }
    }
    None
}

pub fn execute(
    state: &mut Value,
    graph: &mut Value,
    household: &str,
    workers: &[String],
    day: i64,
    action: &str,
) -> Value {
    let row = super::admissions::pending(state, household);
    if row["housing_work"].as_array().is_some_and(|rows| {
        rows.iter()
            .any(|r| i(&r["day"]) == day || r["action_id"] == action)
    }) {
        return json!({"outcome":"guest_housing_already_worked","labor":0});
    }
    let Some(input) = quote(state, graph, household, day) else {
        return json!({"outcome":"guest_housing_unavailable","labor":0});
    };
    let roster = super::admissions::guest_roster(state, &state["frontier"]["parties"][household]);
    let unique: std::collections::BTreeSet<_> = workers.iter().collect();
    if workers.is_empty()
        || unique.len() != workers.len()
        || state["decisions"][action]["accepted"] != true
        || state["decisions"][action]["id"] != action
        || state["decisions"][action]["action"] != "help_build"
        || i(&state["decisions"][action]["day"]) != day
        || state["decisions"][action]["chosen"] != "help_build"
        || state["decisions"][action]["group_id"] != household
        || !same(&state["decisions"][action]["member_ids"], &json!(workers))
        || !workers
            .iter()
            .any(|id| state["decisions"][action]["actor_id"] == *id)
        || workers.iter().any(|id| {
            !roster.contains(id)
                || day - i(&state["people"][id]["born_day"]) < 16 * 365
                || i(&state["people"][id]["skills"]["building"]) < 1
        })
    {
        return json!({"outcome":"guest_builders_unavailable","labor":0});
    }
    if !super::admissions::work(state, household, workers, day, action, "guest_housing") {
        return json!({"outcome":"workers_unavailable","labor":0});
    }
    let site_id = s(&input["site"]).to_owned();
    let owner = s(&input["owner"]).to_owned();
    let mut project = input["project"].clone();
    let labor = (workers.len() as i64).min(residents::development::LABOR - i(&project["labor"]));
    project["labor"] = json!(i(&project["labor"]) + labor);
    project["labor_total"] = json!(i(&project["labor_total"]) + labor);
    project["guest_labor_total"] = json!(i(&project["guest_labor_total"]) + labor);
    project["last_day"] = json!(day);
    let party = &mut state["frontier"]["parties"][household];
    let tools_before = json!({"axe":party["tools"]["axe"],"uses":party["tool_uses"]});
    party["tool_uses"] = json!(i(&party["tool_uses"]) - 1);
    party["ledger"]["tool_uses"] = json!(i(&party["ledger"]["tool_uses"]) + 1);
    party["ledger"]["donated_housing_labor"] =
        json!(i(&party["ledger"]["donated_housing_labor"]) + labor);
    let site = graph["sites"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|x| x["id"] == input["site"])
        .unwrap();
    residents::development::finish_project(site, &mut project, &owner, day, action);
    state["sites"][&site_id]["development"]["projects"][&owner] = project.clone();
    let receipt = json!({"action_id":action,"day":day,"household":household,"host_household":owner,"site":site_id,"workers":workers,"construction_labor":labor,"own_tool_uses":1,"housing_before":input["housing"],"housing_after":site["housing_capacity"],"tools_before":tools_before,"tools_after":{"axe":tools_before["axe"],"uses":i(&tools_before["uses"])-1},"project_before":input["project"],"project_after":project,"decision":compact_decision(&state["decisions"][action])});
    let record = &mut state["admissions"]["records"][s(&input["admission"])];
    if !record["housing_work"].is_array() {
        record["housing_work"] = json!([]);
    }
    record["housing_work"]
        .as_array_mut()
        .unwrap()
        .push(receipt.clone());
    json!({"outcome":"guest_housing_work","labor":workers.len(),"housing_work":receipt})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Value, Value) {
        let terms = json!({"housing_work":TERMS});
        let mut state = json!({"people":{},"frontier":{"cooperation":{},"parties":{
            "guest":{"id":"guest","status":"searching","chunk":[0,0],"travel":{},"project":{},"household_members":["g0","g1"],"fatigue":0,"tools":{"axe":1},"tool_uses":10,"ledger":{"labor":0,"tool_uses":0}},
            "host":{"id":"host","status":"established","settlement_id":"town","household_members":["h0","h1"]}}},
            "admissions":{"pending":{"guest":"admission/1"},"records":{"admission/1":{"id":"admission/1","household":"guest","site":"town","roster":["g0","g1"],"adults":["g0","g1"],"hosts":{"host":"h0"},"status":"approved","issued_day":0,"expires":21,"terms":terms,"responses":{"host":{"choice":"accept","day":0,"decision":{"admission_context":{"terms":terms}}}}}}},
            "sites":{"town":{"timber":0,"tools":{"axe":1},"tool_uses":19,"development":{"projects":{"host":{"reserved_timber":4,"labor":2,"completed":0,"built_timber":0,"labor_total":2,"spent_uses":1}}}}},"decisions":{}});
        for (id, location, household) in [
            ("g0", "guest", "guest"),
            ("g1", "guest", "guest"),
            ("h0", "town", "host"),
            ("h1", "town", "host"),
        ] {
            state["people"][id] = json!({"name":id,"alive":true,"location":location,"household_id":household,"born_day":-7300,"skills":{"building":1}});
        }
        let graph = json!({"simulation_day":0,"sites":[{"id":"town","kind":"settlement","status":"stable","population":2,"housing_capacity":2,"chunk":[0,0],"structures":[]}]});
        (state, graph)
    }
    fn decision(state: &mut Value, day: i64) -> String {
        let id = format!("build/{day}");
        state["decisions"][&id] = json!({"id":id,"accepted":true,"day":day,"action":"help_build","chosen":"help_build","group_id":"guest","actor_id":"g0","actor_name":"g0","member_ids":["g0","g1"]});
        id
    }
    fn run(state: &mut Value, graph: &mut Value, day: i64) -> Value {
        graph["simulation_day"] = json!(day - 1);
        let id = decision(state, day);
        execute(state, graph, "guest", &["g0".into(), "g1".into()], day, &id)
    }
    #[test]
    fn guest_labor_finishes_host_escrow_without_free_tools_or_admission() {
        let (mut state, mut graph) = fixture();
        let people = state["people"].clone();
        for day in 1..=3 {
            assert_eq!(
                run(&mut state, &mut graph, day)["housing_work"]["construction_labor"],
                2
            );
            if day < 3 {
                assert_eq!(graph["sites"][0]["housing_capacity"], 2);
            }
        }
        assert_eq!(graph["sites"][0]["housing_capacity"], 6);
        assert_eq!(graph["sites"][0]["structures"][0]["labor"], 8);
        assert_eq!(graph["sites"][0]["structures"][0]["timber"], 4);
        let project = &state["sites"]["town"]["development"]["projects"]["host"];
        assert_eq!(project["labor_total"], 8);
        assert_eq!(project["guest_labor_total"], 6);
        assert_eq!(project["built_timber"], 4);
        assert_eq!(project["reserved_timber"], 0);
        assert_eq!(project["spent_uses"], 1);
        assert_eq!(state["sites"]["town"]["tool_uses"], 19);
        assert_eq!(state["frontier"]["parties"]["guest"]["tool_uses"], 7);
        assert_eq!(
            state["frontier"]["parties"]["guest"]["ledger"]["donated_housing_labor"],
            6
        );
        assert_eq!(state["people"], people);
        assert_eq!(
            state["admissions"]["records"]["admission/1"]["status"],
            "approved"
        );
        assert!(valid_record(
            &state,
            &state["admissions"]["records"]["admission/1"]
        ));
        graph["simulation_day"] = json!(3);
        assert!(quote(&state, &graph, "guest", 4).is_none());
    }
    #[test]
    fn expired_changed_host_roster_or_legacy_terms_never_authorize_work() {
        for mode in 0..9 {
            let (mut state, graph) = fixture();
            match mode {
                0 => state["admissions"]["records"]["admission/1"]["expires"] = json!(0),
                1 => {
                    state["admissions"]["records"]["admission/1"]["terms"]
                        .as_object_mut()
                        .unwrap()
                        .remove("housing_work");
                }
                2 => state["frontier"]["parties"]["guest"]["tool_uses"] = json!(0),
                3 => state["people"]["h0"]["location"] = json!("away"),
                4 => state["people"]["g1"]["location"] = json!("away"),
                5 => {
                    state["sites"]["town"]["development"]["projects"]["host"]["reserved_timber"] =
                        json!(0)
                }
                6 => {
                    state["admissions"]["records"]["admission/1"]["responses"]["host"]["choice"] =
                        json!("refuse")
                }
                7 => state["admissions"]["records"]["admission/1"]["status"] = json!("requested"),
                _ => state["frontier"]["parties"]["guest"]["travel"] = json!({"target":[1,0]}),
            }
            assert!(quote(&state, &graph, "guest", 1).is_none(), "mode {mode}");
        }
    }
    #[test]
    fn duplicate_conflicting_and_unskilled_work_cannot_spend_resources() {
        let (mut state, mut graph) = fixture();
        run(&mut state, &mut graph, 1);
        let before = state.clone();
        let g = graph.clone();
        execute(
            &mut state,
            &mut graph,
            "guest",
            &["g0".into(), "g1".into()],
            1,
            "build/1",
        );
        assert_eq!(state, before);
        assert_eq!(graph, g);
        for mode in 0..2 {
            let (mut state, mut graph) = fixture();
            let id = decision(&mut state, 1);
            if mode == 0 {
                residents::reserve_labor_in_state(
                    &mut state,
                    1,
                    "food",
                    "forage",
                    "guest",
                    &["g0".into()],
                );
            } else {
                state["people"]["g0"]["skills"]["building"] = json!(0);
            }
            let before = state.clone();
            execute(
                &mut state,
                &mut graph,
                "guest",
                &["g0".into(), "g1".into()],
                1,
                &id,
            );
            assert_eq!(state, before);
            assert_eq!(graph["sites"][0]["housing_capacity"], 2);
        }
    }
    #[test]
    fn reload_continuation_and_closed_invitation_keep_verifiable_work() {
        let (mut state, mut graph) = fixture();
        run(&mut state, &mut graph, 1);
        let (mut resumed, mut resumed_graph): (Value, Value) =
            serde_json::from_str(&serde_json::to_string(&(state.clone(), graph.clone())).unwrap())
                .unwrap();
        for day in 2..=3 {
            run(&mut state, &mut graph, day);
            run(&mut resumed, &mut resumed_graph, day);
        }
        assert_eq!(state, resumed);
        assert_eq!(graph, resumed_graph);
        state["admissions"]["records"]["admission/1"]["status"] = json!("expired");
        state["decisions"] = json!({});
        assert!(valid_record(
            &state,
            &state["admissions"]["records"]["admission/1"]
        ));
        for key in ["construction_labor", "own_tool_uses", "housing_after"] {
            let mut row = state["admissions"]["records"]["admission/1"].clone();
            row["housing_work"][0][key] = json!(999);
            assert!(!valid_record(&state, &row), "{key}");
        }
        for bad in [json!(123), json!({"labor":2.5})] {
            let mut row = state["admissions"]["records"]["admission/1"].clone();
            row["housing_work"][0]["project_before"] = bad;
            assert!(!valid_record(&state, &row));
        }
    }
}
