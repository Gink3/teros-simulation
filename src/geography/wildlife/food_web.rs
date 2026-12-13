//! Daily competition for edible biomass. A cohort's cumulative flows survive
//! movement, so following a herd across a border never creates a fresh stock.
use crate::util::{i, s, whole};
use serde_json::{json, Value};

pub(crate) fn yield_per_animal(species: &str) -> i64 {
    match species {
        "waterfowl" => 2,
        "boar" => 8,
        "deer" | "caribou" => 12,
        _ => 0,
    }
}

/// Called only for the outstanding demand of a paid gathering action.
/// One kill per cohort and day. Meat beyond carrying capacity spoils.
pub fn hunt(model: &mut Value, chunk: &Value, day: i64, hunter: &str, need: i64) -> i64 {
    if hunter.is_empty() || need <= 0 || i(&model["last_day"]) + 1 != day {
        return 0;
    }
    let Some(rows) = model.get_mut("cohorts").and_then(Value::as_array_mut) else {
        return 0;
    };
    for c in rows {
        let yield_meals = yield_per_animal(s(&c["species"]));
        if yield_meals == 0
            || c.get("hunted").is_none()
            || c["chunk"] != *chunk
            || i(&c["population"]) <= 0
            || c["last_hunt"]["day"] == day
        {
            continue;
        }
        let meals = yield_meals.min(need);
        c["hunted"] = json!(i(&c["hunted"]) + 1);
        c["meat"] = json!(i(&c["meat"]) + meals);
        c["spoiled"] = json!(i(&c["spoiled"]) + yield_meals - meals);
        c["last_hunt"] = json!({"day":day,"chunk":chunk,"hunter":hunter,"meals":meals});
        c["population"] = json!(i(&c["population"]) - 1);
        return meals;
    }
    0
}

pub fn init(c: &mut Value) {
    for key in [
        "hunted",
        "meat",
        "spoiled",
        "predated",
        "kills",
        "demand",
        "grazed",
        "hunger",
        "extinct_day",
    ] {
        c[key] = json!(0);
    }
    c["last_hunt"] = json!({});
    c["last_kill"] = json!({});
}

// A pack travels toward nearby large prey. Its stored carcass feeds it for
// seven days. Once the pack runs out, only prey in its current sector count.
fn predation(model: &mut Value, idx: usize, day: i64) {
    let rows = model["cohorts"].as_array_mut().unwrap();
    let pack = &rows[idx];
    if pack["last_kill"].get("day").is_some_and(|d| day - i(d) < 7) {
        return;
    }
    let candidate = rows
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            c["chunk"] == pack["chunk"]
                && i(&c["population"]) > 0
                && matches!(s(&c["species"]), "caribou" | "deer" | "boar")
        })
        .max_by_key(|(_, c)| i(&c["population"]))
        .map(|(i, _)| i);
    if let Some(prey) = candidate {
        let receipt = json!({"day":day,"prey":rows[prey]["id"],"chunk":pack["chunk"]});
        rows[prey]["population"] = json!(i(&rows[prey]["population"]) - 1);
        rows[prey]["predated"] = json!(i(&rows[prey]["predated"]) + 1);
        rows[idx]["kills"] = json!(i(&rows[idx]["kills"]) + 1);
        rows[idx]["last_kill"] = receipt;
        rows[idx]["hunger"] = json!(0);
    } else {
        rows[idx]["hunger"] = json!((i(&rows[idx]["hunger"]) + 1).min(30));
    }
}

pub fn feed(world: &mut Value, day: i64) {
    if !crate::geography::living(&world["regional_plan"])
        || i(&world["regional_wildlife"]["last_day"]) + 1 != day
    {
        return;
    }
    let mut model = world["regional_wildlife"].take();
    let count = crate::util::array(&model["cohorts"]).len();
    for idx in 0..count {
        let c = &mut model["cohorts"][idx];
        let population = i(&c["population"]);
        if population <= 0 {
            continue;
        }
        if c["species"] == "wolf" {
            predation(&mut model, idx, day);
            continue;
        }
        let point = (i(&c["chunk"][0]) as usize, i(&c["chunk"][1]) as usize);
        // Only the human-edible fraction of wild forage is shared. Smaller
        // cohorts take fractional shares on staggered days. Waterfowl also
        // feed on aquatic matter outside this land biomass budget.
        if c["species"] == "waterfowl" {
            continue;
        }
        let need = (population + (day + idx as i64) % 10) / 10;
        if need == 0 {
            continue;
        }
        let actual = crate::geography::watershed::graze(world, point, day, need);
        c["demand"] = json!(i(&c["demand"]) + need);
        c["grazed"] = json!(i(&c["grazed"]) + actual);
        c["hunger"] = json!((i(&c["hunger"]) + need - 2 * actual).clamp(0, 30));
    }
    world["regional_wildlife"] = model;
}

/// Sum suitable square kilometres, correcting longitude scale poleward.
/// Stratified selection on the cumulative area keeps tiny coastal remnants
/// from receiving the weight of an entire sector at coarse resolutions.
pub fn locations(plan: &Value, species: &str) -> Vec<usize> {
    let columns = i(&plan["chunk_grid"][0]) as usize;
    let height = i(&plan["chunk_grid"][1]) as usize;
    let climate = &plan["climate"];
    let cell = climate["width_km"].as_f64().unwrap_or_default() / columns as f64
        * climate["height_km"].as_f64().unwrap_or_default()
        / height as f64
        / 4.;
    let mut cumulative = Vec::new();
    let mut total = 0.;
    let prefs = super::species(species).unwrap().3;
    for (index, sample) in crate::util::array(&plan["cells"]).iter().enumerate() {
        let biome = s(&sample["biome"]);
        let point = (index % (2 * columns) / 2, index / (4 * columns));
        if !prefs.iter().any(|&(name, w)| name == biome && w >= 3)
            || sample["lake"] != ""
            || super::habitat(plan, point, species) < 3
        {
            continue;
        }
        let area = if climate["scope"] == "planet" {
            cell * sample["latitude"]
                .as_f64()
                .unwrap_or_default()
                .to_radians()
                .cos()
                .max(0.)
        } else {
            cell
        };
        total += area;
        cumulative.push((total, point.1 * columns + point.0));
    }
    // Tracked populations remain a sample on very large worlds. The maximum
    // is four groups of 22 herbivore/omnivore cohorts plus eight packs.
    let (territory, limit) = if species == "wolf" {
        (8192., 8)
    } else {
        (2048., 22)
    };
    let n = ((total / territory).round() as usize)
        .max(usize::from(total >= territory / 16.))
        .min(limit);
    (0..n)
        .map(|j| {
            let sample = super::roll(i(&plan["seed"]), &format!("{species}/arrival/{j}"), 100000);
            let offset = total * ((j as f64 + sample as f64 / 100000.) / n as f64);
            cumulative[cumulative.partition_point(|(a, _)| *a <= offset)].1
        })
        .collect()
}

pub fn valid(c: &Value, model: &Value, plan: &Value, day: i64, partial: bool) -> bool {
    let start = i(&model["started_day"]);
    let elapsed = day - start;
    let today = day + i64::from(partial);
    let species = s(&c["species"]);
    let wolf = species == "wolf";
    let meat = yield_per_animal(species);
    let hunted = i(&c["hunted"]);
    let kills = i(&c["kills"]);
    let extinct = i(&c["extinct_day"]);
    if crate::geography::agrarian(plan)
        && (!whole(
            &c["captured"],
            0,
            if wolf { 0 } else { 2 * (today - start) },
        ) || i(&c["captured"]) % 2 != 0)
    {
        return false;
    }
    if !whole(&c["hunted"], 0, if wolf { 0 } else { today - start })
        || !whole(&c["kills"], 0, if wolf { (elapsed + 6) / 7 } else { 0 })
        || !whole(
            &c["predated"],
            0,
            if wolf || species == "waterfowl" {
                0
            } else {
                elapsed * 8
            },
        )
        || !whole(&c["meat"], hunted, hunted * meat)
        || !whole(&c["spoiled"], 0, hunted * meat)
        || i(&c["spoiled"]) + i(&c["meat"]) != hunted * meat
        || !whole(
            &c["demand"],
            0,
            if wolf || species == "waterfowl" {
                0
            } else {
                elapsed * 100
            },
        )
        || !whole(&c["grazed"], 0, i(&c["demand"]))
        || !whole(&c["hunger"], 0, 30)
        || !whole(&c["extinct_day"], 0, day)
        || (extinct > 0 && (i(&c["population"]) != 0 || extinct <= start))
        || (extinct == 0
            && i(&c["population"]) == 0
            && !(partial && c["last_hunt"]["day"] == today))
    {
        return false;
    }
    let receipt = |r: &Value, count: i64, through: i64| {
        if count == 0 {
            return r.as_object().is_some_and(|m| m.is_empty());
        }
        r.is_object()
            && whole(&r["day"], start + 1, through)
            && (extinct == 0 || i(&r["day"]) <= extinct)
            && r["chunk"].as_array().is_some_and(|a| {
                a.len() == 2
                    && whole(&a[0], 0, i(&plan["chunk_grid"][0]) - 1)
                    && whole(&a[1], 0, i(&plan["chunk_grid"][1]) - 1)
            })
    };
    let h = &c["last_hunt"];
    let k = &c["last_kill"];
    receipt(h, hunted, today)
        && receipt(k, kills, day)
        && (hunted == 0
            || (!s(&h["hunter"]).is_empty()
                && whole(&h["meals"], 1, meat)
                && i(&h["day"]) >= start + hunted
                && i(&h["meals"]) <= i(&c["meat"])
                && (i(&h["day"]) <= day || h["chunk"] == c["chunk"])))
        && (kills == 0
            || (i(&k["day"]) >= start + 1 + (kills - 1) * 7
                && crate::util::array(&model["cohorts"])
                    .iter()
                    .any(|prey| prey["id"] == k["prey"] && i(&prey["predated"]) > 0)))
}
