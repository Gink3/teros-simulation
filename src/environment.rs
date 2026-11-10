//! Finite renewable resources, structural weathering and physical road upkeep.
use crate::{
    actions, history,
    util::{array, find, find_mut, i, s, same},
    Result,
};
use serde_json::{json, Value};
fn nonempty(v: &Value) -> bool {
    v.as_object().map_or(false, |m| !m.is_empty())
}
fn fail(reason: &str) -> Value {
    json!({"committed":false,"reason":reason})
}
pub fn propose_resource_regrowth(resource: &Value, graph_day: i64, day: i64, world: &str) -> Value {
    if day != graph_day + 1 || resource["kind"] != "resource" || resource["renewable"] != true {
        return json!({});
    }
    let remaining = resource.get("remaining").map(i).unwrap_or(-1);
    let capacity = resource.get("capacity").map(i).unwrap_or(-1);
    let rate = resource.get("renewal_rate").map(i).unwrap_or(-1);
    let last = resource.get("renewal_last_day").map(i).unwrap_or(-1);
    if remaining < 0
        || capacity < remaining
        || rate <= 0
        || last < 0
        || last > graph_day
        || day - last < 30
    {
        return json!({});
    }
    let periods = (day - last) / 30;
    let quantity = (capacity - remaining).min(rate * periods);
    json!({"kind":"resource_regrowth","action_id":format!("{world}/regional/resource-regrowth/{}/day/{day}",s(&resource["id"])),"day":day,"resource":resource["id"],"periods":periods,"quantity":quantity,"expected":{"remaining":remaining,"capacity":capacity,"renewable":true,"rate":rate,"last_day":last},"state_after":{"remaining":remaining+quantity,"last_day":last+periods*30}})
}
pub fn commit_resource_regrowth(world: &mut Value, p: &Value) -> Result<Value> {
    if p["kind"] != "resource_regrowth" {
        return Ok(fail("invalid_proposal"));
    }
    let day = i(&p["day"]);
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Ok(fail("stale_frontier"));
    }
    let id = s(&p["resource"]).to_owned();
    let Some(resource) = find(&world["regional_graph"]["sites"], &id) else {
        return Ok(fail("missing_participant"));
    };
    let current =
        propose_resource_regrowth(resource, day - 1, day, s(&world["regional_graph"]["world"]));
    if !nonempty(&current) || !same(&current, p) {
        return Ok(fail("stale_inputs"));
    }
    if let Err(reason) = actions::claim(world, p) {
        return Ok(fail(&reason));
    }
    let resource = find_mut(&mut world["regional_graph"]["sites"], &id)
        .ok_or("Resource disappeared after claim")?;
    let before = i(&resource["remaining"]);
    resource["remaining"] = p["state_after"]["remaining"].clone();
    resource["renewal_last_day"] = p["state_after"]["last_day"].clone();
    let data = json!({"action_id":p["action_id"],"resource":resource["resource"],"quantity":p["quantity"],"periods":p["periods"],"source":"forest regrowth","sink":"finite resource capacity","before":before,"after":resource["remaining"],"capacity":resource["capacity"]});
    let chunk = resource["chunk"].clone();
    let remaining = resource["remaining"].clone();
    let receipt = if i(&p["quantity"]) > 0 {
        history::record(
            world,
            "resource",
            "regrowth",
            &id,
            data,
            day,
            &format!("regional_calendar/day/{day}"),
            chunk,
        )
    } else {
        0
    };
    actions::complete(world, s(&p["action_id"]), receipt)?;
    Ok(
        json!({"committed":true,"action_id":p["action_id"],"receipt":receipt,"quantity":p["quantity"],"remaining":remaining}),
    )
}
pub fn propose_ruin_weathering(site: &Value, graph_day: i64, day: i64, world: &str) -> Value {
    if day != graph_day + 1 || site["kind"] != "settlement" || site["status"] != "ruined" {
        return json!({});
    }
    let last = site.get("last_ruin_decay_day").map(i).unwrap_or(day);
    if day - last < 90 {
        return json!({});
    }
    json!({"kind":"ruin_weathering","action_id":format!("{world}/regional/ruin-weathering/{}/day/{day}",s(&site["id"])),"day":day,"site":site["id"],"condition_after":(i(&site["condition"])-1).max(0),"expected":{"status":site["status"],"condition":i(&site["condition"]),"last_ruin_decay_day":last,"ruin_since_day":site.get("ruin_since_day").map(i).unwrap_or(-1),"ruin_event_id":i(&site["ruin_event_id"])}})
}
pub fn commit_ruin_weathering(world: &mut Value, p: &Value) -> Result<Value> {
    if p["kind"] != "ruin_weathering" {
        return Ok(fail("invalid_proposal"));
    }
    let day = i(&p["day"]);
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Ok(fail("stale_frontier"));
    }
    let id = s(&p["site"]).to_owned();
    let Some(site) = find(&world["regional_graph"]["sites"], &id) else {
        return Ok(fail("missing_site"));
    };
    let current = propose_ruin_weathering(site, day - 1, day, s(&world["regional_graph"]["world"]));
    if !nonempty(&current) || !same(&current, p) {
        return Ok(fail("stale_inputs"));
    }
    if let Err(reason) = actions::claim(world, p) {
        return Ok(fail(&reason));
    }
    let site = find_mut(&mut world["regional_graph"]["sites"], &id)
        .ok_or("Ruin disappeared after claim")?;
    let before = i(&site["condition"]);
    let after = i(&p["condition_after"]);
    site["condition"] = json!(after);
    site["last_ruin_decay_day"] = json!(day);
    let chunk = site.get("chunk").cloned().unwrap_or(json!([]));
    let cause = if i(&site["ruin_event_id"]) > 0 {
        format!("history/{}", i(&site["ruin_event_id"]))
    } else {
        format!(
            "regional_calendar/day/{}",
            site.get("ruin_since_day").map(i).unwrap_or(-1)
        )
    };
    let receipt = if before != after {
        history::record(
            world,
            "ruin",
            "weathering",
            &id,
            json!({"action_id":p["action_id"],"condition_before":before,"condition_after":after,"quantity":before-after,"source":"weather exposure","sink":"structural decay"}),
            day,
            &cause,
            chunk,
        )
    } else {
        0
    };
    actions::complete(world, s(&p["action_id"]), receipt)?;
    Ok(
        json!({"committed":true,"action_id":p["action_id"],"receipt":receipt,"condition_before":before,"condition_after":after}),
    )
}
pub fn run_stage(world: &mut Value, stage: &str, day: i64) -> Result<()> {
    let ids: Vec<String> = array(&world["regional_graph"]["sites"])
        .iter()
        .map(|v| s(&v["id"]).into())
        .collect();
    match stage {
        "resource_renewal" => {
            for id in ids {
                let p = propose_resource_regrowth(
                    find(&world["regional_graph"]["sites"], &id).unwrap(),
                    day - 1,
                    day,
                    s(&world["regional_graph"]["world"]),
                );
                if nonempty(&p) {
                    commit_resource_regrowth(world, &p)?;
                }
            }
        }
        "ruin_weathering" => {
            for id in ids {
                let p = propose_ruin_weathering(
                    find(&world["regional_graph"]["sites"], &id).unwrap(),
                    day - 1,
                    day,
                    s(&world["regional_graph"]["world"]),
                );
                if nonempty(&p) {
                    commit_ruin_weathering(world, &p)?;
                }
            }
        }
        "roads" => advance_roads(world, day)?,
        _ => {}
    }
    Ok(())
}

fn active_population(site: &Value) -> i64 {
    if site["kind"] != "settlement" || ["abandoned", "ruined"].contains(&s(&site["status"])) {
        0
    } else {
        i(&site["population"]).max(0)
    }
}
fn pair(a: &str, b: &str) -> String {
    if a < b {
        format!("{a}|{b}")
    } else {
        format!("{b}|{a}")
    }
}
fn road_demand(a: &Value, b: &Value) -> i64 {
    let population = active_population(a) + active_population(b);
    if population <= 0 {
        return 0;
    }
    if [a, b]
        .iter()
        .any(|v| v["kind"] == "resource" && i(&v["remaining"]) <= 0)
    {
        return 0;
    }
    let mut demand = (population + 19) / 20;
    for site in [a, b] {
        if site["kind"] == "settlement" && i(&site["food_reserve"]) < i(&site["population"]) * 30 {
            demand += 1;
        }
    }
    demand.clamp(0, 1_000_000)
}
pub fn propose_road_activity(
    graph: &Value,
    road: &Value,
    graph_day: i64,
    day: i64,
    world: &str,
) -> Value {
    if day != graph_day + 1 || day % 30 != 0 || !nonempty(road) {
        return json!({});
    }
    let (Some(a), Some(b)) = (
        find(&graph["sites"], s(&road["from"])),
        find(&graph["sites"], s(&road["to"])),
    ) else {
        return json!({});
    };
    let traffic = i(&road["activity_window"]);
    let group_traffic = i(&road["group_traffic_window"]);
    let before = i(&road["condition"]);
    let wear = if traffic > 0 { 1 } else { 4 };
    let receipts = road
        .get("group_travel_receipts_window")
        .cloned()
        .unwrap_or(json!([]));
    json!({"kind":"road_activity","action_id":format!("{world}/regional/road-activity/{}/day/{day}",s(&road["id"])),"day":day,"road":road["id"],"traffic":traffic,"group_traffic":group_traffic,"condition_after":(before-wear).max(0),"wear":wear,"from_population":active_population(a),"to_population":active_population(b),"group_travel_receipts":receipts,"expected":{"from":road["from"],"to":road["to"],"condition":before,"activity_window":traffic,"group_traffic_window":group_traffic,"group_travel_receipts_window":receipts,"traffic":i(&road["traffic"]),"group_traffic":i(&road["group_traffic"])}})
}
pub fn propose_road_activity_accumulation(
    graph: &Value,
    group_traffic: &Value,
    history: &Value,
    graph_day: i64,
    day: i64,
    world: &str,
) -> Value {
    use std::collections::{BTreeMap, BTreeSet};
    if day != graph_day + 1 || !group_traffic.is_object() {
        return json!({});
    }
    let prefix = format!("{world}/regional/group-travel/");
    let suffix = format!("/day/{day}");
    let mut travel_actions = BTreeMap::new();
    if let Some(actions) = graph["committed_actions"].as_object() {
        for (action, receipt) in actions {
            if action.starts_with(&prefix)
                && action.ends_with(&suffix)
                && crate::util::whole(receipt, 1, 9_000_000_000_000_000)
            {
                travel_actions.insert(i(receipt), action.as_str());
            }
        }
    }
    let mut seen = BTreeSet::new();
    for (pair_key, flow) in group_traffic.as_object().unwrap() {
        let mut total = 0;
        let mut all_present = true;
        for receipt in array(&flow["receipts"]) {
            let Some(raw) = s(receipt).strip_prefix("history/") else {
                return json!({});
            };
            let Ok(event_id) = raw.parse::<i64>() else {
                return json!({});
            };
            if event_id <= 0 || !seen.insert(event_id) {
                return json!({});
            }
            let Some(action) = travel_actions.get(&event_id) else {
                return json!({});
            };
            let group_id = &action[prefix.len()..action.len() - suffix.len()];
            let Some(group) = find(&graph["groups"], group_id) else {
                return json!({});
            };
            let route = array(&group["route"]);
            let index = i(&group["route_index"]);
            if i(&group["last_step_day"]) != day
                || index <= 0
                || index as usize >= route.len()
                || s(&route[index as usize]) != s(&group["location"])
            {
                return json!({});
            }
            if pair(s(&route[index as usize - 1]), s(&group["location"])) != *pair_key {
                return json!({});
            }
            if let Some(event) = array(&history["events"])
                .iter()
                .find(|e| i(&e["id"]) == event_id)
            {
                if i(&event["at"]) != day * crate::DAY
                    || event["domain"] != "group"
                    || event["kind"] != "travel"
                    || s(&event["data"]["action_id"]) != *action
                    || i(&event["data"]["population"]) <= 0
                {
                    return json!({});
                }
                total += i(&event["data"]["population"]);
            } else {
                all_present = false;
            }
        }
        let n = flow.get("population").map(i).unwrap_or(-1);
        if n <= 0 || n < array(&flow["receipts"]).len() as i64 || (all_present && total != n) {
            return json!({});
        }
    }
    let mut roads: Vec<_> = array(&graph["roads"]).iter().collect();
    roads.sort_by(|a, b| s(&a["id"]).cmp(s(&b["id"])));
    let mut rows = vec![];
    let mut matched = BTreeSet::new();
    for road in roads {
        let (Some(a), Some(b)) = (
            find(&graph["sites"], s(&road["from"])),
            find(&graph["sites"], s(&road["to"])),
        ) else {
            return json!({});
        };
        let key = pair(s(&road["from"]), s(&road["to"]));
        matched.insert(key.clone());
        let flow = &group_traffic[&key];
        let open = i(&road["condition"]) > 0;
        let group_flow = if open { i(&flow["population"]) } else { 0 };
        let demand = if open { road_demand(a, b) } else { 0 };
        let old_receipts = road
            .get("group_travel_receipts_window")
            .cloned()
            .unwrap_or(json!([]));
        let mut next_receipts = array(&old_receipts).to_vec();
        if open {
            for receipt in array(&flow["receipts"]) {
                if next_receipts.len() >= 2048 {
                    break;
                }
                next_receipts.push(json!(s(receipt)));
            }
        }
        let old_activity = i(&road["activity_window"]);
        let old_group = i(&road["group_traffic_window"]);
        let next_activity = (old_activity + demand + group_flow).min(1_000_000);
        let next_group = (old_group + group_flow).min(1_000_000);
        if next_activity == old_activity
            && next_group == old_group
            && same(&json!(next_receipts), &old_receipts)
        {
            continue;
        }
        rows.push(json!({"road":road["id"],"expected":{"from":road["from"],"to":road["to"],"condition":i(&road["condition"]),"activity_window":old_activity,"group_traffic_window":old_group,"group_travel_receipts_window":old_receipts},"state_after":{"activity_window":next_activity,"group_traffic_window":next_group,"group_travel_receipts_window":next_receipts}}));
    }
    for key in group_traffic.as_object().unwrap().keys() {
        if !matched.contains(key)
            || !array(&graph["roads"]).iter().any(|road| {
                i(&road["condition"]) > 0 && pair(s(&road["from"]), s(&road["to"])) == *key
            })
        {
            return json!({});
        }
    }
    if rows.is_empty() {
        json!({})
    } else {
        json!({"kind":"road_activity_accumulation","action_id":format!("{world}/regional/road-daily-activity/day/{day}"),"day":day,"group_traffic":group_traffic,"roads":rows})
    }
}
pub fn commit_road_activity_accumulation(world: &mut Value, p: &Value) -> Result<Value> {
    if p["kind"] != "road_activity_accumulation" {
        return Ok(fail("invalid_proposal"));
    }
    let day = i(&p["day"]);
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Ok(fail("stale_frontier"));
    }
    let current = propose_road_activity_accumulation(
        &world["regional_graph"],
        &p["group_traffic"],
        &world["setting_history"],
        day - 1,
        day,
        s(&world["regional_graph"]["world"]),
    );
    if !nonempty(&current) || !same(&current, p) {
        return Ok(fail("stale_inputs"));
    }
    if let Err(reason) = actions::claim(world, p) {
        return Ok(fail(&reason));
    }
    for row in array(&p["roads"]) {
        let road = find_mut(&mut world["regional_graph"]["roads"], s(&row["road"]))
            .ok_or("Road disappeared after claim")?;
        if let Some(after) = row["state_after"].as_object() {
            for (k, v) in after {
                road[k] = v.clone();
            }
        }
    }
    actions::complete(world, s(&p["action_id"]), 0)?;
    Ok(
        json!({"committed":true,"action_id":p["action_id"],"receipt":0,"roads_updated":array(&p["roads"]).len()}),
    )
}
pub fn commit_road_activity(world: &mut Value, p: &Value) -> Result<Value> {
    if p["kind"] != "road_activity" {
        return Ok(fail("invalid_proposal"));
    }
    let day = i(&p["day"]);
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Ok(fail("stale_frontier"));
    }
    let id = s(&p["road"]).to_owned();
    let Some(road) = find(&world["regional_graph"]["roads"], &id) else {
        return Ok(fail("missing_road"));
    };
    let current = propose_road_activity(
        &world["regional_graph"],
        road,
        day - 1,
        day,
        s(&world["regional_graph"]["world"]),
    );
    if !nonempty(&current) || !same(&current, p) {
        return Ok(fail("stale_inputs"));
    }
    if let Err(reason) = actions::claim(world, p) {
        return Ok(fail(&reason));
    }
    let road = find_mut(&mut world["regional_graph"]["roads"], &id).ok_or("Road disappeared")?;
    let before = i(&road["condition"]);
    let after = i(&p["condition_after"]);
    road["traffic"] = p["traffic"].clone();
    road["group_traffic"] = p["group_traffic"].clone();
    road["condition"] = json!(after);
    road["activity_window"] = json!(0);
    road["group_traffic_window"] = json!(0);
    road["group_travel_receipts_window"] = json!([]);
    let data = json!({"action_id":p["action_id"],"road":id,"traffic":p["traffic"],"group_traffic":p["group_traffic"],"population_proxy_traffic":i(&p["traffic"])-i(&p["group_traffic"]),"group_travel_receipts":p["group_travel_receipts"],"from":road["from"],"to":road["to"],"from_population":p["from_population"],"to_population":p["to_population"],"condition_before":before,"wear":p["wear"],"condition_after_wear":after,"source":"population pressure and recorded regional travel","sink":"road wear"});
    let event = history::record(
        world,
        "road",
        "activity",
        &id,
        data,
        day,
        &format!("regional_calendar/day/{day}"),
        json!([]),
    );
    let cause = format!("history/{event}");
    if before > 0 && after == 0 {
        history::record(
            world,
            "road",
            "closed",
            &id,
            json!({"action_id":p["action_id"],"road":id,"condition":0,"traffic":p["traffic"]}),
            day,
            &cause,
            json!([]),
        );
    } else if before != after {
        history::record(
            world,
            "road",
            "condition_changed",
            &id,
            json!({"action_id":p["action_id"],"road":id,"from":before,"to":after,"traffic":p["traffic"],"maintained":false}),
            day,
            &cause,
            json!([]),
        );
    }
    actions::complete(world, s(&p["action_id"]), event)?;
    Ok(
        json!({"committed":true,"action_id":p["action_id"],"receipt":event,"traffic":p["traffic"],"group_traffic":p["group_traffic"],"condition_before":before,"condition_after":after,"cause":cause}),
    )
}

pub fn propose_road_maintenance(
    road: &Value,
    timber: &Value,
    labor: &Value,
    owner: &str,
    cost: i64,
    graph_day: i64,
    day: i64,
    world: &str,
    cause: &str,
    data: &Value,
) -> Value {
    if day != graph_day + 1
        || !nonempty(road)
        || !nonempty(timber)
        || cost <= 0
        || owner.is_empty()
        || i(&road["condition"]) >= 100
        || i(&road["traffic"]) <= 0
        || timber["kind"] != "resource"
        || timber["resource"] != "timber"
        || i(&timber["remaining"]) < cost
        || i(&labor[owner]) < cost
    {
        return json!({});
    }
    json!({"kind":"road_maintenance","action_id":format!("{world}/regional/road-maintenance/{}/day/{day}",s(&road["id"])),"day":day,"road":road["id"],"timber":timber["id"],"labor_owner":owner,"cost":cost,"cause":cause,"receipt_data":data,"expected":{"condition":i(&road["condition"]),"last_maintained_day":i(&road["last_maintained_day"]),"timber_remaining":i(&timber["remaining"]),"labor_remaining":labor[owner]}})
}
pub fn commit_road_maintenance(world: &mut Value, labor: &mut Value, p: &Value) -> Result<Value> {
    if p["kind"] != "road_maintenance" {
        return Ok(fail("invalid_proposal"));
    }
    let day = i(&p["day"]);
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Ok(fail("stale_frontier"));
    }
    let id = s(&p["road"]).to_owned();
    let timber_id = s(&p["timber"]).to_owned();
    let owner = s(&p["labor_owner"]).to_owned();
    let (Some(road), Some(timber)) = (
        find(&world["regional_graph"]["roads"], &id),
        find(&world["regional_graph"]["sites"], &timber_id),
    ) else {
        return Ok(fail("missing_participant"));
    };
    let quote = propose_road_maintenance(
        road,
        timber,
        labor,
        &owner,
        i(&p["cost"]),
        day - 1,
        day,
        s(&world["regional_graph"]["world"]),
        s(&p["cause"]),
        &p["receipt_data"],
    );
    if !nonempty(&quote)
        || quote["action_id"] != p["action_id"]
        || !same(&quote["expected"], &p["expected"])
    {
        return Ok(fail("stale_inputs"));
    }
    if let Err(reason) = actions::claim(world, p) {
        return Ok(fail(&reason));
    }
    let road = find_mut(&mut world["regional_graph"]["roads"], &id).ok_or("Road disappeared")?;
    let before = i(&road["condition"]);
    let after = (before + 2).min(100);
    road["condition"] = json!(after);
    road["last_maintained_day"] = json!(day);
    let quantity = i(&p["cost"]);
    let timber = find_mut(&mut world["regional_graph"]["sites"], &timber_id)
        .ok_or("Timber source disappeared")?;
    timber["remaining"] = json!(i(&timber["remaining"]) - quantity);
    let controller = s(&timber["controller"]).to_owned();
    labor[&owner] = json!(i(&labor[&owner]) - quantity);
    let owner_controller = find(&world["regional_graph"]["sites"], &owner)
        .map(|s0| s(&s0["controller"]))
        .unwrap_or("");
    let mut data = p["receipt_data"].clone();
    let extra = json!({"action_id":p["action_id"],"road":id,"labor_owner":owner,"labor":quantity,"material":"timber","material_source":timber_id,"material_controller":controller,"cross_faction_supply":controller!=owner_controller,"quantity":quantity,"condition_before":before,"condition_after":after});
    data.as_object_mut()
        .ok_or("Maintenance receipt data must be an object")?
        .extend(extra.as_object().unwrap().clone());
    let event = history::record(
        world,
        "road",
        "maintenance",
        &id,
        data,
        day,
        s(&p["cause"]),
        json!([]),
    );
    actions::complete(world, s(&p["action_id"]), event)?;
    Ok(json!({"committed":true,"action_id":p["action_id"],"receipt":event,"quantity":quantity}))
}
fn reachable(graph: &Value, origin: &str, destination: &str) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    let mut pending = vec![origin.to_owned()];
    while let Some(current) = pending.pop() {
        if current == destination {
            return true;
        }
        if !seen.insert(current.clone()) {
            continue;
        }
        for road in array(&graph["roads"]) {
            if i(&road["condition"]) <= 0 {
                continue;
            }
            let next = if s(&road["from"]) == current {
                s(&road["to"])
            } else if s(&road["to"]) == current {
                s(&road["from"])
            } else {
                ""
            };
            if !next.is_empty() && !seen.contains(next) {
                pending.push(next.into());
            }
        }
    }
    false
}
fn xy(site: &Value) -> (usize, usize) {
    (i(&site["chunk"][0]) as usize, i(&site["chunk"][1]) as usize)
}
pub fn propose_road_construction(
    graph: &Value,
    plan: &Value,
    road: &Value,
    timber_id: &str,
    owner_id: &str,
    labor: &Value,
    graph_day: i64,
    day: i64,
    world: &str,
) -> Value {
    if day != graph_day + 1
        || !nonempty(road)
        || !nonempty(plan)
        || owner_id.is_empty()
        || array(&graph["roads"]).len() >= 512
        || road["purpose"] != "settlement_link"
    {
        return json!({});
    }
    let (Some(a), Some(b), Some(timber), Some(owner)) = (
        find(&graph["sites"], s(&road["from"])),
        find(&graph["sites"], s(&road["to"])),
        find(&graph["sites"], timber_id),
        find(&graph["sites"], owner_id),
    ) else {
        return json!({});
    };
    if find(&graph["roads"], s(&road["id"])).is_some()
        || [a, b, owner]
            .iter()
            .any(|v| v["kind"] != "settlement" || active_population(v) <= 0)
        || ![s(&a["id"]), s(&b["id"])].contains(&owner_id)
        || a["id"] == b["id"]
    {
        return json!({});
    }
    let ax = i(&a["chunk"][0]);
    let ay = i(&a["chunk"][1]);
    let bx = i(&b["chunk"][0]);
    let by = i(&b["chunk"][1]);
    if (ax - bx).pow(2) + (ay - by).pow(2) > 64 {
        return json!({});
    }
    let mut pressure = i(&a["population"]) + i(&b["population"]);
    if a["controller"] != b["controller"] {
        pressure += i(&a["stress_days"]) + i(&b["stress_days"]);
    }
    let demand = (pressure + 9) / 10;
    if demand < 2 {
        return json!({});
    }
    let gx = i(&graph["chunk_grid"][0]) as usize;
    let gy = i(&graph["chunk_grid"][1]) as usize;
    let route = crate::geography::regional_graph::route(xy(a), xy(b), plan, gx, gy);
    if route.len() < 2 {
        return json!({});
    }
    let canonical = crate::geography::regional_graph::road(
        s(&a["id"]),
        s(&b["id"]),
        &route,
        plan,
        gx,
        gy,
        "settlement_link",
    );
    if !same(&canonical, road) {
        return json!({});
    }
    let cost = ((i(&canonical["maintenance_cost"]) + 9) / 10).max(1);
    if i(&labor[owner_id]) < cost
        || timber["kind"] != "resource"
        || timber["resource"] != "timber"
        || i(&timber["remaining"]) < cost
        || (!reachable(graph, s(&a["id"]), timber_id) && !reachable(graph, s(&b["id"]), timber_id))
    {
        return json!({});
    }
    json!({"kind":"road_construction","action_id":format!("{world}/regional/road-construction/{}/day/{day}",s(&canonical["id"])),"day":day,"road":canonical,"timber":timber_id,"labor_owner":owner_id,"cost":cost,"demand":demand,"pressure":pressure,"from_population":i(&a["population"]),"to_population":i(&b["population"]),"from_stress":i(&a["stress_days"]),"to_stress":i(&b["stress_days"]),"expected":{"timber_remaining":i(&timber["remaining"]),"labor_remaining":labor[owner_id],"road_count":array(&graph["roads"]).len(),"from_controller":s(&a["controller"]),"to_controller":s(&b["controller"]),"owner_population":i(&owner["population"]),"owner_controller":s(&owner["controller"])}})
}
pub fn commit_road_construction(world: &mut Value, labor: &mut Value, p: &Value) -> Result<Value> {
    if p["kind"] != "road_construction" {
        return Ok(fail("invalid_proposal"));
    }
    let day = i(&p["day"]);
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Ok(fail("stale_frontier"));
    }
    let current = propose_road_construction(
        &world["regional_graph"],
        &world["regional_plan"],
        &p["road"],
        s(&p["timber"]),
        s(&p["labor_owner"]),
        labor,
        day - 1,
        day,
        s(&world["regional_graph"]["world"]),
    );
    if !nonempty(&current) || !same(&current, p) {
        return Ok(fail("stale_inputs"));
    }
    if let Err(reason) = actions::claim(world, p) {
        return Ok(fail(&reason));
    }
    let road = &p["road"];
    let a = find(&world["regional_graph"]["sites"], s(&road["from"]))
        .ok_or("Road source disappeared")?;
    let b = find(&world["regional_graph"]["sites"], s(&road["to"]))
        .ok_or("Road destination disappeared")?;
    let owner = find(&world["regional_graph"]["sites"], s(&p["labor_owner"]))
        .ok_or("Road owner disappeared")?;
    let population = i(&a["population"]) + i(&b["population"]);
    let stress = i(&a["stress_days"]) + i(&b["stress_days"]);
    let owner_controller = s(&owner["controller"]).to_owned();
    let a_id = s(&a["id"]).to_owned();
    let b_id = s(&b["id"]).to_owned();
    let cost = i(&p["cost"]);
    let timber = find_mut(&mut world["regional_graph"]["sites"], s(&p["timber"]))
        .ok_or("Timber disappeared")?;
    let before = i(&timber["remaining"]);
    timber["remaining"] = json!(before - cost);
    let controller = s(&timber["controller"]).to_owned();
    labor[s(&p["labor_owner"])] = json!(i(&labor[s(&p["labor_owner"])]) - cost);
    let mut built = road.clone();
    built["condition"] = json!(80);
    built["traffic"] = json!(0);
    built["last_maintained_day"] = json!(day);
    world["regional_graph"]["roads"]
        .as_array_mut()
        .ok_or("Road list missing")?
        .push(built);
    let id = s(&road["id"]);
    let demand = history::record(
        world,
        "road",
        "network_demand",
        id,
        json!({"action_id":p["action_id"],"road":id,"from":a_id,"to":b_id,"population":population,"stress_days":stress,"pressure":p["pressure"],"traffic":p["demand"]}),
        day,
        "",
        json!([]),
    );
    let receipt = history::record(
        world,
        "road",
        "construction",
        id,
        json!({"action_id":p["action_id"],"from":a_id,"to":b_id,"purpose":road["purpose"],"traffic":p["demand"],"labor_owner":p["labor_owner"],"labor":cost,"material":"timber","material_source":p["timber"],"material_controller":controller,"cross_faction_supply":controller!=owner_controller,"quantity":cost,"material_before":before,"material_after":before-cost,"path":road["path"]}),
        day,
        &format!("history/{demand}"),
        json!([]),
    );
    actions::complete(world, s(&p["action_id"]), receipt)?;
    Ok(json!({"committed":true,"action_id":p["action_id"],"receipt":receipt,"quantity":cost}))
}

fn labor_owner(graph: &Value, road: &Value, labor: &Value, cost: i64) -> String {
    let mut ids: Vec<String> = [s(&road["from"]), s(&road["to"])]
        .into_iter()
        .filter(|id| {
            find(&graph["sites"], id).map_or(false, |site| site["kind"] == "settlement")
                && i(&labor[*id]) >= cost
        })
        .map(String::from)
        .collect();
    ids.sort_by(|a, b| {
        let pa = find(&graph["sites"], a)
            .map(|v| i(&v["population"]))
            .unwrap_or(0);
        let pb = find(&graph["sites"], b)
            .map(|v| i(&v["population"]))
            .unwrap_or(0);
        pb.cmp(&pa).then_with(|| a.cmp(b))
    });
    ids.into_iter().next().unwrap_or_default()
}
fn timber_source(graph: &Value, road: &Value, cost: i64) -> String {
    let (Some(a), Some(b)) = (
        find(&graph["sites"], s(&road["from"])),
        find(&graph["sites"], s(&road["to"])),
    ) else {
        return String::new();
    };
    let midx = (i(&a["chunk"][0]) + i(&b["chunk"][0])) as f64 * 0.5;
    let midy = (i(&a["chunk"][1]) + i(&b["chunk"][1])) as f64 * 0.5;
    let mut seen = std::collections::BTreeSet::new();
    let mut pending = vec![s(&road["from"]).to_owned(), s(&road["to"]).to_owned()];
    while let Some(current) = pending.pop() {
        if !seen.insert(current.clone()) {
            continue;
        }
        for link in array(&graph["roads"]) {
            if i(&link["condition"]) <= 0 {
                continue;
            }
            let next = if s(&link["from"]) == current {
                s(&link["to"])
            } else if s(&link["to"]) == current {
                s(&link["from"])
            } else {
                ""
            };
            if !next.is_empty() && !seen.contains(next) {
                pending.push(next.into());
            }
        }
    }
    let mut candidates: Vec<_> = array(&graph["sites"])
        .iter()
        .filter(|site| {
            site["kind"] == "resource"
                && site["resource"] == "timber"
                && i(&site["remaining"]) >= cost
                && seen.contains(s(&site["id"]))
        })
        .collect();
    let distance = |site: &Value| {
        (i(&site["chunk"][0]) as f64 - midx).powi(2) + (i(&site["chunk"][1]) as f64 - midy).powi(2)
    };
    candidates.sort_by(|a, b| {
        distance(a)
            .total_cmp(&distance(b))
            .then_with(|| s(&a["id"]).cmp(s(&b["id"])))
    });
    candidates
        .first()
        .map(|v| s(&v["id"]).into())
        .unwrap_or_default()
}
fn build_demanded_road(world: &mut Value, labor: &mut Value, day: i64) -> Result<()> {
    if !nonempty(&world["regional_plan"]) {
        return Ok(());
    }
    let graph = &world["regional_graph"];
    let mut settlements: Vec<_> = array(&graph["sites"])
        .iter()
        .filter(|site| active_population(site) > 0)
        .collect();
    settlements.sort_by(|a, b| s(&a["id"]).cmp(s(&b["id"])));
    let connected: std::collections::BTreeSet<_> = array(&graph["roads"])
        .iter()
        .map(|r| pair(s(&r["from"]), s(&r["to"])))
        .collect();
    let mut candidates = vec![];
    for (index, a) in settlements.iter().enumerate() {
        for b in &settlements[index + 1..] {
            let tie = pair(s(&a["id"]), s(&b["id"]));
            if connected.contains(&tie) {
                continue;
            }
            let mut pressure = i(&a["population"]) + i(&b["population"]);
            if a["controller"] != b["controller"] {
                pressure += i(&a["stress_days"]) + i(&b["stress_days"]);
            }
            let demand = (pressure + 9) / 10;
            if demand < 2 {
                continue;
            }
            let dx = i(&a["chunk"][0]) - i(&b["chunk"][0]);
            let dy = i(&a["chunk"][1]) - i(&b["chunk"][1]);
            if dx * dx + dy * dy > 64 {
                continue;
            }
            candidates.push((demand, tie, s(&a["id"]).to_owned(), s(&b["id"]).to_owned()));
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    for (_, _, a_id, b_id) in candidates.into_iter().take(64) {
        let graph = &world["regional_graph"];
        let a = find(&graph["sites"], &a_id).ok_or("Road endpoint missing")?;
        let b = find(&graph["sites"], &b_id).ok_or("Road endpoint missing")?;
        let gx = i(&graph["chunk_grid"][0]) as usize;
        let gy = i(&graph["chunk_grid"][1]) as usize;
        let path =
            crate::geography::regional_graph::route(xy(a), xy(b), &world["regional_plan"], gx, gy);
        if path.len() < 2 {
            continue;
        }
        let road = crate::geography::regional_graph::road(
            &a_id,
            &b_id,
            &path,
            &world["regional_plan"],
            gx,
            gy,
            "settlement_link",
        );
        let cost = ((i(&road["maintenance_cost"]) + 9) / 10).max(1);
        let owner = labor_owner(graph, &road, labor, cost);
        let timber = timber_source(graph, &road, cost);
        if owner.is_empty() || timber.is_empty() {
            continue;
        }
        let p = propose_road_construction(
            graph,
            &world["regional_plan"],
            &road,
            &timber,
            &owner,
            labor,
            day - 1,
            day,
            s(&graph["world"]),
        );
        if !nonempty(&p) {
            continue;
        }
        if commit_road_construction(world, labor, &p)?["committed"] == true {
            break;
        }
    }
    Ok(())
}
fn advance_roads(world: &mut Value, day: i64) -> Result<()> {
    let traffic = world["regional_graph"]["day_work"]["traffic"]
        .get("all")
        .cloned()
        .unwrap_or(json!({}));
    let p = propose_road_activity_accumulation(
        &world["regional_graph"],
        &traffic,
        &world["setting_history"],
        day - 1,
        day,
        s(&world["regional_graph"]["world"]),
    );
    if nonempty(&p) {
        if commit_road_activity_accumulation(world, &p)?["committed"] != true {
            return Ok(());
        }
    } else if nonempty(&traffic) {
        return Ok(());
    }
    // The native local roads variable aliases the saved Array; sorting it
    // changes persistent order even on a non-monthly day.
    if let Some(roads) = world["regional_graph"]["roads"].as_array_mut() {
        roads.sort_by(|a, b| s(&a["id"]).cmp(s(&b["id"])));
    }
    if day % 30 != 0 {
        return Ok(());
    }
    let mut labor = json!({});
    for site in array(&world["regional_graph"]["sites"]) {
        if site["kind"] == "settlement" && i(&site["population"]) > 0 {
            labor[s(&site["id"])] = json!((i(&site["population"]) / 10 + 1).max(2));
        }
    }
    let mut roads: Vec<_> = array(&world["regional_graph"]["roads"])
        .iter()
        .map(|r| (i(&r["activity_window"]), s(&r["id"]).to_owned()))
        .collect();
    roads.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    for (_, id) in roads {
        let Some(road) = find(&world["regional_graph"]["roads"], &id) else {
            continue;
        };
        let p = propose_road_activity(
            &world["regional_graph"],
            road,
            day - 1,
            day,
            s(&world["regional_graph"]["world"]),
        );
        if !nonempty(&p) {
            continue;
        }
        let result = commit_road_activity(world, &p)?;
        if result["committed"] != true {
            continue;
        }
        let road = find(&world["regional_graph"]["roads"], &id).ok_or("Road disappeared")?;
        let cost = ((i(&road["maintenance_cost"]) + 9) / 10).max(1);
        let owner = labor_owner(&world["regional_graph"], road, &labor, cost);
        let timber_id = timber_source(&world["regional_graph"], road, cost);
        let mut receipt = 0;
        let mut action = String::new();
        if i(&road["condition"]) < 100
            && i(&result["traffic"]) > 0
            && !owner.is_empty()
            && !timber_id.is_empty()
        {
            let timber = find(&world["regional_graph"]["sites"], &timber_id)
                .ok_or("Timber source missing")?;
            let owner_controller = find(&world["regional_graph"]["sites"], &owner)
                .map(|v| s(&v["controller"]))
                .unwrap_or("");
            let data = json!({"traffic":result["traffic"],"group_traffic":result["group_traffic"],"material_controller":s(&timber["controller"]),"cross_faction_supply":s(&timber["controller"])!=owner_controller});
            let p = propose_road_maintenance(
                road,
                timber,
                &labor,
                &owner,
                cost,
                day - 1,
                day,
                s(&world["regional_graph"]["world"]),
                s(&result["cause"]),
                &data,
            );
            if nonempty(&p) {
                let outcome = commit_road_maintenance(world, &mut labor, &p)?;
                if outcome["committed"] == true {
                    receipt = i(&outcome["receipt"]);
                    action = s(&outcome["action_id"]).into();
                }
            }
        }
        let condition = find(&world["regional_graph"]["roads"], &id)
            .map(|v| i(&v["condition"]))
            .unwrap_or(0);
        if condition != i(&result["condition_after"]) && receipt > 0 {
            history::record(
                world,
                "road",
                "condition_changed",
                &id,
                json!({"action_id":action,"road":id,"from":result["condition_after"],"to":condition,"traffic":result["traffic"],"maintained":true}),
                day,
                &format!("history/{receipt}"),
                json!([]),
            );
        }
    }
    build_demanded_road(world, &mut labor, day)
}
