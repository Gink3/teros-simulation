//! Dated physical food support policy, ported from `food_support.gd`.
use serde_json::{json, Value};
use sha2::Digest;

pub const RULES: &str = r#"{"food_per_worker_day":4,"radius_km":10,"area_per_rate_km2":40,"decay_bps":100,"cargo_decay_bps":200,"storage_days":90,"buffer_low_days":7,"buffer_high_days":14,"import_days":90,"labor_reserve_percent":15}"#;
fn i(v: &Value) -> i64 {
    crate::util::i(v)
}
fn s(v: &Value) -> &str {
    crate::util::s(v)
}

/// Mirror `RegionalScouting.needs_contacts`: contact-enabled settlements
/// keep a larger food reserve while a reachable settlement lacks a fresh
/// report. This reserve is part of the food action proposal and therefore
/// also affects named food-work decisions.
fn needs_contacts(state: &Value, graph: &Value, home: &str, day: i64) -> bool {
    let _profile_scope = crate::profiling::scope("food_support.needs_contacts");
    let contact_enabled = state["frontier"]["parties"]
        .as_object()
        .map_or(false, |parties| {
            parties.values().any(|p| {
                p["connections_enabled"] == true
                    && s(&p["status"]) == "established"
                    && s(&p["settlement_id"]) == home
            })
        });
    if !contact_enabled
        || crate::util::array(&graph["groups"]).iter().any(|g| {
            g["kind"] == "scout" && s(&g["source"]) == home && s(&g["status"]) != "dissolved"
        })
    {
        return false;
    }
    crate::util::array(&graph["roads"]).iter().any(|road| {
        let other = if s(&road["from"]) == home {
            s(&road["to"])
        } else if s(&road["to"]) == home {
            s(&road["from"])
        } else {
            return false;
        };
        if i(&road["condition"]) <= 0 {
            return false;
        }
        let target = crate::util::find(&graph["sites"], other).unwrap_or(&Value::Null);
        target["kind"] == "settlement"
            && crate::economy::knowledge::report_for(state, home, other, day)
                .as_object()
                .map_or(true, |report| report.is_empty())
    })
}

pub fn enabled(state: &Value) -> bool {
    state.get("food_support").is_some()
}

/// Exact calendar harvest estimate used before settlement food work and the
/// finite food action. Climate values are the mean of the settlement's 2x2
/// atlas cell footprint.
pub fn harvest(site: &Value, day: i64, seed: i64, plan: &Value) -> Value {
    let _profile_scope = crate::profiling::scope("food_support.harvest");
    let mut moisture = 0.5f64;
    let mut elevation = site["elevation"].as_f64().unwrap_or(0.5);
    let chunk = &site["chunk"];
    let grid = &plan["chunk_grid"];
    let cells = crate::util::array(&plan["cells"]);
    let cols = i(&grid[0]) * 2;
    let mut mt = 0.0;
    let mut et = 0.0;
    let mut count = 0.0;
    if chunk.is_array() && chunk.as_array().map_or(false, |a| a.len() == 2) && cols > 0 {
        for y in i(&chunk[1]) * 2..i(&chunk[1]) * 2 + 2 {
            for x in i(&chunk[0]) * 2..i(&chunk[0]) * 2 + 2 {
                let ix = y * cols + x;
                if ix >= 0 && (ix as usize) < cells.len() {
                    mt += cells[ix as usize]["moisture"].as_f64().unwrap_or(0.5);
                    et += cells[ix as usize]["elevation"]
                        .as_f64()
                        .unwrap_or(elevation);
                    count += 1.0;
                }
            }
        }
    }
    if count > 0.0 {
        moisture = mt / count;
        elevation = et / count;
    }
    moisture = moisture.clamp(0.0, 1.0);
    elevation = elevation.clamp(0.0, 1.0);
    let mut qty = 0;
    let mut weather = 1.0;
    let mut climate = 1.0;
    let pop = i(&site["population"]).max(0);
    let biomes = crate::util::array(&site["biomes"]);
    let services = crate::util::array(&site["services"]);
    if pop > 0
        && services.iter().any(|x| s(x) == "farms")
        && (day.rem_euclid(365) >= 90 && day.rem_euclid(365) < 250)
    {
        let mut rate = 2.3f64;
        if biomes.iter().any(|b| s(b) == "grassland") {
            rate += 0.2;
        }
        if biomes.iter().any(|b| s(b) == "wetland") {
            rate -= 0.2;
        }
        let year = day.div_euclid(365);
        let channel = format!(
            "{seed}/geography/v1/regional_yield/{}/{}",
            s(&site["id"]),
            year
        );
        let digest = sha2::Sha256::digest(channel.as_bytes());
        let roll =
            (u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) & 0x7fff_ffff) % 61;
        weather = 0.7 + roll as f64 / 100.0;
        climate =
            (0.55 + moisture * 0.9) * (1.1 - ((elevation - 0.4).max(0.0) * 0.75)).clamp(0.65, 1.1);
        qty = ((pop as f64 * rate * weather * climate).round() as i64).max(1);
    } else if pop > 0
        && biomes
            .iter()
            .any(|b| ["woodland", "dense_woods", "wetland"].contains(&s(b)))
    {
        qty = (pop as f64 * 0.08).floor() as i64;
    }
    json!({"quantity":qty,"moisture":moisture,"elevation":elevation,"weather_factor":weather,"climate_factor":climate})
}

pub fn ecology(plan: &Value, x: i64, y: i64) -> Value {
    if crate::geography::watershed::active(plan) {
        let h = crate::geography::watershed::habitat(plan,x as usize,y as usize);
        let mut rule=json!({"version":1,"area_km2":h["area"],"base_rate":h["base"],
            "renewal_rate":(i(&h["daily_milli"])+999)/1000,"daily_milli":h["daily_milli"],
            "latitude":h["latitude"],"source":"watershed_v1 seasonal local production"});
        if crate::geography::living(plan) {
            rule["living"]=json!(true);
            rule["source"]=json!(if crate::geography::developed(plan) {"living_v3 seasonal catchment"} else if crate::geography::agrarian(plan) {"living_v2 seasonal catchment"} else {"living_v1 seasonal catchment"});
            for key in ["coast","fisheries","water","temperature"] {rule[key]=h[key].clone();}
            rule["water_cycle"]=json!(crate::geography::watershed::water_cycle(&h));
        }
        return rule;
    }
    let cols = i(&plan["chunk_grid"][0]);
    let index = y * cols + x;
    let chunk = &plan["chunks"][index as usize];
    let id = format!("{x},{y}");
    let mut base =
        crate::geography::regional_graph::forage_profile(&chunk["biomes"], i(&plan["seed"]), &id).2;
    let forest = crate::util::array(&chunk["biomes"])
        .iter()
        .any(|b| ["woodland", "dense_woods", "rainforest"].contains(&s(b)));
    if forest {
        base = base.max(4);
    }
    let width = plan["climate"]["width_km"].as_f64().unwrap_or(256.0) / cols.max(1) as f64;
    let area = (std::f64::consts::PI * 100.0).min(width * width);
    let rate = (base as f64 * area / 40.0).floor() as i64;
    json!({"version":1,"area_km2":(area*10000.0).round()/10000.0,"base_rate":base,"renewal_rate":rate,"source":"habitat within a ten-kilometer local catchment, bounded by sector area"})
}

/// Explicitly migrate future food renewal while preserving all existing stocks.
pub fn activate(state: &mut Value, graph: &mut Value, plan: &Value, day: i64) {
    if i(&state["food_support"]["version"]) == 2 {
        return;
    }
    let rules: Value = serde_json::from_str(RULES).expect("static food support rules");
    state["food_support"] = json!({"version":2,"started_day":day,"rules":rules,"sites":{},"origin":"finite food support begins here; no past production or imports inferred"});
    if let Some(sites) = graph["sites"].as_array_mut() {
        for site in sites {
            if s(&site["kind"]) != "settlement" {
                continue;
            }
            let x = i(&site["chunk"][0]);
            let y = i(&site["chunk"][1]);
            let rule = ecology(plan, x, y);
            site["food_ecology"] = rule.clone();
            site["forage_rate"] = rule["renewal_rate"].clone();
            site["forage_capacity"] =
                json!(i(&site["forage_stock"]).max(i(&rule["renewal_rate"]) * 20));
        }
    }
    if let Some(patches) = state.get_mut("frontier")
        .and_then(|frontier| frontier.get_mut("patches"))
        .and_then(Value::as_object_mut) {
        for (key, patch) in patches {
            if patch.get("transferred_food").is_some() {
                continue;
            }
            let mut parts = key.split(',');
            let Some(x) = parts.next().and_then(|v| v.parse::<i64>().ok()) else {
                continue;
            };
            let Some(y) = parts.next().and_then(|v| v.parse::<i64>().ok()) else {
                continue;
            };
            let rule = ecology(plan, x, y);
            patch["rate"] = rule["renewal_rate"].clone();
            patch["capacity"] = json!(i(&patch["food"]).max(i(&rule["renewal_rate"]) * 20));
        }
    }
}

pub fn node_mut<'a>(state: &'a mut Value, site: &str) -> &'a mut Value {
    if !state["food_support"]["sites"].is_object() {
        state["food_support"]["sites"] = json!({});
    }
    if state["food_support"]["sites"].get(site).is_none() {
        state["food_support"]["sites"][site] = json!({"imports":[],"exports":[],"returns":[],"farm":[],"losses":[],"refilling":false,"spoiled":0,"last_day":i(&state["food_support"]["started_day"]),"last_support":{}});
    }
    &mut state["food_support"]["sites"][site]
}

pub fn record(state: &mut Value, site: &str, kind: &str, day: i64, quantity: i64) {
    if !enabled(state) || quantity <= 0 {
        return;
    }
    let start = i(&state["food_support"]["started_day"]);
    let node = node_mut(state, site);
    if !node[kind].is_array() {
        node[kind] = json!([]);
    }
    let rows = node[kind].as_array_mut().unwrap();
    if rows.last().map(|r| i(&r[0]) == day).unwrap_or(false) {
        let last = rows.len() - 1;
        rows[last][1] = json!(i(&rows[last][1]) + quantity);
    } else {
        rows.push(json!([day, quantity]));
    }
    while rows.first().map(|r| i(&r[0]) <= day - 365).unwrap_or(false) {
        rows.remove(0);
    }
    if i(&node["last_day"]) < start {
        node["last_day"] = json!(start);
    }
}

pub fn sum(rows: &Value, day: i64, days: i64) -> i64 {
    crate::util::array(rows)
        .iter()
        .filter(|r| i(&r[0]) > day - days && i(&r[0]) <= day)
        .map(|r| i(&r[1]))
        .sum()
}

pub fn willingness(person: &Value) -> i64 {
    let work = i(&person["weights"]["work"]);
    let wait = person["weights"].get("wait").map(i).unwrap_or(10);
    (work * 1000) / (work + wait).max(1)
}

/// Derive reliable, sustained support. Four quarter minima prevent a glut or
/// one delivery from being mistaken for year round capacity.
pub fn evidence(
    state: &Value,
    site: &Value,
    day: i64,
    extra_adults: i64,
    extra_work_milli: i64,
) -> Value {
    evidence_from_people(
        state,
        site,
        day,
        extra_adults,
        extra_work_milli,
        state["people"]
            .as_object()
            .into_iter()
            .flat_map(|people| people.values()),
    )
}

/// Use a complete location roster from the current reproduction stage. This is
/// not a household membership list: visiting residents count toward support too.
/// Read current person facts rather than caching labor, age or life state.
pub(crate) fn evidence_for_roster(
    state: &Value,
    site: &Value,
    day: i64,
    extra_adults: i64,
    extra_work_milli: i64,
    roster: &[String],
) -> Value {
    evidence_from_people(
        state,
        site,
        day,
        extra_adults,
        extra_work_milli,
        roster.iter().filter_map(|id| state["people"].get(id)),
    )
}

fn evidence_from_people<'a>(
    state: &Value,
    site: &Value,
    day: i64,
    extra_adults: i64,
    extra_work_milli: i64,
    people: impl Iterator<Item = &'a Value>,
) -> Value {
    let _profile_scope = crate::profiling::scope("food_support.evidence");
    let id = s(&site["id"]);
    // Site IDs contain slashes (for example `settlement/3/7`), so JSON
    // pointers interpret an ID as several nested keys.  Index the map by the
    // complete ID instead.
    let node = state["food_support"]["sites"]
        .get(id)
        .cloned()
        .unwrap_or(json!({"farm":[],"imports":[],"exports":[],"returns":[],"losses":[]}));
    let mut adults = extra_adults.max(0);
    let mut work_milli = if extra_work_milli < 0 {
        extra_adults.max(0) * 1000
    } else {
        extra_work_milli.max(0)
    };
    for person in people {
        if person["alive"] == true
            && s(&person["location"]) == id
            && day - i(&person["born_day"]) >= 16 * 365
            && i(&person["weights"]["work"]) > 0
        {
            adults += 1;
            work_milli += willingness(person);
        }
    }
    let mut farm_floor = 0;
    let mut import_floor = 0;
    let mut worst_loss = 0;
    if day - i(&state["food_support"]["started_day"]) >= 360 {
        farm_floor = i64::MAX;
        import_floor = i64::MAX;
        for quarter in 0..4 {
            farm_floor = farm_floor.min(sum(&node["farm"], day - quarter * 90, 90));
            import_floor = import_floor.min(sum(&node["imports"], day - quarter * 90, 90));
            worst_loss = worst_loss.max(sum(&node["losses"], day - quarter * 90, 90));
        }
    }
    let v = i(&state["food_support"]["version"]);
    let (farm, imports) = if v >= 2 {
        (
            (farm_floor - (worst_loss - import_floor).max(0)).max(0) * 4,
            (import_floor - worst_loss).max(0),
        )
    } else {
        (sum(&node["farm"], day, 365), sum(&node["imports"], day, 90))
    };
    json!({"version":v,"renewal":i(&site["forage_rate"]),"farm_365":farm,"imports_90":imports,"exports_90":(sum(&node["exports"],day,90)-sum(&node["returns"],day,90)).max(0),"adults":adults,"labor_reserve_percent":15,"decay_bps":100,"buffer_days":10,"labor_milli":work_milli})
}

pub fn from_evidence(value: &Value) -> i64 {
    let labor_milli = value
        .get("labor_milli")
        .map(i)
        .unwrap_or(i(&value["adults"]) * 1000);
    let labor = labor_milli.max(0) as f64 / 1000.0 * 4.0 * 0.85;
    let renewal = i(&value["renewal"]) as f64;
    let farm = i(&value["farm_365"]) as f64;
    let imports = i(&value["imports_90"]) as f64;
    let exports = i(&value["exports_90"]) as f64;
    let support = if i(&value["version"]) == 1 {
        (renewal + farm / 365.0 + (imports - exports) / 90.0).min(labor)
    } else {
        renewal.min(labor) + farm / 360.0 + (imports - exports) / 90.0
    };
    (support.max(0.0) / 1.1).floor() as i64
}

pub fn evidence_errors(v: &Value) -> Vec<String> {
    let mut e = Vec::new();
    let keys = [
        "version",
        "renewal",
        "farm_365",
        "imports_90",
        "exports_90",
        "adults",
        "labor_reserve_percent",
        "decay_bps",
        "buffer_days",
    ];
    if !v.is_object()
        || !(v.as_object().unwrap().len() == 9 || v.as_object().unwrap().len() == 10)
        || (v.as_object().unwrap().len() == 10 && v.get("labor_milli").is_none())
        || (v.as_object().unwrap().len() == 9 && v.get("labor_milli").is_some())
        || keys.iter().any(|k| v.get(k).is_none())
        || i(&v["version"]) < 1
        || i(&v["version"]) > 2
        || i(&v["labor_reserve_percent"]) != 15
        || i(&v["decay_bps"]) != 100
        || i(&v["buffer_days"]) != 10
    {
        return vec!["Invalid food support evidence".into()];
    }
    for k in ["renewal", "farm_365", "imports_90", "exports_90", "adults"] {
        if !crate::util::whole(&v[k], 0, 100_000_000) {
            e.push("Invalid sustainable food quantity".into());
        }
    }
    if v.get("labor_milli").is_some()
        && (!crate::util::whole(&v["labor_milli"], 0, i(&v["adults"]) * 1000))
    {
        e.push("Invalid expected food work capacity".into());
    }
    e
}

pub fn capacity(
    state: &Value,
    site: &Value,
    day: i64,
    extra_adults: i64,
    extra_work_milli: i64,
) -> i64 {
    from_evidence(&evidence(state, site, day, extra_adults, extra_work_milli))
}

pub fn prepare_food(state: &mut Value, site: &Value, day: i64, harvest: &mut Value) {
    prepare_food_with_roster(state, site, day, harvest, None)
}

fn prepare_food_with_roster(
    state: &mut Value,
    site: &Value,
    day: i64,
    harvest: &mut Value,
    physical: Option<&[String]>,
) {
    let _profile_scope = crate::profiling::scope("food_support.prepare_food");
    if !enabled(state) {
        return;
    }
    let id = s(&site["id"]).to_owned();
    let pop = i(&site["population"]);
    let reserve = i(&site["food_reserve"]);
    let proof = if let Some(physical) = physical {
        evidence_for_roster(state, site, day, 0, -1, physical)
    } else {
        evidence(state, site, day, 0, -1)
    };
    let node = node_mut(state, &id);
    if reserve < pop * 7 {
        node["refilling"] = json!(true);
    } else if reserve >= pop * 14 {
        node["refilling"] = json!(false);
    }
    harvest["reserve_days"] = json!(if node["refilling"] == true { 15 } else { 1 });
    harvest["storage_policy"] = json!({"capacity":i(&site["housing_capacity"])*90,"decay_bps":100});
    node["last_support"] = proof;
    node["last_day"] = json!(day);
}

pub fn completed_food(state: &mut Value, site: &Value, day: i64, result: &Value) {
    if !enabled(state) {
        return;
    }
    let id = s(&site["id"]).to_owned();
    let loss = i(&result["spoiled"]) + i(&result["ruin_spoiled"]);
    record(state, &id, "losses", day, loss);
    record(state, &id, "farm", day, i(&result["harvest"]));
    let node = node_mut(state, &id);
    node["spoiled"] = json!(i(&node["spoiled"]) + loss);
    node["last_day"] = json!(day);
}

/// Execute the source settlement food calendar: seasonal production, resident
/// work choice, finite forage/food stocks, spoilage, meals and dated receipts.
pub fn advance_settlements(world: &mut Value, day: i64) -> Result<(), String> {
    let index = super::food_rosters::FoodResidentIndex::default();
    advance_settlements_selected(world, day, None, Some(&index))
}

pub fn advance_settlement(world: &mut Value, site_id: &str, day: i64) -> Result<(), String> {
    advance_settlements_selected(world, day, Some(site_id), None)
}

pub(crate) fn advance_settlement_with_index(
    world: &mut Value,
    site_id: &str,
    day: i64,
    index: &super::food_rosters::FoodResidentIndex,
) -> Result<(), String> {
    advance_settlements_selected(world, day, Some(site_id), Some(index))
}

/// The named work decision has already reserved labor. Use only the spare
/// portion after expected local harvesting and gathering.
fn supplement(world:&mut Value,site:&Value,harvest:&mut Value,day:i64){
    let action=format!("{}/regional/settlement-food/{}/day/{day}",
        s(&world["regional_graph"]["world"]),s(&site["id"]));
    let worker=s(&world["society"]["decisions"][&action]["labor"]["workers"][0]).to_owned();
    let local=i(&site["forage_stock"])+renewal(site,i(&site["forage_last_day"]),day)
        .min(i(&site["forage_capacity"])-i(&site["forage_stock"]));
    let target=i(&site["population"])*i(&harvest["reserve_days"])-i(&site["food_reserve"])-i(&harvest["quantity"]);
    let capacity=target.min(i(&harvest["gather_capacity"]));
    if capacity<=0 || worker.is_empty(){return;}
    // Perishable eggs and milk use a real food worker before wild gathering.
    let livestock=if crate::geography::agrarian(&world["regional_plan"]) {
        crate::geography::husbandry::collect(&mut world["society"],s(&site["id"]),capacity,day)
    } else {0};
    let spare=capacity-livestock-local;
    if spare<=0 && livestock==0{return;}
    let mut state=world["society"].take();
    let mut wildlife=world["regional_wildlife"].take();
    let mut extra=crate::geography::watershed::supplement(
        &mut state,&world["regional_plan"],&world["regional_graph"],&mut wildlife,
        &site["chunk"],day,&worker,spare);
    world["society"]=state;
    world["regional_wildlife"]=wildlife;
    let n=i(&extra["quantity"])+livestock;
    if livestock>0 {
        extra["quantity"]=json!(n);
        extra["worker"]=json!(worker);
        extra["day"]=json!(day);
        extra["chunk"]=site["chunk"].clone();
        extra["livestock"]=json!(livestock);
    }
    if n>0{
        harvest["supplement"]=extra;
        harvest["quantity"]=json!(i(&harvest["quantity"])+n);
        harvest["gather_capacity"]=json!(i(&harvest["gather_capacity"])-n);
    }
}

fn advance_settlements_selected(
    world: &mut Value,
    day: i64,
    selected: Option<&str>,
    index: Option<&super::food_rosters::FoodResidentIndex>,
) -> Result<(), String> {
    let _profile_scope = crate::profiling::scope("food_support.advance_settlements");
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Err("stale_frontier".into());
    }
    let fallback = super::food_rosters::FoodResidentIndex::default();
    let storage_index = index.unwrap_or(&fallback);
    let selection_profile = crate::profiling::scope("food_support.select_sites");
    let ids = if let Some(index) = index {
        index.selected_sites(&world["regional_graph"], selected)
    } else {
        let mut ids: Vec<String> = crate::util::array(&world["regional_graph"]["sites"])
            .iter()
            // Single-site scheduler jobs must not allocate/sort all other IDs.
            // Filtering first preserves full-pass order and duplicate-ID behavior.
            .filter(|v| {
                s(&v["kind"]) == "settlement" && selected.map_or(true, |id| s(&v["id"]) == id)
            })
            .map(|v| s(&v["id"]).to_owned())
            .collect();
        ids.sort();
        ids
    };
    drop(selection_profile);
    for id in ids {
        let public_food = storage_index.public_storage(world, &id)?;
        let lookup_profile = crate::profiling::scope("food_support.site_lookup");
        let ix = if let Some(index) = index {
            index
                .site_index(&world["regional_graph"], &id)
                .ok_or("missing_site")?
        } else {
            crate::util::array(&world["regional_graph"]["sites"])
                .iter()
                .position(|v| s(&v["id"]) == id)
                .ok_or("missing_site")?
        };
        let site = world["regional_graph"]["sites"][ix].clone();
        drop(lookup_profile);
        let mut harvest = harvest(
            &site,
            day,
            i(&world["regional_graph"]["seed"]),
            &world["regional_plan"],
        );
        harvest["reserve_days"] = json!(if site.get("founder_ids").is_some()
            || site["resident_forage_buffer"] == true
        {
            4
        } else {
            1
        });
        if !crate::economy::farming::snapshot(&world["society"], &id).is_empty() {
            harvest["reserve_days"] = json!(180);
        }
        let contacts = if let Some(index) = index {
            let _profile = crate::profiling::scope("food_support.needs_contacts");
            index.needs_contacts(&world["society"], &world["regional_graph"], &id, day)
        } else {
            needs_contacts(&world["society"], &world["regional_graph"], &id, day)
        };
        if contacts {
            harvest["reserve_days"] = json!(i(&harvest["reserve_days"]).max(8));
        }
        // An uninterrupted scheduler food pass may share complete addresses:
        // food jobs do not move/create people. Public job calls rebuild here,
        // so edits or reloads between invocations cannot inherit stale IDs.
        let food_enabled = enabled(&world["society"]);
        let owned_physical = (food_enabled && index.is_none())
            .then(|| crate::residents::physical_members(&world["society"], &id));
        let physical = if food_enabled {
            match index {
                Some(index) => Some(index.at(&world["society"], &id)),
                None => owned_physical.as_deref(),
            }
        } else {
            None
        };
        prepare_food_with_roster(&mut world["society"], &site, day, &mut harvest, physical);
        let living=crate::geography::living(&world["regional_plan"]);
        if living && food_enabled {
            crate::geography::watershed::storage(&site,&mut harvest,day);
            if crate::geography::developed(&world["regional_plan"]) {
                super::farming::developed::prepare(&mut world["society"],&site,day,&mut harvest);
            }
        }
        crate::residents::food_work_with_roster(world, &id, day, &mut harvest, physical)?;
        if living && food_enabled && harvest["work_allowed"]==true {
            supplement(world,&site,&mut harvest,day);
        }
        if let Some(food) = public_food {
            harvest["public_storage"] = json!({"model":crate::government::food_stores::storage::MODEL,"food":food});
        }
        let food_action_profile = crate::profiling::scope("food_support.food_action");
        let proposal = propose_settlement_food_day(
            &site,
            day - 1,
            day,
            s(&world["regional_graph"]["world"]),
            &harvest,
        );
        if proposal.get("kind").is_none() {
            return Err(format!("No settlement food proposal for {id}"));
        }
        let labor = crate::residents::food_labor_error(world, &proposal);
        if !labor.is_empty() {
            return Err(labor);
        }
        crate::actions::claim(world, &proposal)?;
        for (key, value) in proposal["state_after"]
            .as_object()
            .ok_or("invalid food state")?
        {
            world["regional_graph"]["sites"][ix][key] = value.clone();
        }
        let effects = proposal["effects"].clone();
        let mut data = effects.clone();
        data["action_id"] = proposal["action_id"].clone();
        data["day"] = json!(day);
        data["action"] = json!("settlement_food_day");
        data["source"] = json!("settlement food production and habitat");
        data["sink"] = json!("settlement population, storage spoilage and ruin decay");
        if !world["regional_graph"]["sites"][ix]["food_action_window"].is_array() {
            world["regional_graph"]["sites"][ix]["food_action_window"] = json!([]);
        }
        world["regional_graph"]["sites"][ix]["food_action_window"]
            .as_array_mut()
            .unwrap()
            .push(data);
        let action_id = s(&proposal["action_id"]).to_owned();
        let cause = format!("regional_action/{action_id}");
        let mut cause_id = cause.clone();
        if let Some(extra)=harvest.get("supplement"){
            crate::history::record(world,"ecology","catchment_food",&id,extra.clone(),
                day,&cause,site["chunk"].clone());
        }
        if i(&effects["forage_gathered"]) > 0 {
            crate::history::record(
                world,
                "ecology",
                "wild_food_gathered",
                &id,
                json!({"action_id":action_id,"consumer":"settlement","quantity":effects["forage_gathered"],"source":"habitat-supported wild food","biomes":site["biomes"],"stock_remaining":world["regional_graph"]["sites"][ix]["forage_stock"]}),
                day,
                &cause,
                site["chunk"].clone(),
            );
        }
        if i(&effects["harvest"]) > 0 && day.rem_euclid(365) == 90 {
            let receipt = crate::history::record(
                world,
                "settlement",
                "harvest_conditions",
                &id,
                json!({"action_id":action_id,"source":"seasonal harvest from regional moisture and elevation","daily_yield":effects["harvest"],"moisture":harvest["moisture"],"elevation":harvest["elevation"],"weather_factor":harvest["weather_factor"],"climate_factor":harvest["climate_factor"]}),
                day,
                &cause,
                site["chunk"].clone(),
            );
            cause_id = format!("history/{receipt}");
        }
        if i(&effects["ruin_spoilage"]) > 0 {
            crate::history::record(
                world,
                "ruin",
                "salvage_spoilage",
                &id,
                json!({"action_id":action_id,"quantity":effects["ruin_spoilage"],"source":"abandoned settlement stores","sink":"spoilage","food_remaining":world["regional_graph"]["sites"][ix]["food_reserve"]}),
                day,
                &cause_id,
                site["chunk"].clone(),
            );
        }
        crate::actions::complete_with_food_roster(world, &action_id, 0, physical)?;
        let result = json!({"harvest":effects["harvest"],"spoiled":effects["storage_spoilage"],"ruin_spoiled":effects["ruin_spoilage"]});
        completed_food(&mut world["society"], &site, day, &result);
        drop(food_action_profile);
        if !world["regional_graph"]["day_work"]["causes"].is_object() {
            world["regional_graph"]["day_work"]["causes"] = json!({});
        }
        world["regional_graph"]["day_work"]["causes"][&id] =
            json!(format!("regional_action/{action_id}"));
        let _condition_profile = crate::profiling::scope("food_support.condition_update");
        let current = world["regional_graph"]["sites"][ix].clone();
        let row = crate::util::array(&current["food_action_window"])
            .iter()
            .find(|r| s(&r["action_id"]) == action_id && i(&r["day"]) == day)
            .cloned()
            .unwrap_or(Value::Null);
        if !row.is_null() {
            let population = i(&current["population"]);
            let food = i(&row["food_closing"]);
            let shortage = i(&row["food_consumed"]) < population;
            let foraging =
                current.get("founder_ids").is_some() || current["resident_forage_buffer"] == true;
            let housing_shortage = foraging && population > i(&current["housing_capacity"]);
            let reserve = food as f64 / (population.max(1) as f64);
            let stress =
                if shortage || housing_shortage || reserve < if foraging { 2.0 } else { 20.0 } {
                    i(&current["stress_days"]) + 1
                } else {
                    0
                };
            let mut surplus = if reserve >= 120.0 && !shortage {
                i(&current["surplus_days"]) + 1
            } else {
                0
            };
            let mut growth = if reserve >= 120.0 && !shortage {
                i(&current["growth_days"]) + 1
            } else {
                i(&current["growth_days"])
            };
            if foraging {
                let supported = !shortage
                    && !housing_shortage
                    && population < i(&current["housing_capacity"])
                    && i(&current["condition"]) >= 60
                    && (reserve >= 120.0
                        || reserve >= 2.0 && i(&current["forage_rate"]) > population);
                surplus = if supported {
                    i(&current["surplus_days"]) + 1
                } else {
                    0
                };
                growth = if supported {
                    i(&current["growth_days"]) + 1
                } else {
                    0
                };
            }
            if stress > 0 {
                growth = 0;
            }
            let recovery = if foraging { 2.0 } else { 30.0 };
            let condition = if population > 0 {
                if shortage {
                    (i(&current["condition"]) - 2).max(0)
                } else if reserve >= recovery && !housing_shortage {
                    (i(&current["condition"]) + 1).min(100)
                } else {
                    (i(&current["condition"]) - 1).max(0)
                }
            } else {
                i(&current["condition"])
            };
            if stress != i(&current["stress_days"])
                || surplus != i(&current["surplus_days"])
                || growth != i(&current["growth_days"])
                || condition != i(&current["condition"])
            {
                let condition_id = format!(
                    "{}/regional/settlement-condition/{id}/day/{day}",
                    s(&world["regional_graph"]["world"])
                );
                let cp = json!({"kind":"settlement_condition_day","action_id":condition_id,"day":day,"site":id,"workers":0,"expected":{"population":population,"status":current["status"],"food_reserve":food,"stress_days":current["stress_days"],"surplus_days":current["surplus_days"],"growth_days":current["growth_days"],"condition":current["condition"],"food_action":row,"foraging_policy":foraging,"housing_capacity":current["housing_capacity"]}});
                crate::actions::claim(world, &cp)?;
                world["regional_graph"]["sites"][ix]["stress_days"] = json!(stress);
                world["regional_graph"]["sites"][ix]["surplus_days"] = json!(surplus);
                world["regional_graph"]["sites"][ix]["growth_days"] = json!(growth);
                world["regional_graph"]["sites"][ix]["condition"] = json!(condition);
                crate::actions::complete(world, &condition_id, 0)?;
                world["regional_graph"]["day_work"]["causes"][&id] =
                    json!(format!("regional_action/{condition_id}"));
            }
        }
    }
    Ok(())
}

fn founding_site_score(site: &Value) -> i64 {
    let mut score = 0;
    for biome in crate::util::array(&site["biomes"]) {
        score += match s(biome) {
            "grassland" => 12,
            "wetland" => 10,
            "woodland" => 9,
            "dense_woods" => 5,
            "hills" | "upland" => 4,
            "mountains" => -12,
            _ => 0,
        };
    }
    let elevation = site["elevation"].as_f64().unwrap_or(0.5);
    if (0.25..=0.68).contains(&elevation) {
        score += 8;
    }
    score += (i(&site["forage_capacity"]) / 18).min(24);
    score += i(&site["condition"]) / 5;
    score
}

pub(crate) fn dispatch_displaced_group(
    world: &mut Value,
    source_id: &str,
    day: i64,
    cause: &str,
) -> Result<bool, String> {
    let Some(si) = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .position(|v| s(&v["id"]) == source_id)
    else {
        return Ok(false);
    };
    let source = world["regional_graph"]["sites"][si].clone();
    if i(&source["population"]) <= 0 || i(&source["food_reserve"]) <= 0 {
        return Ok(false);
    }
    if crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .any(|g| {
            !["scout", "migrant", "caravan", "border_party"].contains(&s(&g["kind"]))
                && s(&g["source"]) == source_id
                && s(&g["status"]) != "dissolved"
        })
    {
        return Ok(false);
    }
    if crate::util::array(&world["regional_graph"]["groups"]).len() >= 512 {
        return Ok(false);
    }
    let mut candidates = Vec::new();
    for target in crate::util::array(&world["regional_graph"]["sites"]) {
        if target["kind"] != "settlement"
            || target["status"] != "ruined"
            || i(&target["condition"]) < 20
            || !s(&target["occupant_group"]).is_empty()
            || !s(&target["frontier_claim"]).is_empty()
        {
            continue;
        }
        if crate::util::array(&world["regional_graph"]["groups"])
            .iter()
            .any(|g| {
                !["scout", "migrant", "caravan", "border_party"].contains(&s(&g["kind"]))
                    && s(&g["destination"]) == s(&target["id"])
                    && s(&g["status"]) != "dissolved"
            })
        {
            continue;
        }
        let dest = s(&target["id"]).to_owned();
        let graph=&world["regional_graph"];
        let policy=&world["society"]["commerce"]["travel_policy"];
        let metric=crate::geography::watershed::active(&world["regional_plan"]) && policy["model"]=="metric";
        let route=if metric {super::travel::path(graph,source_id,&dest,policy)}
                  else {super::routes::path(graph,source_id,&dest)};
        if route.len() < 2 {
            continue;
        }
        let cost=if metric {
            let days=super::travel::observations(graph,&route,policy).iter().map(|edge|i(&edge["days"])).sum::<i64>();
            let members=3.min(i(&source["population"]));
            if days>14 || days*members>i(&source["food_reserve"]) {continue;}
            days
        } else {route.len() as i64};
        let score = founding_site_score(target) - cost * 3;
        candidates.push((dest, route, score));
    }
    candidates.sort_by(|a, b| {
        b.2.cmp(&a.2)
            .then_with(|| a.1.len().cmp(&b.1.len()))
            .then_with(|| a.0.cmp(&b.0))
    });
    let Some((destination, route, _)) = candidates.into_iter().next() else {
        return Ok(false);
    };
    let members = 3.min(i(&source["population"]));
    let provisions = i(&source["food_reserve"]).min(members * 14);
    if provisions <= 0 {
        return Ok(false);
    }
    let gid = format!("cohort/{source_id}/{day}");
    let group = json!({"id":gid,"kind":"displaced","source":source_id,"origin_controller":source["controller"],"raid_target":"","destination":destination,"location":source_id,"route":route,"route_index":0,"population":members,"provisions":provisions,"created_day":day,"last_step_day":day,"status":"traveling","growth_days":0});
    let aid = format!(
        "{}/regional/group-departure/{gid}/day/{day}",
        s(&world["regional_graph"]["world"])
    );
    let p = json!({"kind":"displacement_departure","action_id":aid,"day":day,"source":source_id,"cause":cause,"group":group,"workers":1,"expected":{"population":source["population"],"food_reserve":source["food_reserve"],"ledger_transferred":source["ledger_transferred"],"controller":source["controller"],"stress_days":source["stress_days"]}});
    match crate::actions::claim(world, &p) {
        Ok(()) => {}
        Err(e) if e == "decision_declined" || e == "workers_unavailable" || e == "duplicate_action" => return Ok(false),
        Err(e) => return Err(e),
    }
    let selected =
        crate::util::array(&world["society"]["decisions"][&aid]["member_ids"]).len() as i64;
    if selected != members {
        return Err("departure_members_changed".into());
    }
    world["regional_graph"]["sites"][si]["population"] = json!(i(&source["population"]) - members);
    world["regional_graph"]["sites"][si]["food_reserve"] =
        json!(i(&source["food_reserve"]) - provisions);
    world["regional_graph"]["sites"][si]["ledger_transferred"] =
        json!(i(&source["ledger_transferred"]) + provisions);
    let mut stored = group.clone();
    stored["provision_batches"] = json!({});
    stored["provision_batches"][source_id] = json!(provisions);
    world["regional_graph"]["groups"]
        .as_array_mut()
        .unwrap()
        .push(stored);
    let departure = crate::history::record(
        world,
        "group",
        "departure",
        &gid,
        json!({"action_id":aid,"kind":"displaced","source":source_id,"destination":destination,"raid_target":"","population":members,"provisions":provisions,"provision_source":source_id,"source_population_before":source["population"],"source_population_after":i(&source["population"])-members,"source_food_before":source["food_reserve"],"source_food_after":i(&source["food_reserve"])-provisions,"route":route,"reason":if cause=="siege_evacuation" {"siege evacuation"} else {"sustained settlement food stress"}}),
        day,
        cause,
        json!([]),
    );
    crate::history::record(
        world,
        "settlement",
        "migration_cohort",
        source_id,
        json!({"action_id":aid,"group":gid,"quantity":members,"destination":destination,"population_after":i(&source["population"])-members}),
        day,
        &format!("history/{departure}"),
        json!([]),
    );
    crate::actions::complete(world, &aid, departure)?;
    Ok(true)
}

pub fn advance_settlement_loss(world: &mut Value, day: i64) -> Result<(), String> {
    advance_settlement_loss_selected(world, day, None)
}

pub fn advance_settlement_loss_for(
    world: &mut Value,
    site_id: &str,
    day: i64,
) -> Result<(), String> {
    advance_settlement_loss_selected(world, day, Some(site_id))
}

fn advance_settlement_loss_selected(
    world: &mut Value,
    day: i64,
    selected: Option<&str>,
) -> Result<(), String> {
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Err("stale_frontier".into());
    }
    let mut ids: Vec<String> = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        // Single-site scheduler jobs must not allocate/sort all other IDs.
        // Filtering first preserves full-pass order and duplicate-ID behavior.
        .filter(|v| s(&v["kind"]) == "settlement"
            && selected.map_or(true, |id| s(&v["id"]) == id))
        .map(|v| s(&v["id"]).to_owned())
        .collect();
    ids.sort();
    for id in ids {
        let ix = crate::util::array(&world["regional_graph"]["sites"])
            .iter()
            .position(|v| s(&v["id"]) == id)
            .ok_or("missing_site")?;
        let site = world["regional_graph"]["sites"][ix].clone();
        if i(&site["population"]) > 0
            && i(&site["stress_days"]) >= 10
            && i(&site["stress_days"]) % 10 == 0
        {
            let cause = world["regional_graph"]["day_work"]["causes"]
                .get(&id)
                .map(s)
                .filter(|v| !v.is_empty())
                .unwrap_or("regional_calendar")
                .to_owned();
            let moved = dispatch_displaced_group(world, &id, day, &cause)?;
            let current = crate::util::find(&world["regional_graph"]["sites"], &id)
                .cloned()
                .unwrap_or(site.clone());
            if !moved && i(&current["food_reserve"]) == 0 && i(&current["population"]) > 0 {
                let aid = format!(
                    "{}/regional/famine-death/{id}/day/{day}",
                    s(&world["regional_graph"]["world"])
                );
                let p = json!({"kind":"famine_death","action_id":aid,"day":day,"site":id,"cause":cause,"expected":{"population":current["population"],"food_reserve":current["food_reserve"],"status":current["status"]}});
                crate::actions::claim(world, &p)?;
                world["regional_graph"]["sites"][ix]["population"] =
                    json!(i(&current["population"]) - 1);
                let receipt = crate::history::record(
                    world,
                    "settlement",
                    "famine_death",
                    &id,
                    json!({"action_id":aid,"quantity":1,"source":id,"sink":"death","population_before":current["population"],"population_after":i(&current["population"])-1}),
                    day,
                    &cause,
                    json!([]),
                );
                crate::actions::complete(world, &aid, receipt)?;
            }
        }
        let site = crate::util::find(&world["regional_graph"]["sites"], &id)
            .cloned()
            .unwrap_or(site);
        let old = s(&site["status"]).to_owned();
        let population = i(&site["population"]);
        let abandoned = if population <= 0 {
            i(&site["abandoned_days"]) + 1
        } else {
            0
        };
        let reserve = i(&site["food_reserve"]) as f64 / (population.max(1) as f64);
        let foraging = site.get("founder_ids").is_some() || site["resident_forage_buffer"] == true;
        let status = if population <= 0 {
            if abandoned >= 60 || site["razed_day"].is_number() {
                "ruined"
            } else {
                "abandoned"
            }
        } else if i(&site["stress_days"]) >= 3 || i(&site["condition"]) <= 20 {
            "stressed"
        } else if i(&site["surplus_days"]) >= 30 && population < i(&site["housing_capacity"]) {
            "growing"
        } else if reserve >= if foraging { 2.0 } else { 20.0 } {
            "stable"
        } else {
            "founded"
        };
        if population > 0 && site["razed_day"].is_number() {
            if let Some(t) = world["regional_graph"]["sites"][ix].as_object_mut() {
                t.remove("razed_day");
                t.remove("overlord");
                t.remove("occupied_day");
            }
        }
        let changed = status != old || abandoned != i(&site["abandoned_days"]);
        if !changed {
            continue;
        }
        let control_plan = if old != "ruined" && status == "ruined" {
            settlement_ruin_control_plan(&world["regional_graph"], &site)
        } else {
            json!({})
        };
        if old != "ruined"
            && status == "ruined"
            && !s(&site["controller"]).is_empty()
            && control_plan.as_object().map_or(true, |m| m.is_empty())
        {
            continue;
        }
        let aid = format!(
            "{}/regional/settlement-phase/{id}/day/{day}",
            s(&world["regional_graph"]["world"])
        );
        let cause = world["regional_graph"]["day_work"]["causes"]
            .get(&id)
            .map(s)
            .filter(|v| !v.is_empty())
            .unwrap_or("regional_calendar")
            .to_owned();
        let proposal = json!({"kind":"settlement_phase_day","action_id":aid,"day":day,"site":id,"workers":0,"cause":cause,"expected":{"status":old,"abandoned_days":site["abandoned_days"],"population":population,"condition":site["condition"],"food_reserve":site["food_reserve"]}});
        crate::actions::claim(world, &proposal)?;
        world["regional_graph"]["sites"][ix]["status"] = json!(status);
        world["regional_graph"]["sites"][ix]["abandoned_days"] = json!(abandoned);
        if status == "ruined" {
            world["regional_graph"]["sites"][ix]["ruin_since_day"] = json!(day);
            world["regional_graph"]["sites"][ix]["last_ruin_decay_day"] = json!(day);
        } else if old == "ruined" {
            world["regional_graph"]["sites"][ix]["ruin_since_day"] = json!(-1);
            world["regional_graph"]["sites"][ix]["last_ruin_decay_day"] = json!(-1);
            world["regional_graph"]["sites"][ix]["ruin_event_id"] = json!(0);
        }
        let mut receipt = 0;
        if old != status {
            receipt = crate::history::record(
                world,
                "settlement",
                "lifecycle_transition",
                &id,
                json!({"action_id":aid,"from":old,"to":status,"population":population,"condition":site["condition"],"food_reserve":site["food_reserve"],"abandoned_days":abandoned,"ruin_since_day":world["regional_graph"]["sites"][ix]["ruin_since_day"]}),
                day,
                &cause,
                site["chunk"].clone(),
            );
            if status == "ruined" {
                world["regional_graph"]["sites"][ix]["ruin_event_id"] = json!(receipt);
                apply_settlement_ruin_control(world, ix, &control_plan, day, &aid, receipt);
            }
        }
        crate::actions::complete(world, &aid, receipt)?;
    }
    Ok(())
}

fn settlement_ruin_control_plan(graph: &Value, site: &Value) -> Value {
    let controller = s(&site["controller"]);
    if controller.is_empty() {
        return json!({});
    }
    let Some(faction) = crate::util::find(&graph["factions"], controller) else {
        return json!({});
    };
    let mut members = crate::util::array(&faction["member_sites"]).to_vec();
    members.retain(|id| s(id) != s(&site["id"]));
    let capital = s(&faction["capital"]).to_owned();
    let mut replacement = String::new();
    let mut dissolve = false;
    let mut neutralize = Vec::<Value>::new();
    if capital == s(&site["id"]) {
        let mut candidates = crate::util::array(&graph["sites"])
            .iter()
            .filter(|other| {
                s(&other["kind"]) == "settlement"
                    && s(&other["controller"]) == controller
                    && members.iter().any(|id| s(id) == s(&other["id"]))
            })
            .cloned()
            .collect::<Vec<_>>();
        candidates.sort_by(|a, b| {
            let active_a = !["abandoned", "ruined"].contains(&s(&a["status"]));
            let active_b = !["abandoned", "ruined"].contains(&s(&b["status"]));
            let distance = |v: &Value| {
                (i(&v["chunk"][0]) - i(&site["chunk"][0])).pow(2)
                    + (i(&v["chunk"][1]) - i(&site["chunk"][1])).pow(2)
            };
            active_b
                .cmp(&active_a)
                .then_with(|| distance(&a).cmp(&distance(&b)))
                .then_with(|| s(&a["id"]).cmp(s(&b["id"])))
        });
        if let Some(candidate) = candidates.first() {
            replacement = s(&candidate["id"]).to_owned();
        } else if members.is_empty() {
            dissolve = true;
            neutralize = crate::util::array(&graph["sites"])
                .iter()
                .filter(|other| {
                    s(&other["id"]) != s(&site["id"]) && s(&other["controller"]) == controller
                })
                .map(|other| json!(s(&other["id"])))
                .collect();
            neutralize.sort_by(|a, b| s(a).cmp(s(b)));
        }
    }
    json!({"faction":controller,"name":faction["name"],"capital":capital,"members_before":faction["member_sites"],"members_after":members,"replacement_capital":replacement,"dissolve":dissolve,"neutralize":neutralize})
}

fn apply_settlement_ruin_control(
    world: &mut Value,
    site_index: usize,
    plan: &Value,
    day: i64,
    action_id: &str,
    transition_id: i64,
) {
    let controller = s(&plan["faction"]).to_owned();
    if controller.is_empty() {
        return;
    }
    let site_id = s(&world["regional_graph"]["sites"][site_index]["id"]).to_owned();
    let Some(fi) = crate::util::array(&world["regional_graph"]["factions"])
        .iter()
        .position(|f| s(&f["id"]) == controller)
    else {
        return;
    };
    world["regional_graph"]["factions"][fi]["member_sites"] = plan["members_after"].clone();
    world["regional_graph"]["sites"][site_index]["controller"] = json!("");
    let relinquished = crate::history::record(
        world,
        "control",
        "site_relinquished",
        &site_id,
        json!({"action_id":action_id,"from":controller,"to":"","reason":"settlement_ruined"}),
        day,
        &format!("history/{transition_id}"),
        world["regional_graph"]["sites"][site_index]["chunk"].clone(),
    );
    if s(&plan["capital"]) == site_id {
        if !s(&plan["replacement_capital"]).is_empty() {
            let old_capital = s(&world["regional_graph"]["factions"][fi]["capital"]).to_owned();
            world["regional_graph"]["factions"][fi]["capital"] =
                plan["replacement_capital"].clone();
            crate::history::record(
                world,
                "faction",
                "capital_transferred",
                &controller,
                json!({"action_id":action_id,"from":old_capital,"to":plan["replacement_capital"],"cause_site":site_id}),
                day,
                &format!("history/{relinquished}"),
                json!([]),
            );
        } else if plan["dissolve"] == true {
            let ids = crate::util::array(&plan["neutralize"])
                .iter()
                .map(|id| s(id).to_owned())
                .collect::<Vec<_>>();
            for id in ids {
                if let Some(row) = world["regional_graph"]["sites"]
                    .as_array_mut()
                    .and_then(|a| {
                        a.iter_mut()
                            .find(|v| s(&v["id"]) == id && s(&v["controller"]) == controller)
                    })
                {
                    row["controller"] = json!("");
                    let chunk = row["chunk"].clone();
                    crate::history::record(
                        world,
                        "control",
                        "site_neutralized",
                        &id,
                        json!({"action_id":action_id,"from":controller,"to":"","reason":"faction_dissolved"}),
                        day,
                        &format!("history/{relinquished}"),
                        chunk,
                    );
                }
            }
            let faction_name = s(&world["regional_graph"]["factions"][fi]["name"]).to_owned();
            world["regional_graph"]["factions"]
                .as_array_mut()
                .unwrap()
                .remove(fi);
            crate::history::record(
                world,
                "faction",
                "dissolved",
                &controller,
                json!({"action_id":action_id,"name":faction_name,"cause_site":site_id}),
                day,
                &format!("history/{relinquished}"),
                json!([]),
            );
        }
    }
}

pub fn snapshot(state: &Value, site: &Value, day: i64) -> Value {
    snapshot_for_people(
        state,
        site,
        day,
        state["people"]
            .as_object()
            .into_iter()
            .flat_map(|people| people.values()),
    )
}

/// Sample a complete physical-location group from the same immutable world.
/// Include visitors rather than using a declared household membership roster.
pub(crate) fn snapshot_for_people<'a>(
    state: &Value,
    site: &Value,
    day: i64,
    people: impl Iterator<Item = &'a Value>,
) -> Value {
    if !enabled(state) {
        return json!({});
    }
    let mut result = evidence_from_people(state, site, day, 0, -1, people);
    result["capacity"] = json!(from_evidence(&result));
    let id = s(&site["id"]);
    let node = state["food_support"]["sites"]
        .get(id)
        .cloned()
        .unwrap_or(json!({"imports":[],"farm":[]}));
    result["spoiled_total"] = json!(i(&node["spoiled"]));
    result["delivered_90"] = json!(sum(&node["imports"], day, 90));
    result["harvested_365"] = json!(sum(&node["farm"], day, 365));
    result["area_km2"] = site["food_ecology"]["area_km2"].clone();
    result
}

pub fn validate(state: &Value, graph: &Value) -> Vec<String> {
    validate_with_plan(state, graph, &Value::Null)
}

pub fn validate_with_plan(state: &Value, graph: &Value, plan: &Value) -> Vec<String> {
    if !enabled(state) {
        return vec![];
    }
    let settlement_ids = if crate::capacity::enabled(graph) || i(&graph["version"])>=19 {
        if let Err(error)=crate::capacity::limits(graph) {return vec![error];}
        Some(crate::util::array(&graph["sites"]).iter().filter(|site|site["kind"]=="settlement").map(|site|s(&site["id"])).collect::<std::collections::BTreeSet<_>>())
    } else {None};
    if crate::geography::living(plan) && !crate::geography::watershed::stocks_valid(state,graph,plan){
        return vec!["Unbalanced or invalid catchment stock ledger".into()];
    }
    let model = &state["food_support"];
    let day = i(&graph["simulation_day"]);
    let mut errors = Vec::new();
    if !model.is_object()
        || i(&model["version"]) < 1
        || i(&model["version"]) > 2
        || i(&model["started_day"]) < 0
        || i(&model["started_day"]) > day
        || model["rules"] != serde_json::from_str::<Value>(RULES).unwrap()
        || !model["sites"].is_object()
        || model["sites"].as_object().map_or(0, |m| m.len()) > settlement_ids.as_ref().map_or(256,|ids|ids.len())
    {
        return vec!["Invalid sustainable food policy".into()];
    }
    if let Some(nodes) = model["sites"].as_object() {
        for (id, node) in nodes {
            if !super::farming::developed::valid(node,day) {
                return vec!["Invalid irrigation or preservation ledger".into()];
            }
            if state["sites"].get(id).is_none()
                || settlement_ids.as_ref().is_some_and(|ids|!ids.contains(id.as_str()))
                || !node.is_object()
                || [
                    "imports",
                    "exports",
                    "returns",
                    "farm",
                    "refilling",
                    "spoiled",
                    "last_day",
                    "last_support",
                ]
                .iter()
                .any(|k| node.get(k).is_none())
                || !node["last_day"]
                    .as_i64()
                    .map_or(false, |d| d >= i(&model["started_day"]) && d <= day)
                || (!node["last_support"].is_null()
                    && node["last_support"] != json!({})
                    && (!node["last_support"].is_object()
                        || !evidence_errors(&node["last_support"]).is_empty()))
            {
                errors.push("Invalid settlement food support ledger".into());
                continue;
            }
            for field in ["imports", "exports", "returns", "farm", "losses"] {
                if let Some(rows) = node[field].as_array() {
                    let mut prev = -1;
                    for r in rows {
                        if !r.is_array()
                            || r.as_array().map_or(0, |a| a.len()) != 2
                            || !crate::util::whole(&r[0], i(&model["started_day"]), day)
                            || i(&r[0]) < prev
                            || !crate::util::whole(&r[1], 1, 100_000_000)
                        {
                            errors.push("Invalid recorded food flow".into());
                            break;
                        }
                        prev = i(&r[0]);
                    }
                } else if field != "losses" {
                    errors.push("Unbounded food support ledger".into());
                }
            }
        }
    }
    for site in crate::util::array(&graph["sites"]) {
        if site.get("food_decay_remainder").is_some()
            && !crate::util::whole(&site["food_decay_remainder"], 0, 9999)
        {
            errors.push("Invalid fractional food decay ledger".into());
        }
        if site.get("food_ecology").is_none() {
            continue;
        }
        let rule = &site["food_ecology"];
        if !rule.is_object()
            || ["version", "area_km2", "base_rate", "renewal_rate", "source"]
                .iter()
                .any(|k| rule.get(k).is_none())
            || i(&rule["version"]) != 1
            || rule["area_km2"]
                .as_f64()
                .map_or(true, |v| v < 0.0 || v > 315.0)
            || !crate::util::whole(&rule["base_rate"], 0, 5)
            || !crate::util::whole(&rule["renewal_rate"], 0, 40)
            || i(&site["forage_rate"]) != i(&rule["renewal_rate"])
        {
            errors.push("Invalid settlement catchment ecology".into());
        }
        if plan.is_object() && plan.get("chunks").is_some() && plan.get("cells").is_some() {
            let expected = ecology(plan, i(&site["chunk"][0]), i(&site["chunk"][1]));
            if crate::util::canonical(rule) != crate::util::canonical(&expected) {
                errors.push("Settlement catchment does not match physical habitat".into());
            }
        }
    }
    errors
}

/// Apply daily cargo loss with a persisted fractional remainder. The batch is
/// removed from only the shipment's own provision batch.
pub(crate) fn renewal(site:&Value, last:i64, day:i64)->i64 {
    let rule = &site["food_ecology"];
    if rule["living"]==true {
        return crate::geography::watershed::renewal(rule,last,day);
    }
    if let Some(milli) = rule["daily_milli"].as_i64() {
        return crate::geography::watershed::growth(milli,rule["latitude"].as_f64().unwrap_or_default(),last,day);
    }
    i(&site["forage_rate"]).max(0)*(day-last).max(0)
}
pub fn propose_settlement_food_day(
    site: &Value,
    graph_day: i64,
    day: i64,
    world: &str,
    harvest: &Value,
) -> Value {
    if day != graph_day + 1 || site.is_null() || s(&site["kind"]) != "settlement" {
        return json!({});
    }
    let id = s(&site["id"]);
    let pop = i(&site["population"]).max(0);
    let food = i(&site["food_reserve"]);
    let forage = i(&site["forage_stock"]);
    let capacity = i(&site["forage_capacity"]).max(forage);
    let period = (day - 1).div_euclid(30);
    let last_forage_day = site.get("forage_last_day").map(i).unwrap_or(day);

    let regrown = (capacity - forage)
        .max(0)
        .min(renewal(site,last_forage_day,day));
    let forage_available = forage + regrown;
    let harvest_qty = i(&harvest["quantity"]).max(0);
    let work_allowed = harvest
        .get("work_allowed")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let mut gathered = if work_allowed {
        (pop - food - harvest_qty).max(0).min(forage_available)
    } else {
        0
    };
    if (site.get("founder_ids").is_some() || site["resident_forage_buffer"] == true) && work_allowed
    {
        let reserve_days = i(&harvest["reserve_days"]).clamp(1, 180);
        gathered = (pop * reserve_days - food - harvest_qty)
            .max(0)
            .min(forage_available)
            .min(pop * 3);
    }
    if harvest.get("gather_capacity").is_some() {
        gathered = gathered.min(i(&harvest["gather_capacity"]));
    }
    let mut stored_capacity = if harvest.get("storage_policy").is_some() {
        i(&harvest["storage_policy"]["capacity"])
    } else {
        food.max(pop * 450)
    };
    let mut shared_capacity = None;
    if let Some(public) = harvest.get("public_storage") {
        if public["model"] != crate::government::food_stores::storage::MODEL { return json!({}); }
        let Some(held) = public["food"].as_i64().filter(|n| *n >= 0) else { return json!({}); };
        let total_capacity = if harvest.get("storage_policy").is_some() {
            if stored_capacity < 0 { return json!({}); } stored_capacity
        } else {
            let Some(combined) = food.checked_add(held) else { return json!({}); };
            stored_capacity.max(combined)
        };
        stored_capacity = total_capacity.saturating_sub(held).max(0);
        shared_capacity = Some((held, total_capacity));
    }
    let total = food + harvest_qty + gathered;
    let overflow = (total - stored_capacity).max(0);
    let stored = total.min(stored_capacity);
    let consumed = stored.min(pop);
    let food_after = stored - consumed;
    let mut remainder = i(&site["food_decay_remainder"]);
    let mut routine = 0;
    if harvest.get("storage_policy").is_some() {
        let policy=&harvest["storage_policy"];
        let protected=food_after.min(i(&policy["protected_slots"]));
        let budget = (food_after-protected)*i(&policy["decay_bps"])
            + protected*i(&policy["protected_bps"]) + remainder;
        routine = (budget / 10000).min(food_after);
        remainder = budget % 10000;
        if food_after - routine == 0 {
            remainder = 0;
        }
    }
    let mut closing = food_after - routine;
    let spoil = overflow + routine;
    let ruin = if s(&site["status"]) == "ruined" && day.rem_euclid(90) == 0 && closing > 0 {
        closing.min((closing / 90).max(1))
    } else {
        0
    };
    closing -= ruin;
    let changed = i(&site["ledger_period"]) != period;
    let forage_changed = i(&site["forage_ledger_period"]) != period;
    let state_after = json!({"food_reserve":closing,"forage_stock":forage_available-gathered,"forage_last_day":day,"ledger_period":period,"ledger_opening_reserve":if changed{food}else{i(&site["ledger_opening_reserve"])},"ledger_harvested":harvest_qty+gathered+if changed{0}else{i(&site["ledger_harvested"])},"ledger_consumed":consumed+if changed{0}else{i(&site["ledger_consumed"])},"ledger_spoiled":spoil+ruin+if changed{0}else{i(&site["ledger_spoiled"])},"ledger_transferred":if changed{0}else{i(&site["ledger_transferred"])},"forage_ledger_period":period,"forage_ledger_opening":if forage_changed{forage}else{i(&site["forage_ledger_opening"])},"forage_ledger_regrown":regrown+if forage_changed{0}else{i(&site["forage_ledger_regrown"])},"forage_ledger_gathered":gathered+if forage_changed{0}else{i(&site["forage_ledger_gathered"])}});
    let mut expected = json!({"population":pop,"status":site["status"],"food_reserve":food,"forage_stock":forage,"forage_capacity":capacity,"forage_rate":i(&site["forage_rate"]),"forage_last_day":site.get("forage_last_day").cloned().unwrap_or(json!(day)),"ledger_period":i(&site["ledger_period"]),"ledger_opening_reserve":i(&site["ledger_opening_reserve"]),"ledger_harvested":i(&site["ledger_harvested"]),"ledger_consumed":i(&site["ledger_consumed"]),"ledger_spoiled":i(&site["ledger_spoiled"]),"ledger_transferred":i(&site["ledger_transferred"]),"forage_ledger_period":i(&site["forage_ledger_period"]),"forage_ledger_opening":i(&site["forage_ledger_opening"]),"forage_ledger_regrown":i(&site["forage_ledger_regrown"]),"forage_ledger_gathered":i(&site["forage_ledger_gathered"])});
    let mut after = state_after;
    if harvest.get("storage_policy").is_some() {
        expected["food_decay_remainder"] = json!(i(&site["food_decay_remainder"]));
        after["food_decay_remainder"] = json!(remainder);
    }
    if site.get("ledger_received").is_some() {
        expected["ledger_received"] = site["ledger_received"].clone();
        after["ledger_received"] = json!(if changed {
            0
        } else {
            i(&site["ledger_received"])
        });
    }
    let mut effects = json!({"food_opening":food,"harvest":harvest_qty,"forage_opening":forage,"forage_regrown":regrown,"forage_gathered":gathered,"food_consumed":consumed,"storage_spoilage":spoil,"ruin_spoilage":ruin,"food_closing":closing,"forage_closing":forage_available-gathered,"food_capacity":stored_capacity,"population":pop});
    if let Some((held, capacity)) = shared_capacity {
        effects["public_food_held"] = json!(held);
        effects["shared_food_capacity"] = json!(capacity);
    }
    json!({"kind":"settlement_food_day","action_id":format!("{world}/regional/settlement-food/{id}/day/{day}"),"day":day,"site":id,"harvest_result":harvest,"expected":expected,"state_after":after,"effects":effects})
}

pub fn spoil_cargo(group: &mut Value, trip: &mut Value, day: i64) -> i64 {
    let departed = i(&trip["departed_day"]);
    if !trip["spoilage"].is_object() {
        let start = departed.max(day - 1);
        trip["spoilage"] = json!({"started_day":start,"last_day":start,"remainder":0,"lost":0});
    }
    let batch = s(&trip["batch"]).to_owned();
    let policy = &mut trip["spoilage"];
    if i(&policy["last_day"]) >= day {
        return 0;
    }
    let cargo = i(&group["provision_batches"][&batch]).max(0);
    let budget = cargo * 200 + i(&policy["remainder"]);
    let loss = (budget / 10000).min(cargo);
    policy["remainder"] = json!(budget % 10000);
    policy["last_day"] = json!(day);
    if loss > 0 {
        let remainder = cargo - loss;
        group["provision_batches"][&batch] = json!(remainder);
        group["provisions"] = json!((i(&group["provisions"]) - loss).max(0));
        trip["spoilage"]["lost"] = json!(i(&trip["spoilage"]["lost"]) + loss);
    }
    loss
}

#[cfg(test)]
mod tests {
    use super::*;
    fn food_roster_world() -> Value {
        json!({"regional_graph":{"world":"w","simulation_day":3,"sites":[{"id":"town","kind":"settlement","chunk":[0,0],"population":4,"food_reserve":0,"forage_rate":20}],"groups":[]},
            "society":{"seed":42,"world":"w","started_day":0,"sites":{"town":{"name":"Town"}},"people":{
                "a":{"id":"different-inner-id","name":"Ada","alive":true,"location":"town","born_day":-7300,"decision_counter":0,"weights":{"work":100,"wait":0}},
                "child":{"id":"child","name":"Child","alive":true,"location":"town","born_day":0,"weights":{"work":100,"wait":0}},
                "dead":{"id":"dead","name":"Dara","alive":false,"location":"town","born_day":-7300,"weights":{"work":100,"wait":0}},
                "visitor":{"id":"visitor","name":"Vera","alive":true,"location":"town","born_day":-7300,"weights":{"work":60,"wait":40}},
                "away":{"id":"away","name":"Wren","alive":true,"location":"away","born_day":-7300,"weights":{"work":100,"wait":0}}},
                "frontier":{"parties":{"town":{"household_members":["a","child"]}}},"food_support":{"version":2,"started_day":0,"sites":{}},"decisions":{},"decision_order":[]}})
    }

    #[test]
    fn food_job_roster_keeps_visitors_in_evidence_and_household_authority_in_choices() {
        let mut w = food_roster_world();
        let state = &mut w["society"];
        let site = json!({"id":"town","population":4,"food_reserve":0,"forage_rate":20});
        let physical = crate::residents::physical_members(state, "town");
        assert_eq!(physical, ["a", "child", "dead", "visitor"]);
        assert_eq!(
            crate::residents::members_from_physical_roster(state, "town", &physical),
            ["a", "child"]
        );
        assert_eq!(
            evidence_for_roster(state, &site, 4, 0, -1, &physical)["adults"],
            2
        );
        for version in [1, 2] {
            state["food_support"]["version"] = json!(version);
            for day in [4, 359, 360, 400] {
                let mut indexed = state.clone();
                let mut reference = state.clone();
                let mut fast_harvest = json!({"quantity":3});
                let mut slow_harvest = fast_harvest.clone();
                prepare_food_with_roster(
                    &mut indexed,
                    &site,
                    day,
                    &mut fast_harvest,
                    Some(&physical),
                );
                prepare_food(&mut reference, &site, day, &mut slow_harvest);
                assert_eq!(indexed, reference);
                assert_eq!(fast_harvest, slow_harvest);
            }
        }
        state["frontier"]["parties"]["town"]["household_members"] =
            json!(["visitor", "visitor", "child"]);
        assert_eq!(
            crate::residents::members_from_physical_roster(state, "town", &physical),
            ["child", "visitor", "visitor"]
        );
        state["frontier"]["parties"] = json!({});
        state["people"]["a"]["alive"] = json!(false);
        state["people"]["visitor"]["location"] = json!("away");
        assert_eq!(
            crate::residents::members_from_physical_roster(state, "town", &physical),
            crate::residents::members_in_state(state, "town")
        );
        state["people"]["new-adult"] = json!({"alive":true,"location":"town","born_day":-7300,"weights":{"work":100,"wait":0}});
        state["people"]["newborn"] =
            json!({"alive":true,"location":"town","born_day":5,"weights":{"work":100,"wait":0}});
        let next = crate::residents::physical_members(state, "town");
        assert_eq!(
            crate::residents::members_from_physical_roster(state, "town", &next),
            crate::residents::members_in_state(state, "town")
        );
        assert_eq!(
            evidence_for_roster(state, &site, 5, 0, -1, &next),
            evidence(state, &site, 5, 0, -1)
        );
        state.as_object_mut().unwrap().remove("food_support");
        let mut reference = state.clone();
        let mut a = json!({"quantity":7});
        let mut b = a.clone();
        prepare_food_with_roster(state, &site, 5, &mut a, Some(&next));
        prepare_food(&mut reference, &site, 5, &mut b);
        assert_eq!(state, &reference);
        assert_eq!(a, b);
    }

    #[test]
    fn food_work_roster_reuse_preserves_named_decisions_claims_refusals_and_reloads() {
        for authority in [false, true] {
            for labor_day in [3, 4, 5] {
                let mut reference = food_roster_world();
                if !authority {
                    reference["society"]["frontier"]["parties"] = json!({});
                }
                reference["society"]["labor"] =
                    json!({"day":labor_day,"claims":{"a":"earlier-job"},"actions":{}});
                let mut indexed = reference.clone();
                for (day, quantity) in [(4, 5), (4, 5), (5, 0)] {
                    for world in [&mut indexed, &mut reference] {
                        world["regional_graph"]["simulation_day"] = json!(day - 1);
                    }
                    let physical = crate::residents::physical_members(&indexed["society"], "town");
                    let mut a = json!({"quantity":quantity,"reserve_days":4});
                    let mut b = a.clone();
                    crate::residents::food_work_with_roster(
                        &mut indexed,
                        "town",
                        day,
                        &mut a,
                        Some(&physical),
                    )
                    .unwrap();
                    crate::residents::food_work(&mut reference, "town", day, &mut b).unwrap();
                    assert_eq!(indexed, reference, "{authority} {labor_day} {day}");
                    assert_eq!(a, b);
                    indexed = serde_json::from_str(&indexed.to_string()).unwrap();
                    reference = serde_json::from_str(&reference.to_string()).unwrap();
                }
                for world in [&mut indexed, &mut reference] {
                    world["regional_graph"]["simulation_day"] = json!(5);
                    world["society"]["people"]["visitor"]["location"] = json!("away");
                    world["society"]["people"]["arrival"] = json!({"id":"arrival","name":"Nara","alive":true,"location":"town","born_day":-7300,"weights":{"work":100,"wait":0}});
                }
                let physical = crate::residents::physical_members(&indexed["society"], "town");
                let mut a = json!({"quantity":4});
                let mut b = a.clone();
                crate::residents::food_work_with_roster(
                    &mut indexed,
                    "town",
                    6,
                    &mut a,
                    Some(&physical),
                )
                .unwrap();
                crate::residents::food_work(&mut reference, "town", 6, &mut b).unwrap();
                assert_eq!(indexed, reference);
                assert_eq!(a, b);
            }
        }
    }
    #[test]
    fn food_completion_roster_preserves_meals_receipts_and_repeated_completion() {
        for authority in [false, true] {
            for reproduction in [false, true] {
                for politics in [false, true] {
                    for population in [0, 4] {
                        let mut reference = food_roster_world();
                        if authority {
                            reference["society"]["frontier"]["parties"]["town"]
                                ["household_members"] =
                                json!(["visitor", "child", "visitor", "dead", "away"]);
                        } else {
                            reference["society"]["frontier"]["parties"] = json!({});
                        }
                        if reproduction {
                            reference["society"]["reproduction"] = json!({});
                        }
                        if politics {
                            reference["society"]["politics"] = json!({});
                        }
                        for id in ["a", "child", "visitor", "dead", "away"] {
                            reference["society"]["people"][id]["politics"] = json!({});
                        }
                        let mut indexed = reference.clone();
                        for (day, receipt) in [(4, 0), (4, 27), (5, 28)] {
                            let action_id = format!("food/{day}/{receipt}");
                            let proposal = json!({"kind":"settlement_food_day","action_id":action_id,"day":day,"site":"town","effects":{"food_consumed":1,"population":population}});
                            for world in [&mut indexed, &mut reference] {
                                crate::actions::claim(world, &proposal).unwrap();
                            }
                            let physical =
                                crate::residents::physical_members(&indexed["society"], "town");
                            // Current facts are re-read, even for identities already in the hint.
                            for world in [&mut indexed, &mut reference] {
                                world["society"]["people"]["a"]["alive"] = json!(day != 5);
                                world["society"]["people"]["visitor"]["location"] =
                                    json!(if day == 5 { "away" } else { "town" });
                            }
                            for _ in 0..2 {
                                crate::actions::complete_with_food_roster(
                                    &mut indexed,
                                    &action_id,
                                    receipt,
                                    Some(&physical),
                                )
                                .unwrap();
                                crate::actions::complete(&mut reference, &action_id, receipt)
                                    .unwrap();
                                assert_eq!(indexed, reference, "{authority} {reproduction} {politics} {population} {day} {receipt}");
                            }
                            indexed = serde_json::from_str(&indexed.to_string()).unwrap();
                            reference = serde_json::from_str(&reference.to_string()).unwrap();
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn location_roster_support_counts_visitors_and_reads_current_facts() {
        let mut state = json!({"food_support":{"version":2,"started_day":0,"sites":{}},"frontier":{"parties":{"s":{"household_members":["adult"]}}},"people":{
            "adult":{"alive":true,"location":"s","born_day":-5840,"weights":{"work":100,"wait":0}},
            "visitor":{"alive":true,"location":"s","born_day":-7000,"weights":{"work":60,"wait":40}},
            "child":{"alive":true,"location":"s","born_day":0,"weights":{"work":100,"wait":0}},
            "dead":{"alive":false,"location":"s","born_day":-7000,"weights":{"work":100,"wait":0}},
            "away":{"alive":true,"location":"away","born_day":-7000,"weights":{"work":100,"wait":0}}}});
        let site = json!({"id":"s","forage_rate":10});
        let roster = vec!["adult".into(), "child".into(), "visitor".into()];
        for version in [1, 2] {
            state["food_support"]["version"] = json!(version);
            for day in [0, 90, 360, 400] {
                for (extra, work) in [(0, -1), (2, -1), (2, 750)] {
                    assert_eq!(
                        evidence_for_roster(&state, &site, day, extra, work, &roster),
                        evidence(&state, &site, day, extra, work)
                    );
                }
            }
        }
        let proof = evidence_for_roster(&state, &site, 0, 0, 0, &roster);
        assert_eq!(proof["adults"], 2);
        assert_eq!(proof["labor_milli"], 1600);
        state["people"]["visitor"]["location"] = json!("away");
        state["people"]["adult"]["weights"]["work"] = json!(0);
        let proof = evidence_for_roster(&state, &site, 0, 0, 0, &roster);
        assert_eq!(proof["adults"], 0);
        state["people"]["visitor"]["location"] = json!("s");
        state["people"]["visitor"]["alive"] = json!(false);
        assert_eq!(
            evidence_for_roster(&state, &site, 0, 0, 0, &roster)["adults"],
            0
        );
    }

    #[test]
    fn indexed_contact_queries_read_live_flags_roads_reports_and_freshness() {
        let mut state = json!({"frontier":{"parties":{"f":{"connections_enabled":true,"status":"established","settlement_id":"home"}}},"people":{
                "reporter":{"alive":true,"location":"home","knowledge":{}}}});
        let mut graph = json!({"groups":[{"kind":"scout","source":"home","status":"dissolved"}],
                "roads":[{"from":"home","to":"neighbor","condition":100},{"from":"neighbor","to":"home","condition":0}],
                "sites":[{"id":"home","kind":"settlement"},{"id":"neighbor","kind":"settlement"}]});
        let index = super::super::food_rosters::FoodResidentIndex::default();
        let check = |state: &Value, graph: &Value, day: i64| {
            for home in ["home", "neighbor", "missing", ""] {
                assert_eq!(
                    index.needs_contacts(state, graph, home, day),
                    needs_contacts(state, graph, home, day),
                    "{home}/{day}"
                );
            }
        };
        check(&state, &graph, 12);
        state["people"]["reporter"]["knowledge"]["neighbor"] =
            json!({"site_id":"neighbor","observed_day":10});
        for day in [9, 10, 40, 41] {
            check(&state, &graph, day);
        }
        state["people"]["reporter"]["alive"] = json!(false);
        check(&state, &graph, 12);
        graph["groups"][0]["status"] = json!("traveling");
        check(&state, &graph, 12);
        graph["groups"][0]["status"] = json!("dissolved");
        graph["roads"][0]["condition"] = json!(0);
        check(&state, &graph, 12);
        graph["roads"][1]["condition"] = json!(100);
        check(&state, &graph, 12);
        graph["sites"][1]["kind"] = json!("ruin");
        check(&state, &graph, 12);
        graph["sites"][1]["kind"] = json!("settlement");
        state["frontier"]["parties"]["f"]["connections_enabled"] = json!(false);
        check(&state, &graph, 12);
        state["frontier"]["parties"]["f"]["connections_enabled"] = json!(true);
        state["frontier"]["parties"]["f"]["status"] = json!("searching");
        check(&state, &graph, 12);
    }

    #[test]
    fn contact_need_raises_food_reserve_only_when_unreported_neighbors_exist() {
        let society = json!({"frontier":{"parties":{"f":{"connections_enabled":true,"status":"established","settlement_id":"home"}}},"people":{}});
        let graph = json!({
            "groups":[],
            "roads":[{"from":"home","to":"neighbor","condition":100}],
            "sites":[{"id":"neighbor","kind":"settlement"}]
        });
        assert!(needs_contacts(&society, &graph, "home", 12));
        assert!(!needs_contacts(&society, &graph, "elsewhere", 12));
        let graph_with_scout = json!({
            "groups":[{"kind":"scout","source":"home","status":"traveling"}],
            "roads":[{"from":"home","to":"neighbor","condition":100}],
            "sites":[{"id":"neighbor","kind":"settlement"}]
        });
        assert!(!needs_contacts(&society, &graph_with_scout, "home", 12));
        let mut society_with_report = society.clone();
        society_with_report["people"] = json!({"reporter":{"id":"reporter","alive":true,"location":"home","knowledge":{"neighbor":{"site_id":"neighbor","observed_day":10}}}});
        assert!(!needs_contacts(&society_with_report, &graph, "home", 12));
    }

    #[test]
    fn severe_stress_departure_moves_a_named_cohort_with_finite_food() {
        let mut world = json!({
            "regional_graph":{"world":"w","simulation_day":9,"sites":[
                {"id":"src","kind":"settlement","name":"Home","status":"stable","population":1,"food_reserve":30,"ledger_transferred":0,"stress_days":10,"controller":"","chunk":[0,0]},
                {"id":"ruin","kind":"settlement","status":"ruined","condition":40,"occupant_group":"","frontier_claim":"","forage_capacity":18,"biomes":["grassland"],"elevation":0.5,"chunk":[1,0]}
            ],"roads":[{"id":"r","from":"src","to":"ruin","condition":100}],"groups":[],"committed_actions":{},"day_work":{"causes":{"src":"regional_calendar"}}},
            "society":{"people":{"p":{"id":"p","name":"Ada","alive":true,"born_day":-30*365,"location":"src","weights":{"migration":100,"wait":0,"work":100},"decision_counter":0}},"sites":{"src":{"name":"Home"}},"groups":{},"decisions":{},"decision_order":[],"pending":{},"labor":{"day":9,"claims":{},"actions":{}},"frontier":{"parties":{}},"seed":1},
            "setting_history":crate::history::empty("w")
        });
        assert!(dispatch_displaced_group(&mut world, "src", 10, "regional_calendar").unwrap());
        let group = crate::util::find(&world["regional_graph"]["groups"], "cohort/src/10").unwrap();
        assert_eq!(group["kind"], "displaced");
        assert_eq!(group["provisions"], 14);
        assert_eq!(group["provision_batches"]["src"], 14);
        assert_eq!(world["regional_graph"]["sites"][0]["population"], 0);
        assert_eq!(world["regional_graph"]["sites"][0]["food_reserve"], 16);
        assert_eq!(world["society"]["people"]["p"]["location"], "cohort/src/10");
    }
    #[test]
    fn capacity_reserves_labor_and_spoilage() {
        let proof = json!({"version":2,"renewal":25,"farm_365":0,"imports_90":0,"exports_90":0,"adults":8,"labor_reserve_percent":15,"decay_bps":100,"buffer_days":10});
        assert_eq!(from_evidence(&proof), 22);
        assert!(evidence_errors(&proof).is_empty());
    }
    #[test]
    fn seasonal_harvest_uses_source_weather_channel_and_atlas_means() {
        let site = json!({"id":"settlement/1/2","population":10,"elevation":0.5,"chunk":[0,0],"services":["farms"],"biomes":["grassland"]});
        let plan = json!({"seed":7,"chunk_grid":[1,1],"cells":[{"moisture":0.4,"elevation":0.3},{"moisture":0.6,"elevation":0.5},{"moisture":0.8,"elevation":0.7},{"moisture":0.2,"elevation":0.5}]});
        let climate =
            (0.55 + 0.5 * 0.9) * (1.1 - ((0.5 - 0.4f64).max(0.0) * 0.75)).clamp(0.65, 1.1);
        let roll = crate::geography::geography_seed(7, "regional_yield/settlement/1/2/0") % 61;
        let weather = 0.7 + roll as f64 / 100.0;
        let expected = (10.0 * 2.5 * weather * climate).round() as i64;
        assert_eq!(harvest(&site, 100, 7, &plan)["quantity"], expected);
        assert_eq!(harvest(&site, 89, 7, &plan)["quantity"], 0);
        assert_eq!(harvest(&site, 250, 7, &plan)["quantity"], 0);
    }
    #[test]
    fn work_weights_reduce_food_labor() {
        let proof = json!({"version":2,"renewal":25,"farm_365":0,"imports_90":0,"exports_90":0,"adults":2,"labor_reserve_percent":15,"decay_bps":100,"buffer_days":10,"labor_milli":500});
        assert_eq!(from_evidence(&proof), 1);
    }
    #[test]
    fn quarter_minimum_rejects_delivery_bursts_and_charges_losses() {
        let mut w = json!({"food_support":{"version":2,"started_day":0,"sites":{}}});
        for q in 0..4 {
            record(&mut w, "s", "imports", q * 90 + 45, 900);
        }
        let site = json!({"id":"s","forage_rate":0});
        assert_eq!(evidence(&w, &site, 360, 0, -1)["imports_90"], 900);
        record(&mut w, "s", "losses", 359, 300);
        assert_eq!(evidence(&w, &site, 360, 0, -1)["imports_90"], 600);
    }
    #[test]
    fn cargo_spoilage_is_fractional_finite_and_idempotent() {
        let mut group = json!({"provisions":16,"provision_batches":{"cargo":16}});
        let mut trip = json!({"batch":"cargo","departed_day":0});
        for day in 1..=30 {
            spoil_cargo(&mut group, &mut trip, day);
        }
        assert_eq!(i(&group["provisions"]) + i(&trip["spoilage"]["lost"]), 16);
        assert!(i(&trip["spoilage"]["lost"]) > 0);
        let before = (group.clone(), trip.clone());
        assert_eq!(spoil_cargo(&mut group, &mut trip, 30), 0);
        assert_eq!((group, trip), before);
    }

    #[test]
    fn food_support_site_ids_with_slashes_are_looked_up_as_single_keys() {
        let state = json!({"food_support":{"version":2,"started_day":0,"sites":{
            "settlement/3/7":{"imports":[[45,9],[135,9],[225,9],[315,9]],"exports":[],"returns":[],"farm":[[45,12],[135,12],[225,12],[315,12]],"losses":[],"refilling":false,"spoiled":6,"last_day":360,"last_support":{}}
        }},"people":{}});
        let site = json!({"id":"settlement/3/7","forage_rate":2,"food_ecology":{"area_km2":10}});
        let snapshot = snapshot(&state, &site, 360);
        assert_eq!(snapshot["spoiled_total"], 6);
        assert_eq!(snapshot["delivered_90"], 9);
        assert_eq!(snapshot["harvested_365"], 48);
        assert_eq!(evidence(&state, &site, 360, 0, -1)["imports_90"], 9);
        assert_eq!(evidence(&state, &site, 360, 0, -1)["farm_365"], 48);
    }

    #[test]
    fn settlement_food_proposal_conserves_storage_loss_meals_and_food() {
        let site = json!({"id":"s","kind":"settlement","population":4,"food_reserve":1000,"forage_stock":0,"forage_capacity":0,"forage_rate":0,"forage_last_day":0,"status":"active","ledger_period":-1,"ledger_opening_reserve":0,"ledger_harvested":0,"ledger_consumed":0,"ledger_spoiled":0,"ledger_transferred":0,"forage_ledger_period":-1,"forage_ledger_opening":0,"forage_ledger_regrown":0,"forage_ledger_gathered":0,"food_decay_remainder":0});
        let harvest = json!({"quantity":0,"work_allowed":false,"storage_policy":{"capacity":360,"decay_bps":100}});
        let p = propose_settlement_food_day(&site, 0, 1, "w", &harvest);
        let e = &p["effects"];
        assert_eq!(
            i(&e["food_opening"]) + i(&e["harvest"]) + i(&e["forage_gathered"])
                - i(&e["food_consumed"])
                - i(&e["storage_spoilage"])
                - i(&e["ruin_spoilage"]),
            i(&e["food_closing"])
        );
        assert!(i(&e["storage_spoilage"]) > 640);
        assert_eq!(i(&site["food_reserve"]), 1000);
        let legacy = propose_settlement_food_day(
            &site,
            0,
            1,
            "w",
            &json!({"quantity":0,"work_allowed":false}),
        );
        assert!(legacy["state_after"].get("food_decay_remainder").is_none());
        assert_eq!(i(&legacy["effects"]["storage_spoilage"]), 0);
    }

    #[test]
    fn activation_preserves_existing_food_and_sets_future_habitat_policy() {
        let plan = json!({"seed":1,"chunk_grid":[1,1],"climate":{"width_km":10.0},"chunks":[{"biomes":["woodland"]}],"cells":[]});
        let mut graph = json!({"simulation_day":0,"sites":[{"id":"s","kind":"settlement","chunk":[0,0],"food_reserve":17,"forage_stock":2,"forage_capacity":2,"forage_rate":1}]});
        let mut state = json!({"sites":{},"frontier":{"patches":{}}});
        activate(&mut state, &mut graph, &plan, 0);
        assert_eq!(graph["sites"][0]["food_reserve"], 17);
        assert_eq!(graph["sites"][0]["forage_stock"], 2);
        assert_eq!(
            graph["sites"][0]["forage_capacity"],
            graph["sites"][0]["forage_rate"].as_i64().unwrap() * 20
        );
        assert_eq!(state["food_support"]["version"], 2);
    }

    #[test]
    fn capital_ruin_transfers_to_the_best_remaining_faction_site() {
        let graph = json!({
            "factions":[{"id":"f","name":"League","capital":"capital","member_sites":["capital","near","active"]}],
            "sites":[
                {"id":"capital","kind":"settlement","status":"ruined","controller":"f","chunk":[5,5]},
                {"id":"near","kind":"settlement","status":"ruined","controller":"f","chunk":[5,6]},
                {"id":"active","kind":"settlement","status":"stable","controller":"f","chunk":[20,20]}
            ]
        });
        let plan = settlement_ruin_control_plan(&graph, &graph["sites"][0]);
        assert_eq!(plan["faction"], "f");
        assert_eq!(plan["members_after"], json!(["near", "active"]));
        assert_eq!(plan["replacement_capital"], "active");
        assert_eq!(plan["dissolve"], false);
    }
}
