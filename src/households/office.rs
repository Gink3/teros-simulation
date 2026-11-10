//! Shared municipal office evidence; elections, battles and succession remain distinct.
use crate::{
    residents,
    util::{i, s},
};
use serde_json::{json, Value};
pub fn ids(v: &Value) -> Vec<String> {
    v.as_object()
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect()
}
pub fn site<'a>(graph: &'a Value, id: &str) -> Option<&'a Value> {
    graph["sites"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| s(&v["id"]) == id)
}
pub fn base(state: &Value, graph: &Value, person: &str, day: i64, purpose: &str) -> Value {
    if !state["institutions"].is_object()
        || !state["organizations"].is_object()
        || !state["politics"].is_object()
        || i(&graph["simulation_day"]) != day - 1
    {
        return json!({});
    }
    let p = &state["people"][person];
    let location = s(&p["location"]);
    let physical = graph["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|g| s(&g["id"]) == location)
        .map(|g| s(&g["location"]))
        .unwrap_or(location);
    let Some(town) = site(graph, physical) else {
        return json!({});
    };
    if p["alive"] != true
        || day - i(&p["born_day"]) < 18 * 365
        || town["kind"] != "settlement"
        || ["abandoned", "ruined"].contains(&s(&town["status"]))
        || home(state, graph, p) != physical
        || !residents::available_workers_in_state(state, location, day, purpose)
            .contains(&person.to_owned())
    {
        return json!({});
    }
    json!({"day":day,"site":location,"place":physical,"person_id":person,"workers":1,"eligible_workers":[person],"expected_person":{"preferences":residents::politics::preferences(state,person),"weights":p["weights"],"memberships":residents::organizations::memberships(state,person)}})
}
pub fn home<'a>(state: &'a Value, graph: &'a Value, person: &'a Value) -> &'a str {
    let location = s(&person["location"]);
    if site(graph, location).is_some_and(|v| v["kind"] == "settlement") {
        return location;
    }
    let party = &state["frontier"]["parties"][s(&person["household_id"])];
    if party["status"] == "established" {
        return s(&party["settlement_id"]);
    }
    graph["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| s(&v["id"]) == location)
        .map(|v| s(&v["source"]))
        .unwrap_or("")
}
pub fn signature(state: &Value, p: &Value, choice: &str) -> Value {
    json!({"person_id":p["person_id"],"person_name":state["people"][s(&p["person_id"])]["name"],"day":p["day"],"choice":choice,"decision_id":p["action_id"],"decision":state["decisions"][s(&p["action_id"])]})
}
pub fn record(
    world: &mut Value,
    p: &Value,
    kind: &str,
    subject: &str,
    mut data: Value,
) -> Result<Value, String> {
    let action = s(&p["action_id"]);
    data["action_id"] = json!(action);
    let chunk = site(&world["regional_graph"], s(&p["place"]))
        .map(|v| v["chunk"].clone())
        .unwrap_or(json!([]));
    let receipt = crate::history::record(
        world,
        "government",
        kind,
        subject,
        data,
        i(&p["day"]),
        &format!("decision/{action}"),
        chunk,
    );
    crate::actions::complete(world, action, receipt)?;
    Ok(json!({"committed":true,"receipt":receipt}))
}
