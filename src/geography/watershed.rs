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
    let mut surface = false;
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
                surface = true;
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
            surface |= bank;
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
    let mut result = json!({"water":water,"forest":forest,"timber":timber,"temperature":warm,"coast":coast,
        "viable":viable,"base":base,"soil":soil/n,"area":(area*10000.).round()/10000.,
        "daily_milli":milli,"latitude":lat/n});
    if super::living(plan) {
        result["fisheries"] = json!(land > 0 && (surface || coast));
        result["surface"] = json!(surface);
    }
    result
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

/// Grain is chosen from local climate. The same rule quotes field work and
/// reconstructs growing conditions at maturity.
pub(crate) fn grain(h: &Value) -> &'static str {
    let temp = h["temperature"].as_f64().unwrap_or_default();
    let soil = h["soil"].as_f64().unwrap_or_default();
    if temp < 8. {
        "barley"
    } else if temp >= 23. || soil < 0.35 {
        "millet"
    } else {
        "wheat"
    }
}

/// Reconstruct the growing season only on maturity. No daily per-plot logs.
/// The same climate observations drive migrating animals and field production.
pub fn crop_factor(plan: &Value, chunk: &Value, day: i64) -> f64 {
    irrigated_factor(plan,chunk,day,0)
}

pub(crate) fn irrigated_factor(plan:&Value,chunk:&Value,day:i64,water:i64)->f64 {
    let point = (i(&chunk[0]) as usize, i(&chunk[1]) as usize);
    let h = habitat(plan, point.0, point.1);
    let mut soil = 60. * h["soil"].as_f64().unwrap_or_default();
    let mut snow = 0.0_f64;
    let mut usable = 0.;
    let crop = if super::agrarian(plan) { grain(&h) } else { "" };
    let days = crate::economy::farming::agrarian::duration(crop);
    for date in day - days + 1..=day {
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
        // Amortize actual field withdrawals over the season. Saturated
        // soil sheds excess water and frozen days still yield no heat.
        soil += water as f64 / days as f64;
        // Early millet ground cover reduces evaporative losses.
        let evaporation = if crop == "millet" { 0.055 } else { 0.09 };
        soil = (soil + melt - evaporation * t.max(0.) - 0.4).clamp(0., 60.);
        if super::living(plan) && h["surface"] == true && t > 0. {
            // A riverbank has access to shallow groundwater even between rains.
            soil = (soil + 1.5).min(60.);
        }
        let (low, span, high, need) = match crop {
            "barley" => (0., 8., 32., 16.),
            "millet" => (10., 12., 46., 10.),
            _ => (2., 10., 42., 18.),
        };
        let heat = ((t - low) / span).clamp(0., 1.) * ((high - t) / 10.).clamp(0., 1.);
        usable += heat * (soil / need).min(1.);
    }
    usable / days as f64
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

/// All participants debit the source sector. A sector's ledger moves to the
/// regional graph when a village takes ownership. The frontier never reopens
/// that stock. Established worlds have no founding roster.
fn patches_mut(state: &mut Value) -> &mut Value {
    if state["frontier"]["parties"].is_object() {
        &mut state["frontier"]["patches"]
    } else {
        &mut state["food_support"]["wild_patches"]
    }
}

pub(crate) fn patch(
    state: &mut Value,
    plan: &Value,
    chunk: &Value,
    day: i64,
    graph: &Value,
) -> Value {
    let (x, y) = (i(&chunk[0]) as usize, i(&chunk[1]) as usize);
    let key = format!("{x},{y}");
    let patches = patches_mut(state);
    if patches.get(&key).is_none() {
        let ecology = crate::economy::food_support::ecology(plan, x as i64, y as i64);
        let settled = crate::residents::ruins::site_index(graph, chunk).is_some();
        let timber = if settled {
            0
        } else {
            i(&habitat(plan, x, y)["timber"])
        };
        let rate = if settled {
            0
        } else {
            i(&ecology["renewal_rate"])
        };
        let opening = if rate > 0 {
            (i(&ecology["daily_milli"]) * 20 / 1000).max(1)
        } else {
            0
        };
        patches[&key] = json!({"food":opening,"capacity":opening,"timber":timber,"rate":rate,
            "last_day":day,"opening_food":opening,"opening_timber":timber,"regrown":0,
            "gathered_food":0,"gathered_timber":0,"grazed":0});
    }
    let p = &mut patches[&key];
    let gap = i(&p["capacity"]) - i(&p["food"]);
    if i(&p["rate"]) > 0 && gap > 0 && i(&p["last_day"]) < day {
        let rule = crate::economy::food_support::ecology(plan, x as i64, y as i64);
        let n = renewal(&rule, i(&p["last_day"]), day).min(gap);
        p["food"] = json!(i(&p["food"]) + n);
        p["regrown"] = json!(i(&p["regrown"]) + n);
    }
    p["last_day"] = json!(day);
    p.clone()
}

fn debit(
    state: &mut Value,
    plan: &Value,
    graph: &Value,
    point: (usize, usize),
    day: i64,
    wanted: i64,
    kind: &str,
) -> i64 {
    let chunk = json!([point.0, point.1]);
    let source = patch(state, plan, &chunk, day, graph);
    let n = wanted.max(0).min(i(&source["food"]));
    let p = &mut patches_mut(state)[format!("{},{}", point.0, point.1)];
    p["food"] = json!(i(&source["food"]) - n);
    p[kind] = json!(i(&source[kind]) + n);
    n
}

/// Grazers cannot draw from food stored in buildings or from fish.
pub fn graze(world: &mut Value, point: (usize, usize), day: i64, requested: i64) -> i64 {
    if requested <= 0 || !super::living(&world["regional_plan"]) {
        return 0;
    }
    let chunk = json!([point.0, point.1]);
    if let Some(idx) = crate::residents::ruins::site_index(&world["regional_graph"], &chunk) {
        let site = &mut world["regional_graph"]["sites"][idx];
        let n = requested.min(i(&site["forage_stock"]));
        site["forage_stock"] = json!(i(&site["forage_stock"]) - n);
        if site["forage_ledger_period"].as_i64().unwrap_or(-1) >= 0 {
            site["forage_ledger_gathered"] = json!(i(&site["forage_ledger_gathered"]) + n);
        }
        site["wildlife_grazed"] = json!(i(&site["wildlife_grazed"]) + n);
        return n;
    }
    let mut state = world["society"].take();
    let n = debit(
        &mut state,
        &world["regional_plan"],
        &world["regional_graph"],
        point,
        day,
        requested,
        "grazed",
    );
    world["society"] = state;
    n
}

/// Thirty-day climate normals (the last month includes five extra days).
/// Expected rainfall follows the observed weather model. Winter snow melts
/// into soil before excess runs off. Spin up a year before measuring.
pub(crate) fn water_cycle(h: &Value) -> Vec<i64> {
    let lat = h["latitude"].as_f64().unwrap_or_default();
    let annual = h["temperature"].as_f64().unwrap_or_default();
    let rain = h["soil"].as_f64().unwrap_or_default() * 0.6 * 8.;
    let mut snow = 0.0_f64;
    let mut soil = 30.;
    let mut water = vec![0; 12];
    for month in 0..24 {
        let m = month % 12;
        let angle = std::f64::consts::TAU * (m as f64 * 30. + 15. - 172.) / 365.;
        let temp = annual + 12. * lat.to_radians().sin() * angle.cos();
        let days = if m == 11 { 35. } else { 30. };
        let liquid = if temp < 0. {
            snow = (snow + days * rain).min(300.);
            0.
        } else {
            let melt = snow.min(temp * 1.5 * days);
            snow -= melt;
            rain * days + melt
        };
        let recharge = if h["surface"] == true { 1.5 } else { 0. };
        soil = (soil + liquid + (recharge - 0.4 - 0.09 * temp.max(0.)) * days).clamp(0., 60.);
        water[m] = (1000. * soil / 60.).round() as i64;
    }
    water
}

/// Integrate the piecewise production curve from a single epoch. Retaining
/// the fractional phase avoids losing a sub-meal after saving or skipping days.
pub(crate) fn renewal(rule: &Value, last: i64, day: i64) -> i64 {
    let milli = i(&rule["daily_milli"]);
    let latitude = rule["latitude"].as_f64().unwrap_or_default();
    let Some(water) = rule["water_cycle"].as_array().filter(|w| w.len() == 12) else {
        return growth(milli, latitude, last, day);
    };
    let mut annual = 0i128;
    let mut start = 0i128;
    let mut end = 0i128;
    for (m, level) in water.iter().enumerate() {
        let first = m as i64 * 30;
        let length = if m == 11 { 35 } else { 30 };
        let seasonal = (1000.
            + 800. * latitude / 90.
                * (std::f64::consts::TAU * (first as f64 + 15. - 172.) / 365.).cos())
        .round() as i64;
        // Drought-tolerant perennials retain a quarter of productive capacity.
        let factor = i128::from(seasonal) * i128::from(250 + 3 * i(level).clamp(0, 1000) / 4);
        annual += factor * i128::from(length);
        start += factor * i128::from((last % 365 - first).clamp(0, length));
        end += factor * i128::from((day % 365 - first).clamp(0, length));
    }
    let integral = |year: i64, partial: i128| {
        (annual * i128::from(year) + partial) * i128::from(milli) / 1_000_000_000
    };
    (integral(day / 365, end) - integral(last / 365, start)).clamp(0, i128::from(i64::MAX)) as i64
}

/// Fish and land stocks are separate. Shore fishing is possible under ice
/// with a smaller daily catch. No offshore boat or deep-water food is assumed.
fn fish(state: &mut Value, plan: &Value, point: (usize, usize), day: i64, need: i64) -> i64 {
    let h = habitat(plan, point.0, point.1);
    if h["fisheries"] != true || need <= 0 {
        return 0;
    }
    let temperature = super::wildlife::weather(plan, point, day)["temperature_c"]
        .as_f64()
        .unwrap_or_default();
    let id = format!("{},{}", point.0, point.1);
    let pool = &mut state["food_support"]["fisheries"][&id];
    let milli = (h["area"].as_f64().unwrap_or_default().sqrt() * 300.).round() as i64;
    if !pool.is_object() {
        let opening = (milli * 20 / 1000).max(1);
        *pool = json!({"capacity":opening,"stock":opening,"last_day":day,"caught":0,"regrown":0});
    }
    let regrown = growth(
        milli,
        h["latitude"].as_f64().unwrap_or_default(),
        i(&pool["last_day"]),
        day,
    )
    .min(i(&pool["capacity"]) - i(&pool["stock"]));
    let available = i(&pool["stock"]) + regrown;
    let n = available
        .min(need)
        .min(if temperature < 0. { 2 } else { 4 });
    pool["stock"] = json!(available - n);
    pool["last_day"] = json!(day);
    pool["regrown"] = json!(i(&pool["regrown"]) + regrown);
    pool["caught"] = json!(i(&pool["caught"]) + n);
    n
}

/// Visit nearest reachable unoccupied sources first. Each step has physical
/// cost. A crew travelling 24 km per day pays for the round trip.
/// Stop as soon as the crew has enough, including on sub-kilometre maps.
fn outlying(
    state: &mut Value,
    plan: &Value,
    graph: &Value,
    origin: (usize, usize),
    day: i64,
    mut need: i64,
) -> Vec<Value> {
    use std::collections::{BTreeSet, VecDeque};
    let mut receipts = vec![];
    let width = i(&plan["chunk_grid"][0]) as usize;
    let height = i(&plan["chunk_grid"][1]) as usize;
    let km = plan["climate"]["width_km"].as_f64().unwrap_or(256.) / width as f64;
    if need <= 0 || km > 10. {
        return receipts;
    }
    let budget = need;
    let mut queue = VecDeque::from([(origin, 0usize)]);
    let mut seen = BTreeSet::from([origin]);
    while let Some(((x, y), distance)) = queue.pop_front() {
        let steps = distance + 1;
        let cost = (steps as f64 * km * 1000.).round() as i64;
        // A bounded survey avoids traversing an entire high-resolution
        // atlas in one shift when every nearby source is exhausted.
        let travel = (budget * cost + 11999) / 12000;
        if cost > 10_000 || need <= travel || seen.len() > 128 {
            break;
        }
        for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            let next_x = if super::wraps(plan) {
                Some((x as isize + dx).rem_euclid(width as isize) as usize)
            } else {
                x.checked_add_signed(dx)
            };
            let (Some(nx), Some(ny)) = (next_x, y.checked_add_signed(dy)) else {
                continue;
            };
            if nx >= width
                || ny >= height
                || !seen.insert((nx, ny))
                || blocked(&plan["chunks"][ny * width + nx])
            {
                continue;
            }
            if crate::residents::ruins::site_index(graph, &json!([nx, ny])).is_some() {
                continue;
            }
            queue.push_back(((nx, ny), steps));
            let n = debit(
                state,
                plan,
                graph,
                (nx, ny),
                day,
                need - travel,
                "gathered_food",
            );
            if n > 0 {
                receipts.push(json!({"chunk":[nx,ny],"metres":cost,"food":n}));
                need -= n;
                if need <= travel {
                    return receipts;
                }
            }
        }
    }
    receipts
}

/// Split a single already-authorized crew budget across alternative sources.
/// Every receipt corresponds to an actual withdrawal, never a survey estimate.
pub(crate) fn supplement(
    state: &mut Value,
    plan: &Value,
    graph: &Value,
    wildlife: &mut Value,
    chunk: &Value,
    day: i64,
    worker: &str,
    capacity: i64,
) -> Value {
    let point = (i(&chunk[0]) as usize, i(&chunk[1]) as usize);
    if capacity <= 0 || worker.is_empty() {
        return json!({});
    }
    let catch = fish(state, plan, point, day, capacity);
    let meat = super::wildlife::hunt(wildlife, chunk, day, worker, capacity - catch);
    let sources = outlying(state, plan, graph, point, day, capacity - catch - meat);
    let total = catch + meat + sources.iter().map(|r| i(&r["food"])).sum::<i64>();
    json!({"worker":worker,"day":day,"chunk":chunk,"fish":catch,"meat":meat,"outlying":sources,"quantity":total})
}

/// Completed shelters protect a proportional share of stored meals. Cold
/// weather further slows spoilage. The stock still competes for the same
/// shared capacity, and only actual workers can build the winter reserve.
pub(crate) fn storage(site: &Value, harvest: &mut Value, day: i64) {
    let pop = i(&site["population"]);
    if pop <= 0 || !harvest["storage_policy"].is_object() {
        return;
    }
    let rules = &site["food_ecology"];
    let latitude = rules["latitude"].as_f64().unwrap_or_default();
    let cycle = (std::f64::consts::TAU * (day as f64 - 172.) / 365.).cos();
    let temp = rules["temperature"].as_f64().unwrap_or_default()
        + 12. * latitude.to_radians().sin() * cycle;
    let covered = crate::util::array(&site["structures"])
        .iter()
        .filter(|row| row["condition"].as_i64().unwrap_or(100) > 0)
        .map(|row| i(&row["capacity"]).clamp(0, pop))
        .sum::<i64>()
        .min(pop);
    let decay = if temp <= 4. {
        45
    } else if temp > 26. {
        150
    } else {
        100
    };
    harvest["storage_policy"]["decay_bps"] = json!(decay - decay * covered / (2 * pop));
    if covered > 0 && temp <= 10. {
        harvest["reserve_days"] = json!(i(&harvest["reserve_days"]).max(4 + 17 * covered / pop));
    }
}

/// A transferred patch is a closed account. Only its new owner may gather
/// the remaining balance. Open accounts must reconcile through cold reload.
pub(crate) fn stocks_valid(state: &Value, graph: &Value, plan: &Value) -> bool {
    let cols = i(&plan["chunk_grid"][0]);
    let rows = i(&plan["chunk_grid"][1]);
    let latest = i(&graph["simulation_day"]) + i64::from(graph.get("day_work").is_some());
    let sources = if state["frontier"]["parties"].is_object() {
        &state["frontier"]["patches"]
    } else {
        &state["food_support"]["wild_patches"]
    };
    for (records, fish) in [
        (sources, false),
        (&state["food_support"]["fisheries"], true),
    ] {
        if records.is_null() {
            continue;
        }
        let Some(map) = records.as_object() else {
            return false;
        };
        for (key, row) in map {
            let Some((x, y)) = key.split_once(',') else {
                return false;
            };
            let (Ok(x), Ok(y)) = (x.parse::<i64>(), y.parse::<i64>()) else {
                return false;
            };
            if !(0..cols).contains(&x)
                || !(0..rows).contains(&y)
                || key != &format!("{x},{y}")
                || !crate::util::whole(&row["last_day"], 0, latest)
            {
                return false;
            }
            let valid = |k: &str| crate::util::whole(&row[k], 0, 1_000_000_000);
            let n = |k: &str| i(&row[k]);
            if !valid("capacity") || !valid("regrown") {
                return false;
            }
            let h = habitat(plan, x as usize, y as usize);
            if fish {
                let milli = (h["area"].as_f64().unwrap_or_default().sqrt() * 300.).round() as i64;
                if h["fisheries"] != true
                    || !valid("stock")
                    || !valid("caught")
                    || n("capacity") != (milli * 20 / 1000).max(1)
                    || n("stock") > n("capacity")
                    || n("stock") + n("caught") != n("capacity") + n("regrown")
                {
                    return false;
                }
            } else {
                let claimed = crate::residents::ruins::site_index(graph, &json!([x, y])).is_some();
                let closed = row.get("transferred_food").is_some();
                if ![
                    "food",
                    "gathered_food",
                    "grazed",
                    "opening_food",
                    "rate",
                    "timber",
                    "gathered_timber",
                    "opening_timber",
                ]
                .iter()
                .all(|k| valid(k))
                    || closed
                        && (!claimed || !valid("transferred_food") || !valid("transferred_timber"))
                    || (!closed && row.get("transferred_timber").is_some())
                    || n("food") > n("capacity")
                    || n("food") + n("grazed") + n("gathered_food") + n("transferred_food")
                        != n("opening_food") + n("regrown")
                    || n("timber") + n("gathered_timber") + n("transferred_timber")
                        != n("opening_timber")
                    || claimed && (n("rate") != 0 || n("capacity") != 0 || n("timber") != 0)
                    || !claimed
                        && (n("rate") != (i(&h["daily_milli"]) + 999) / 1000
                            || n("opening_food") != n("capacity")
                            || n("capacity")
                                != if n("rate") > 0 {
                                    (i(&h["daily_milli"]) * 20 / 1000).max(1)
                                } else {
                                    0
                                })
                {
                    return false;
                }
            }
        }
    }
    true
}
