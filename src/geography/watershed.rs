//! Version-three habitat and production. All food flows use integer thousandths.
//! Difference of cumulative production preserves fractions across skipped days.
use crate::util::i;
use serde_json::{json, Value};

pub fn active(plan: &Value) -> bool {
    i(&plan["generator_version"]) == 3
}

pub fn habitat(plan: &Value, x: usize, y: usize) -> Value {
    let cols = i(&plan["chunk_grid"][0]) as usize;
    let chunk = &plan["chunks"][y * cols + x];
    let mut land = 0;
    let mut forest = 0;
    let mut soil = 0.0;
    let mut water = false;
    let mut temperature = 0.0;
    let mut lat = 0.0;
    for dy in 0..2 {
        for dx in 0..2 {
            let c = &plan["cells"][(y * 2 + dy) * cols * 2 + x * 2 + dx];
            if c["biome"] == "ocean" || c["biome"] == "ice" {
                continue;
            }
            if c["lake"] != "" {
                water = true;
                continue;
            }
            land += 1;
            if matches!(
                c["biome"].as_str(),
                Some("woodland" | "rainforest" | "dense_woods")
            ) {
                forest += 1;
            }
            let moisture = c["moisture"].as_f64().unwrap_or_default();
            let t = c["temperature_c"].as_f64().unwrap_or_default();
            let bank = c["discharge"].as_f64().unwrap_or_default() >= 8.;
            water |= bank || moisture >= 0.46;
            temperature += t;
            lat += c["latitude"].as_f64().unwrap_or_default();
            soil += (moisture + if bank { 0.38 } else { 0.0 }).min(1.);
        }
    }
    let n = f64::from(land.max(1));
    let warm = temperature / n;
    let coast = chunk["biomes"]
        .as_array()
        .is_some_and(|a| a.iter().any(|b| b == "ocean"));
    let width = plan["climate"]["width_km"].as_f64().unwrap_or_default() / cols as f64;
    let projection = if plan["climate"]["scope"] == "planet" {
        (lat / n).to_radians().cos().max(0.)
    } else {
        1.
    };
    let area = (width * width * projection * f64::from(land) / 4.).min(std::f64::consts::PI * 100.);
    let slope = chunk["elevation"].as_f64().unwrap_or(1.);
    let base = if land == 0 || slope >= 0.8 {
        0
    } else if forest > 0 {
        4
    } else if water && (coast || warm < 4.) {
        3
    } else if water && soil / n >= 0.3 {
        4
    } else if soil / n >= 0.18 {
        1
    } else {
        0
    };
    let milli = (f64::from(base) * area * 25.).round() as i64;
    // Riparian scrub and driftwood are finite, even on treeless floodplains.
    let timber = if forest > 0 {
        forest * 6
    } else if water && base > 0 {
        4
    } else {
        0
    };
    let viable = water && timber >= 4 && milli > 0 && warm > -8. && warm < 40.;
    json!({"water":water,"forest":forest,"timber":timber,"temperature":warm,"coast":coast,
        "viable":viable,"base":base,"soil":soil/n,"area":(area*10000.).round()/10000.,
        "daily_milli":milli,"latitude":lat/n})
}

pub fn growth(milli: i64, latitude: f64, from: i64, to: i64) -> i64 {
    // A 365-day year with opposed winter and summer and five shoulder days.
    // The annual integral is exactly 365 times the baseline.
    let amplitude = (latitude.abs() / 90. * 800.).round() as i128;
    let offset = if latitude < 0. { 182 } else { 0 };
    let cumulative = |day: i64| {
        let d = (day + offset).rem_euclid(365);
        let seasonal = -(d.min(91)) + (d - 91).clamp(0, 182) - (d - 273).clamp(0, 91);
        (i128::from(day) * 1000 + i128::from(seasonal) * amplitude) * i128::from(milli) / 1_000_000
    };
    (cumulative(to) - cumulative(from)).clamp(0, i128::from(i64::MAX)) as i64
}

#[test]
fn renewal_survives_subunit_rates_and_partial_intervals() {
    for latitude in [-65., 0., 65.] {
        assert_eq!(growth(400, latitude, 0, 365), 146);
        assert_eq!(
            (1..=365)
                .map(|d| growth(400, latitude, d - 1, d))
                .sum::<i64>(),
            146
        );
    }
}

/// Reconstruct the growing season only on maturity. No daily per-plot logs.
/// The same climate observations drive migrating animals and field production.
pub fn crop_factor(plan: &Value, chunk: &Value, day: i64) -> f64 {
    let point = (i(&chunk[0]) as usize, i(&chunk[1]) as usize);
    let h = habitat(plan, point.0, point.1);
    let mut soil = 60. * h["soil"].as_f64().unwrap_or_default();
    let mut snow = 0.0_f64;
    let mut usable = 0.;
    for date in day - 89..=day {
        let obs = super::wildlife::weather(plan, point, date);
        let t = obs["temperature_c"].as_f64().unwrap_or_default();
        let melt = snow.min(t.max(0.) * 1.5);
        snow -= melt;
        if obs["precipitation"] == "snow" {
            snow += 8.;
        }
        if obs["precipitation"] == "rain" {
            soil += 8.;
        }
        soil = (soil + melt - 0.09 * t.max(0.) - 0.4).clamp(0., 60.);
        let heat = ((t - 2.) / 10.).clamp(0., 1.) * ((42. - t) / 10.).clamp(0., 1.);
        usable += heat * (soil / 18.).min(1.);
    }
    usable / 90.
}

/// Earlier atlases treated an entire coastal sector as ocean.
pub fn blocked(chunk: &Value) -> bool {
    chunk["dry_cells"].as_f64().map_or_else(
        || {
            chunk["biomes"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == "ocean"))
        },
        |count| count == 0.,
    )
}
