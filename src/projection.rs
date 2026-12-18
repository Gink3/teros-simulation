//! Frozen projections of recorded sites for Godot. No invented construction jobs.
mod journal;
mod civic;
mod architecture;
mod landscape;
mod gateways;
mod town;
pub(crate) use town::survey;
pub mod persistence;
use crate::{
    economy::travel,
    util::{array, i, s},
    Result,
};
use journal::Journal;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

fn settlement(world: &Value, site: &Value, journal: &Journal, physical: bool, minimum: usize) -> Result<Value> {
    let atlas = &world["regional_plan"];
    let graph = &world["regional_graph"];
    let cols = i(&atlas["chunk_grid"][0]);
    let x = i(&site["chunk"][0]);
    let y = i(&site["chunk"][1]);
    let mut ground = vec![vec!["grass"; 2]; 2];
    let mut land = None;
    let mut dry = Vec::new();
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
            if family != "water" { dry.push((dx*64,dy*64)); }
            if family != "water" && land.is_none() {
                land = Some((dx * 64, dy * 64));
            }
        }
    }
    let (ox, oy) = land.ok_or("Settlement has no dry atlas sample")?;
    let mut buildings = Vec::new();
    let id = s(&site["id"]);
    let vacant = matches!(s(&site["status"]), "ruined" | "abandoned");
    let structures = array(&site["structures"]);
    let developed = crate::geography::developed(atlas);
    let housing_slots = if developed { 18 + (dry.len()-1)*36 } else {36};
    if !physical && structures.len() > housing_slots {
        return Err("Settlement exceeds the local shelter window".into());
    }
    for (idx, row) in structures.iter().enumerate() {
        let (base,slot) = if !physical && developed && idx>=18 {
            (dry[1+(idx-18)/36],(idx-18)%36)
        } else {((ox,oy),idx)};
        let left = base.0 + 2 + (slot as i64 % 6) * 10;
        let top = base.1 + 2 + (slot as i64 / 6) * 10;
        let mut name = s(&row["kind"]).replace('_', " ");
        if name.is_empty() {
            return Err("Missing structure kind".into());
        }
        if vacant {
            name = format!("Abandoned {name}");
        }
        buildings.push(json!({"version":1,"world_id":graph["world"],"site":site["id"],
            "owner":row["builder_household"].as_str().or(site["owner_household"].as_str()).unwrap_or(""),"building":format!("shelter_{idx}"),
            "stage":"complete","bounds":[left,top,7,6],"entrance":[left+3,top+5],"owner_chunk":"0,0",
            "interior":{"name":name,"exit":[4,5],"start":[4,4],"dimensions":[9,8],"rendering":{"cell_pitch_px":26,"outdoor":false}}}));
    }
    let state = &world["society"];
    let facilities = &state["works"]["sites"][id]["buildings"];
    if developed {
        for (kind,work) in facilities.as_object().into_iter().flat_map(|o|o.iter()) {
            if matches!(kind.as_str(),"well"|"pasture"|"reservoir"|"canal"|"paving"|"windows"|"statue"|"plaque") {continue;}
            let slot=i(&work["slot"]);
            let left=ox+2+(slot%6)*10;
            let top=oy+32+(slot/6)*10;
            let complete = work["status"]!="foundation";
            let mut record=json!({"version":1,"world_id":graph["world"],"site":id,"owner":"",
                "building":format!("works_{kind}"),"stage":if complete{"complete"}else{"foundation"},
                "bounds":[left,top,7,6],"entrance":[left+3,top+5],"owner_chunk":"0,0"});
            if complete {
                record["interior"]=json!({"name":kind.replace('_'," "),"exit":[4,5],"start":[4,4],
                    "dimensions":[9,8],"rendering":{"cell_pitch_px":26,"outdoor":false}});
            }
            buildings.push(record);
        }
    }
    let transition=journal.events(id).rev().find(|e|e["kind"]=="lifecycle_transition")
        .map(|e|json!({"sequence":e["sequence"],"day":e["day"],"from":e["from"],"to":e["to"],"food":e["food_reserve"]}));
    let mut events: Vec<_> = journal.events(id).rev().take(24).collect();
    events.reverse();
    let blocked: Vec<_> = array(&graph["roads"])
        .iter()
        .filter(|r| i(&r["condition"]) <= 0 && (r["from"] == id || r["to"] == id))
        .map(|r| &r["id"])
        .collect();
    let held = world["society"]["institutions"]["food_stores"]
        .as_object()
        .into_iter()
        .flat_map(|v| v.values())
        .filter(|p| p["location"] == id)
        .map(|p| i(&p["food"]))
        .sum::<i64>();
    let founders: Vec<_> = array(&site["founder_ids"])
        .iter()
        .filter_map(|p| world["society"]["people"][s(p)]["name"].as_str())
        .take(8)
        .collect();
    let mut bundle = json!({"kind":"teros_construction_projection","version":1,"world_id":graph["world"],
        "world_seed":atlas["seed"],"profile_id":atlas["profile_id"],"dimensions":[128,128],
        "day":graph["simulation_day"],"sequence":world["setting_history"]["sequence"],
        "window":{"version":1,"origin":[x*128,y*128],"site":site["id"],"name":site["name"],
            "ground":ground,"arrival":[ox+32,oy+61]},
        "terrain":{"version":1,"world_seed":atlas["seed"],"profile_id":atlas["profile_id"],"cells":[]},
        "terrain_records":[],"buildings":buildings,
        "census":{"status":site["status"],"founders":founders,"events":events,"public_food":held,"blocked_roads":blocked,"transition":transition,"population":site["population"],"food":site["food_reserve"],"condition":site["condition"],
            "founding_day":site["founding_day"],"services":site["services"],"owner":site["owner_household"],
            "fields":world["society"]["sites"][s(&site["id"])]["farming"]["plots"]}});
    crate::industry::sources::project(world, site, &mut bundle)?;
    if minimum == 0 { bundle["census"]["races"] = crate::resident_races::census(world, id); }
    if let Some(herd) = world["society"]["husbandry"]["sites"].get(id) {
        let mut report = json!({});
        for key in ["species", "status", "population", "generation", "capture_day",
                    "product", "produced", "collected", "manure_used", "keeper"] {
            report[key] = herd[key].clone();
        }
        bundle["census"]["livestock"] = report;
    }
    if developed {
        let support=&state["food_support"]["sites"][id];
        bundle["census"]["development"]=json!({
            "stage":crate::residents::works::tier(state,site),
            "facilities":facilities,"irrigation":support["irrigation"],"preservation":support["preservation"]});
        if let Some(herd)=bundle["census"].get_mut("livestock"){
            let m=&state["husbandry"]["sites"][id]["management"];
            for key in ["health","sick_days","illnesses","fodder","traits","generations","selection","exchanges"] {
                herd[key]=m[key].clone();
            }
        }
    }
    if physical {
        if minimum == 0 {
            crate::infestations::project(world,site,&mut bundle);
            if let Some(saved) = world["settlement_layouts"]["sites"].get(id) {
                persistence::restore(&mut bundle, saved)?;
                civic::decorate(world,site,&mut bundle);
                return Ok(bundle);
            }
        }
        let mut tiles = landscape::generate(world, site, &ground);
        bundle["gateways"] = Value::Array(gateways::project(graph, site));
        town::expand(world, site, &mut bundle, &mut tiles, minimum.max(128))?;
        let rows: Vec<String> = tiles.iter()
            .map(|row| row.iter().map(|v| char::from(b'0' + *v)).collect())
            .collect();
        bundle["physical"] = json!({"version":1,"rows":rows});
        if minimum==0 {civic::decorate(world,site,&mut bundle);}
    }
    Ok(bundle)
}

pub fn export(world: &Value, start: &str, region: bool) -> Result<Value> {
    export_layout(world, start, region, false)
}

/// Roads can have parallel links. Prefer the quicker quote, then the
/// bridge-served link, so the freight and travel offers use one crossing.
#[derive(Clone, Copy)]
pub(crate) struct RoadQuote {
    pub days: i64,
    pub bridged: bool,
    base: i64,
}

impl RoadQuote {
    pub fn rank(self) -> (i64, bool, i64) {
        (self.days, !self.bridged, self.base)
    }
    pub fn export(self, from: &str, to: &str) -> Value {
        let mut road = json!({"from":from,"to":to,"days":self.days});
        if self.bridged {
            road["bridge"] = json!({"base_days":self.base,"saved_days":self.base-self.days});
        }
        road
    }
}

pub(crate) fn road_quote(world: &Value, road: &Value, policy: &Value) -> RoadQuote {
    let base = if policy["model"] == "metric" {
        let height = i(&world["regional_graph"]["chunk_grid"][1]);
        travel::days(travel::distance(road, policy, height), i(&road["condition"]), policy)
    } else {
        7
    };
    let days = crate::campaign::crossings::adjusted_days(world, road, base);
    let bridged = days < base || (base == 1 && crate::campaign::crossings::benefits(world, road));
    RoadQuote { days, bridged, base }
}

/// Physical layout is an optional projection of the same immutable checkpoint.
/// Keep established expeditions on their original plot coordinate system.
pub fn export_layout(world: &Value, start: &str, region: bool, physical: bool) -> Result<Value> {
    let graph = &world["regional_graph"];
    if graph.get("day_work").is_some() {
        return Err("Export requires a completed simulation day".into());
    }
    let sites: BTreeMap<_, _> = array(&graph["sites"])
        .iter()
        .filter(|v| v["kind"] == "settlement")
        .map(|v| (s(&v["id"]), v))
        .collect();
    let first = sites.get(start).ok_or("Choose a founded settlement")?;
    let journal = Journal::read(world)?;
    if !region {
        return settlement(world, first, &journal, physical, 0);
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
        let quote = road_quote(world, road, &policy);
        if quote.days > 100000 {
            continue;
        }
        neighbors.entry(a).or_default().insert(b);
        neighbors.entry(b).or_default().insert(a);
        let pair = (a.min(b), a.max(b));
        links
            .entry(pair)
            .and_modify(|n: &mut RoadQuote| {
                if quote.rank() < n.rank() {
                    *n = quote;
                }
            })
            .or_insert(quote);
    }
    let mut queue = VecDeque::from([start]);
    let mut selected = BTreeMap::new();
    while let Some(id) = queue.pop_front() {
        if selected.contains_key(id) {
            continue;
        }
        selected.insert(id, settlement(world, sites[id], &journal, physical, 0)?);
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
        .map(|((a, b), quote)| quote.export(a, b))
        .collect();
    Ok(
        json!({"kind":"teros_playable_region","version":1,"settlements":selected,"start":start,"roads":roads}),
    )
}

/// Walk isolated settlements through the same immutable journal in a single pass.
pub(crate) fn isolated_sites(
    world: &Value,
    selected: &Value,
    mut consume: impl FnMut(&Value, Value) -> Result<()>,
) -> Result<()> {
    let journal = Journal::read(world)?;
    for site in array(&world["regional_graph"]["sites"]) {
        if site["kind"] == "settlement" && selected.get(s(&site["id"])).is_none() {
            consume(site, settlement(world, site, &journal, true, 0)?)?;
        }
    }
    Ok(())
}

pub fn community_history(world: &Value, id: &str) -> Result<Value> {
    let graph = &world["regional_graph"];
    if graph.get("day_work").is_some()
        || !array(&graph["sites"])
            .iter()
            .any(|r| r["kind"] == "settlement" && r["id"] == id)
    {
        return Err("Choose a recorded settlement at a completed day".into());
    }
    let journal = Journal::read(world)?;
    Ok(
        json!({"kind":"teros_community_history","version":1,"site":id,"world_id":graph["world"],
       "day":graph["simulation_day"],"through_sequence":world["setting_history"]["sequence"],
       "events":journal.events(id).collect::<Vec<_>>() }),
    )
}
