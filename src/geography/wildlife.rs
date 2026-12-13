//! Tracked regional animal cohorts, seasonal weather and persisted travel.
mod food_web;
pub(crate) use food_web::yield_per_animal;
pub use food_web::{feed, hunt};
use serde_json::{json, Map, Value};
use sha2::Digest;
use std::collections::{HashMap, HashSet};

const SPECIES: [(&str, &str, i64, &[(&str, i64)]); 5] = [
    (
        "deer",
        "herd",
        20,
        &[
            ("woodland", 8),
            ("dense_woods", 7),
            ("grassland", 6),
            ("rainforest", 4),
            ("hills", 3),
            ("wetland", 2),
        ],
    ),
    (
        "boar",
        "resident",
        5,
        &[
            ("woodland", 8),
            ("dense_woods", 9),
            ("rainforest", 7),
            ("wetland", 4),
            ("grassland", 2),
        ],
    ),
    (
        "waterfowl",
        "seasonal_migrant",
        300,
        &[
            ("wetland", 12),
            ("grassland", 5),
            ("woodland", 3),
            ("dense_woods", 2),
            ("hills", 2),
            ("rainforest", 3),
            ("tundra", 2),
            ("desert", 1),
            ("ice", 1),
            ("mountains", 1),
            ("ocean", 1),
        ],
    ),
    (
        "caribou",
        "herd",
        25,
        &[
            ("tundra", 8),
            ("hills", 2),
            ("mountains", 2),
            ("woodland", 2),
        ],
    ),
    (
        "wolf",
        "pack",
        32,
        &[
            ("tundra", 6),
            ("woodland", 7),
            ("hills", 4),
            ("dense_woods", 7),
            ("grassland", 4),
            ("mountains", 2),
            ("wetland", 2),
            ("rainforest", 3),
            ("savanna", 3),
        ],
    ),
];

pub fn initialize(plan: &Value, day: i64) -> Value {
    let mut cohorts = Vec::new();
    let gx = plan["chunk_grid"][0].as_i64().unwrap_or(0) as usize;
    for (species, behavior, _, _) in SPECIES {
        if !super::living(plan) && matches!(species, "caribou" | "wolf") {
            continue;
        }
        let locations = if super::living(plan) {
            food_web::locations(plan, species)
        } else {
            let mut eligible = Vec::new();
            for index in 0..plan["chunks"].as_array().map_or(0, |a| a.len()) {
                let p = (index % gx, index / gx);
                if habitat(plan, p, species) >= 3 {
                    eligible.push(index)
                }
            }
            let count = if eligible.is_empty() {
                0
            } else {
                32.min((eligible.len() / 16).max(1))
            };
            (0..count)
                .map(|index| {
                    let first = index * eligible.len() / count;
                    let end = (index + 1) * eligible.len() / count;
                    eligible[first
                        + roll(
                            plan["seed"].as_i64().unwrap_or(0),
                            &format!("{species}/arrival/{index}"),
                            (end - first).max(1),
                        )]
                })
                .collect()
        };
        for (index, tile) in locations.into_iter().enumerate() {
            let p = (tile % gx, tile / gx);
            let size = (if species == "waterfowl" {
                8
            } else if species == "deer" {
                6
            } else {
                2
            }) + roll(
                plan["seed"].as_i64().unwrap_or(0),
                &format!("{species}/size/{index}"),
                8,
            ) as i64;
            let lat = cell_latitude(plan, p);
            cohorts.push(json!({"id":format!("wildlife/{species}/{index}"),"name":format!("{species} {behavior} {}",index+1),"species":species,"behavior":behavior,"chunk":[p.0,p.1],"home_latitude":lat,"population":size,"opening_population":size,"last_action":"declared opening cohort","last_decision":{},"journey":{}}));
        }
    }
    if super::watershed::active(plan) {
        for c in &mut cohorts {
            c["births"] = json!(0);
            c["deaths"] = json!(0);
            if super::living(plan) {
                food_web::init(c);
                if super::agrarian(plan) {
                    c["captured"] = json!(0);
                }
            }
        }
    }
    let population: i64 = cohorts
        .iter()
        .map(|c| c["population"].as_i64().unwrap_or(0))
        .sum();
    let profile = plan["profile_id"].clone();
    json!({"atlas":{"seed":plan["seed"],"profile_id":profile,"chunk_grid":plan["chunk_grid"]},"opening_population":population,"opening_cohort_count":cohorts.len(),"version":1,"started_day":day,"last_day":day,"origin":"tracked opening animal cohorts; untracked wildlife is not measured; no past movements inferred","cohorts":cohorts,"movements":[]})
}

pub fn weather(plan: &Value, p: (usize, usize), day: i64) -> Value {
    let gx = plan["chunk_grid"][0].as_i64().unwrap_or(1) as usize;
    let mut latitude = 0.0;
    let mut base = 0.0;
    let mut moisture = 0.0;
    for dy in 0..2 {
        for dx in 0..2 {
            let c = &plan["cells"][(p.1 * 2 + dy) * gx * 2 + p.0 * 2 + dx];
            latitude += c["latitude"].as_f64().unwrap_or(40.0) / 4.0;
            base += c["temperature_c"].as_f64().unwrap_or(15.0) / 4.0;
            moisture += c["moisture"].as_f64().unwrap_or(0.0) / 4.0;
        }
    }
    let hemisphere = if latitude >= 0.0 { 1.0 } else { -1.0 };
    let cycle = (std::f64::consts::TAU * (day as f64 - 172.0) / 365.0).cos() * hemisphere;
    let seed = plan["seed"].as_i64().unwrap_or(0);
    let anomaly =
        (roll(seed, &format!("weather/{}/{}/{day}", p.0, p.1), 401) as i64 - 200) as f64 / 100.0;
    let temp = round_to(
        base + 12.0 * latitude.abs().to_radians().sin() * cycle + anomaly,
        2,
    );
    let wet =
        roll(seed, &format!("rain/{}/{}/{day}", p.0, p.1), 10000) < (moisture * 6000.0) as usize;
    json!({"day":day,"temperature_c":temp,"precipitation":if wet&&temp<=0.0{"snow"}else if wet{"rain"}else{"dry"},"source":"regional climate-season weather model v1"})
}

fn separation(plan: &Value, a: (usize, usize), b: (usize, usize)) -> usize {
    let dx = a.0.abs_diff(b.0);
    let gx = crate::util::i(&plan["chunk_grid"][0]) as usize;
    let horizontal = if super::wraps(plan) && dx < gx {
        dx.min(gx - dx)
    } else {
        dx
    };
    horizontal + a.1.abs_diff(b.1)
}

fn leg_metres(plan: &Value, a: (usize, usize), b: (usize, usize)) -> i64 {
    let climate = &plan["climate"];
    let mut length =
        climate["width_km"].as_f64().unwrap_or(256.) / plan["chunk_grid"][0].as_f64().unwrap_or(1.);
    if super::wraps(plan) {
        if a.0 == b.0 {
            length = climate["height_km"].as_f64().unwrap_or_default()
                / plan["chunk_grid"][1].as_f64().unwrap_or(1.);
        } else {
            let rows = plan["chunk_grid"][1].as_f64().unwrap_or(1.);
            let latitude = 90. - 180. * (a.1 as f64 + 0.5) / rows;
            length *= latitude.to_radians().cos();
        }
    }
    ((length * 1000.).ceil() as i64).max(1)
}

pub fn advance(model: &mut Value, plan: &Value, day: i64) {
    let last = crate::util::i(&model["last_day"]);
    let gx = plan["chunk_grid"][0].as_i64().unwrap_or(1) as usize;
    let seed = plan["seed"].as_i64().unwrap_or(0);
    let living = super::living(plan);
    for next in last + 1..=day {
        let count = model["cohorts"].as_array().map_or(0, |a| a.len());
        for ci in 0..count {
            if living && model["cohorts"][ci]["population"] == 0 {
                let c = &mut model["cohorts"][ci];
                if c["extinct_day"] == 0 {
                    c["extinct_day"] = json!(next);
                    c["journey"] = json!({});
                }
                continue;
            }
            let c = &model["cohorts"][ci];
            let p = (
                c["chunk"][0].as_u64().unwrap_or(0) as usize,
                c["chunk"][1].as_u64().unwrap_or(0) as usize,
            );
            let mut candidates = vec![p];
            for (dx, dy) in [(0isize, -1isize), (1, 0), (0, 1), (-1, 0)] {
                let x = p.0 as isize + dx;
                let x = if super::wraps(plan) {
                    x.rem_euclid(gx as isize)
                } else {
                    x
                };
                let y = p.1 as isize + dy;
                if x >= 0
                    && y >= 0
                    && x < plan["chunk_grid"][0].as_i64().unwrap_or(0) as isize
                    && y < plan["chunk_grid"][1].as_i64().unwrap_or(0) as isize
                {
                    let q = (x as usize, y as usize);
                    if habitat(plan, q, c["species"].as_str().unwrap_or("")) > 0 {
                        candidates.push(q)
                    }
                }
            }
            let behavior = c["behavior"].as_str().unwrap_or("");
            let migr = behavior == "seasonal_migrant";
            let sign = if c["home_latitude"].as_f64().unwrap_or(0.0) >= 0.0 {
                1.0
            } else {
                -1.0
            };
            let target_lat = sign
                * (30.0
                    + 20.0 * (std::f64::consts::TAU * (next as f64 - 172.0) / 365.0).cos() * sign);
            let mut target = p;
            let mut best = f64::NEG_INFINITY;
            let mut weights = Map::new();
            for q in candidates {
                let mut w = habitat(plan, q, c["species"].as_str().unwrap_or("")) as f64 * 2.0;
                if behavior == "pack"
                    && crate::util::array(&model["cohorts"]).iter().any(|other| {
                        matches!(other["species"].as_str(), Some("deer" | "caribou" | "boar"))
                            && crate::util::i(&other["population"]) > 0
                            && other["chunk"][0] == q.0
                            && other["chunk"][1] == q.1
                    })
                {
                    w += 30.;
                }
                if migr {
                    w -= (cell_latitude(plan, q) - target_lat).abs() * 4.0
                } else if behavior == "resident" && q == p {
                    w += 12.0
                } else if behavior == "herd" && q == p {
                    w -= 3.0
                }
                let weather = weather(plan, q, next);
                w -= ((weather["temperature_c"].as_f64().unwrap_or(15.0) - 15.0).abs() - 15.0)
                    .max(0.0)
                    * 0.3;
                w += roll(
                    seed,
                    &format!("{}/{next}/{}/{}", c["id"].as_str().unwrap_or(""), q.0, q.1),
                    100,
                ) as f64
                    / 20.0;
                w = (w * 100.0).round() / 100.0;
                weights.insert(format!("{},{}", q.0, q.1), json!(w));
                if w > best {
                    best = w;
                    target = q
                }
            }
            if behavior == "resident"
                && roll(
                    seed,
                    &format!("{}/rest/{next}", c["id"].as_str().unwrap_or("")),
                    7,
                ) != 0
            {
                target = p
            }
            let mut journey = c.get("journey").cloned().unwrap_or(json!({}));
            if journey.is_object() && !journey.as_object().unwrap().is_empty() {
                target = (
                    journey["target"][0].as_u64().unwrap_or(0) as usize,
                    journey["target"][1].as_u64().unwrap_or(0) as usize,
                )
            }
            if target != p {
                if journey.as_object().unwrap().is_empty() {
                    journey = json!({"target":[target.0,target.1],"remaining_m":leg_metres(plan,p,target)})
                }
                let speed = species(c["species"].as_str().unwrap_or(""))
                    .map(|s| s.2)
                    .unwrap_or(1);
                journey["remaining_m"] =
                    json!((journey["remaining_m"].as_i64().unwrap_or(0) - speed * 1000).max(0));
                if journey["remaining_m"].as_i64().unwrap_or(0) > 0 {
                    target = p
                } else {
                    journey = json!({})
                }
            }
            let action = if journey.as_object().is_some_and(|m| !m.is_empty()) {
                "traveling"
            } else if target != p && behavior == "pack" {
                "following prey"
            } else if target != p && migr {
                "seasonal migration"
            } else if target != p && behavior == "herd" {
                "herd foraging movement"
            } else if target != p && behavior == "resident" {
                "resident ranging"
            } else {
                "local foraging"
            };
            let to = json!([target.0, target.1]);
            let from = json!([p.0, p.1]);
            let target_value = if migr {
                json!(round_to(target_lat, 4))
            } else {
                Value::Null
            };
            let decision = json!({"day":next,"actor_id":c["id"],"actor_name":c["name"],"action":action,"from":from,"to":to,"options":weights,"target_latitude":target_value});
            if super::watershed::active(plan) && next % 30 == 0 {
                let stock = &mut model["cohorts"][ci];
                let pop = crate::util::i(&stock["population"]);
                let suitability =
                    habitat(plan, target, stock["species"].as_str().unwrap_or_default());
                let temp = weather(plan, target, next)["temperature_c"]
                    .as_f64()
                    .unwrap_or_default();
                let capacity = 2 + suitability * 2;
                let cold = matches!(stock["species"].as_str(), Some("wolf" | "caribou"));
                let stress = pop > capacity
                    || !(if cold { -35.0..=25.0 } else { -5.0..=33.0 }).contains(&temp)
                    || (living && crate::util::i(&stock["hunger"]) >= 7);
                let births = i64::from(
                    !stress
                        && pop >= 2
                        && pop < capacity
                        && (if cold { 0.0..=15.0 } else { 8.0..=25.0 }).contains(&temp),
                );
                let losses = i64::from(stress && pop > 1);
                stock["births"] = json!(crate::util::i(&stock["births"]) + births);
                stock["deaths"] = json!(crate::util::i(&stock["deaths"]) + losses);
                stock["population"] = json!(pop + births - losses);
            }
            model["cohorts"][ci]["journey"] = journey;
            model["cohorts"][ci]["chunk"] = to;
            model["cohorts"][ci]["last_action"] = json!(action);
            model["cohorts"][ci]["last_decision"] = decision.clone();
            if target != p {
                model["movements"].as_array_mut().unwrap().push(decision)
            }
        }
        let arr = model["movements"].as_array_mut().unwrap();
        if arr.len() > 256 {
            let remove = arr.len() - 256;
            arr.drain(0..remove);
        }
        model["last_day"] = json!(next);
    }
}
pub fn errors(model: &Value, plan: &Value, day: i64) -> Vec<String> {
    checkpoint_errors(model, plan, day, false)
}
pub fn checkpoint_errors(model: &Value, plan: &Value, day: i64, partial: bool) -> Vec<String> {
    let err = |s: &str| vec![s.to_owned()];
    if plan["chunk_grid"].as_array().map_or(true, |a| a.len() != 2)
        || plan["chunks"].as_array().is_none()
        || plan["cells"].as_array().is_none()
    {
        return err("Wildlife requires a valid regional atlas");
    }
    if !model.is_object()
        || model.as_object().map_or(0, |m| m.len()) != 9
        || !crate::util::whole(&model["version"], 1, 1)
        || !crate::util::whole(&model["started_day"], 0, day)
        || !crate::util::whole(&model["last_day"], day, day)
        || model["origin"].as_str().is_none()
        || model["cohorts"].as_array().map_or(true, |a| a.len() > 96)
        || model["movements"]
            .as_array()
            .map_or(true, |a| a.len() > 256)
    {
        return err("Invalid regional wildlife model");
    }
    if model["atlas"]
        != json!({"seed":plan["seed"],"profile_id":plan["profile_id"],"chunk_grid":plan["chunk_grid"]})
        || !crate::util::whole(&model["opening_cohort_count"], 0, 96)
        || crate::util::i(&model["opening_cohort_count"]) as usize
            != model["cohorts"].as_array().map_or(usize::MAX, |a| a.len())
        || !crate::util::whole(&model["opening_population"], 0, 96000)
    {
        return err("Wildlife baseline belongs to a different atlas or lost animal cohorts");
    }
    let gx = plan["chunk_grid"][0].as_i64().unwrap_or(0) as usize;
    let gy = plan["chunk_grid"][1].as_i64().unwrap_or(0) as usize;
    let mut seen = HashSet::new();
    let mut population = 0i64;
    let living = super::living(plan);
    let mut kills = 0i64;
    let mut prey = 0i64;
    let mut by_id = HashMap::new();
    for c in model["cohorts"].as_array().unwrap() {
        if !c.is_object()
            || ![
                "id",
                "name",
                "species",
                "behavior",
                "chunk",
                "home_latitude",
                "population",
                "opening_population",
                "last_action",
                "last_decision",
            ]
            .iter()
            .all(|k| c.get(*k).is_some())
        {
            return err("Invalid animal cohort or changed population");
        }
        let id = c["id"].as_str().unwrap_or("");
        let species_name = c["species"].as_str().unwrap_or("");
        let Some(sp) = species(species_name) else {
            return err("Invalid animal cohort or changed population");
        };
        if c["chunk"].as_array().map_or(true, |a| a.len() != 2) {
            return err("Invalid animal cohort or changed population");
        }
        let x = crate::util::i(&c["chunk"][0]).max(0) as usize;
        let y = crate::util::i(&c["chunk"][1]).max(0) as usize;
        let pop = crate::util::i(&c["population"]);
        let opening = crate::util::i(&c["opening_population"]);
        if living {
            if !food_web::valid(c, model, plan, day, partial) {
                return err("Invalid animal grazing, hunting or predation receipt");
            }
            if c.get("monster_losses").is_some() && !crate::util::whole(&c["monster_losses"],0,day*512) {
                return err("Invalid monster prey losses");
            }
            kills += crate::util::i(&c["kills"]);
            prey += crate::util::i(&c["predated"]);
        } else if matches!(species_name, "wolf" | "caribou") {
            return err("Unknown species in historical atlas");
        }
        if super::watershed::active(plan) {
            let removals = if living {
                crate::util::i(&c["hunted"])
                    + crate::util::i(&c["predated"])
                    + crate::util::i(&c["monster_losses"])
                    + if super::agrarian(plan) {
                        crate::util::i(&c["captured"])
                    } else {
                        0
                    }
            } else {
                0
            };
            let periods = day / 30 - crate::util::i(&model["started_day"]) / 30;
            if !crate::util::whole(&c["births"], 0, periods)
                || !crate::util::whole(&c["deaths"], 0, periods)
                || !(1..=1000).contains(&opening)
                || crate::util::i(&c["births"]) + crate::util::i(&c["deaths"]) > periods
                || opening + crate::util::i(&c["births"]) - crate::util::i(&c["deaths"]) - removals
                    != pop
            {
                return err("Invalid tracked animal demographic ledger");
            }
        } else if opening != pop {
            return err("Changed opening population");
        }
        if id.is_empty()
            || !seen.insert(id.to_owned())
            || c["behavior"] != sp.1
            || c["name"].as_str().is_none()
            || x >= gx
            || y >= gy
            || pop < i64::from(!living)
            || pop > 1000
            || !crate::util::whole(&c["chunk"][0], 0, gx as i64 - 1)
            || !crate::util::whole(&c["chunk"][1], 0, gy as i64 - 1)
            || !crate::util::whole(&c["population"], i64::from(!living), 1000)
            || !crate::util::whole(&c["opening_population"], 1, 1000)
            || c["home_latitude"]
                .as_f64()
                .map_or(true, |v| !(-90.0..=90.0).contains(&v))
            || c["last_action"].as_str().is_none()
            || !c["last_decision"].is_object()
            || !c.get("journey").is_some_and(Value::is_object)
            || habitat(plan, (x, y), species_name) <= 0
        {
            return err("Invalid animal cohort or changed population");
        };
        population += opening;
        by_id.insert(id.to_owned(), c);
        let journey = &c["journey"];
        if journey.as_object().map_or(false, |m| !m.is_empty()) {
            if journey["target"].as_array().map_or(true, |a| a.len() != 2) {
                return err("Invalid animal travel distance");
            }
            let tx = crate::util::i(&journey["target"][0]).max(0) as usize;
            let ty = crate::util::i(&journey["target"][1]).max(0) as usize;
            if journey.as_object().unwrap().len() != 2
                || tx >= gx
                || ty >= gy
                || !crate::util::whole(&journey["target"][0], 0, gx as i64 - 1)
                || !crate::util::whole(&journey["target"][1], 0, gy as i64 - 1)
                || !crate::util::whole(
                    &journey["remaining_m"],
                    1,
                    leg_metres(plan, (x, y), (tx, ty)),
                )
                || separation(plan, (x, y), (tx, ty)) != 1
                || habitat(plan, (tx, ty), species_name) <= 0
            {
                return err("Invalid animal travel distance");
            }
        }
    }
    if kills != prey {
        return err("Predator kills do not match prey losses");
    }
    if population != crate::util::i(&model["opening_population"]) {
        return err("Tracked wildlife population is not conserved");
    }
    for c in model["cohorts"].as_array().unwrap() {
        let day = if living && crate::util::i(&c["extinct_day"]) > 0 {
            crate::util::i(&c["extinct_day"]) - 1
        } else {
            day
        };
        let last = c["last_decision"].as_object();
        if day > crate::util::i(&model["started_day"]) {
            if last.is_none()
                || !decision_valid(
                    &c["last_decision"],
                    c,
                    plan,
                    crate::util::i(&model["started_day"]),
                    day,
                )
                || crate::util::i(&c["last_decision"]["day"]) != day
                || c["last_decision"]["to"] != c["chunk"]
                || c["last_decision"]["action"] != c["last_action"]
            {
                return err("Animal decision lost its actual date or position");
            }
        } else if last.is_some_and(|m| !m.is_empty()) {
            return err("Opening animals cannot invent past decisions");
        }
    }
    let mut prior = -1;
    let mut receipts = HashSet::new();
    for m in model["movements"].as_array().unwrap() {
        let id = m["actor_id"].as_str().unwrap_or("");
        let Some(c) = by_id.get(id) else {
            return err("Invalid wildlife movement attribution or path");
        };
        if !decision_valid(m, c, plan, crate::util::i(&model["started_day"]), day) {
            return err("Invalid wildlife movement attribution or path");
        }
        let d = crate::util::i(&m["day"]);
        let fx = crate::util::i(&m["from"][0]).max(0) as usize;
        let fy = crate::util::i(&m["from"][1]).max(0) as usize;
        let tx = crate::util::i(&m["to"][0]).max(0) as usize;
        let ty = crate::util::i(&m["to"][1]).max(0) as usize;
        if d < crate::util::i(&model["started_day"]) + 1
            || d > day
            || d < prior
            || m["from"] == m["to"]
            || fx >= gx
            || fy >= gy
            || tx >= gx
            || ty >= gy
            || separation(plan, (fx, fy), (tx, ty)) > 1
            || m["options"]
                .as_object()
                .map_or(true, |o| o.is_empty() || o.len() > 5)
            || !receipts.insert(format!("{id}/{d}"))
        {
            return err("Invalid wildlife movement attribution or path");
        }
        prior = d;
    }
    Vec::new()
}

fn decision_valid(m: &Value, c: &Value, plan: &Value, start: i64, day: i64) -> bool {
    if !m.is_object()
        || m.as_object().map_or(0, |o| o.len()) != 8
        || ![
            "actor_id",
            "actor_name",
            "day",
            "action",
            "from",
            "to",
            "options",
            "target_latitude",
        ]
        .iter()
        .all(|k| m.get(*k).is_some())
        || m["actor_id"] != c["id"]
        || m["actor_name"] != c["name"]
        || !crate::util::whole(&m["day"], start + 1, day)
    {
        return false;
    }
    let action = m["action"].as_str().unwrap_or("");
    if ![
        "following prey",
        "local foraging",
        "seasonal migration",
        "herd foraging movement",
        "resident ranging",
        "traveling",
    ]
    .contains(&action)
    {
        return false;
    }
    let behavior = c["behavior"].as_str().unwrap_or("");
    if (action == "following prey" && behavior != "pack")
        || (action == "seasonal migration" && behavior != "seasonal_migrant")
        || (action == "herd foraging movement" && behavior != "herd")
        || (action == "resident ranging" && behavior != "resident")
    {
        return false;
    }
    let point = |v: &Value| {
        v.as_array().is_some_and(|a| {
            a.len() == 2
                && crate::util::whole(&a[0], 0, plan["chunk_grid"][0].as_i64().unwrap_or(0) - 1)
                && crate::util::whole(&a[1], 0, plan["chunk_grid"][1].as_i64().unwrap_or(0) - 1)
        })
    };
    if !point(&m["from"]) || !point(&m["to"]) {
        return false;
    }
    let fx = crate::util::i(&m["from"][0]);
    let fy = crate::util::i(&m["from"][1]);
    let tx = crate::util::i(&m["to"][0]);
    let ty = crate::util::i(&m["to"][1]);
    if separation(plan, (fx as usize, fy as usize), (tx as usize, ty as usize)) > 1 {
        return false;
    }
    if behavior == "seasonal_migrant" {
        if m["target_latitude"]
            .as_f64()
            .map_or(true, |v| !(-50.0..=50.0).contains(&v))
        {
            return false;
        }
    } else if !m["target_latitude"].is_null() {
        return false;
    }
    let Some(options) = m["options"].as_object() else {
        return false;
    };
    if options.is_empty()
        || options.len() > 5
        || options.values().any(|v| {
            v.as_f64()
                .map_or(true, |n| !n.is_finite() || !(-1000.0..=1000.0).contains(&n))
        })
    {
        return false;
    }
    options.contains_key(&format!("{tx},{ty}"))
}

fn species(
    name: &str,
) -> Option<&'static (
    &'static str,
    &'static str,
    i64,
    &'static [(&'static str, i64)],
)> {
    SPECIES.iter().find(|s| s.0 == name)
}
fn habitat(plan: &Value, p: (usize, usize), sp: &str) -> i64 {
    let gx = plan["chunk_grid"][0].as_i64().unwrap_or(0) as usize;
    let i = p.1 * gx + p.0;
    if super::watershed::active(plan) && super::watershed::blocked(&plan["chunks"][i]) {
        return if sp == "waterfowl" { 1 } else { 0 };
    }
    let Some(biomes) = plan["chunks"][i]["biomes"].as_array() else {
        return 0;
    };
    species(sp)
        .map(|s| {
            biomes
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|b| s.3.iter().find(|h| h.0 == b).map(|h| h.1))
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0)
}
fn cell_latitude(plan: &Value, p: (usize, usize)) -> f64 {
    let gx = plan["chunk_grid"][0].as_i64().unwrap_or(0) as usize;
    plan["cells"][(p.1 * 2) * gx * 2 + p.0 * 2]["latitude"]
        .as_f64()
        .unwrap_or(40.0)
}
fn roll(seed: i64, key: &str, n: usize) -> usize {
    let d = sha2::Sha256::digest(format!("{seed}/wildlife/{key}").as_bytes());
    u32::from_be_bytes([d[0], d[1], d[2], d[3]]) as usize % n
}
fn round_to(v: f64, digits: u32) -> f64 {
    let p = 10f64.powi(digits as i32);
    (v * p).round() / p
}
