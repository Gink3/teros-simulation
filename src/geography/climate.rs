//! Physical scale and climate formulas used by regional atlas generation.
use serde_json::{json, Value};

pub const SEA_LEVEL: f64 = 0.36;
pub const PRESETS: &[&str] = &["mixed", "forest", "desert", "tundra"];

pub fn settings(config: &Value) -> Value {
    let scope = config
        .get("scope")
        .and_then(Value::as_str)
        .unwrap_or("region");
    let planet = scope == "planet";
    let grid = config.get("chunk_grid").and_then(Value::as_array);
    let gx = grid
        .and_then(|a| a.first())
        .and_then(Value::as_f64)
        .unwrap_or(32.0);
    let gy = grid
        .and_then(|a| a.get(1))
        .and_then(Value::as_f64)
        .unwrap_or(32.0);
    let width = config
        .get("width_km")
        .and_then(Value::as_f64)
        .unwrap_or(if planet { 40000.0 } else { 256.0 });
    json!({"scope":scope,"region_biome":config.get("region_biome").and_then(Value::as_str).unwrap_or("mixed"),
      "latitude_north":if planet {90.0} else {config.get("latitude_north").and_then(Value::as_f64).unwrap_or(45.0)},
      "latitude_south":if planet {-90.0} else {config.get("latitude_south").and_then(Value::as_f64).unwrap_or(35.0)},
      "width_km":width,"height_km":if planet {width*0.5} else {width*gy/gx},
      "projection":"equirectangular","grid_role":"atlas_sectors"})
}

pub fn errors(config: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(obj) = config.as_object() {
        for k in obj.keys() {
            if ![
                "version",
                "landscape",
                "chunk_grid",
                "scope",
                "region_biome",
                "latitude_north",
                "latitude_south",
                "width_km",
            ]
            .contains(&k.as_str())
            {
                out.push(format!("Unknown world generation setting: {k}"));
            }
        }
    }
    if config.get("landscape").is_some_and(|v|v!="watershed_v1" && v!="living_v1" && v!="living_v2" && v!="living_v3"){out.push("Unknown landscape".into());}
    let scope = config.get("scope").and_then(Value::as_str).unwrap_or("region");
    let biome = config
        .get("region_biome")
        .and_then(Value::as_str)
        .unwrap_or("mixed");
    if !["planet", "region"].contains(&scope) || !PRESETS.contains(&biome) {
        out.push("Choose planet/region and a supported region biome".into());
        return out;
    }
    for (key, default) in [("latitude_north", 45.0), ("latitude_south", 35.0)] {
        if let Some(v) = config.get(key) {
            if !finite_in(v, -90.0, 90.0) {
                out.push("Latitudes must be between -90 and 90 degrees".into());
            }
        }
        let _ = default;
    }
    let settings = settings(config);
    if settings["latitude_north"].as_f64().unwrap_or(45.0)
        <= settings["latitude_south"].as_f64().unwrap_or(35.0)
    {
        out.push("Northern latitude must exceed southern latitude".into());
    }
    if config
        .get("width_km")
        .is_some_and(|v| !finite_in(v, f64::MIN_POSITIVE, 25_000_000.0))
    {
        out.push(
            "Physical width must be positive and fit one million 25-km travel days (25000000 km)"
                .into(),
        );
    }
    if scope == "planet" && biome != "mixed" {
        out.push("Planet mode uses its latitude-driven biome distribution".into());
    }
    if scope == "planet" {
        if let Some(a) = config.get("chunk_grid").and_then(Value::as_array) {
            if a.len() >= 2 && crate::util::i(&a[0]) != crate::util::i(&a[1]) * 2 {
                out.push("Planet atlas width must be twice its height for square equirectangular samples".into());
            }
        }
    }
    out
}

pub fn latitude(row: usize, rows: usize, climate: &Value) -> f64 {
    let n = climate["latitude_north"].as_f64().unwrap_or(45.0);
    let s = climate["latitude_south"].as_f64().unwrap_or(35.0);
    n + (s - n) * (row as f64 + 0.5) / rows as f64
}
pub fn temperature_bias(lat: f64) -> f64 {
    -25.0 + 55.0 * lat.to_radians().cos()
}
pub fn biome(e: f64, m: f64, t: f64, c: &Value) -> &'static str {
    if c["scope"] == "planet" && e < SEA_LEVEL {
        return "ocean";
    }
    if e >= 0.72 {
        return "mountains";
    }
    if t < -8.0 {
        return "ice";
    }
    if t < 3.0 {
        return "tundra";
    }
    if e >= 0.54 {
        return "hills";
    }
    if c["scope"] == "region" && c["landscape"]!="watershed_v1" && c["landscape"]!="living_v1" && c["landscape"]!="living_v2" && c["landscape"]!="living_v3" {
        match c["region_biome"].as_str().unwrap_or("mixed") {
            "forest" => return "dense_woods",
            "desert" => return "desert",
            "tundra" => return "tundra",
            _ => (),
        }
    }
    if m < 0.30 && t > 16.0 {
        return "desert";
    }
    if m < 0.40 && t > 22.0 {
        return "savanna";
    }
    if e < 0.40 && m > 0.60 {
        return "wetland";
    }
    if t > 22.0 && m > 0.60 {
        return "rainforest";
    }
    if m >= 0.57 {
        "dense_woods"
    } else if m >= 0.47 {
        "woodland"
    } else {
        "grassland"
    }
}
fn finite_in(v: &Value, lo: f64, hi: f64) -> bool {
    v.as_f64()
        .is_some_and(|x| x.is_finite() && x >= lo && x <= hi)
}
