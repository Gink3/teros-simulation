//! Regional macro atlas generation: climate samples, priority-flood drainage,
//! lakes, river reaches, seams, and stable per-sector summaries.
use fastnoise_lite::{FastNoiseLite, FractalType, NoiseType};
use serde_json::{json, Map, Value};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

const CELL: i32 = 64;
const CHUNK: i32 = 128;
const MAX_AXIS: i64 = 512;
const MAX_SECTORS: i64 = 131072;

#[derive(Clone, Copy, Debug)]
struct Flood {
    level: f64,
    index: usize,
}
impl PartialEq for Flood {
    fn eq(&self, o: &Self) -> bool {
        self.level == o.level && self.index == o.index
    }
}
impl Eq for Flood {}
impl PartialOrd for Flood {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Flood {
    fn cmp(&self, o: &Self) -> Ordering {
        o.level
            .total_cmp(&self.level)
            .then_with(|| o.index.cmp(&self.index))
    }
}

pub fn config_errors(v: &Value) -> Vec<String> {
    let Some(grid) = v.get("chunk_grid").and_then(Value::as_array) else {
        return vec!["Regional world requires version and chunk_grid".into()];
    };
    if !crate::util::whole(&v["version"], 1, 1) || grid.len() != 2 {
        return vec!["Regional world requires version and chunk_grid".into()];
    }
    let limit = if v.as_object().is_some_and(|m| m.len() > 2) {
        MAX_AXIS
    } else {
        64
    };
    if grid.iter().any(|x| !crate::util::whole(x, 2, limit)) {
        return vec![format!(
            "Atlas dimensions must be 2–{limit} sectors per axis"
        )];
    }
    if crate::util::i(&grid[0]) * crate::util::i(&grid[1]) > MAX_SECTORS {
        return vec!["Atlas exceeds the 131072-sector sampling budget".into()];
    }
    crate::geography::climate::errors(v)
}

pub fn build(seed: i64, config: &Value, profile_id: &str) -> Value {
    if !config_errors(config).is_empty() {
        return Value::Null;
    }
    let grid = config["chunk_grid"].as_array().unwrap();
    let gx = crate::util::i(&grid[0]) as usize;
    let gy = crate::util::i(&grid[1]) as usize;
    let w = gx * 2;
    let h = gy * 2;
    let extent_x = (gx as i32) * CHUNK;
    let extent_y = (gy as i32) * CHUNK;
    let modern = config.as_object().unwrap().len() > 2;
    let mut climate = crate::geography::climate::settings(config);
    let physical = matches!(config["landscape"].as_str(), Some("watershed_v1" | "living_v1" | "living_v2" | "living_v3"));
    if physical {climate["landscape"]=config["landscape"].clone();}
    let planetary = modern && climate["scope"] == "planet";
    let mut height = FastNoiseLite::new();
    height.set_seed(Some(
        crate::geography::geography_seed(seed, "regional/elevation") as i32,
    ));
    height.set_frequency(Some(1.0 / 420.0));
    // Godot 4.5 FastNoiseLite defaults: SIMPLEX_SMOOTH + FBM, five octaves.
    height.set_noise_type(Some(NoiseType::OpenSimplex2S));
    height.set_fractal_type(Some(FractalType::FBm));
    height.set_fractal_octaves(Some(5));
    let mut wet = FastNoiseLite::new();
    wet.set_seed(Some(
        crate::geography::geography_seed(seed, "regional/moisture") as i32,
    ));
    wet.set_frequency(Some(1.0 / 320.0));
    wet.set_noise_type(Some(NoiseType::OpenSimplex2S));
    wet.set_fractal_type(Some(FractalType::FBm));
    wet.set_fractal_octaves(Some(5));
    let shift = (seed.rem_euclid(997) as f64) / 997.0 * std::f64::consts::TAU;
    let mut thermal = FastNoiseLite::new();
    thermal.set_seed(Some(crate::geography::geography_seed(seed,"regional/heat") as i32));
    thermal.set_frequency(Some(1.0/640.0));
    let mut cells: Vec<Value> = Vec::with_capacity(w * h);
    let mut heap = BinaryHeap::new();
    let mut seen = vec![false; w * h];
    let mut order = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let px = (x as i32 * CELL + CELL / 2) as f64;
            let py = (y as i32 * CELL + CELL / 2) as f64;
            let mut e = height_value(&height, px, py, extent_x as f64, extent_y as f64, shift);
            let mut m =
                q((0.5 + wet.get_noise_2d(px as f32, py as f32) as f64 * 0.7).clamp(0.0, 1.0));
            let lat = crate::geography::climate::latitude(y, h, &climate);
            let mut anomaly = wet.get_noise_2d(px as f32, py as f32) as f64 * 4.0;
            if planetary {
                let lon = (x as f64 + 0.5) / (w as f64) * std::f64::consts::TAU;
                let lr = lat.to_radians();
                let (sx, sy, sz) = (
                    lr.cos() * lon.cos() * 900.0,
                    lr.sin() * 900.0,
                    lr.cos() * lon.sin() * 900.0,
                );
                let hn = height.get_noise_3d(sx as f32, sy as f32, sz as f32) as f64;
                let mn = wet.get_noise_3d(sx as f32, sy as f32, sz as f32) as f64;
                e = q((0.39 + hn * 0.95).clamp(0.01, 0.99));
                anomaly = if physical {thermal.get_noise_3d(sx as f32,sy as f32,sz as f32) as f64*4.0} else {mn * 4.0};
                m = q(
                    (0.55 + mn * 0.7 - 0.25 * (-((lat.abs() - 25.0) / 12.0).powi(2)).exp())
                        .clamp(0.0, 1.0),
                );
            } else if physical {
                // Sample in physical coordinates. Prevailing westerlies lose
                // moisture on the lee side of regional ridges.
                let scale = climate["width_km"].as_f64().unwrap()/extent_x as f64;
                let (u,v) = ((px*scale*12.) as f32,(py*scale*12.) as f32);
                let relief = |x| 0.44 + height.get_noise_2d(x,v) as f64*0.67;
                e=q(relief(u).clamp(0.04,0.98));
                let shadow = (relief(u-192.)-e).max(0.)*0.65;
                let base = match climate["region_biome"].as_str() {
                    Some("forest")=>0.69,Some("desert")=>0.19,Some("tundra")=>0.43,_=>0.51
                };
                m=q((base+wet.get_noise_2d(u,v) as f64*0.68-shadow).clamp(0.,1.));
                anomaly=thermal.get_noise_2d(u,v) as f64*5.;
            } else if modern && climate["region_biome"] != "mixed" {
                e = q(e.clamp(0.37, 0.53));
                let base = match climate["region_biome"].as_str().unwrap_or("mixed") {
                    "forest" => 0.78,
                    "desert" => 0.10,
                    _ => 0.4,
                };
                m = q((base + wet.get_noise_2d(px as f32, py as f32) as f64 * 0.1).clamp(0.0, 1.0));
            }
            let mut cell = json!({"elevation":e,"moisture":m,"level":e,"rank":-1,"drain_to":-1,"runoff":q(0.5+m),"discharge":q(0.5+m),"biome":"grassland","lake":""});
            if modern {
                let mut temp = q(crate::geography::climate::temperature_bias(lat)
                    - (e - 0.5).max(0.0) * 55.0
                    + anomaly);
                if climate["scope"] == "region" && climate["region_biome"] == "desert" {
                    temp = temp.max(25.0)
                }
                if climate["scope"] == "region" && climate["region_biome"] == "tundra" {
                    temp = temp.min(1.0)
                }
                let b = crate::geography::climate::biome(e, m, temp, &climate);
                if physical {
                    let evaporation=(temp.max(0.)*0.009).min(0.5);
                    let infiltration=(0.35-e*0.25).max(0.1);
                    let runoff=q((m-evaporation).max(0.)*(1.-infiltration)*2.);
                    cell["runoff"]=json!(runoff);
                    cell["discharge"]=json!(runoff);
                }
                cell["latitude"] = json!(q(lat));
                cell["temperature_c"] = json!(temp);
                cell["biome"] = json!(b);
                if b == "ocean" {
                    cell["level"] = json!(crate::geography::climate::SEA_LEVEL)
                }
            }
            let i = y * w + x;
            let b = cell["biome"].as_str().unwrap();
            if (!(physical && planetary) && (x == 0 || x + 1 == w)) || y == 0 || y + 1 == h || b == "ocean" {
                seen[i] = true;
                heap.push(Flood {
                    level: cell["level"].as_f64().unwrap(),
                    index: i,
                });
            }
            cells.push(cell);
        }
    }
    while let Some(item) = heap.pop() {
        let i = item.index;
        cells[i]["rank"] = json!(order.len());
        order.push(i);
        let x = i % w;
        let y = i / w;
        for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            let nx = x as i32 + dx;
            let nx = if physical && planetary {nx.rem_euclid(w as i32)} else {nx};
            let ny = y as i32 + dy;
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let n = ny as usize * w + nx as usize;
            if seen[n] {
                continue;
            }
            seen[n] = true;
            cells[n]["drain_to"] = json!(i);
            let lev = cells[n]["elevation"]
                .as_f64()
                .unwrap()
                .max(cells[i]["level"].as_f64().unwrap());
            cells[n]["level"] = json!(lev);
            heap.push(Flood {
                level: lev,
                index: n,
            });
        }
    }
    for &i in order.iter().rev() {
        let p = cells[i]["drain_to"].as_i64().unwrap();
        if p >= 0 {
            let r = p as usize;
            let d =
                q(cells[r]["discharge"].as_f64().unwrap()
                    + cells[i]["discharge"].as_f64().unwrap());
            cells[r]["discharge"] = json!(d)
        }
    }
    let mut lakes = Vec::new();
    let mut wet_seen = vec![false; w * h];
    for i in 0..cells.len() {
        if cells[i]["biome"] == "ocean"
            || wet_seen[i]
            || cells[i]["level"].as_f64().unwrap() - cells[i]["elevation"].as_f64().unwrap() < 0.025
        {
            continue;
        }
        let level = cells[i]["level"].as_f64().unwrap();
        let mut members = vec![i];
        wet_seen[i] = true;
        let mut cur = 0;
        while cur < members.len() {
            let z = members[cur];
            cur += 1;
            let x = z % w;
            let y = z / w;
            for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                let nx = x as i32 + dx;
            let nx = if physical && planetary {nx.rem_euclid(w as i32)} else {nx};
                let ny = y as i32 + dy;
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let n = ny as usize * w + nx as usize;
                if wet_seen[n]
                    || cells[n]["biome"] == "ocean"
                    || cells[n]["level"].as_f64() != Some(level)
                    || cells[n]["level"].as_f64().unwrap() - cells[n]["elevation"].as_f64().unwrap()
                        < 0.025
                {
                    continue;
                }
                wet_seen[n] = true;
                members.push(n)
            }
        }
        if members.len() < 4 {
            continue;
        }
        members.sort_unstable();
        let id = format!("lake/{:04}", members[0]);
        let (mut lx, mut ly, mut hx, mut hy) = (w, h, 0, 0);
        for &z in &members {
            cells[z]["lake"] = json!(id);
            let (x, y) = (z % w, z / w);
            lx = lx.min(x);
            ly = ly.min(y);
            hx = hx.max(x);
            hy = hy.max(y)
        }
        lakes.push(json!({"id":id,"cells":members,"level":level,"bounds":[lx as i32*CELL,ly as i32*CELL,(hx-lx+1) as i32*CELL,(hy-ly+1) as i32*CELL]}));
    }
    let mut rivers = Vec::new();
    for i in 0..cells.len() {
        let e = cells[i]["elevation"].as_f64().unwrap();
        let m = cells[i]["moisture"].as_f64().unwrap();
        if !modern {
            cells[i]["biome"] = json!(if e >= 0.72 {
                "mountains"
            } else if e >= 0.54 {
                "hills"
            } else if e < 0.34 && m > 0.48 {
                "wetland"
            } else if m >= 0.57 {
                "dense_woods"
            } else if m >= 0.47 {
                "woodland"
            } else {
                "grassland"
            })
        }
        if !channel(&cells, i) {
            continue;
        }
        let x = (i % w) as i32;
        let y = (i / w) as i32;
        let p = [x * CELL + CELL / 2, y * CELL + CELL / 2];
        let parent = cells[i]["drain_to"].as_i64().unwrap() as i32;
        let end = if parent >= 0 {
            let r = parent as usize;
            if physical && planetary && x.abs_diff((r%w) as i32)>1 {
                // Keep a dateline crossing out of the interior of the map.
                [if x==0 {0} else {extent_x},p[1]]
            } else { [((r % w) as i32)*CELL+CELL/2,((r / w) as i32)*CELL+CELL/2] }
        } else if p[0] == CELL / 2 {
            [0, p[1]]
        } else if p[0] == extent_x - CELL / 2 {
            [extent_x, p[1]]
        } else if p[1] == CELL / 2 {
            [p[0], 0]
        } else {
            [p[0], extent_y]
        };
        let width =
            ((cells[i]["discharge"].as_f64().unwrap().sqrt() * 3.0).round() as i64).clamp(12, 64);
        rivers.push(json!({"id":format!("river/{i:04}"),"cell":i,"receiver":parent,"points":[p,end],"width":width,"shallow_bank":3}));
    }
    let seams = water_seams(&rivers, &lakes, gx, gy);
    let mut chunks = Vec::new();
    for y in 0..gy {
        for x in 0..gx {
            let edges = json!({"west":format!("v/{x}/{y}"),"east":format!("v/{}/{y}",x+1),"north":format!("h/{x}/{y}"),"south":format!("h/{x}/{}",y+1)});
            let mut biomes = Vec::new();
            let mut dry = 0;
            let mut avg = 0.0;
            for dy in 0..2 {
                for dx in 0..2 {
                    let c = &cells[(y * 2 + dy) * w + x * 2 + dx];
                    let b = c["biome"].as_str().unwrap();
                    if !matches!(b,"ocean"|"ice") && c["lake"]=="" {dry+=1;}
                    if !biomes.iter().any(|v: &Value| v.as_str() == Some(b)) {
                        biomes.push(json!(b))
                    }
                    avg += c["elevation"].as_f64().unwrap() / 4.0
                }
            }
            let cseed = crate::geography::geography_seed(seed, &format!("regional/chunk/{x}/{y}"));
            chunks.push(json!({"id":format!("{x},{y}"),"bounds":[x as i32*CHUNK,y as i32*CHUNK,CHUNK,CHUNK],"seed":cseed,"biomes":biomes,"elevation":q(avg),"edges":edges}));
            if physical { chunks.last_mut().unwrap()["dry_cells"]=json!(dry); }
        }
    }
    let version = if physical {3} else if modern { 2 } else { 1 };
    let mut result = json!({"version":1,"generator_version":version,"seed":seed,"profile_id":profile_id,"chunk_grid":[gx,gy],"chunk_size":CHUNK,"dimensions":[extent_x,extent_y],"cell_size":CELL,"cells":cells,"lakes":lakes,"rivers":rivers,"chunks":chunks,"seams":seams});
    if modern {
        result["climate"] = climate;
        let suffix = sha256_short(&format!(
            "[{gx},{gy},{}]",
            source_climate_json(&result["climate"])
        ));
        result["profile_id"] = json!(format!("{profile_id}/atlas/{suffix}"));
    }
    result
}

/// Validate by reconstructing the deterministic atlas and comparing its full
/// persisted shape. This enforces the same drainage, hydrology and seam
/// invariants as the source's detailed validator while avoiding partial checks.
pub fn validate(value: &Value) -> Vec<String> {
    let Some(obj) = value.as_object() else {
        return vec!["Incomplete regional world".into()];
    };
    let Some(grid) = value.get("chunk_grid").and_then(Value::as_array) else {
        return vec!["Invalid regional extent".into()];
    };
    if !crate::util::whole(&value["version"], 1, 1)
        || grid.len() != 2
        || !crate::util::whole(&value["seed"], 0, i32::MAX as i64)
        || value["profile_id"].as_str().map_or(true, str::is_empty)
    {
        return vec!["Invalid regional identity/version".into()];
    }
    let mut config = json!({"version":1,"chunk_grid":grid});
    let modern = crate::util::whole(&value["generator_version"], 2, 3);
    if crate::util::i(&value["generator_version"])==3 {config["landscape"]=value["climate"]["landscape"].clone();}
    if modern {
        let c = &value["climate"];
        for k in [
            "scope",
            "region_biome",
            "latitude_north",
            "latitude_south",
            "width_km",
        ] {
            if c.get(k).is_none() {
                return vec!["Invalid climate metadata".into()];
            }
            config[k] = c[k].clone();
        }
    }
    if !modern && !crate::util::whole(&value["generator_version"], 1, 1) {
        return vec!["Invalid regional identity/version".into()];
    }
    let es = config_errors(&config);
    if !es.is_empty() {
        return vec!["Invalid regional extent".into()];
    }
    let pid = value["profile_id"].as_str().unwrap();
    let base = if modern {
        pid.rsplit_once("/atlas/").map(|x| x.0).unwrap_or("")
    } else {
        pid
    };
    if base.is_empty() {
        return vec!["Invalid regional identity/version".into()];
    }
    let expected = build(crate::util::i(&value["seed"]), &config, base);
    // Godot persists integer-valued numbers as JSON floats in older and live
    // exports. Compare recursively without materializing canonical clones of
    // both large atlas trees (the world can contain 131072 sampled sectors).
    if expected.is_null() || !same_source_value(&expected, value) {
        return vec!["Regional atlas disagrees with deterministic generation or hydrology".into()];
    }
    // Keep strict size as part of the schema boundary; serde's structural comparison
    // above checks each expected key and all known fields.
    if obj.len() != if modern { 14 } else { 13 } {
        return vec!["Incomplete regional world".into()];
    }
    Vec::new()
}

fn same_source_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(an), Value::Number(bn)) => {
            if an == bn {
                return true;
            }
            let whole = |n: &serde_json::Number| {
                n.as_i64().or_else(|| {
                    n.as_f64().and_then(|f| {
                        (f.is_finite() && f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_991.0)
                            .then_some(f as i64)
                    })
                })
            };
            match (whole(an), whole(bn)) {
                (Some(x), Some(y)) => x == y,
                _ => an == bn,
            }
        }
        (Value::Array(aa), Value::Array(ba)) => {
            aa.len() == ba.len() && aa.iter().zip(ba).all(|(x, y)| same_source_value(x, y))
        }
        (Value::Object(ao), Value::Object(bo)) => {
            ao.len() == bo.len()
                && ao
                    .iter()
                    .all(|(k, x)| bo.get(k).is_some_and(|y| same_source_value(x, y)))
        }
        _ => a == b,
    }
}

pub fn chunk_contract(plan: &Value, x: usize, y: usize) -> Value {
    let Some(grid) = plan["chunk_grid"].as_array() else {
        return json!({});
    };
    let gx = grid[0].as_u64().unwrap_or(0) as usize;
    let gy = grid[1].as_u64().unwrap_or(0) as usize;
    if x >= gx || y >= gy {
        return json!({});
    }
    let manifest = &plan["chunks"][y * gx + x];
    let bounds = manifest["bounds"].as_array().unwrap();
    let (bx, by, bw, bh) = (
        bounds[0].as_i64().unwrap() as i32,
        bounds[1].as_i64().unwrap() as i32,
        bounds[2].as_i64().unwrap() as i32,
        bounds[3].as_i64().unwrap() as i32,
    );
    let w = gx * 2;
    let mut cells = Vec::new();
    for dy in 0..2 {
        for dx in 0..2 {
            cells.push(plan["cells"][(y * 2 + dy) * w + x * 2 + dx].clone())
        }
    }
    let intersects = |points: &Value, width: i32| {
        let a = &points[0];
        let b = &points[1];
        let half = (width + 1) / 2;
        let x0 = a[0].as_i64().unwrap().min(b[0].as_i64().unwrap()) as i32 - half;
        let y0 = a[1].as_i64().unwrap().min(b[1].as_i64().unwrap()) as i32 - half;
        let x1 = a[0].as_i64().unwrap().max(b[0].as_i64().unwrap()) as i32 + half + 1;
        let y1 = a[1].as_i64().unwrap().max(b[1].as_i64().unwrap()) as i32 + half + 1;
        x0 < bx + bw && x1 > bx && y0 < by + bh && y1 > by
    };
    let rivers = plan["rivers"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|r| intersects(&r["points"], r["width"].as_i64().unwrap() as i32))
                .cloned()
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let lakes = plan["lakes"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|l| {
                    let b = l["bounds"].as_array().unwrap();
                    let (lx, ly, lw, lh) = (
                        b[0].as_i64().unwrap() as i32,
                        b[1].as_i64().unwrap() as i32,
                        b[2].as_i64().unwrap() as i32,
                        b[3].as_i64().unwrap() as i32,
                    );
                    lx < bx + bw && lx + lw > bx && ly < by + bh && ly + lh > by
                })
                .cloned()
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let mut seams = Map::new();
    if let Some(edges) = manifest["edges"].as_object() {
        for (_, id) in edges {
            if let Some(v) = plan["seams"].get(id.as_str().unwrap_or("")) {
                seams.insert(id.as_str().unwrap_or("").to_owned(), v.clone());
            }
        }
    }
    let mut out = json!({"version":plan["version"],"generator_version":plan["generator_version"],"world_seed":plan["seed"],"profile_id":plan["profile_id"],"dimensions":plan["dimensions"],"cell_size":CELL,"manifest":manifest,"cells":cells,"rivers":rivers,"lakes":lakes,"seams":seams});
    if plan.get("climate").is_some() {
        out["climate"] = plan["climate"].clone()
    }
    out
}

fn height_value(noise: &FastNoiseLite, x: f64, y: f64, ex: f64, ey: f64, shift: f64) -> f64 {
    let u = x / ex;
    let v = y / ey;
    let ridge = (-(((u - (0.62 + 0.08 * (v * 8.0 + shift).sin())) / 0.09).powi(2))).exp() * 0.4;
    let mut h =
        0.3 + (1.0 - v) * 0.18 + noise.get_noise_2d(x as f32, y as f32) as f64 * 0.2 + ridge;
    for (cx, cy) in [(0.40, 0.63), (0.80, 0.39)] {
        let d = (((u - cx).powi(2) + (v - cy).powi(2)).sqrt()) / 0.075;
        h -= (1.0 - d * d).max(0.0) * 0.42
    }
    q(h.clamp(0.01, 0.99))
}
fn q(v: f64) -> f64 {
    (v * 10000.0).round() / 10000.0
}
fn channel(cells: &[Value], i: usize) -> bool {
    let c = &cells[i];
    if c["biome"] == "ocean" {
        return false;
    }
    let p = c["drain_to"].as_i64().unwrap();
    let lake = c["lake"].as_str().unwrap();
    let outlet = !lake.is_empty() && (p < 0 || cells[p as usize]["lake"].as_str() != Some(lake));
    outlet || (c["discharge"].as_f64().unwrap() >= 16.0 && lake.is_empty())
}
fn water_seams(rivers: &[Value], lakes: &[Value], gx: usize, gy: usize) -> Value {
    let mut out = Map::new();
    for y in 0..gy {
        for x in 0..=gx {
            out.insert(format!("v/{x}/{y}"), json!({"rivers":[],"lakes":[]}));
        }
    }
    for y in 0..=gy {
        for x in 0..gx {
            out.insert(format!("h/{x}/{y}"), json!({"rivers":[],"lakes":[]}));
        }
    }
    for r in rivers {
        let a = &r["points"][0];
        let b = &r["points"][1];
        let half = (r["width"].as_i64().unwrap() as i32 + 1) / 2;
        let x0 = a[0].as_i64().unwrap().min(b[0].as_i64().unwrap()) as i32 - half;
        let x1 = a[0].as_i64().unwrap().max(b[0].as_i64().unwrap()) as i32 + half + 1;
        let y0 = a[1].as_i64().unwrap().min(b[1].as_i64().unwrap()) as i32 - half;
        let y1 = a[1].as_i64().unwrap().max(b[1].as_i64().unwrap()) as i32 + half + 1;
        for y in 0..gy {
            for x in 0..=gx {
                if x0 < x as i32 * CHUNK + 1
                    && x1 > x as i32 * CHUNK
                    && y0 < y as i32 * CHUNK + CHUNK
                    && y1 > y as i32 * CHUNK
                {
                    out.get_mut(&format!("v/{x}/{y}")).unwrap()["rivers"]
                        .as_array_mut()
                        .unwrap()
                        .push(r["id"].clone())
                }
            }
        }
        for y in 0..=gy {
            for x in 0..gx {
                if x0 < x as i32 * CHUNK + CHUNK
                    && x1 > x as i32 * CHUNK
                    && y0 < y as i32 * CHUNK + 1
                    && y1 > y as i32 * CHUNK
                {
                    out.get_mut(&format!("h/{x}/{y}")).unwrap()["rivers"]
                        .as_array_mut()
                        .unwrap()
                        .push(r["id"].clone())
                }
            }
        }
    }
    for l in lakes {
        let b = l["bounds"].as_array().unwrap();
        let (x0, y0, x1, y1) = (
            b[0].as_i64().unwrap() as i32 - 1,
            b[1].as_i64().unwrap() as i32 - 1,
            b[0].as_i64().unwrap() as i32 + b[2].as_i64().unwrap() as i32 + 1,
            b[1].as_i64().unwrap() as i32 + b[3].as_i64().unwrap() as i32 + 1,
        );
        for y in 0..gy {
            for x in 0..=gx {
                if x0 < x as i32 * CHUNK + 1
                    && x1 > x as i32 * CHUNK
                    && y0 < y as i32 * CHUNK + CHUNK
                    && y1 > y as i32 * CHUNK
                {
                    out.get_mut(&format!("v/{x}/{y}")).unwrap()["lakes"]
                        .as_array_mut()
                        .unwrap()
                        .push(l["id"].clone())
                }
            }
        }
        for y in 0..=gy {
            for x in 0..gx {
                if x0 < x as i32 * CHUNK + CHUNK
                    && x1 > x as i32 * CHUNK
                    && y0 < y as i32 * CHUNK + 1
                    && y1 > y as i32 * CHUNK
                {
                    out.get_mut(&format!("h/{x}/{y}")).unwrap()["lakes"]
                        .as_array_mut()
                        .unwrap()
                        .push(l["id"].clone())
                }
            }
        }
    }
    Value::Object(out)
}
fn source_climate_json(v: &Value) -> String {
    // GDScript Dictionary iteration follows its deterministic hash-table order;
    // for the climate keys this matches serde_json's sorted object order.
    serde_json::to_string(v).unwrap_or_default()
}
fn sha256_short(s: &str) -> String {
    use sha2::Digest;
    let d = sha2::Sha256::digest(s.as_bytes());
    d[..6].iter().map(|b| format!("{b:02x}")).collect()
}
