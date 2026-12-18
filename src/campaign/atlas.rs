//! Compact, row-major terrain index. Each unpaged settlement is an independent
//! zlib stream, so a player can arrive on foot without a running server.
mod landmarks;
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use flate2::{write::ZlibEncoder, Compression};
use std::{collections::BTreeMap, io::Write};

const MAX_BLOCK: usize = 32_000_000;

fn block(bundle: &Value) -> Result<Value> {
    let raw = serde_json::to_vec(bundle).map_err(|e| e.to_string())?;
    if raw.len() > MAX_BLOCK {
        return Err("Settlement exceeds the tactical decompression limit".into());
    }
    let mut writer = ZlibEncoder::new(Vec::new(), Compression::fast());
    writer.write_all(&raw).map_err(|e| e.to_string())?;
    let bytes = writer.finish().map_err(|e| e.to_string())?;
    Ok(json!({"size":raw.len(),"data":STANDARD.encode(bytes)}))
}

pub(super) fn water_edges(plan: &Value, c: &Value) -> i64 {
    let mut banks = 0;
    for (bit, side) in ["north", "east", "south", "west"].iter().enumerate() {
        let edge = &plan["seams"][s(&c["edges"][*side])];
        if !array(&edge["rivers"]).is_empty() || !array(&edge["lakes"]).is_empty() {
            banks |= 1 << bit;
        }
    }
    banks
}

fn terrain(plan: &Value) -> Result<Value> {
    let width = i(&plan["chunk_grid"][0]);
    let height = i(&plan["chunk_grid"][1]);
    let chunks = array(&plan["chunks"]);
    if !(2..=512).contains(&width)
        || !(2..=512).contains(&height)
        || width * height > 131072
        || chunks.len() != (width * height) as usize
    {
        return Err("Missing or malformed wilderness atlas".into());
    }
    let mut lookup = BTreeMap::new();
    let mut profiles = Vec::new();
    let mut cells = Vec::with_capacity(chunks.len());
    for c in chunks {
        let biome = c["biomes"][0].as_str().ok_or("Missing chunk biome")?;
        let seed = i(&c["seed"]);
        let sources = crate::industry::wild_sources(seed, biome);
        let profile = *lookup.entry((biome, sources.clone())).or_insert_with(|| {
            profiles.push(json!([biome, sources]));
            profiles.len() - 1
        });
        let banks = water_edges(plan, c);
        cells.push(json!([seed, profile, banks]));
    }
    Ok(json!({"version":1,"grid":[width,height],"cells":cells,"profiles":profiles}))
}

pub(crate) fn index(w: &Value) -> Result<Value> {
    // Census work only needs the at-most-eight neighbours of each town.
    let plan = &w["regional_plan"];
    let width = i(&plan["chunk_grid"][0]);
    let height = i(&plan["chunk_grid"][1]);
    if !(2..=512).contains(&width)
        || !(2..=512).contains(&height)
        || array(&plan["chunks"]).len() != (width * height) as usize
    {
        return Err("Invalid landmark grid".into());
    }
    let mut atlas = json!({"grid":[width,height]});
    atlas["sites"] = json!({});
    atlas["bundles"] = json!({});
    for v in array(&w["regional_graph"]["sites"])
        .iter()
        .filter(|v| v["kind"] == "settlement")
    {
        let key = format!("{},{}", i(&v["chunk"][0]), i(&v["chunk"][1]));
        atlas["sites"][&key] = json!([v["id"], v["name"]]);
    }
    atlas["landmarks"] = landmarks::generate(&atlas, plan);
    for (id, row) in atlas["landmarks"].as_object_mut().unwrap() {
        if let Some(host) = w["landmark_hosts"].get(id) {
            // A pre-sizing roster may exceed the new one-floor capacity.
            // Retain the people while preventing further recruitment.
            if array(&host["members"]).len() as i64 > i(&row["capacity"]) {
                row["overcrowded"] = json!(true);
            }
            row["host"] = host.clone();
            row["occupant"] = if array(&host["members"]).is_empty() {
                Value::Null
            } else {
                host["species"].clone()
            };
        }
    }
    Ok(atlas)
}

pub(super) fn project(w: &Value, selected: &Value) -> Result<Value> {
    let mut atlas = index(w)?;
    super::frontier::project(w, &mut atlas);
    super::plots::project(w, &mut atlas);
    super::charters::project(w, &mut atlas);
    super::settlers::project(w, &mut atlas);
    super::districts::project(w, &mut atlas);
    super::armies::project(w, &mut atlas);
    super::recovery::project(w, &mut atlas);
    let mut ground = terrain(&w["regional_plan"])?;
    atlas
        .as_object_mut()
        .unwrap()
        .append(ground.as_object_mut().unwrap());
    let mut total = 0;
    crate::projection::isolated_sites(w, selected, |v, mut bundle| {
        describe(w, v, &mut bundle);
        let packed = block(&bundle)?;
        total += s(&packed["data"]).len();
        if total > 32 * 1024 * 1024 {
            return Err("Settlement archive exceeds 32 MiB. Export a smaller region.".into());
        }
        atlas["bundles"][s(&v["id"])] = packed;
        Ok(())
    })?;
    Ok(atlas)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn sectors_share_profiles_and_decode_water_edges() {
        let c = json!({"biomes":["hills"],"seed":91,"edges":{"west":"a"}});
        let mut p = json!({"chunk_grid":[2,2],"seams":{"a":{"rivers":[4]}},"chunks":[c,c,c,c]});
        let atlas = terrain(&p).unwrap();
        assert_eq!(atlas["profiles"].as_array().unwrap().len(), 1);
        assert_eq!(atlas["cells"][2], json!([91, 0, 8]));
        p["chunks"][1] = Value::Null;
        assert!(terrain(&p).is_err());
    }

    #[test]
    fn bundles_are_independently_decodable() {
        let bundle = json!({"site":"hamlet", "day":30});
        let b = block(&bundle).unwrap();
        let packed = STANDARD.decode(s(&b["data"])).unwrap();
        let mut raw = Vec::new();
        flate2::read::ZlibDecoder::new(&packed[..])
            .read_to_end(&mut raw)
            .unwrap();
        assert_eq!(raw.len(), i(&b["size"]) as usize);
        assert_eq!(serde_json::from_slice::<Value>(&raw).unwrap(), bundle);
    }
}
