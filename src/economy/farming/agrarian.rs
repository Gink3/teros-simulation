//! Climate selects a local grain from the same finite household seed kit.
//! Fertility is measured in thousandths. No field gets an extra harvest
//! for resting or fertilizing: these inputs only affect the next crop.
use crate::util::{i, s, whole};
use serde_json::{json, Value};

pub fn profile(h: &Value, elevation: f64) -> Value {
    let temperature = h["temperature"].as_f64().unwrap_or_default();
    let latitude = h["latitude"].as_f64().unwrap_or_default();
    let moisture = h["soil"].as_f64().unwrap_or_default();
    let crop = crate::geography::watershed::grain(h);
    let peak = temperature + 12. * latitude.to_radians().sin().abs();
    let min_soil = if crop == "millet" { 0.12 } else { 0.27 };
    let suitable = h["water"] == true
        && h["area"].as_f64().unwrap_or_default() > 0.
        && moisture >= min_soil
        && peak > 5.
        && temperature < 36.
        && elevation < 0.72;
    json!({"suitable":suitable,"crop":crop,"temperature":temperature,"latitude":latitude,
        "moisture":moisture,"watershed":true})
}

pub fn sowable(plot: &Value, day: i64, climate: &Value) -> bool {
    if climate.get("crop").is_none() {
        return super::in_season(day, climate);
    }
    // Permit a second planting only after a month's rest. Exhausted soil
    // needs a longer fallow, even in year-round growing regions.
    if i(&plot["cycle"]) > 0 {
        let rest = day - i(&plot["last_event_day"]);
        if rest < 30 || i(&plot["fertility"]) + rest / 2 < 250 {
            return false;
        }
    }
    let lat = climate["latitude"].as_f64().unwrap_or_default();
    let d = (day - if lat < 0. { 182 } else { 0 }).rem_euclid(365);
    match s(&climate["crop"]) {
        "barley" => (110..156).contains(&d),
        "millet" => lat.abs() < 15. || (42..105).contains(&d) || (201..245).contains(&d),
        _ => super::in_season(day, climate),
    }
}

pub fn duration(crop: &str) -> i64 {
    match crop {
        "barley" => 70,
        "millet" => 75,
        _ => super::GROW_DAYS,
    }
}

const NUTRIENTS: i64 = 60;

fn fallow(plot: &Value, day: i64) -> (i64, i64) {
    let days = (day - i(&plot["last_event_day"])).max(0);
    (days, (days / 2).min((1000 - i(&plot["fertility"])).max(0)))
}

pub fn request(plot: &Value, day: i64) -> i64 {
    if i(&plot["cycle"]) == 0 {
        return 2;
    }
    let room = 1000 - i(&plot["fertility"]) - fallow(plot, day).1;
    (room / NUTRIENTS).clamp(0, 2)
}

pub fn plant(plot: &mut Value, day: i64, climate: &Value, manure: i64) {
    let crop = s(&climate["crop"]);
    let moisture = climate["moisture"].as_f64().unwrap_or_default();
    let (rest, recovered) = if i(&plot["cycle"]) == 1 {
        let initial = 500 + (350. * moisture).round() as i64;
        plot["initial_fertility"] = json!(initial);
        plot["fertility"] = json!(initial);
        (0, 0)
    } else {
        fallow(plot, day)
    };
    let available = i(&plot["fertility"]) + recovered + manure * NUTRIENTS;
    let (maximum, cost) = match crop {
        "barley" => (480, 125),
        "millet" => (460, 110),
        _ => (720, 180),
    };
    let spent = available.min(cost);
    plot["crop"] = json!(crop);
    plot["fallow_days"] = json!(rest);
    plot["manure_applied"] = json!(manure);
    plot["manure_total"] = json!(i(&plot["manure_total"]) + manure);
    plot["soil_recovered"] = json!(i(&plot["soil_recovered"]) + recovered);
    plot["soil_spent"] = json!(i(&plot["soil_spent"]) + spent);
    plot["fertility"] = json!(available - spent);
    plot["mature_day"] = json!(day + duration(crop));
    plot["potential"] = json!(available * maximum / 1000);
    plot["season_factor"] = Value::Null;
}

pub fn valid(plot: &Value, day: i64) -> bool {
    let cycle = i(&plot["cycle"]);
    if cycle < 1 || !matches!(s(&plot["crop"]), "barley" | "millet" | "wheat") {
        return false;
    }
    let growing = plot["phase"] == "growing";
    whole(&plot["initial_fertility"], 500, 850)
        && whole(&plot["fertility"], 0, 1000)
        && whole(&plot["soil_recovered"], 0, day / 2)
        && whole(&plot["soil_spent"], 0, cycle * 180)
        && whole(&plot["fallow_days"], if cycle == 1 { 0 } else { 30 }, day)
        && whole(&plot["manure_applied"], 0, 2)
        && whole(&plot["manure_total"], i(&plot["manure_applied"]), cycle * 2)
        && ((growing && plot["season_factor"].is_null())
            || (!growing && whole(&plot["season_factor"], 0, 1000)))
        && i(&plot["fertility"]) + i(&plot["soil_spent"])
            == i(&plot["initial_fertility"])
                + i(&plot["soil_recovered"])
                + NUTRIENTS * i(&plot["manure_total"])
}

pub fn describe(plot: &Value, record: &mut Value) {
    if plot.get("crop").is_some() {
        for key in [
            "crop",
            "fertility",
            "manure_applied",
            "fallow_days",
            "season_factor",
        ] {
            record[key] = plot[key].clone();
        }
    }
}
