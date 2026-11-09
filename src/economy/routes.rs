//! Public-road route plans and bounded trip timing snapshots.
use serde_json::{json, Value};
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
    let metric = s(&travel["model"]) == "metric";
    let outward = if metric {
        crate::economy::travel::path(graph, home, target, travel)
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
        crate::economy::travel::observations(graph, &outward, travel)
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
    fn legacy_path_is_sorted_shortest_edges_and_plan_is_round_trip() {
        let g = json!({"roads":[{"id":"1","from":"A","to":"B","condition":100},{"id":"2","from":"B","to":"D","condition":100},{"id":"3","from":"A","to":"C","condition":100},{"id":"4","from":"C","to":"D","condition":100}]});
        assert_eq!(path(&g, "A", "D"), vec!["A", "B", "D"]);
        let p = plan(&g, "A", "D", &json!({"model":"fixed_seven_days"}));
        assert_eq!(p["route"], json!(["A", "B", "D", "B", "A"]));
        assert_eq!(p["rations"], json!(30));
        assert_eq!(p["delivery_index"], 2);
    }
}
