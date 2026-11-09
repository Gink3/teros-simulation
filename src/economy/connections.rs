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
