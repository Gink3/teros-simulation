//! Public-road route plans and bounded trip timing snapshots.
use serde_json::{json, Value};
use std::collections::BTreeSet;
const STEP: i64 = 7;
pub const MAX_PATH: usize = 32;
pub const MAX_ROUTE: usize = 128;
pub const MAX_REVISIONS: usize = 8;
fn i(v: &Value) -> i64 {
    crate::util::i(v)
}
fn s(v: &Value) -> &str {
    crate::util::s(v)
}
pub fn enabled(state: &Value, graph: &Value) -> bool {
    state["commerce"].get("routing").is_some()
        && (!graph.get("day_work").is_some() || i(&graph["day_work"]["version"]) >= 11)
}
pub fn path(graph: &Value, source: &str, target: &str) -> Vec<String> {
    if source == target {
        return vec![source.to_owned()];
    }
    let mut links: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for road in crate::util::array(&graph["roads"]) {
        if i(&road["condition"]) <= 0 {
            continue;
        }
        let a = s(&road["from"]).to_owned();
        let b = s(&road["to"]).to_owned();
        links.entry(a.clone()).or_default().push(b.clone());
        links.entry(b).or_default().push(a);
    }
    let mut queue = vec![source.to_owned()];
    let mut previous = std::collections::BTreeMap::from([(source.to_owned(), String::new())]);
    let mut cursor = 0;
    while cursor < queue.len() {
        let here = queue[cursor].clone();
        cursor += 1;
        let mut neighbors = links.get(&here).cloned().unwrap_or_default();
        neighbors.sort();
        for next in neighbors {
            if previous.contains_key(&next) {
                continue;
            }
            previous.insert(next.clone(), here.clone());
            if next == target {
                let mut result = vec![target.to_owned()];
                let mut node = target.to_owned();
                while node != source {
                    node = previous[&node].clone();
                    result.insert(0, node.clone());
                }
                return if result.len() <= MAX_PATH {
                    result
                } else {
                    vec![]
                };
            }
            queue.push(next);
        }
    }
    vec![]
}
pub fn edges(graph: &Value, nodes: &[String]) -> Vec<Value> {
    let mut result = Vec::new();
    for pair in nodes.windows(2) {
        let road = crate::util::array(&graph["roads"]).iter().find(|r| {
            ((s(&r["from"]) == pair[0] && s(&r["to"]) == pair[1])
                || (s(&r["from"]) == pair[1] && s(&r["to"]) == pair[0]))
                && i(&r["condition"]) > 0
        });
        let Some(r) = road else { return vec![] };
        result.push(json!({"id":r["id"],"from":pair[0],"to":pair[1],"condition":r["condition"]}));
    }
    result
}
pub fn plan(graph: &Value, home: &str, target: &str, travel: &Value) -> Value {
    freight_plan(graph, home, target, travel, &BTreeSet::new())
}

pub(super) fn freight_plan(
    graph: &Value,
    home: &str,
    target: &str,
    travel: &Value,
    crossings: &BTreeSet<String>,
) -> Value {
    let metric = s(&travel["model"]) == "metric";
    let outward = if metric {
        super::travel::path_with_crossings(graph, home, target, travel, crossings)
    } else {
        path(graph, home, target)
    };
    if outward.len() < 2 {
        return json!({});
    }
    let mut returning = outward.clone();
    returning.reverse();
    returning.remove(0);
    let mut route = outward.clone();
    route.extend(returning);
    if route.len() > MAX_ROUTE {
        return json!({});
    }
    let observed = if metric {
        super::travel::observations_with_crossings(graph, &outward, travel, crossings)
    } else {
        edges(graph, &outward)
    };
    let duration = if metric {
        observed.iter().map(|e| i(&e["days"])).sum()
    } else {
        (outward.len() as i64 - 1) * STEP
    };
    let mut result = json!({"version":if metric{2}else{1},"outward":outward,"route":route,"delivery_index":outward.len()-1,"rations":16.max(duration*2+2),"edges":observed});
    if metric {
        let mut legs = observed.clone();
        legs.extend(reversed(&observed));
        result["legs"] = Value::Array(legs);
        result["travel"] = travel.clone();
    }
    result
}
pub fn reversed(edges: &[Value]) -> Vec<Value> {
    let mut result = edges.to_vec();
    result.reverse();
    for edge in &mut result {
        let from = edge["from"].clone();
        edge["from"] = edge["to"].clone();
        edge["to"] = from;
    }
    result
}
pub fn delivery(trip: &Value) -> i64 {
    if trip.get("routing").is_none() {
        return 1;
    }
    let revisions = crate::util::array(&trip["routing"]["revisions"]);
    if let Some(last) = revisions.last() {
        i(&last["delivery_index"])
    } else {
        i(&trip["routing"]["plan"]["delivery_index"])
    }
}
pub fn rations(trip: &Value) -> i64 {
    if trip.get("routing").is_some() {
        i(&trip["routing"]["plan"]["rations"])
    } else {
        16
    }
}

pub fn leg_days(trip: &Value, index: usize) -> i64 {
    let revisions = crate::util::array(&trip["routing"]["revisions"]);
    let legs = revisions
        .last()
        .map(|v| crate::util::array(&v["legs"]))
        .unwrap_or_else(|| crate::util::array(&trip["routing"]["plan"]["legs"]));
    legs.get(index)
        .map(|leg| i(&leg["days"]).max(1))
        .unwrap_or(STEP)
}

fn current_legs(trip: &Value) -> Vec<Value> {
    crate::util::array(&trip["routing"]["revisions"])
        .last()
        .map(|v| crate::util::array(&v["legs"]).to_vec())
        .unwrap_or_else(|| crate::util::array(&trip["routing"]["plan"]["legs"]).to_vec())
}

pub fn propose_replan(state: &Value, graph: &Value, group_id: &str, day: i64) -> Value {
    freight_replan(state, graph, group_id, day, &BTreeSet::new())
}

pub(super) fn freight_replan(
    state: &Value,
    graph: &Value,
    group_id: &str,
    day: i64,
    crossings: &BTreeSet<String>,
) -> Value {
    if i(&graph["simulation_day"]) != day - 1 {
        return json!({});
    }
    let Some(group) = crate::util::find(&graph["groups"], group_id) else {
        return json!({});
    };
    let trip = &state["groups"][group_id]["commerce"];
    let revisions = crate::util::array(&trip["routing"]["revisions"]);
    if s(&group["kind"]) != "caravan"
        || s(&group["status"]) != "traveling"
        || trip["routing"].is_null()
        || !["outbound", "returning"].contains(&s(&trip["phase"]))
        || revisions.len() >= MAX_REVISIONS
    {
        return json!({});
    }
    let index = i(&group["route_index"]).max(0) as usize;
    let route = crate::util::array(&group["route"]);
    if index + 1 >= route.len() {
        return json!({});
    }
    let blocked = crate::util::array(&graph["roads"])
        .iter()
        .find(|r| {
            (s(&r["from"]) == s(&group["location"]) && s(&r["to"]) == s(&route[index + 1]))
                || (s(&r["to"]) == s(&group["location"]) && s(&r["from"]) == s(&route[index + 1]))
        })
        .cloned()
        .unwrap_or(json!({}));
    if !blocked.is_null()
        && !blocked.as_object().map_or(true, |m| m.is_empty())
        && i(&blocked["condition"]) > 0
    {
        return json!({});
    }
    let days = if s(&trip["routing"]["plan"]["travel"]["model"]) == "metric" {
        leg_days(trip, index)
    } else {
        7
    };
    if day - i(&group["last_step_day"]) < days {
        return json!({});
    }
    let goal = if s(&trip["phase"]) == "outbound" {
        s(&trip["target"])
    } else {
        s(&trip["home"])
    };
    let model = &trip["routing"]["plan"]["travel"];
    let onward = if model.is_object() && !model.as_object().unwrap().is_empty() {
        super::travel::path_with_crossings(graph, s(&group["location"]), goal, model, crossings)
    } else {
        path(graph, s(&group["location"]), goal)
    };
    if onward.len() < 2 {
        return json!({});
    }
    let target_index = delivery(trip).max(0) as usize;
    let tail = if s(&trip["phase"]) == "outbound" {
        route
            .iter()
            .skip(target_index + 1)
            .cloned()
            .collect::<Vec<_>>()
    } else {
        vec![]
    };
    let mut revised = route.iter().take(index + 1).cloned().collect::<Vec<_>>();
    revised.extend(onward.iter().skip(1).map(|v| json!(v)));
    revised.extend(tail);
    if revised.len() > MAX_ROUTE {
        return json!({});
    }
    let model_on = model.is_object() && !model.as_object().unwrap().is_empty();
    let edge_observations = if model_on {
        super::travel::observations_with_crossings(graph, &onward, model, crossings)
    } else {
        edges(graph, &onward)
    };
    let mut proof = json!({"prior_route":group["route"],"prior_delivery":target_index,"index":index,"path":onward,"edges":edge_observations,"route":revised,"delivery_index":if s(&trip["phase"])=="outbound"{index+onward.len()-1}else{target_index},"phase":trip["phase"],"previous_step_day":group["last_step_day"],"blocked_next":route[index+1]});
    if model_on {
        let old = current_legs(trip);
        let mut legs = old.into_iter().take(index).collect::<Vec<_>>();
        legs.extend(edge_observations.clone());
        if s(&trip["phase"]) == "outbound" {
            legs.extend(current_legs(trip).into_iter().skip(target_index));
        }
        proof["legs"] = json!(legs);
    }
    let workers =
        crate::residents::available_workers_in_state(state, group_id, day, "commerce_replan");
    let person = s(&trip["person_id"]);
    if !workers.iter().any(|v| v == person) {
        return json!({});
    }
    let action_id = format!(
        "{}/commerce/replan/{group_id}/day/{day}",
        s(&graph["world"])
    );
    json!({"kind":"commerce_replan","action_id":action_id,"day":day,"group":group_id,"workers":1,"eligible_workers":[person],"route_revision":proof,"expected":{"group":group,"revision_count":revisions.len(),"blocked":blocked}})
}

pub fn commit_replan(world: &mut Value, proposal: &Value) -> Result<Value, String> {
    let group_id = s(&proposal["group"]).to_owned();
    let day = i(&proposal["day"]);
    let fresh = freight_replan(
        &world["society"],
        &world["regional_graph"],
        &group_id,
        day,
        &crate::campaign::crossings::discounted_roads(world),
    );
    if fresh.as_object().map_or(true, |m| m.is_empty()) || !crate::util::same(&fresh, proposal) {
        return Ok(json!({"committed":false,"reason":"stale_inputs"}));
    }
    match crate::actions::claim(world, proposal) {
        Ok(()) => {}
        Err(e) if crate::actions::is_refusal(&e) => {
            return Ok(json!({"committed":false,"reason":e,"action_id":proposal["action_id"]}));
        }
        Err(e) => return Err(e),
    }
    let action_id = s(&proposal["action_id"]).to_owned();
    let person = s(&world["society"]["groups"][&group_id]["commerce"]["person_id"]).to_owned();
    let mut revision = proposal["route_revision"].clone();
    revision["day"] = json!(day);
    revision["decision"] = world["society"]["decisions"][&action_id].clone();
    world["society"]["groups"][&group_id]["commerce"]["routing"]["revisions"]
        .as_array_mut()
        .ok_or("missing routing revisions")?
        .push(revision.clone());
    let route = revision["route"].clone();
    let index = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .position(|g| s(&g["id"]) == group_id)
        .ok_or("missing caravan")?;
    world["regional_graph"]["groups"][index]["route"] = route;
    world["regional_graph"]["groups"][index]["last_step_day"] = json!(day);
    let location = s(&world["regional_graph"]["groups"][index]["location"]).to_owned();
    let chunk = crate::util::find(&world["regional_graph"]["sites"], &location)
        .map(|v| v["chunk"].clone())
        .unwrap_or(json!([]));
    let receipt = crate::history::record(
        world,
        "commerce",
        "route_replanned",
        &group_id,
        json!({"action_id":action_id,"person_id":person,"person_name":world["society"]["people"][&person]["name"],"revision":revision,"location":location,"cargo_unchanged":true,"payment_unchanged":true}),
        day,
        &format!("decision/{action_id}"),
        chunk,
    );
    crate::actions::complete(world, &action_id, receipt)?;
    Ok(json!({"committed":true,"receipt":receipt}))
}

pub fn validate(state: &Value, graph: &Value) -> Vec<String> {
    let c = &state["commerce"];
    if c.get("routing").is_none() {
        if i(&c["version"]) >= 2 {
            return vec!["Merchant society lost its original public routes".into()];
        }
        return vec![];
    }
    let r = &c["routing"];
    if i(&c["version"]) < 2
        || r.as_object().map_or(0, |o| o.len()) != 3
        || i(&r["version"]) != 1
        || i(&r["started_day"]) < 0
        || i(&r["started_day"]) > i(&graph["simulation_day"])
        || !r["source"].is_string()
    {
        return vec!["Invalid public routing policy".into()];
    }
    vec![]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn freight_takes_the_bridged_road_and_reduces_round_trip_rations_once() {
        let mut world = json!({"regional_graph":{"chunk_grid":[10,10],"roads":[
            {"id":"ab","from":"A","to":"B","condition":100,"path":[[1,1],[2,1],[3,1]]},
            {"id":"bd","from":"B","to":"D","condition":100,"path":[[3,1],[3,2],[3,3]]},
            {"id":"ac","from":"A","to":"C","condition":100,"path":[[1,1],[1,2],[1,3]]},
            {"id":"cd","from":"C","to":"D","condition":100,"path":[[1,3],[2,3],[3,3]]}
        ]},"adventure":{"ow":{"bridges":{
            "atlas@1,2":[{"axis":"y","start":[63,62],"length":3}],
            "A":[{"axis":"y","start":[64,110],"length":4}]
        }}}});
        let model = json!({"model":"metric","speed_m_day":24000,"cell_m":[48000,48000]});
        let ordinary = plan(&world["regional_graph"],"A","D",&model);
        assert_eq!(ordinary["outward"],json!(["A","B","D"]));
        assert_eq!(ordinary["rations"],18);
        let quote = |w: &Value| freight_plan(&w["regional_graph"], "A", "D", &model,
            &crate::campaign::crossings::discounted_roads(w));
        let fast = quote(&world);
        assert_eq!(fast["outward"],json!(["A","C","D"]));
        assert_eq!(fast["legs"][0]["days"],3);
        assert_eq!(fast["legs"][3]["bridge"]["saved_days"],1);
        assert_eq!(fast["rations"],16);
        world["regional_graph"]["roads"][2]["condition"] = json!(0);
        assert_eq!(quote(&world),ordinary);
    }

    #[test]
    fn legacy_path_is_sorted_shortest_edges_and_plan_is_round_trip() {
        let g = json!({"roads":[{"id":"1","from":"A","to":"B","condition":100},{"id":"2","from":"B","to":"D","condition":100},{"id":"3","from":"A","to":"C","condition":100},{"id":"4","from":"C","to":"D","condition":100}]});
        assert_eq!(path(&g, "A", "D"), vec!["A", "B", "D"]);
        let p = plan(&g, "A", "D", &json!({"model":"fixed_seven_days"}));
        assert_eq!(p["route"], json!(["A", "B", "D", "B", "A"]));
        assert_eq!(p["rations"], json!(30));
        assert_eq!(p["delivery_index"], 2);
    }

    #[test]
    fn blocked_caravan_road_quotes_a_named_alternative_route() {
        let state = json!({
            "people":{"p":{"id":"p","alive":true,"location":"g","born_day":-6000}},
            "groups":{"g":{"commerce":{
                "person_id":"p","home":"A","target":"C","phase":"outbound",
                "routing":{"revisions":[],"plan":{"version":1,"delivery_index":2,"travel":{}}}
            }}},
            "labor":{"day":-1}
        });
        let graph = json!({"world":"world","simulation_day":6,"roads":[
            {"id":"ab","from":"A","to":"B","condition":0},
            {"id":"bc","from":"B","to":"C","condition":100},
            {"id":"ad","from":"A","to":"D","condition":100},
            {"id":"dc","from":"D","to":"C","condition":100}
        ],"groups":[{"id":"g","kind":"caravan","status":"traveling","location":"A","destination":"C","route":["A","B","C","B","A"],"route_index":0,"last_step_day":0}]});
        assert_eq!(
            crate::residents::available_workers_in_state(&state, "g", 7, "commerce_replan"),
            vec!["p"]
        );
        assert_eq!(path(&graph, "A", "C"), vec!["A", "D", "C"]);
        let proposal = propose_replan(&state, &graph, "g", 7);
        assert_eq!(proposal["kind"], "commerce_replan");
        assert_eq!(proposal["eligible_workers"], json!(["p"]));
        assert_eq!(proposal["route_revision"]["path"], json!(["A", "D", "C"]));
        assert_eq!(
            proposal["route_revision"]["route"],
            json!(["A", "D", "C", "B", "A"])
        );
        assert_eq!(proposal["route_revision"]["delivery_index"], 2);
        assert_eq!(proposal["expected"]["blocked"]["id"], "ab");
    }
}
