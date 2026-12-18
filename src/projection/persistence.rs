//! Completed-day physical state. Keep the terrain compressed and separate
//! from the journal, current census and historical appraisals.
use super::{gateways, settlement, Journal};
use crate::{
    heritage, materials,
    util::{array, i, s},
    Result,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};

pub fn enable(world: &mut Value) -> Result<()> {
    if world["regional_graph"].get("day_work").is_some() {
        return Err("Enable settlement layouts at a completed day".into());
    }
    if world.get("settlement_layouts").is_none() {
        world["settlement_layouts"] = json!({"version":1,"sites":{}});
    }
    sync(world)
}

fn vacant(site: &Value) -> bool {
    matches!(s(&site["status"]), "abandoned" | "ruined")
}

fn digest(data: &Value) -> String {
    format!("{:x}", Sha256::digest(data.to_string().as_bytes()))
}

// Economic counters, food and population changes inside a size band do
// not require another terrain pass.
fn inputs(world: &Value, site: &Value) -> Value {
    let id = s(&site["id"]);
    let state = &world["society"];
    let homes: Vec<_> = array(&site["structures"])
        .iter()
        .map(|v| json!([v["kind"], v["builder_household"]]))
        .collect();
    let works: Vec<_> = state["works"]["sites"][id]["buildings"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| json!([k, v["slot"], v["status"]]))
        .collect();
    let crops: Vec<_> = array(&state["sites"][id]["farming"]["plots"])
        .iter()
        .map(|v| v["phase"] == "growing")
        .collect();
    let herd = i(&state["husbandry"]["sites"][id]["population"]) > 0;
    let pop = i(&site["population"]);
    json!([
        site["chunk"],
        site["owner_household"],
        homes,
        works,
        crops,
        herd,
        pop >= 100,
        pop >= 320,
        vacant(site),
        gateways::project(&world["regional_graph"], site)
    ])
}

fn plan(world: &Value, site: &Value, old: &Value, key: Value) -> Result<Value> {
    let day = i(&world["regional_graph"]["simulation_day"]);
    let mut bundle = settlement(
        world,
        site,
        &Journal::default(),
        true,
        (i(&old["dimensions"][0]) as usize).max(128),
    )?;
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    for row in array(&bundle["physical"]["rows"]) {
        encoder
            .write_all(s(row).as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let packed = STANDARD.encode(encoder.finish().map_err(|e| e.to_string())?);
    let mut ruins = array(&old["ruins"]).to_vec();
    let since = i(&site["ruin_since_day"]);
    let collapse = if site["status"] == "ruined" && since >= 0 {
        since
    } else {
        day
    };
    // Retain the last occupied lots even if the lifecycle stage removed them.
    // Individual works stay closed through resettlement until repaired.
    for field in ["buildings", "plots"] {
        let mut active = Vec::new();
        let previous = if vacant(site) && !old.is_null() {
            old
        } else {
            &bundle
        };
        for lot in array(&previous[field]) {
            let name = lot["building"].as_str().unwrap_or(s(&lot["kind"]));
            let kind = if name.starts_with("shelter_") {
                "shelter"
            } else {
                name.trim_start_matches("works_")
            };
            let work = &bundle["census"]["development"]["facilities"][kind];
            if vacant(site) || work["status"] == "ruined" {
                if ruins
                    .iter()
                    .any(|r| r["bounds"] == lot["bounds"] && r["reclaimed"] == false)
                {
                    continue;
                }
                let date = work["ruin_day"]
                    .as_i64()
                    .filter(|_| work["status"] == "ruined")
                    .unwrap_or(collapse);
                ruins.retain(|v| v["bounds"] != lot["bounds"]);
                let id = format!(
                    "{}/ruin/{}/{}/{}",
                    s(&site["id"]),
                    date,
                    lot["bounds"][0],
                    lot["bounds"][1]
                );
                ruins.push(json!({"id":id,"kind":kind,"bounds":lot["bounds"],"day":date,"reclaimed":false}));
            } else {
                for r in &mut ruins {
                    if r["bounds"] == lot["bounds"] {
                        r["reclaimed"] = json!(true);
                    }
                }
                active.push(lot.clone());
            }
        }
        bundle[field] = Value::Array(active);
    }
    let mut map = json!({"inputs":key,"terrain_zlib":packed,"ruins":ruins});
    if let Some(relocated) = bundle.get("relocated") {
        map["relocated"] = relocated.clone();
    }
    for field in ["dimensions", "window", "gateways", "buildings", "plots"] {
        map[field] = bundle[field].take();
    }
    Ok(map)
}

pub(crate) fn sync(world: &mut Value) -> Result<()> {
    if world.get("settlement_layouts").is_none() {
        return Ok(());
    }
    let saved = &world["settlement_layouts"]["sites"];
    if !saved.is_object() {
        return Err("Invalid settlement registry".into());
    }
    let mut changes = Vec::new();
    for site in array(&world["regional_graph"]["sites"])
        .iter()
        .filter(|v| v["kind"] == "settlement")
    {
        let id = s(&site["id"]);
        let entry = &saved[id];
        let key = inputs(world, site);
        let mut artifacts = heritage::update(world, site, &entry["artifacts"]);
        let new_craft = entry
            .get("craftsmanship")
            .is_none()
            .then(|| materials::generate(world, site));
        if new_craft.is_some() || entry["artifacts"].is_null() {
            materials::provenance(
                &mut artifacts,
                site,
                new_craft.as_ref().unwrap_or(&entry["craftsmanship"]),
            );
        }
        let map = if entry["map"]["inputs"] != key {
            Some(
                plan(world, site, &entry["map"], key)
                    .map_err(|e| format!("Layout for {id}: {e}"))?,
            )
        } else {
            None
        };
        if map.is_some() || new_craft.is_some() || artifacts != entry["artifacts"] {
            changes.push((id.to_owned(), map, artifacts, new_craft));
        }
    }
    for (id, map, artifacts, new_craft) in changes {
        let entry = &mut world["settlement_layouts"]["sites"][&id];
        if let Some(map) = map {
            entry["checksum"] = json!(digest(&map));
            entry["map"] = map;
        }
        entry["artifacts"] = artifacts;
        if let Some(c) = new_craft {
            entry["craftsmanship"] = c;
        }
    }
    Ok(())
}

fn terrain(map: &Value) -> Result<Vec<Vec<u8>>> {
    let side = i(&map["dimensions"][0]) as usize;
    let packed = s(&map["terrain_zlib"]);
    if !matches!(side, 128 | 256 | 384)
        || map["dimensions"] != json!([side, side])
        || packed.len() > 256 * 1024
    {
        return Err("Invalid settlement dimensions or terrain size".into());
    }
    let bytes = STANDARD.decode(packed).map_err(|e| e.to_string())?;
    let mut grid = Vec::new();
    ZlibDecoder::new(&bytes[..])
        .take((side * side + 1) as u64)
        .read_to_end(&mut grid)
        .map_err(|e| e.to_string())?;
    if grid.len() != side * side || grid.iter().any(|b| !(b'0'..=b'7').contains(b)) {
        return Err("Invalid saved terrain".into());
    }
    Ok(grid.chunks(side).map(|v| v.to_vec()).collect())
}

pub(super) fn restore(bundle: &mut Value, entry: &Value) -> Result<()> {
    let map = &entry["map"];
    let mut grid = terrain(map)?;
    for field in [
        "dimensions",
        "window",
        "gateways",
        "buildings",
        "plots",
        "ruins",
    ] {
        bundle[field] = map[field].clone();
    }
    materials::project(bundle, entry);
    let day = i(&bundle["day"]);
    let works = bundle["census"]["development"]["facilities"].clone();
    for ruin in bundle["ruins"].as_array_mut().ok_or("Missing ruins")? {
        let age = (day - i(&ruin["day"])).max(0);
        let kind = s(&ruin["kind"]);
        let work = &works[kind];
        let mat = materials::material(&entry["craftsmanship"], work);
        ruin["condition"] = json!((100 - age / materials::weather_interval(mat)).max(0));
        if mat.is_object() {
            ruin["material"] = mat["id"].clone();
            ruin["salvage"] = json!(i64::from(
                ruin["reclaimed"] == false
                    && (work.is_object() || ruin["kind"] == "shelter")
                    && materials::recoverable(mat, age)
            ));
        }
        if ruin["reclaimed"] == true {
            continue;
        }
        let [x, y, w, h]: [usize; 4] =
            serde_json::from_value(ruin["bounds"].clone()).map_err(|e| e.to_string())?;
        if x.saturating_add(w) > grid.len() || y.saturating_add(h) > grid.len() {
            return Err("Invalid ruin footprint".into());
        }
        for (dy, row) in grid[y..y + h].iter_mut().enumerate() {
            for (dx, tile) in row[x..x + w].iter_mut().enumerate() {
                if dx == 0 || dy == 0 || dx + 1 == w || dy + 1 == h || (dx + dy) % 3 == 0 {
                    *tile = b'8';
                } else {
                    *tile = b'3';
                }
            }
        }
    }
    let rows: Vec<_> = grid
        .into_iter()
        .map(|r| String::from_utf8(r).expect("digits"))
        .collect();
    bundle["physical"] = json!({"version":1,"rows":rows,"persistent":true});
    bundle["artifacts"] = entry["artifacts"].clone();
    Ok(())
}

pub(crate) fn errors(world: &Value) -> Vec<String> {
    let Some(saved) = world.get("settlement_layouts") else {
        return vec![];
    };
    let sites = array(&world["regional_graph"]["sites"])
        .iter()
        .filter(|v| v["kind"] == "settlement");
    if saved["version"] != 1
        || saved["sites"].as_object().map(|m| m.len()) != Some(sites.clone().count())
    {
        return vec!["Invalid settlement layout registry".into()];
    }
    let mut errors = Vec::new();
    for site in sites {
        let id = s(&site["id"]);
        let entry = &saved["sites"][id];
        let map = &entry["map"];
        if entry["checksum"] != digest(map)
            || map["window"]["site"] != id
            || map["inputs"] != inputs(world, site)
            || terrain(map).is_err()
        {
            errors.push(format!("Invalid or stale settlement layout for {id}"));
        }
        errors.extend(heritage::errors(world, site, &entry["artifacts"]));
        if !materials::valid(world, site, entry) {
            errors.push(format!("Invalid craftsmanship at {id}"));
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world() -> Value {
        let cell = json!({"biome":"woodland","elevation":0.35,"moisture":0.63,"lake":""});
        json!({"regional_plan":{"climate":{"landscape":"living_v3"},"chunk_grid":[3,3],"seed":32,"cells":vec![cell;36],"rivers":[]},
    "society":{"works":{"sites":{"s":{"buildings":{"well":{"slot":0,"status":"complete","completed":4}}}}}},
    "regional_graph":{"simulation_day":5,"world":"test","sites":[{"id":"s","kind":"settlement","chunk":[0,0],"status":"stable","population":4,"founding_day":1,"name":"Elm","structures":[{"kind":"lean_to"}]}]}})
    }
    fn export(w: &Value) -> Value {
        assert_eq!(errors(w), Vec::<String>::new());
        settlement(
            w,
            &w["regional_graph"]["sites"][0],
            &Journal::default(),
            true,
            0,
        )
        .unwrap()
    }
    #[test]
    fn resume_grow_collapse_repair() {
        let mut w = world();
        enable(&mut w).unwrap();
        let first = export(&w);
        w["regional_graph"]["sites"][0]["population"] = json!(110);
        sync(&mut w).unwrap();
        let large = export(&w);
        assert_eq!(large["dimensions"], json!([256, 256]));
        assert_eq!(large["buildings"], first["buildings"]);
        w["regional_graph"]["simulation_day"] = json!(10);
        let site = &mut w["regional_graph"]["sites"][0];
        site["population"] = json!(0);
        site["structures"] = json!([]);
        site["status"] = json!("ruined");
        site["ruin_since_day"] = json!(10);
        sync(&mut w).unwrap();
        let saved = w.to_string();
        let mut w: Value = serde_json::from_str(&saved).unwrap();
        sync(&mut w).unwrap();
        assert_eq!(saved, w.to_string());
        let dead = export(&w);
        assert_eq!(dead["dimensions"], large["dimensions"]);
        assert_eq!(dead["ruins"][0]["bounds"], first["buildings"][0]["bounds"]);
        assert_eq!(dead["buildings"], json!([]));
        assert_eq!(dead["plots"], json!([]));
        assert!(array(&dead["physical"]["rows"])
            .iter()
            .any(|r| s(r).contains('8')));
        assert_eq!(
            i(&dead["artifacts"][0]["value"]),
            i(&large["artifacts"][0]["value"]) + 25
        );
        w["regional_graph"]["simulation_day"] = json!(40);
        w["regional_graph"]["sites"] = world()["regional_graph"]["sites"].clone();
        w["society"]["works"]["sites"]["s"]["buildings"]["well"]["status"] = json!("ruined");
        sync(&mut w).unwrap();
        let back = export(&w);
        assert_eq!(back["ruins"][0]["reclaimed"], true);
        assert_eq!(back["ruins"][1]["reclaimed"], false);
        assert_eq!(
            i(&back["ruins"][1]["condition"]),
            100 - 30 / materials::weather_interval(&back["craftsmanship"]["material"])
        );
        assert_eq!(back["plots"], json!([]));
        assert_eq!(back["artifacts"][0]["id"], first["artifacts"][0]["id"]);
        w["society"] = world()["society"].clone();
        sync(&mut w).unwrap();
        assert_eq!(export(&w)["ruins"][1]["reclaimed"], true);
    }
    #[test]
    fn reject_stale_or_damaged_checkpoint() {
        let mut w = world();
        enable(&mut w).unwrap();
        w["regional_graph"]["sites"][0]["structures"] = json!([]);
        assert!(!errors(&w).is_empty());
        sync(&mut w).unwrap();
        assert!(errors(&w).is_empty());
        w["settlement_layouts"]["sites"]["s"]["map"]["terrain_zlib"] = json!("AAAA");
        assert!(!errors(&w).is_empty());
    }
}
