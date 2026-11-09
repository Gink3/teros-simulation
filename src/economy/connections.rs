//! Bounded resident surveys and first settlement-link projects.
use serde_json::{json, Value};
const RADIUS: i64 = 8;
const PROJECT_LIMIT: usize = 8;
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

fn planned_road(plan: &Value, home: &Value, target: &Value) -> Value {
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
    let hid = s(&home["id"]).to_owned();
    if !world["society"]["sites"][&hid]["connections"].is_object() {
        world["society"]["sites"][&hid]["connections"] =
            json!({"version":1,"cursor":0,"observations":{},"projects":[]});
    }
    let book = world["society"]["sites"][&hid]["connections"].clone();
    let mut project = crate::util::array(&book["projects"])
        .iter()
        .find(|p| s(&p["household_id"]) == household && s(&p["status"]) == "active")
        .cloned()
        .unwrap_or(Value::Null);
    if project.is_null() {
        if crate::util::array(&world["regional_graph"]["roads"]).len() >= 512
            || crate::util::array(&book["projects"]).len() >= PROJECT_LIMIT
        {
            return Ok(false);
        }
        let mut reports = crate::util::array(&book["observations"])
            .iter()
            .cloned()
            .collect::<Vec<_>>();
        reports.sort_by(|a, b| {
            i(&a["distance"])
                .cmp(&i(&b["distance"]))
                .then_with(|| s(&a["id"]).cmp(s(&b["id"])))
        });
        for report in reports {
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
    let assets = crate::residents::assets::account(&world["society"], &hid, household);
    let meta = world["society"]["sites"][&hid].clone();
    let kind = if i(&assets["timber"]) < i(&project["cost"]) {
        "connection_timber"
    } else {
        "connection_build"
    };
    let skill = if kind == "connection_timber" {
        "woodcutting"
    } else {
        "building"
    };
    if i(&assets["axe"]) <= 0
        || i(&assets["tool_uses"]) <= 0
        || i(&meta["tools"]["axe"]) <= 0
        || i(&meta["tool_uses"]) <= 0
    {
        return Ok(false);
    }
    if kind == "connection_timber" && i(&meta["standing_timber"]) <= 0 {
        return Ok(false);
    }
    let action_id = format!(
        "{}/connections/{household}/{kind}/day/{day}",
        s(&world["regional_graph"]["world"])
    );
    let mut workers =
        crate::residents::available_workers_in_state(&world["society"], &hid, day, kind);
    workers.retain(|id| {
        crate::util::array(&party["household_members"])
            .iter()
            .any(|p| s(p) == id)
            && i(&world["society"]["people"][id]["skills"][skill]) >= 1
    });
    let needed = if kind == "connection_timber" {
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
    let proposal = json!({"kind":kind,"action_id":action_id,"day":day,"site":hid,"household_id":household,"workers":workers.len(),"eligible_workers":workers,"project":project,"information":project["information"]});
    match crate::actions::claim(world, &proposal) {
        Ok(()) => {}
        Err(e) if e == "decision_declined" => return Ok(true),
        Err(e) if e == "workers_unavailable" => return Ok(false),
        Err(e) => return Err(e),
    }
    let actor = s(&world["society"]["decisions"][&action_id]["actor_id"]).to_owned();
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
    let mut effect = json!({"action_id":action_id,"workers":world["society"]["decisions"][&action_id]["labor"]["workers"],"household_id":household});
    if kind == "connection_timber" {
        let qty = n
            .min((i(&project["cost"]) - i(&assets["timber"])).max(0))
            .min(i(&meta["standing_timber"]));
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
    let receipt = crate::history::record(
        world,
        "connection",
        kind,
        &hid,
        json!({"action_id":action_id,"effects":effect,"information":project["information"]}),
        day,
        "resident_access_to_other_communities",
        home["chunk"].clone(),
    );
    crate::actions::complete(world, &action_id, receipt)?;
    let _ = actor;
    Ok(true)
}
fn ring(plan: &Value, home: &Value) -> Vec<(i64, i64)> {
    let gx = i(&plan["chunk_grid"][0]);
    let gy = i(&plan["chunk_grid"][1]);
    let hx = i(&home["chunk"][0]);
    let hy = i(&home["chunk"][1]);
    let mut pts = Vec::new();
    for y in (hy - RADIUS).max(0)..(hy + RADIUS + 1).min(gy) {
        for x in (hx - RADIUS).max(0)..(hx + RADIUS + 1).min(gx) {
            if (x - hx).pow(2) + (y - hy).pow(2) > RADIUS * RADIUS || (x == hx && y == hy) {
                continue;
            }
            let chunk = &plan["chunks"][(y * gx + x) as usize];
            if !crate::util::array(&chunk["biomes"])
                .iter()
                .any(|b| s(b) == "ocean")
            {
                pts.push((x, y));
            }
        }
    }
    pts.sort_by_key(|(x, y)| ((x - hx).pow(2) + (y - hy).pow(2), *y, *x));
    pts
}
pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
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
        if !world["society"]["sites"][&home]["connections"].is_object() {
            world["society"]["sites"][&home]["connections"] =
                json!({"version":1,"cursor":0,"observations":{},"projects":[]});
        }
        let book = world["society"]["sites"][&home]["connections"].clone();
        if crate::util::array(&book["projects"]).len() >= PROJECT_LIMIT || day.rem_euclid(7) != 0 {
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
        let mut eligible = crate::residents::available_workers_in_state(
            &world["society"],
            &home,
            day,
            "connection_survey",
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
            if e == "decision_declined" || e == "workers_unavailable" {
                continue;
            }
            return Err(e);
        }
        world["society"]["sites"][&home]["connections"]["cursor"] = json!(cursor + 1);
        let actor = s(&world["society"]["decisions"][&aid]["actor_id"]).to_owned();
        let mut observation = Value::Null;
        let target_sites = crate::util::array(&world["regional_graph"]["sites"]).to_vec();
        for target in &target_sites {
            if s(&target["kind"]) != "settlement"
                || i(&target["chunk"][0]) != x
                || i(&target["chunk"][1]) != y
            {
                continue;
            }
            let distance = (x - i(&site["chunk"][0])).pow(2) + (y - i(&site["chunk"][1])).pow(2);
            observation = json!({"id":target["id"],"name":target["name"],"chunk":target["chunk"],"occupied":i(&target["population"])>0,"day":day,"observer_id":actor,"observer_name":world["society"]["people"][&actor]["name"],"distance":distance});
            world["society"]["sites"][&home]["connections"]["observations"][s(&target["id"])] =
                observation.clone();
            break;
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
        let receipt = crate::history::record(
            world,
            "connection",
            "connection_survey",
            &home,
            json!({"action_id":aid,"household_id":hh,"chunk":[x,y],"observation":observation}),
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
}
