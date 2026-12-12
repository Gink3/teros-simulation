//! Bounded resident surveys and first settlement-link projects.
use serde_json::{json, Value};
const RADIUS: i64 = 8;
pub(crate) const PROJECT_LIMIT: usize = 8;
fn i(v: &Value) -> i64 {
    crate::util::i(v)
}
fn s(v: &Value) -> &str {
    crate::util::s(v)
}
fn party_ids(state: &Value) -> Vec<String> {
    let mut v = crate::util::keys(&state["frontier"]["parties"]);
    v.sort();
    v
}

fn linked(graph: &Value, a: &str, b: &str) -> bool {
    crate::util::array(&graph["roads"]).iter().any(|r| {
        (s(&r["from"]) == a && s(&r["to"]) == b) || (s(&r["to"]) == a && s(&r["from"]) == b)
    })
}

fn ordered_reports(book: &Value) -> Vec<Value> {
    let mut reports = book["observations"]
        .as_object()
        .into_iter()
        .flat_map(|rows| rows.values())
        .cloned()
        .collect::<Vec<_>>();
    reports.sort_by(|a, b| {
        i(&a["distance"])
            .cmp(&i(&b["distance"]))
            .then_with(|| s(&a["id"]).cmp(s(&b["id"])))
    });
    reports
}

fn project_kind(maintenance: bool, cancel: bool, assets: &Value, project: &Value) -> &'static str {
    if maintenance && i(&assets["timber"]) < 1 {
        "connection_upkeep_timber"
    } else if maintenance {
        "connection_maintain"
    } else if cancel {
        "connection_cancel"
    } else if i(&project["escrow"]) > 0 || i(&assets["timber"]) >= i(&project["cost"]) {
        "connection_build"
    } else {
        "connection_timber"
    }
}

fn survey_due(site: &Value, day: i64) -> bool {
    i(&site["population"]) > 0
        && day.rem_euclid(7) == 0
        && i(&site["food_reserve"]) >= i(&site["population"]) * 2
}

fn planned_road(plan: &Value, home: &Value, target: &Value) -> Value {
    let _profile_scope = crate::profiling::scope("connections.plan_road");
    let start = (i(&home["chunk"][0]), i(&home["chunk"][1]));
    let finish = (i(&target["chunk"][0]), i(&target["chunk"][1]));
    let path = crate::geography::regional_graph::terrain_path(plan, start, finish);
    if path.len() < 2 {
        return Value::Null;
    }
    let path = path
        .into_iter()
        .map(|p| (p[0] as usize, p[1] as usize))
        .collect::<Vec<_>>();
    crate::geography::regional_graph::road(
        s(&home["id"]),
        s(&target["id"]),
        &path,
        plan,
        i(&plan["chunk_grid"][0]) as usize,
        i(&plan["chunk_grid"][1]) as usize,
        "settlement_link",
    )
}

fn project_work(
    world: &mut Value,
    household: &str,
    party: &Value,
    home: &Value,
    day: i64,
) -> Result<bool, String> {
    let _profile_scope = crate::profiling::scope("connections.project_work");
    let hid = s(&home["id"]).to_owned();
    let book = if world["society"]["sites"][&hid]["connections"].is_object() {
        world["society"]["sites"][&hid]["connections"].clone()
    } else {
        json!({"version":1,"cursor":0,"observations":{},"projects":[]})
    };
    let mut project = crate::util::array(&book["projects"])
        .iter()
        .find(|p| s(&p["household_id"]) == household && s(&p["status"]) == "active")
        .cloned()
        .unwrap_or(Value::Null);
    let assets = crate::residents::assets::account(&world["society"], &hid, household);
    let meta = world["society"]["sites"][&hid].clone();
    let mut maintenance = false;
    if project.is_null() {
        for candidate in crate::util::array(&book["projects"]) {
            if s(&candidate["household_id"]) != household || s(&candidate["status"]) != "complete" {
                continue;
            }
            let road_id = s(&candidate["road"]["id"]);
            let Some(road) = crate::util::find(&world["regional_graph"]["roads"], road_id) else {
                continue;
            };
            if i(&road["condition"]) <= 75 && i(&road["traffic"]) > 0 {
                project = candidate.clone();
                maintenance = true;
                break;
            }
        }
    }
    let cancel = !maintenance
        && s(&project["status"]) == "active"
        && (linked(&world["regional_graph"], &hid, s(&project["target"]))
            || crate::util::array(&world["regional_graph"]["roads"]).len() >= 512);
    if project.is_null() {
        if crate::util::array(&world["regional_graph"]["roads"]).len() >= 512
            || crate::util::array(&book["projects"]).len() >= PROJECT_LIMIT
        {
            return Ok(false);
        }
        for report in ordered_reports(&book) {
            let target_id = s(&report["id"]);
            if report["occupied"] != true
                || day - i(&report["day"]) > 180
                || linked(&world["regional_graph"], &hid, target_id)
                || crate::util::array(&book["projects"])
                    .iter()
                    .any(|p| s(&p["target"]) == target_id)
            {
                continue;
            }
            let target = crate::util::find(&world["regional_graph"]["sites"], target_id)
                .cloned()
                .unwrap_or(Value::Null);
            if target["kind"] != "settlement" {
                continue;
            }
            let road = planned_road(&world["regional_plan"], home, &target);
            if road.is_null() {
                continue;
            }
            let cost = ((road["terrain_cost"].as_f64().unwrap_or(0.0) / 4.0).ceil() as i64).max(1);
            project = json!({"household_id":household,"target":target_id,"road":road,"cost":cost,"required_labor":cost*4,"escrow":0,"labor":0,"gathered":0,"tool_uses":0,"debited":0,"refunded":0,"consumed":0,"maintenance_materials":0,"maintenance_labor":0,"status":"active","last_day":day,"origin_action":"","information":report});
            break;
        }
        if project.is_null() {
            return Ok(false);
        }
    }
    let kind = project_kind(maintenance, cancel, &assets, &project);
    let skill = if kind == "connection_timber" || kind == "connection_upkeep_timber" {
        "woodcutting"
    } else {
        "building"
    };
    if kind != "connection_cancel"
        && (i(&assets["axe"]) <= 0
            || i(&assets["tool_uses"]) <= 0
            || i(&meta["tools"]["axe"]) <= 0
            || i(&meta["tool_uses"]) <= 0)
    {
        return Ok(false);
    }
    if (kind == "connection_timber" || kind == "connection_upkeep_timber")
        && i(&meta["standing_timber"]) <= 0
    {
        return Ok(false);
    }
    let action_id = format!(
        "{}/connections/{household}/{kind}/day/{day}",
        s(&world["regional_graph"]["world"])
    );
    let mut workers = crate::residents::available_workers_from_roster(
        &world["society"],
        &hid,
        day,
        kind,
        &party["household_members"],
    );
    workers.retain(|id| {
        crate::util::array(&party["household_members"])
            .iter()
            .any(|p| s(p) == id)
            && i(&world["society"]["people"][id]["skills"][skill]) >= 1
    });
    let needed = if kind == "connection_cancel"
        || kind == "connection_upkeep_timber"
        || kind == "connection_maintain"
    {
        1
    } else if kind == "connection_maintain" {
        1
    } else if kind == "connection_timber" {
        (i(&project["cost"]) - i(&assets["timber"])).min(i(&meta["standing_timber"]))
    } else {
        i(&project["required_labor"]) - i(&project["labor"])
    };
    workers.truncate(if kind == "connection_timber" {
        needed.max(1).min(2) as usize
    } else {
        needed.max(1).min(2) as usize
    });
    if workers.is_empty() {
        return Ok(false);
    }
    let mut proposal = json!({"kind":kind,"action_id":action_id,"day":day,"site":hid,"household_id":household,"workers":workers.len(),"eligible_workers":workers,"project":project,"information":project["information"]});
    let contract =
        crate::government::contract_for(&world["society"], &world["regional_graph"], &proposal);
    if contract.as_object().map_or(false, |m| !m.is_empty()) {
        proposal["public_contract"] = contract;
    }
    match crate::actions::claim(world, &proposal) {
        Ok(()) => {}
        Err(e) if crate::actions::is_refusal(&e) => return Ok(e == "decision_declined"),
        Err(e) => return Err(e),
    }
    let actor = s(&world["society"]["decisions"][&action_id]["actor_id"]).to_owned();
    if !world["society"]["sites"][&hid]["connections"].is_object() {
        world["society"]["sites"][&hid]["connections"] =
            json!({"version":1,"cursor":0,"observations":{},"projects":[]});
    }
    if !world["society"]["sites"][&hid]["connections"]["projects"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| s(&p["target"]) == s(&project["target"]) && s(&p["household_id"]) == household)
    {
        project["origin_action"] = json!(action_id);
        world["society"]["sites"][&hid]["connections"]["projects"]
            .as_array_mut()
            .unwrap()
            .push(project.clone());
    }
    let pi = crate::util::array(&world["society"]["sites"][&hid]["connections"]["projects"])
        .iter()
        .position(|p| {
            s(&p["target"]) == s(&project["target"]) && s(&p["household_id"]) == household
        })
        .unwrap();
    let n = crate::util::array(&world["society"]["decisions"][&action_id]["labor"]["workers"]).len()
        as i64;
    let mut effect = json!({"workers":world["society"]["decisions"][&action_id]["labor"]["workers"],"household_id":household});
    if kind == "connection_cancel" {
        let refund = i(&project["escrow"]);
        crate::residents::assets::receive_external(&mut world["society"], &hid, household, refund);
        world["society"]["sites"][&hid]["connections"]["projects"][pi]["refunded"] =
            json!(i(&project["refunded"]) + refund);
        world["society"]["sites"][&hid]["connections"]["projects"][pi]["escrow"] = json!(0);
        world["society"]["sites"][&hid]["connections"]["projects"][pi]["status"] =
            json!("cancelled");
        effect["refunded"] = json!(refund);
    } else if kind == "connection_timber" || kind == "connection_upkeep_timber" {
        let requested = if kind == "connection_upkeep_timber" {
            1
        } else {
            (i(&project["cost"]) - i(&assets["timber"])).max(0)
        };
        let qty = n.min(requested).min(i(&meta["standing_timber"]));
        if !crate::residents::assets::spend_external(&mut world["society"], &hid, household, 0, 1) {
            return Err("resident_assets_unavailable".into());
        }
        let sm = &mut world["society"]["sites"][&hid];
        if sm.get("standing_timber_opening").is_none() {
            sm["standing_timber_opening"] = json!(i(&sm["standing_timber"]));
            sm["standing_timber_gathered"] = json!(0);
        }
        sm["standing_timber"] = json!(i(&sm["standing_timber"]) - qty);
        sm["standing_timber_gathered"] = json!(i(&sm["standing_timber_gathered"]) + qty);
        crate::residents::assets::receive_external(&mut world["society"], &hid, household, qty);
        world["society"]["sites"][&hid]["connections"]["projects"][pi]["gathered"] =
            json!(i(&project["gathered"]) + qty);
        world["society"]["sites"][&hid]["connections"]["projects"][pi]["tool_uses"] =
            json!(i(&project["tool_uses"]) + 1);
        effect["timber"] = json!(qty);
    } else if kind == "connection_maintain" {
        if !crate::residents::assets::spend_external(&mut world["society"], &hid, household, 1, 1) {
            return Err("resident_assets_unavailable".into());
        }
        let road_id = s(&project["road"]["id"]).to_owned();
        let road_index = crate::util::array(&world["regional_graph"]["roads"])
            .iter()
            .position(|road| s(&road["id"]) == road_id)
            .ok_or("connection road disappeared")?;
        let before = i(&world["regional_graph"]["roads"][road_index]["condition"]);
        world["regional_graph"]["roads"][road_index]["condition"] = json!((before + 25).min(100));
        world["regional_graph"]["roads"][road_index]["last_maintained_day"] = json!(day);
        for (field, value) in [
            ("debited", i(&project["debited"]) + 1),
            ("consumed", i(&project["consumed"]) + 1),
            ("tool_uses", i(&project["tool_uses"]) + 1),
            (
                "maintenance_materials",
                i(&project["maintenance_materials"]) + 1,
            ),
            ("maintenance_labor", i(&project["maintenance_labor"]) + 1),
        ] {
            world["society"]["sites"][&hid]["connections"]["projects"][pi][field] = json!(value);
        }
        effect["road"] = json!(road_id);
        effect["condition_before"] = json!(before);
        effect["condition_after"] = json!((before + 25).min(100));
    } else {
        let timber = if i(&project["escrow"]) == 0 {
            i(&project["cost"])
        } else {
            0
        };
        if !crate::residents::assets::spend_external(
            &mut world["society"],
            &hid,
            household,
            timber,
            1,
        ) {
            return Err("resident_assets_unavailable".into());
        }
        let labor = (i(&project["labor"]) + n).min(i(&project["required_labor"]));
        for (field, value) in [
            ("debited", i(&project["debited"]) + timber),
            ("escrow", i(&project["cost"])),
            ("labor", labor),
            ("tool_uses", i(&project["tool_uses"]) + 1),
        ] {
            world["society"]["sites"][&hid]["connections"]["projects"][pi][field] = json!(value);
        }
        if labor == i(&project["required_labor"]) {
            world["regional_graph"]["roads"]
                .as_array_mut()
                .unwrap()
                .push(project["road"].clone());
            world["society"]["sites"][&hid]["connections"]["projects"][pi]["status"] =
                json!("complete");
            world["society"]["sites"][&hid]["connections"]["projects"][pi]["consumed"] =
                json!(i(&project["cost"]));
            world["society"]["sites"][&hid]["connections"]["projects"][pi]["escrow"] = json!(0);
            effect["road"] = project["road"]["id"].clone();
        }
    }
    world["society"]["sites"][&hid]["connections"]["projects"][pi]["last_day"] = json!(day);
    effect["project"] = world["society"]["sites"][&hid]["connections"]["projects"][pi].clone();
    let parent = s(&effect["project"]["origin_action"]);
    let cause = if !parent.is_empty() && parent != action_id {
        format!("decision/{parent}")
    } else {
        "resident_access_to_other_communities".to_owned()
    };
    let receipt = crate::history::record(
        world,
        "connection",
        kind,
        &hid,
        json!({"action_id":action_id,"effects":effect,"information":project["information"]}),
        day,
        &cause,
        home["chunk"].clone(),
    );
    crate::actions::complete(world, &action_id, receipt)?;
    crate::government::pay_contract(world, &proposal, receipt)?;
    let _ = actor;
    Ok(true)
}
fn horizontal(plan: &Value, x: i64, hx: i64) -> i64 {
    let dx = (x - hx).abs();
    if crate::geography::wraps(plan) {
        dx.min(i(&plan["chunk_grid"][0]) - dx)
    } else {
        dx
    }
}

fn ring(plan: &Value, home: &Value) -> Vec<(i64, i64)> {
    let _profile_scope = crate::profiling::scope("connections.survey_ring");
    let gx = i(&plan["chunk_grid"][0]);
    let gy = i(&plan["chunk_grid"][1]);
    let hx = i(&home["chunk"][0]);
    let hy = i(&home["chunk"][1]);
    let mut pts = Vec::new();
    for y in (hy - RADIUS).max(0)..(hy + RADIUS + 1).min(gy) {
        for offset in -RADIUS..=RADIUS {
            let x = if gx > 0 && crate::geography::wraps(plan) {
                if offset >= gx - RADIUS {
                    break;
                }
                (hx + offset).rem_euclid(gx)
            } else {
                hx + offset
            };
            if x < 0
                || x >= gx
                || horizontal(plan, x, hx).pow(2) + (y - hy).pow(2) > RADIUS * RADIUS
                || (x == hx && y == hy)
            {
                continue;
            }
            let chunk = &plan["chunks"][(y * gx + x) as usize];
            let impassable = if crate::geography::living(plan) {
                crate::geography::watershed::blocked(chunk)
            } else {
                crate::util::array(&chunk["biomes"])
                    .iter()
                    .any(|b| b == "ocean")
            };
            if !impassable {
                pts.push((x, y));
            }
        }
    }
    pts.sort_by_key(|(x, y)| (horizontal(plan, *x, hx).pow(2) + (y - hy).pow(2), *y, *x));
    pts
}

fn survey_observation(world: &Value, home: &Value, actor: &str, x: i64, y: i64, day: i64) -> Value {
    let _profile_scope = crate::profiling::scope("connections.survey_observation");
    let Some(target) = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .find(|site| {
            s(&site["kind"]) == "settlement"
                && i(&site["chunk"][0]) == x
                && i(&site["chunk"][1]) == y
        })
    else {
        return Value::Null;
    };
    let distance = horizontal(&world["regional_plan"], x, i(&home["chunk"][0])).pow(2)
        + (y - i(&home["chunk"][1])).pow(2);
    json!({"id":target["id"],"name":target["name"],"chunk":target["chunk"],"occupied":i(&target["population"])>0,"day":day,"observer_id":actor,"observer_name":world["society"]["people"][actor]["name"],"distance":distance})
}

/// A paid survey can carry a public notice home only if the surveyor can
/// actually reach the neighbor and return within one workday. A distant
/// sighting still describes occupancy alone until a scout visits in person.
fn local_contact(world: &mut Value, home: &Value, observation: &Value, day: i64) -> Option<Value> {
    if !crate::geography::living(&world["regional_plan"])
        || i(&observation["distance"]) != 1
        || observation["occupied"] != true
    {
        return None;
    }
    let actor = s(&observation["observer_id"]);
    let policy = &world["society"]["commerce"]["travel_policy"];
    if policy["model"] != "metric" {
        return None;
    }
    let path = json!({"path":[home["chunk"],observation["chunk"]]});
    let metres =
        super::travel::distance(&path, policy, i(&world["regional_graph"]["chunk_grid"][1]));
    if metres * 2 > i(&policy["speed_m_day"]) {
        return None;
    }
    let target = crate::util::find(&world["regional_graph"]["sites"], s(&observation["id"]))?;
    let mut report = super::knowledge::facts(
        target,
        &world["society"]["people"][actor],
        day,
        "neighbor_survey",
    );
    super::knowledge::attach_work(&world["society"], target, day, &mut report);
    let offer = super::commerce::advertisement(&world["society"], s(&target["id"]), day);
    if offer.get("id").is_some() {
        report["market"] = offer;
    }
    super::knowledge::learn(&mut world["society"]["people"][actor], &report, day, "");
    super::commerce::share_notices(&mut world["society"], s(&home["id"]), actor, day);
    Some(report)
}

pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    let _profile_scope = crate::profiling::scope("connections.advance");
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Err("stale_frontier".into());
    }
    for hh in party_ids(&world["society"]) {
        let party = world["society"]["frontier"]["parties"][&hh].clone();
        if party["connections_enabled"] != true || s(&party["status"]) != "established" {
            continue;
        }
        let home = s(&party["settlement_id"]).to_owned();
        let Some(si) = crate::util::array(&world["regional_graph"]["sites"])
            .iter()
            .position(|x| s(&x["id"]) == home)
        else {
            continue;
        };
        let site = world["regional_graph"]["sites"][si].clone();
        if ["abandoned", "ruined"].contains(&s(&site["status"])) || i(&site["population"]) <= 0 {
            continue;
        }
        if project_work(world, &hh, &party, &site, day)? {
            continue;
        }
        let book = if world["society"]["sites"][&home]["connections"].is_object() {
            world["society"]["sites"][&home]["connections"].clone()
        } else {
            json!({"version":1,"cursor":0,"observations":{},"projects":[]})
        };
        // Source only spends a named workday surveying when the settlement
        // holds at least two days of food per resident.
        if crate::util::array(&book["projects"]).len() >= PROJECT_LIMIT || !survey_due(&site, day) {
            continue;
        }
        let ring = ring(&world["regional_plan"], &site);
        if ring.is_empty() {
            continue;
        }
        let cursor = i(&book["cursor"]).max(0) as usize;
        let (x, y) = ring[cursor % ring.len()];
        let aid = format!(
            "{}/connections/{hh}/connection_survey/day/{day}",
            s(&world["regional_graph"]["world"])
        );
        let mut eligible = crate::residents::available_workers_from_roster(
            &world["society"],
            &home,
            day,
            "connection_survey",
            &party["household_members"],
        );
        eligible.retain(|id| {
            crate::util::array(&party["household_members"])
                .iter()
                .any(|x| s(x) == id)
        });
        if eligible.is_empty() {
            continue;
        }
        let p = json!({"kind":"connection_survey","action_id":aid,"day":day,"site":home,"household_id":hh,"workers":1,"eligible_workers":[eligible[0]],"cursor":cursor,"target_chunk":[x,y],"expected":{"population":site["population"],"status":site["status"],"cursor":cursor}});
        if let Err(e) = crate::actions::claim(world, &p) {
            if crate::actions::is_refusal(&e) {
                continue;
            }
            return Err(e);
        }
        if !world["society"]["sites"][&home]["connections"].is_object() {
            world["society"]["sites"][&home]["connections"] =
                json!({"version":1,"cursor":0,"observations":{},"projects":[]});
        }
        world["society"]["sites"][&home]["connections"]["cursor"] = json!(cursor + 1);
        let actor = s(&world["society"]["decisions"][&aid]["actor_id"]).to_owned();
        // Read the first matching site's observed fields before mutating the
        // report book. Empty surveyed terrain requires no graph-wide copy.
        let observation = survey_observation(world, &site, &actor, x, y, day);
        if !observation.is_null() {
            let target_id = s(&observation["id"]).to_owned();
            world["society"]["sites"][&home]["connections"]["observations"][&target_id] =
                observation.clone();
        }
        while world["society"]["sites"][&home]["connections"]["observations"]
            .as_object()
            .map_or(0, |m| m.len())
            > 64
        {
            let key =
                crate::util::keys(&world["society"]["sites"][&home]["connections"]["observations"])
                    .into_iter()
                    .next()
                    .unwrap();
            world["society"]["sites"][&home]["connections"]["observations"]
                .as_object_mut()
                .unwrap()
                .remove(&key);
        }
        let mut survey_effects = json!({
            "workers": world["society"]["decisions"][&aid]["labor"]["workers"],
            "household_id": hh,
            "chunk": [x, y],
        });
        if !observation.is_null() {
            if let Some(report) = local_contact(world, &site, &observation, day) {
                survey_effects["report"] = report;
            }
            survey_effects["observation"] = observation;
        }
        let receipt = crate::history::record(
            world,
            "connection",
            "connection_survey",
            &home,
            json!({
                "action_id": aid,
                "effects": survey_effects,
                "information": {}
            }),
            day,
            "resident_access_to_other_communities",
            site["chunk"].clone(),
        );
        crate::actions::complete(world, &aid, receipt)?;
    }
    Ok(())
}
pub fn snapshot(state: &Value, site: &str) -> Vec<Value> {
    crate::util::array(&state["sites"][site]["connections"]["projects"]).iter().map(|p|json!({"target":p["target"],"escrow":p["escrow"],"labor":p["labor"],"required_labor":p["required_labor"],"status":p["status"]})).collect()
}
pub fn validate(state: &Value, graph: &Value) -> Vec<String> {
    let mut e = Vec::new();
    if let Some(sites) = state["sites"].as_object() {
        for (id, meta) in sites {
            let b = &meta["connections"];
            if b.is_null() {
                continue;
            }
            if !b.is_object()
                || i(&b["version"]) != 1
                || !b["observations"].is_object()
                || b["observations"].as_object().map_or(0, |m| m.len()) > 64
                || !b["projects"].is_array()
                || crate::util::array(&b["projects"]).len() > PROJECT_LIMIT
            {
                e.push(format!("Invalid settlement connections at {id}"));
                continue;
            }
            if crate::util::find(&graph["sites"], id).is_none() {
                e.push("Connection book has no settlement".into());
            }
        }
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn survey_records_first_matching_settlement_and_keeps_empty_terrain_unknown() {
        let world = json!({"regional_graph":{"sites":[
            {"id":"ore","kind":"resource","chunk":[1,0]},
            {"id":"far","kind":"settlement","chunk":[3,0],"population":8},
            {"id":"first","name":"Old Home","kind":"settlement","chunk":[1,0],"population":0},
            {"id":"second","name":"New Home","kind":"settlement","chunk":[1,0],"population":6}]},
            "society":{"people":{"observer":{"name":"Ada"}}}});
        let home = json!({"chunk":[0,0]});
        assert_eq!(
            survey_observation(&world, &home, "observer", 1, 0, 7),
            json!({"id":"first","name":"Old Home","chunk":[1,0],"occupied":false,"day":7,"observer_id":"observer","observer_name":"Ada","distance":1})
        );
        assert_eq!(
            survey_observation(&world, &home, "observer", 2, 0, 7),
            Value::Null
        );
    }

    #[test]
    fn survey_ring_is_bounded_and_stably_distance_sorted() {
        let plan = json!({"chunk_grid":[3,3],"chunks":[{"biomes":["grassland"]},{"biomes":["grassland"]},{"biomes":["grassland"]},{"biomes":["ocean"]},{"biomes":["grassland"]},{"biomes":["grassland"]},{"biomes":["grassland"]},{"biomes":["grassland"]},{"biomes":["grassland"]}]});
        let home = json!({"chunk":[1,1]});
        let pts = ring(&plan, &home);
        assert_eq!(pts.iter().filter(|&&(x, y)| x == 0 && y == 1).count(), 0);
        assert_eq!(pts.first(), Some(&(1, 0)));
        assert!(pts
            .iter()
            .all(|(x, y)| (x - 1).pow(2) + (y - 1).pow(2) <= RADIUS * RADIUS));
    }

    #[test]
    fn dictionary_observations_are_sorted_into_project_candidates() {
        let book = json!({"observations":{
            "settlement/2/0":{"id":"settlement/2/0","distance":4},
            "settlement/1/0":{"id":"settlement/1/0","distance":4},
            "settlement/0/0":{"id":"settlement/0/0","distance":2}
        }});
        let rows = ordered_reports(&book);
        assert_eq!(
            rows.iter().map(|r| s(&r["id"])).collect::<Vec<_>>(),
            vec!["settlement/0/0", "settlement/1/0", "settlement/2/0"]
        );
    }

    #[test]
    fn funded_active_project_builds_without_gathering_duplicate_timber() {
        let project = json!({"cost":3,"escrow":3});
        let assets = json!({"timber":0});
        assert_eq!(
            project_kind(false, false, &assets, &project),
            "connection_build"
        );
        assert_eq!(
            project_kind(false, false, &assets, &json!({"cost":3,"escrow":0})),
            "connection_timber"
        );
    }

    #[test]
    fn surveys_require_two_days_of_food_per_resident_on_the_weekly_review_day() {
        assert!(!survey_due(&json!({"population":5,"food_reserve":9}), 14));
        assert!(survey_due(&json!({"population":5,"food_reserve":10}), 14));
        assert!(!survey_due(&json!({"population":5,"food_reserve":100}), 15));
    }
}
