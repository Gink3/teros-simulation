//! Frozen projections of recorded sites for Godot. No invented construction jobs.
use crate::{
    economy::travel,
    util::{array, i, s},
    Result,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

fn settlement(world: &Value, site: &Value) -> Result<Value> {
    let atlas = &world["regional_plan"];
    let graph = &world["regional_graph"];
    let cols = i(&atlas["chunk_grid"][0]);
    let x = i(&site["chunk"][0]);
    let y = i(&site["chunk"][1]);
    let mut ground = vec![vec!["grass"; 2]; 2];
    let mut land = None;
    for dy in 0..2 {
        for dx in 0..2 {
            let cell = &atlas["cells"][((2 * y + dy) * 2 * cols + 2 * x + dx) as usize];
            let family = match s(&cell["biome"]) {
                "ocean" => "water",
                _ if crate::geography::watershed::active(atlas) && !s(&cell["lake"]).is_empty() => {
                    "water"
                }
                "hills" | "mountains" | "ice" => "rock",
                "desert" | "savanna" => "sand",
                "wetland" | "rainforest" => "wetland",
                _ => "grass",
            };
            ground[dy as usize][dx as usize] = family;
            if family != "water" && land.is_none() {
                land = Some((dx * 64, dy * 64));
            }
        }
    }
    let (ox, oy) = land.ok_or("Settlement has no dry atlas sample")?;
    let mut buildings = Vec::new();
    let structures = array(&site["structures"]);
    if structures.len() > 36 {
        return Err("Settlement exceeds the local shelter window".into());
    }
    for (idx, row) in structures.iter().enumerate() {
        let left = ox + 2 + (idx as i64 % 6) * 10;
        let top = oy + 2 + (idx as i64 / 6) * 10;
        let name = s(&row["kind"]).replace('_', " ");
        if name.is_empty() {
            return Err("Missing structure kind".into());
        }
        buildings.push(json!({"version":1,"world_id":graph["world"],"site":site["id"],
            "owner":site["owner_household"].as_str().unwrap_or(""),"building":format!("shelter_{idx}"),
            "stage":"complete","bounds":[left,top,7,6],"entrance":[left+3,top+5],"owner_chunk":"0,0",
            "interior":{"name":name,"exit":[4,5],"start":[4,4],"dimensions":[9,8],"rendering":{"cell_pitch_px":26,"outdoor":false}}}));
    }
    let transition = array(&world["setting_history"]["events"])
        .iter()
        .rev()
        .find(|e| e["kind"] == "lifecycle_transition" && e["subject"] == site["id"])
        .map(|e| {
            json!({"sequence":e["id"],"day":i(&e["at"])/crate::DAY,
            "from":e["data"]["from"],"to":e["data"]["to"],"food":e["data"]["food_reserve"]})
        });
    Ok(
        json!({"kind":"teros_construction_projection","version":1,"world_id":graph["world"],
        "world_seed":atlas["seed"],"profile_id":atlas["profile_id"],"dimensions":[128,128],
        "day":graph["simulation_day"],"sequence":world["setting_history"]["sequence"],
        "window":{"version":1,"origin":[x*128,y*128],"site":site["id"],"name":site["name"],
            "ground":ground,"arrival":[ox+32,oy+61]},
        "terrain":{"version":1,"world_seed":atlas["seed"],"profile_id":atlas["profile_id"],"cells":[]},
        "terrain_records":[],"buildings":buildings,
        "census":{"transition":transition,"population":site["population"],"food":site["food_reserve"],"condition":site["condition"],
            "founding_day":site["founding_day"],"services":site["services"],"owner":site["owner_household"],
            "fields":world["society"]["sites"][s(&site["id"])]["farming"]["plots"]}}),
    )
}

pub fn export(world: &Value, start: &str, region: bool) -> Result<Value> {
    let graph = &world["regional_graph"];
    if graph.get("day_work").is_some() {
        return Err("Export requires a completed simulation day".into());
    }
    let sites: BTreeMap<_, _> = array(&graph["sites"])
        .iter()
        .filter(|v| v["kind"] == "settlement" && !matches!(s(&v["status"]), "ruined" | "abandoned"))
        .map(|v| (s(&v["id"]), v))
        .collect();
    let first = sites.get(start).ok_or("Choose a founded settlement")?;
    if !region {
        return settlement(world, first);
    }
    let policy = travel::policy(&world["regional_plan"], 0, false);
    let mut links = BTreeMap::new();
    let mut neighbors: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for road in array(&graph["roads"]) {
        let (a, b) = (s(&road["from"]), s(&road["to"]));
        let condition = i(&road["condition"]);
        if a == b || condition <= 0 || !sites.contains_key(a) || !sites.contains_key(b) {
            continue;
        }
        let days = if policy["model"] == "metric" {
            travel::days(
                travel::distance(road, &policy, i(&graph["chunk_grid"][1])),
                condition,
                &policy,
            )
        } else {
            7
        };
        if days > 100000 {
            continue;
        }
        neighbors.entry(a).or_default().insert(b);
        neighbors.entry(b).or_default().insert(a);
        let pair = (a.min(b), a.max(b));
        links
            .entry(pair)
            .and_modify(|n: &mut i64| *n = (*n).min(days))
            .or_insert(days);
    }
    let mut queue = VecDeque::from([start]);
    let mut selected = BTreeMap::new();
    while let Some(id) = queue.pop_front() {
        if selected.contains_key(id) {
            continue;
        }
        selected.insert(id, settlement(world, sites[id])?);
        if selected.len() == 32 {
            break;
        }
        if let Some(adj) = neighbors.get(id) {
            queue.extend(adj.iter().copied());
        }
    }
    let roads: Vec<_> = links
        .into_iter()
        .filter(|((a, b), _)| selected.contains_key(a) && selected.contains_key(b))
        .map(|((a, b), days)| json!({"from":a,"to":b,"days":days}))
        .collect();
    Ok(
        json!({"kind":"teros_playable_region","version":1,"settlements":selected,"start":start,"roads":roads}),
    )
}
