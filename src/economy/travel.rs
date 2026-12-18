//! Metric route quoting for commerce and resident travel.
use serde_json::{json, Value};
use std::collections::BTreeSet;
const SPEED: i64 = 24_000;
const MAX_PATH: usize = 32;
fn i(v: &Value) -> i64 {
    crate::util::i(v)
}
fn s(v: &Value) -> &str {
    crate::util::s(v)
}
pub fn policy(plan: &Value, day: i64, legacy: bool) -> Value {
    let c = &plan["climate"];
    let grid = &plan["chunk_grid"];
    let metric = !legacy
        && ["width_km", "height_km", "latitude_north", "latitude_south"]
            .iter()
            .all(|k| c.get(k).is_some());
    let cell = if metric {
        vec![
            ((c["width_km"].as_f64().unwrap_or(0.0) * 1000.0 / i(&grid[0]).max(1) as f64).round()
                as i64)
                .max(1),
            ((c["height_km"].as_f64().unwrap_or(0.0) * 1000.0 / i(&grid[1]).max(1) as f64).round()
                as i64)
                .max(1),
        ]
    } else {
        vec![0, 0]
    };
    json!({"version":1,"started_day":day,"model":if metric{"metric"}else{"fixed_seven_days"},"cell_m":cell,"north_mdeg":if metric{(c["latitude_north"].as_f64().unwrap_or(0.0)*1000.0).round() as i64}else{0},"south_mdeg":if metric{(c["latitude_south"].as_f64().unwrap_or(0.0)*1000.0).round() as i64}else{0},"speed_m_day":if metric{SPEED}else{0},"source":if metric{"saved atlas dimensions; public road paths"}else{"declared legacy fixed-step travel"}})
}
pub fn enabled(state: &Value, graph: &Value) -> bool {
    s(&state["commerce"]["travel_policy"]["model"]) == "metric"
        && (!graph.get("day_work").is_some() || i(&graph["day_work"]["version"]) >= 13)
}
pub fn distance(road: &Value, model: &Value, height: i64) -> i64 {
    let path = crate::util::array(&road["path"]);
    let mut result = 0;
    for pair in path.windows(2) {
        let a = &pair[0];
        let b = &pair[1];
        if i(&a[0]) == i(&b[0]) {
            result += i(&model["cell_m"][1]);
        } else {
            let latitude = model["north_mdeg"].as_f64().unwrap_or(0.0)
                + (model["south_mdeg"].as_f64().unwrap_or(0.0)
                    - model["north_mdeg"].as_f64().unwrap_or(0.0))
                    * (i(&a[1]) as f64 + 0.5)
                    / height.max(1) as f64;
            let dx = i(&model["cell_m"][0]) as f64 * ((latitude / 1000.0).to_radians().cos());
            result += (dx.round() as i64).max(1);
        }
    }
    result
}
pub fn days(metres: i64, condition: i64, model: &Value) -> i64 {
    let speed = i(&model["speed_m_day"]).max(1);
    ((((metres * (200 - condition)) as f64) / (100.0 * speed as f64)).ceil() as i64).max(1)
}
pub fn path(graph: &Value, home: &str, target: &str, model: &Value) -> Vec<String> {
    path_with_crossings(graph, home, target, model, &BTreeSet::new())
}

pub(super) fn path_with_crossings(
    graph: &Value,
    home: &str,
    target: &str,
    model: &Value,
    crossings: &BTreeSet<String>,
) -> Vec<String> {
    let mut links: std::collections::BTreeMap<String, Vec<(String, i64)>> = Default::default();
    for road in crate::util::array(&graph["roads"]) {
        let condition = i(&road["condition"]);
        if condition <= 0 {
            continue;
        }
        let a = s(&road["from"]).to_owned();
        let b = s(&road["to"]).to_owned();
        let cost = days(
            distance(road, model, i(&graph["chunk_grid"][1])),
            condition,
            model,
        );
        let cost = (cost - i64::from(crossings.contains(s(&road["id"])))).max(1);
        links.entry(a.clone()).or_default().push((b.clone(), cost));
        links.entry(b).or_default().push((a, cost));
    }
    let mut costs = std::collections::BTreeMap::from([(home.to_owned(), 0i64)]);
    let mut prev = std::collections::BTreeMap::new();
    let mut pending = vec![home.to_owned()];
    let mut settled = std::collections::BTreeSet::new();
    while !pending.is_empty() {
        pending.sort_by(|a, b| costs[a].cmp(&costs[b]).then(a.cmp(b)));
        let here = pending.remove(0);
        if !settled.insert(here.clone()) {
            continue;
        }
        if here == target {
            let mut route = vec![here.clone()];
            while route[0] != home {
                let Some(parent) = prev.get(&route[0]).cloned() else {
                    return vec![];
                };
                route.insert(0, parent);
                if route.len() > MAX_PATH {
                    return vec![];
                }
            }
            return route;
        }
        let mut neighbors = links.get(&here).cloned().unwrap_or_default();
        neighbors.sort_by(|a, b| a.0.cmp(&b.0));
        for (to, cost) in neighbors {
            if settled.contains(&to) {
                continue;
            }
            let next = costs[&here] + cost;
            if costs.get(&to).map_or(true, |old| next < *old) {
                costs.insert(to.clone(), next);
                prev.insert(to.clone(), here.clone());
                pending.push(to);
            }
        }
    }
    vec![]
}
pub fn observations(graph: &Value, route: &[String], model: &Value) -> Vec<Value> {
    observations_with_crossings(graph, route, model, &BTreeSet::new())
}

pub(super) fn observations_with_crossings(
    graph: &Value,
    route: &[String],
    model: &Value,
    crossings: &BTreeSet<String>,
) -> Vec<Value> {
    let mut result = Vec::new();
    for pair in route.windows(2) {
        let mut options = crate::util::array(&graph["roads"])
            .iter()
            .filter(|r| {
                (s(&r["from"]) == pair[0] && s(&r["to"]) == pair[1])
                    || (s(&r["to"]) == pair[0] && s(&r["from"]) == pair[1])
            })
            .map(|road| {
                let metres = distance(road, model, i(&graph["chunk_grid"][1]));
                let base = days(metres, i(&road["condition"]), model);
                let served = crossings.contains(s(&road["id"]));
                let days = (base - i64::from(served)).max(1);
                (road, metres, base, served, days)
            });
        // Preserve historical quotes for vanilla journeys. With player
        // bridges, use the same open link and tie break as the campaign map.
        let selected = if crossings.is_empty() {
            options.next()
        } else {
            options
                .filter(|(r, ..)| i(&r["condition"]) > 0)
                .min_by_key(|(_, _, base, served, d)| (*d, !*served, *base))
        };
        if let Some((road, metres, base, served, d)) = selected {
            let mut row = json!({"id":road["id"],"from":pair[0],"to":pair[1],"condition":road["condition"],"metres":metres,"days":d});
            if served {
                row["bridge"] = json!({"base_days":base,"saved_days":base-d});
            }
            result.push(row);
        }
    }
    result
}

pub fn validate(state: &Value, graph: &Value) -> Vec<String> {
    let c = &state["commerce"];
    if c.get("travel_policy").is_none() {
        if i(&c["version"]) >= 3 {
            return vec!["Commercial society lost its original distance policy".into()];
        }
        return vec![];
    }
    let m = &c["travel_policy"];
    if i(&c["version"]) != 3
        || m.as_object().map_or(0, |o| o.len()) != 8
        || i(&m["version"]) != 1
        || i(&m["started_day"]) < 0
        || i(&m["started_day"]) > i(&graph["simulation_day"])
        || !["metric", "fixed_seven_days"].contains(&s(&m["model"]))
        || !m["cell_m"].is_array()
        || crate::util::array(&m["cell_m"]).len() != 2
        || !m["source"].is_string()
    {
        return vec!["Invalid merchant travel policy".into()];
    }
    if s(&m["model"]) == "fixed_seven_days" {
        if crate::util::array(&m["cell_m"]).iter().any(|n| i(n) != 0)
            || i(&m["north_mdeg"]) != 0
            || i(&m["south_mdeg"]) != 0
            || i(&m["speed_m_day"]) != 0
        {
            return vec!["Invalid legacy travel policy".into()];
        }
    } else {
        if i(&m["speed_m_day"]) != SPEED
            || !crate::util::whole(&m["north_mdeg"], -90_000, 90_000)
            || !crate::util::whole(&m["south_mdeg"], -90_000, i(&m["north_mdeg"]))
            || crate::util::array(&m["cell_m"])
                .iter()
                .any(|n| !crate::util::whole(n, 1, 50_000_000))
        {
            return vec!["Invalid travel calibration".into()];
        }
    }
    vec![]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metric_distance_and_condition_quote_match_policy() {
        let m = json!({"cell_m":[10000,12000],"north_mdeg":50000,"south_mdeg":30000,"speed_m_day":24000});
        let road = json!({"path":[[0,0],[1,0],[1,1]]});
        assert_eq!(distance(&road, &m, 10), 18_561);
        assert_eq!(days(24_000, 100, &m), 1);
        assert_eq!(days(24_000, 50, &m), 2);
    }
    #[test]
    fn routes_use_shortest_travel_days_and_sorted_ties() {
        let m = json!({"cell_m":[1000,1000],"north_mdeg":0,"south_mdeg":0,"speed_m_day":24000});
        let g = json!({"chunk_grid":[4,4],"roads":[{"id":"a","from":"A","to":"B","condition":100,"path":[[0,0],[1,0]]},{"id":"b","from":"B","to":"D","condition":100,"path":[[1,0],[2,0]]},{"id":"c","from":"A","to":"C","condition":100,"path":[[0,0],[0,1]]},{"id":"d","from":"C","to":"D","condition":100,"path":[[0,1],[2,1]]}]});
        assert_eq!(path(&g, "A", "D", &m), vec!["A", "B", "D"]);
    }
}
