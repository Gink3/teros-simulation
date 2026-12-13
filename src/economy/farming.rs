//! Resident-owned crop plots, tools, seed and harvest ledgers.
pub(crate) mod agrarian;
pub(crate) mod developed;
use serde_json::{json, Value};
pub(crate) const SEED: i64 = 4;
pub(crate) const PREPARATION: i64 = 2;
pub(crate) const GROW_DAYS: i64 = 90;
pub(crate) const TEND_DAYS: i64 = 14;
pub(crate) const TENDS: i64 = 4;
pub(crate) const RIPE_DAYS: i64 = 30;
fn i(v: &Value) -> i64 {
    crate::util::i(v)
}
fn s(v: &Value) -> &str {
    crate::util::s(v)
}

pub fn initial_kit(person: &mut Value) {
    person["skills"]["farming"] = json!(1);
    person["farming"] = json!({"version":1,"source":"declared initial farmer kit","hoe":1,"uses":80,"seeds":8,"opening_uses":80,"opening_seeds":8,"spent_uses":0,"sown_seeds":0,"harvested_seeds":0,"food_contributed":0});
}
pub fn plots<'a>(state: &'a Value, site: &str) -> &'a [Value] {
    crate::util::array(&state["sites"][site]["farming"]["plots"])
}
pub fn profile(plan: &Value, site: &Value) -> Value {
    let mut climate=profile_at(plan,&site["chunk"],&site["elevation"],&site["biomes"]);
    if crate::geography::developed(plan) { climate["developed"]=json!(true); }
    climate
}
pub(crate) fn profile_at(plan:&Value,chunk:&Value,elevation:&Value,biomes:&Value)->Value {
    let cols = i(&plan["chunk_grid"][0]) * 2;
    let x = i(&chunk[0]);
    let y = i(&chunk[1]);
    let mut moisture = 0.0;
    let mut temp = 0.0;
    let mut latitude = 0.0;
    for dy in 0..2 {
        for dx in 0..2 {
            let c = &plan["cells"][((y * 2 + dy) * cols + x * 2 + dx) as usize];
            moisture += c["moisture"].as_f64().unwrap_or(0.0) / 4.0;
            temp += c
                .get("temperature_c")
                .and_then(Value::as_f64)
                .unwrap_or(15.0)
                / 4.0;
            latitude += c.get("latitude").and_then(Value::as_f64).unwrap_or(30.0) / 4.0;
        }
    }
    if crate::geography::watershed::active(plan) {
        let habitat = crate::geography::watershed::habitat(plan,x as usize,y as usize);
        if crate::geography::agrarian(plan) {
            return agrarian::profile(&habitat,elevation.as_f64().unwrap_or(1.));
        }
        moisture=habitat["soil"].as_f64().unwrap_or_default();
        return json!({"suitable":habitat["water"]==true && (0.3..=0.95).contains(&moisture) &&
            (3.0..=32.0).contains(&temp) && elevation.as_f64().unwrap_or(1.)<0.72,
            "moisture":moisture,"temperature":temp,"latitude":latitude,"watershed":true});
    }
    let forbidden = crate::util::array(biomes)
        .iter()
        .any(|b| ["ocean", "ice", "mountains", "desert", "tundra"].contains(&s(b)));
    json!({"suitable":moisture>=0.3&&moisture<=0.85&&temp>=8.0&&temp<=30.0&&elevation.as_f64().unwrap_or(0.5)<0.72&&!forbidden,"moisture":moisture,"temperature":temp,"latitude":latitude})
}
pub(crate) fn in_season(day: i64, c: &Value) -> bool {
    if c["latitude"].as_f64().unwrap_or(0.0).abs() < 15.0
        && c["temperature"].as_f64().unwrap_or(0.0) >= 22.0
    {
        return true;
    }
    let shifted = (day
        - if c["latitude"].as_f64().unwrap_or(0.0) < 0.0 {
            182
        } else {
            0
        })
    .rem_euclid(365);
    (90..150).contains(&shifted)
}
pub(crate) fn empty_plot(owner: &str, id: &str) -> Value {
    json!({"id":id,"owner":owner,"phase":"preparing","labor":0,"cycle":0,"sown_day":-1,"mature_day":-1,"last_tend_day":-1,"tends":0,"tending_total":0,"harvest_count":0,"potential":0,"biomass":0,"grown_biomass":0,"seed_escrow":0,"sown_total":0,"harvested_food":0,"harvested_seeds":0,"lost_seeds":0,"spoiled_biomass":0,"last_event_day":0})
}
pub fn propose(state: &Value, graph: &Value, plan: &Value, person_id: &str, day: i64) -> Value {
    if i(&graph["simulation_day"]) != day - 1 {
        return json!({});
    }
    let person = &state["people"][person_id];
    if person.is_null()
        || person["alive"] != true
        || i(&person["skills"]["farming"]) < 1
        || i(&person["farming"]["hoe"]) <= 0
        || i(&person["farming"]["uses"]) <= 0
    {
        return json!({});
    }
    let site = crate::util::find(&graph["sites"], s(&person["location"])).unwrap_or(&Value::Null);
    let hh = s(&person["household_id"]);
    let household = &state["frontier"]["parties"][hh];
    if s(&site["kind"]) != "settlement"
        || ["abandoned", "ruined"].contains(&s(&site["status"]))
        || s(&household["status"]) != "established"
        || s(&household["settlement_id"]) != s(&site["id"])
    {
        return json!({});
    }
    let admitted = crate::economy::food_support::enabled(state)
        && crate::residents::admitted(state, s(&site["id"]), hh);
    let owner_household = site.get("owner_household").map(s).unwrap_or(hh);
    if owner_household != hh && !admitted {
        return json!({});
    }
    let climate = profile(plan, site);
    if climate["suitable"] != true {
        return json!({});
    }
    let all = plots(state, s(&site["id"]));
    let owned: Vec<&Value> = all.iter().filter(|p| s(&p["owner"]) == person_id).collect();
    let mut kind = "";
    let mut plot = Value::Null;
    for p in &owned {
        if s(&p["phase"]) == "ripe" && i(&p["biomass"]) > SEED {
            kind = "farm_harvest";
            plot = (*p).clone();
            break;
        }
    }
    if kind.is_empty() {
        for p in &owned {
            if s(&p["phase"]) == "growing"
                && i(&p["tends"]) < TENDS
                && day - i(&p["last_tend_day"]) >= TEND_DAYS
            {
                kind = "farm_tend";
                plot = (*p).clone();
                break;
            }
        }
    }
    if kind.is_empty() && i(&site["food_reserve"]) < i(&site["population"]) * 180 {
        for p in &owned {
            if s(&p["phase"]) == "ready"
                && (i(&person["farming"]["seeds"]) >= SEED || i(&p["seed_reserve"])==SEED)
                && agrarian::sowable(p,day, &climate)
            {
                kind = "farm_sow";
                plot = (*p).clone();
                break;
            }
        }
    }
    if kind.is_empty() {
        for p in &owned {
            if s(&p["phase"]) == "preparing" {
                kind = "farm_prepare";
                plot = (*p).clone();
                break;
            }
        }
    }
    if kind.is_empty()
        && owned.len() < 2
        && all.len() < 8
        && i(&person["farming"]["seeds"]) >= SEED
        && i(&site["food_reserve"]) < i(&site["population"]) * 180
    {
        kind = "farm_prepare";
        plot = empty_plot(
            person_id,
            &format!("{}/field/{}", s(&site["id"]), all.len()),
        );
    }
    if kind.is_empty() {
        return json!({});
    }
    let action = format!(
        "{}/farming/{person_id}/{kind}/day/{day}",
        s(&graph["world"])
    );
    if !crate::residents::worker_available_in_state(state, person_id, s(&site["id"]), day, "") {
        return json!({});
    }
    json!({"kind":kind,"action_id":action,"day":day,"site":site["id"],"owner":person_id,"workers":1,"eligible_workers":[person_id],"plot":plot,"expected":{"population":site["population"],"status":site["status"],"food":site["food_reserve"],"kit":person["farming"],"climate":climate}})
}

/// Revalidate and commit one named resident's field action. The proposal is
/// expected to have a durable resident decision before this function is used.
pub fn commit(world: &mut Value, p: &Value) -> Result<Value, String> {
    commit_with_index(world, p, None)
}

fn commit_with_index(
    world: &mut Value,
    p: &Value,
    index: Option<&super::farming_rosters::FarmingResidents>,
) -> Result<Value, String> {
    let day = i(&p["day"]);
    let id = s(&p["action_id"]).to_owned();
    let site_id = s(&p["site"]).to_owned();
    let owner = s(&p["owner"]).to_owned();
    let kind = s(&p["kind"]).to_owned();
    if id.is_empty() || day != i(&world["regional_graph"]["simulation_day"]) + 1 {
        return Err("stale_frontier".into());
    }
    let site =
        crate::util::find(&world["regional_graph"]["sites"], &site_id).ok_or("missing_site")?;
    let person = &world["society"]["people"][&owner];
    if i(&site["population"]) != i(&p["expected"]["population"])
        || s(&site["status"]) != s(&p["expected"]["status"])
        || i(&site["food_reserve"]) != i(&p["expected"]["food"])
        || !crate::util::same(&person["farming"], &p["expected"]["kit"])
        || !crate::util::same(
            &profile(&world["regional_plan"], site),
            &p["expected"]["climate"],
        )
    {
        return Err("stale_inputs".into());
    }
    let plot_id = s(&p["plot"]["id"]).to_owned();
    let exists = plots(&world["society"], &site_id)
        .iter()
        .any(|r| s(&r["id"]) == plot_id);
    if exists
        && !plots(&world["society"], &site_id)
            .iter()
            .any(|r| crate::util::same(r, &p["plot"]))
    {
        return Err("stale_plot".into());
    }
    let claimed =
        if let Some(index) = index.filter(|_| world["society"]["decisions"].get(&id).is_none()) {
            // Match shared preparation's address precedence. Fresh generated farm
            // proposals use site; public commits retain their ordinary query path.
            let location = ["group", "labor_owner", "source", "site"]
                .iter()
                .find_map(|key| p.get(*key).and_then(Value::as_str))
                .unwrap_or("");
            let physical = index.at(&world["society"], location);
            crate::actions::claim_with_physical_roster(world, p, physical)
        } else {
            crate::actions::claim(world, p)
        };
    if let Err(reason) = claimed {
        if reason == "decision_declined" || reason == "workers_unavailable" {
            return Ok(json!({"committed":false,"reason":reason,"action_id":id}));
        }
        return Err(reason);
    }
    if world["society"]["decisions"][&id]["accepted"] != true
        || s(&world["society"]["decisions"][&id]["actor_id"]) != owner
    {
        return Err("decision_not_accepted".into());
    }
    if !world["society"]["sites"][&site_id]["farming"].is_object() {
        world["society"]["sites"][&site_id]["farming"] = json!({"version":1,"plots":[]});
    }
    if !exists {
        world["society"]["sites"][&site_id]["farming"]["plots"]
            .as_array_mut()
            .ok_or("Invalid plot ledger")?
            .push(p["plot"].clone());
    }
    let plot_index = plots(&world["society"], &site_id)
        .iter()
        .position(|r| s(&r["id"]) == plot_id)
        .ok_or("missing_plot")?;
    let graph_site_index = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .position(|r| s(&r["id"]) == site_id)
        .ok_or("missing_site")?;
    let seed_value = i(&world["regional_graph"]["seed"]);
    let manure=if kind=="farm_sow" && crate::geography::agrarian(&world["regional_plan"]){
        let need=agrarian::request(&p["plot"],day);
        crate::geography::husbandry::manure(&mut world["society"],&site_id,need)
    }else{0};
    let water=if crate::geography::developed(&world["regional_plan"])
        && (kind=="farm_sow" || (kind=="farm_tend" && p["plot"].get("seed_reserve").is_some())) {
        developed::irrigate(&mut world["society"],&site_id)
    } else {0};
    let mut kit = world["society"]["people"][&owner]["farming"].take();
    let mut effects = work_crop(&mut kit,&mut world["society"]["sites"][&site_id]["farming"]["plots"][plot_index],&kind,day,seed_value,&p["expected"]["climate"],&owner,manure)?;
    let harvest_food=i(&effects["food"]);
    let new_field_model=super::frontier_farming::enabled(&world["society"]);
    let plot=&mut world["society"]["sites"][&site_id]["farming"]["plots"][plot_index];
    if water>0 {
        plot["irrigation"]=json!(i(&plot["irrigation"])+water);
        plot["irrigation_total"]=json!(i(&plot["irrigation_total"])+water);
        effects["water_withdrawn"]=json!(water);
        effects["irrigation"]=plot["irrigation"].clone();
    }
    let retain_sowing=kind=="farm_sow" && (new_field_model || plot.get("sowing_action").is_some());
    if retain_sowing {plot["sowing_action"]=json!(id);}
    world["society"]["people"][&owner]["farming"] = kit;
    if harvest_food > 0 {
        let site = &mut world["regional_graph"]["sites"][graph_site_index];
        let period = (day - 1).div_euclid(30);
        if i(&site["ledger_period"]) != period {
            site["ledger_period"] = json!(period);
            site["ledger_opening_reserve"] = site["food_reserve"].clone();
            for f in [
                "ledger_harvested",
                "ledger_consumed",
                "ledger_spoiled",
                "ledger_transferred",
                "ledger_received",
            ] {
                if site.get(f).is_some() {
                    site[f] = json!(0);
                }
            }
        }
        site["food_reserve"] = json!(i(&site["food_reserve"]) + harvest_food);
        site["ledger_harvested"] = json!(i(&site["ledger_harvested"]) + harvest_food);
    }
    if i(&effects["food"]) > 0 {
        crate::economy::food_support::record(
            &mut world["society"],
            &site_id,
            "farm",
            day,
            i(&effects["food"]),
        );
    }
    let receipt = crate::history::record(
        world,
        "farming",
        &kind,
        &site_id,
        json!({"action_id":id,"effects":effects,"conversion":if kind=="farm_harvest"{"cultivated grain biomass to edible food and retained seed"}else{"resident field work"}}),
        day,
        "resident_food_production",
        world["regional_graph"]["sites"][graph_site_index]["chunk"].clone(),
    );
    if retain_sowing {
        if receipt<=0{return Err("farming:history_publication_failed".into());}
        world["society"]["sites"][&site_id]["farming"]["plots"][plot_index]["sowing_event"]=json!(receipt);
    }
    crate::actions::complete(world, &id, receipt)?;
    Ok(json!({"committed":true,"receipt":receipt,"food":effects["food"]}))
}

pub(crate) fn work_crop(kit:&mut Value,plot:&mut Value,kind:&str,day:i64,seed_value:i64,climate:&Value,owner:&str,manure:i64)->Result<Value,String> {
    let plot_id=s(&plot["id"]).to_owned();let owner=owner.to_owned();
    let mut effects=json!({"plot":plot_id,"person_id":owner,"food":0,"seed":0,"tool_uses":1});
    kit["uses"] = json!(i(&kit["uses"]) - 1);
    kit["spent_uses"] = json!(i(&kit["spent_uses"]) + 1);
    match kind {
        "farm_prepare" => {
            plot["labor"] = json!(i(&plot["labor"]) + 1);
            if i(&plot["labor"]) >= PREPARATION {
                plot["phase"] = json!("ready");
            }
        }
        "farm_sow" => {
            if climate["developed"]==true {
                plot["irrigation"]=json!(0);
                for key in ["irrigation_total","seed_reserve","reserve_used"] {
                    plot[key]=json!(i(&plot[key]));
                }
            }
            if i(&kit["seeds"])<SEED && i(&plot["seed_reserve"])==SEED {
                plot["seed_reserve"]=json!(0);
                plot["reserve_used"]=json!(i(&plot["reserve_used"])+SEED);
                effects["from_reserve"]=json!(SEED);
            } else {
                kit["seeds"] = json!(i(&kit["seeds"]) - SEED);
                kit["sown_seeds"] = json!(i(&kit["sown_seeds"]) + SEED);
            }
            plot["seed_escrow"] = json!(SEED);
            plot["sown_total"] = json!(i(&plot["sown_total"]) + SEED);
            plot["cycle"] = json!(i(&plot["cycle"]) + 1);
            plot["sown_day"] = json!(day);
            plot["mature_day"] = json!(day + GROW_DAYS);
            plot["last_tend_day"] = json!(day);
            plot["tends"] = json!(0);
            plot["biomass"] = json!(0);
            plot["phase"] = json!("growing");
            let moisture = climate["moisture"].as_f64().unwrap_or(0.0);
            let weather = if climate["watershed"]==true {1.0} else {0.7
                + crate::geography::roll(
                    seed_value,
                    &plot_id,
                    &format!("crop/{}", i(&plot["cycle"])),
                    61,
                ) as f64
                    / 100.0};
            plot["potential"] =
                json!(SEED
                    .max((600.0 * (moisture / 0.55).clamp(0.5, 1.2) * weather).round() as i64));
            if climate.get("crop").is_some() {
                agrarian::plant(plot,day,climate,manure);
            }
            effects["seed"] = json!(-SEED);
        }
        "farm_tend" => {
            plot["tends"] = json!(i(&plot["tends"]) + 1);
            plot["tending_total"] = json!(i(&plot["tending_total"]) + 1);
            plot["last_tend_day"] = json!(day);
        }
        "farm_harvest" => {
            let mut food = i(&plot["biomass"]) - SEED;
            if plot["seed_reserve"]==0 && food>SEED {
                plot["seed_reserve"]=json!(SEED);
                effects["retained_on_plot"]=json!(SEED);
                food-=SEED;
            }
            kit["seeds"] = json!(i(&kit["seeds"]) + SEED);
            kit["harvested_seeds"] = json!(i(&kit["harvested_seeds"]) + SEED);
            kit["food_contributed"] = json!(i(&kit["food_contributed"]) + food);
            plot["harvested_food"] = json!(i(&plot["harvested_food"]) + food);
            plot["harvested_seeds"] = json!(i(&plot["harvested_seeds"]) + SEED);
            plot["seed_escrow"] = json!(0);
            plot["biomass"] = json!(0);
            plot["phase"] = json!("ready");
            plot["harvest_count"] = json!(i(&plot["harvest_count"]) + 1);
            effects["food"] = json!(food);
            effects["seed"] = json!(SEED);
        }
        _ => return Err("invalid_proposal".into()),
    }
    agrarian::describe(plot,&mut effects);
    plot["last_event_day"]=json!(day);effects["phase"]=plot["phase"].clone();effects["cycle"]=plot["cycle"].clone();
    Ok(effects)
}

pub fn run_work_stage(world: &mut Value, day: i64) -> Result<(), String> {
    // This exclusive operation has no callbacks or resident creation/movement.
    // Drop candidates before later stages, and rebuild for every invocation,
    // including one entered after a saved admissions/toolwork job boundary.
    let index = super::farming_rosters::FarmingResidents::default();
    let mut ids = crate::util::keys(&world["society"]["people"]);
    ids.sort();
    for id in ids {
        let proposal = {
            let state = &world["society"];
            let graph = &world["regional_graph"];
            let plan = &world["regional_plan"];
            propose(state, graph, plan, &id, day)
        };
        if proposal.is_null() || proposal == json!({}) {
            continue;
        }
        match commit_with_index(world, &proposal, Some(&index)) {
            Ok(_) => (),
            Err(e) if e == "decision_declined" || e == "workers_unavailable" => (),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub(crate) fn apply_season(plot:&mut Value, day:i64, factor:Option<f64>) {
    if let Some(scale) = factor {
        if plot["phase"]=="growing" && i(&plot["mature_day"])==day {
            if plot.get("crop").is_some(){
                let milli=(scale*1000.).round() as i64;
                plot["season_factor"]=json!(milli);
                plot["potential"]=json!((i(&plot["potential"])*milli+500)/1000);
            }else{
                plot["potential"]=json!((i(&plot["potential"]) as f64*scale).round() as i64);
            }
        }
    }
}
pub(crate) fn grow_crop(p:&mut Value,day:i64)->Option<(&'static str,Value)> {
    let mut kind = "";
    if s(&p["phase"]) == "growing" && day >= i(&p["mature_day"]) {
        p["biomass"] = json!((i(&p["potential"]) as f64 * i(&p["tends"]) as f64
            / TENDS as f64)
            .round() as i64);
        p["phase"] = json!("ripe");
        p["grown_biomass"] = json!(i(&p["grown_biomass"]) + i(&p["biomass"]));
        kind = "crop_matured";
    } else if s(&p["phase"]) == "ripe" && day > i(&p["mature_day"]) + RIPE_DAYS {
        p["spoiled_biomass"] = json!(i(&p["spoiled_biomass"]) + i(&p["biomass"]));
        p["lost_seeds"] = json!(i(&p["lost_seeds"]) + i(&p["seed_escrow"]));
        p["seed_escrow"] = json!(0);
        p["biomass"] = json!(0);
        p["phase"] = json!("ready");
        kind = "crop_spoiled";
    }
    if kind.is_empty(){None}else{
        p["last_event_day"]=json!(day);
        let mut data=json!({"plot":p["id"],"owner":p["owner"],"biomass":p["biomass"],"tends":p["tends"],"source":"seasonal photosynthesis using soil, climate, seed and tending","sink":if kind=="crop_spoiled"{"unharvested crop decay"}else{"standing crop biomass"}});
        agrarian::describe(p,&mut data);
        if let Some(action)=p.get("sowing_action"){data["action_id"]=action.clone();}
        if let Some(event)=p.get("sowing_event"){data["sowing_event"]=event.clone();}
        Some((kind,data))
    }
}

pub fn grow(world: &mut Value, day: i64) {
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return;
    }
    let physical = crate::geography::watershed::active(&world["regional_plan"]);
    let mut ids = crate::util::keys(&world["society"]["sites"]);
    ids.sort();
    let mut events = Vec::new();
    for site_id in ids {
        // All fields with the same water allocation share one seasonal
        // reconstruction. No weather work is needed until maturity.
        let mut factors = std::collections::BTreeMap::new();
        if physical {
            for p in plots(&world["society"], &site_id) {
                if p["phase"] == "growing" && i(&p["mature_day"]) == day {
                    factors.insert(i(&p["irrigation"]), None);
                }
            }
            if !factors.is_empty() {
                if let Some(site) = crate::util::find(&world["regional_graph"]["sites"], &site_id) {
                    for (water, factor) in &mut factors {
                        *factor = Some(crate::geography::watershed::irrigated_factor(
                            &world["regional_plan"], &site["chunk"], day, *water,
                        ));
                    }
                }
            }
        }
        if let Some(farm) = world["society"]["sites"]
            .get_mut(&site_id)
            .and_then(|v| v.get_mut("farming"))
        {
            if let Some(rows) = farm["plots"].as_array_mut() {
                for p in rows {
                    if !factors.is_empty() {
                        apply_season(p,day,factors.get(&i(&p["irrigation"])).copied().flatten());
                    }
                    if let Some((kind,data))=grow_crop(p,day){events.push((kind.to_owned(),site_id.clone(),data));}
                }
            }
        }
    }
    for (kind, site, data) in events {
        let cause=data["sowing_event"].as_i64().filter(|id|*id>0).map(|id|format!("history/{id}"))
            .or_else(||data["action_id"].as_str().map(|a|format!("decision/{a}"))).unwrap_or_else(||"crop_growth".into());
        crate::history::record(
            world,
            "farming",
            &kind,
            &site,
            data,
            day,
            &cause,
            json!([]),
        );
    }
}

pub fn snapshot(state: &Value, site: &str) -> Vec<Value> {
    plots(state,site).iter().map(|p|json!({"id":p["id"],"owner":p["owner"],"phase":p["phase"],"labor":p["labor"],"sown_day":p["sown_day"],"mature_day":p["mature_day"],"tends":p["tends"],"biomass":p["biomass"]})).collect()
}

pub fn snapshot_errors(fields: &Value, day: i64) -> Vec<String> {
    let rows = crate::util::array(fields);
    if !fields.is_array() || rows.len() > 8 {
        return vec!["Invalid historical fields".into()];
    }
    let mut ids = std::collections::BTreeSet::new();
    for p in rows {
        if !p.is_object()
            || p.as_object().unwrap().len() != 8
            || [
                "id",
                "owner",
                "phase",
                "labor",
                "sown_day",
                "mature_day",
                "tends",
                "biomass",
            ]
            .iter()
            .any(|k| p.get(k).is_none())
            || !p["id"].is_string()
            || !p["owner"].is_string()
            || !ids.insert(s(&p["id"]).to_owned())
            || !["preparing", "ready", "growing", "ripe"].contains(&s(&p["phase"]))
        {
            return vec!["Invalid historical field".into()];
        }
        if !crate::util::whole(&p["labor"], 0, PREPARATION)
            || !crate::util::whole(&p["tends"], 0, TENDS)
            || !crate::util::whole(&p["biomass"], 0, 936)
            || !crate::util::whole(&p["sown_day"], -1, day)
            || !crate::util::whole(&p["mature_day"], -1, day + GROW_DAYS)
        {
            return vec!["Invalid historical crop quantities".into()];
        }
    }
    vec![]
}

pub(crate) fn accumulate_plot(p:&Value,day:i64,ids:&mut std::collections::BTreeSet<String>,totals:&mut std::collections::BTreeMap<String,[i64;4]>)->Result<(),String> {
    let fields = [
        "id",
        "owner",
        "phase",
        "labor",
        "cycle",
        "sown_day",
        "mature_day",
        "last_tend_day",
        "tends",
        "tending_total",
        "harvest_count",
        "potential",
        "biomass",
        "grown_biomass",
        "seed_escrow",
        "sown_total",
        "harvested_food",
        "harvested_seeds",
        "lost_seeds",
        "spoiled_biomass",
        "last_event_day",
    ];
    if !p.is_object()
        || fields.iter().any(|k| p.get(k).is_none())
        || !p["id"].is_string()
        || !p["owner"].is_string()
        || !totals.contains_key(s(&p["owner"]))
        || !["preparing", "ready", "growing", "ripe"].contains(&s(&p["phase"]))
        || !ids.insert(s(&p["id"]).to_owned())
    {
        return Err("Invalid owned field".into());
    }
    for key in [
        "labor",
        "cycle",
        "tends",
        "tending_total",
        "harvest_count",
        "potential",
        "biomass",
        "grown_biomass",
        "seed_escrow",
        "sown_total",
        "harvested_food",
        "harvested_seeds",
        "lost_seeds",
        "spoiled_biomass",
        "last_event_day",
    ] {
        if !crate::util::whole(&p[key], 0, 100_000_000) {
            return Err("Invalid field quantity".into());
        }
    }
    if i(&p["labor"]) > PREPARATION
        || i(&p["tends"]) > TENDS
        || i(&p["biomass"]) > i(&p["potential"])
        || i(&p["last_event_day"]) > day
        || ![0, SEED].contains(&i(&p["seed_escrow"]))
        || i(&p["sown_total"]) != i(&p["cycle"]) * SEED
        || i(&p["sown_total"])
            != i(&p["harvested_seeds"]) + i(&p["lost_seeds"]) + i(&p["seed_escrow"])
    {
        return Err("Field seed/work is not conserved".into());
    }
    if ["seed_reserve","reserve_used","irrigation","irrigation_total"].iter().any(|k|p.get(*k).is_some()) && !developed::valid_plot(p) {
        return Err("Invalid field reserve or irrigation".into());
    }
    if p.get("crop").is_some() && !agrarian::valid(p,day) {
        return Err("Invalid crop fertility or amendment ledger".into());
    }
    let phase = s(&p["phase"]);
    if (phase == "preparing" && (i(&p["labor"]) >= PREPARATION || i(&p["cycle"]) != 0))
        || (phase != "preparing" && i(&p["labor"]) != PREPARATION)
        || (["growing", "ripe"].contains(&phase)
            && (i(&p["seed_escrow"]) != SEED
                || !crate::util::whole(&p["sown_day"], 0, day)
                || i(&p["mature_day"]) != i(&p["sown_day"]) + agrarian::duration(s(&p["crop"]))))
        || (["ready", "preparing"].contains(&phase)
            && (i(&p["seed_escrow"]) != 0 || i(&p["biomass"]) != 0))
    {
        return Err("Invalid field phase".into());
    }
    if i(&p["potential"]) > 936
        || i(&p["grown_biomass"])
            != i(&p["harvested_food"])
                + i(&p["harvested_seeds"])
                + i(&p["spoiled_biomass"])
                + i(&p["seed_reserve"]) + i(&p["reserve_used"])
                + i(&p["biomass"])
        || i(&p["harvested_seeds"]) != i(&p["harvest_count"]) * SEED
    {
        return Err("Field biomass is not conserved".into());
    }
    if (phase == "growing" && i(&p["mature_day"]) <= day)
        || (phase == "ripe"
            && (i(&p["mature_day"]) > day || day > i(&p["mature_day"]) + RIPE_DAYS))
    {
        return Err("Crop lifecycle is overdue".into());
    }
    let sum = totals.get_mut(s(&p["owner"])).unwrap();
    sum[0] += i(&p["sown_total"])-i(&p["reserve_used"]);
    sum[1] += i(&p["harvested_seeds"]);
    sum[2] += i(&p["harvested_food"]);
    sum[3] += i(&p["labor"])
        + i(&p["cycle"])
        + i(&p["tending_total"])
        + i(&p["harvest_count"]);
    Ok(())
}

pub fn validate(state: &Value, graph: &Value) -> Vec<String> {
    let mut totals = std::collections::BTreeMap::<String, [i64; 4]>::new();
    if let Some(people) = state["people"].as_object() {
        for (id, p) in people {
            if p.get("farming").is_none() {
                continue;
            }
            let k = &p["farming"];
            let keys = [
                "source",
                "hoe",
                "uses",
                "seeds",
                "opening_uses",
                "opening_seeds",
                "spent_uses",
                "sown_seeds",
                "harvested_seeds",
                "food_contributed",
            ];
            if !k.is_object()
                || i(&k["version"]) != 1
                || keys.iter().any(|f| k.get(f).is_none())
                || !k["source"].is_string()
            {
                return vec!["Invalid resident farming kit".into()];
            }
            for field in &keys[1..] {
                if !crate::util::whole(&k[field], 0, 100_000_000) {
                    return vec!["Invalid farming stock".into()];
                }
            }
            if i(&k["hoe"]) != 1
                || i(&k["uses"]) + i(&k["spent_uses"]) != i(&k["opening_uses"])
                || i(&k["seeds"])
                    != i(&k["opening_seeds"]) + i(&k["harvested_seeds"]) - i(&k["sown_seeds"])
            {
                return vec!["Farming kit is not conserved".into()];
            }
            totals.insert(id.clone(), [0; 4]);
        }
    }
    let day = i(&graph["simulation_day"]);
    let mut ids = std::collections::BTreeSet::new();
    if let Some(sites) = state["sites"].as_object() {
        for (site_id, meta) in sites {
            let farm = meta.get("farming");
            if farm.is_none() {
                continue;
            }
            let f = farm.unwrap();
            if i(&f["version"]) != 1
                || !f["plots"].is_array()
                || crate::util::array(&f["plots"]).len() > 8
                || crate::util::find(&graph["sites"], site_id).map(|s| crate::util::s(&s["kind"]))
                    != Some("settlement")
            {
                return vec!["Invalid settlement fields".into()];
            }
            let mut applied=0;
            let mut water=0;
            for p in crate::util::array(&f["plots"]) {
                if let Err(e)=accumulate_plot(p,day,&mut ids,&mut totals){return vec![e];}
                applied+=i(&p["manure_total"]);
                water+=i(&p["irrigation_total"]);
            }
            if water!=i(&state["food_support"]["sites"][site_id]["irrigation"]["withdrawn"]) {
                return vec!["Plot irrigation does not match water withdrawals".into()];
            }
            if applied!=i(&state["husbandry"]["sites"][site_id]["manure_used"]){
                return vec!["Plot amendments do not match livestock manure withdrawals".into()];
            }
        }
    }
    for parcel in state["frontier"]["farming"]["parcels"].as_object().into_iter().flat_map(|o|o.values()) {
        for p in crate::util::array(&parcel["plots"]) {
            if i(&p["manure_total"])!=0{return vec!["Unfunded parcel manure".into()];}
            if let Err(e)=accumulate_plot(p,day,&mut ids,&mut totals){return vec![e];}
        }
    }
    for (id, t) in totals {
        let k = &state["people"][id]["farming"];
        if i(&k["sown_seeds"]) != t[0]
            || i(&k["harvested_seeds"]) != t[1]
            || i(&k["food_contributed"]) != t[2]
            || i(&k["spent_uses"]) != t[3]
        {
            return vec!["Field output does not match its owner's ledger".into()];
        }
    }
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_and_season_use_source_boundaries() {
        let plan = json!({"chunk_grid":[1,1],"cells":[{"moisture":0.3,"temperature_c":8,"latitude":0},{"moisture":0.3,"temperature_c":8,"latitude":0},{"moisture":0.3,"temperature_c":8,"latitude":0},{"moisture":0.3,"temperature_c":8,"latitude":0}]});
        let site = json!({"chunk":[0,0],"elevation":0.71,"biomes":["grassland"]});
        let c = profile(&plan, &site);
        assert_eq!(c["suitable"], true);
        assert!(in_season(90, &json!({"latitude":30,"temperature":15})));
        assert!(!in_season(150, &json!({"latitude":30,"temperature":15})));
    }

    #[test]
    fn named_farmer_prepares_owned_field_with_a_decision_receipt() {
        let mut person = json!({"id":"p","name":"Ada","alive":true,"location":"s","born_day":-20*365,"household_id":"h","weights":{"work":100,"wait":0,"construction":100},"skills":{}});
        initial_kit(&mut person);
        let plan = json!({"chunk_grid":[1,1],"cells":[{"moisture":0.5,"temperature_c":15,"latitude":30},{"moisture":0.5,"temperature_c":15,"latitude":30},{"moisture":0.5,"temperature_c":15,"latitude":30},{"moisture":0.5,"temperature_c":15,"latitude":30}]});
        let mut world = json!({"regional_plan":plan,"regional_graph":{"world":"w","seed":3,"simulation_day":0,"sites":[{"id":"s","kind":"settlement","status":"stable","population":1,"food_reserve":0,"owner_household":"h","chunk":[0,0],"elevation":0.5,"biomes":["woodland"]}],"groups":[]},"society":{"people":{"p":person},"sites":{"s":{"farming":{"version":1,"plots":[]}}},"frontier":{"parties":{"h":{"status":"established","settlement_id":"s"}}},"labor":{"day":0,"claims":{}},"decisions":{},"decision_order":[]}});
        let proposal = propose(
            &world["society"],
            &world["regional_graph"],
            &world["regional_plan"],
            "p",
            1,
        );
        assert_eq!(proposal["kind"], "farm_prepare");
        let result = commit(&mut world, &proposal).unwrap();
        assert_eq!(result["committed"], true);
        assert_eq!(world["society"]["people"]["p"]["farming"]["uses"], 79);
        assert_eq!(
            world["society"]["sites"]["s"]["farming"]["plots"][0]["labor"],
            1
        );
        assert!(snapshot_errors(&json!(snapshot(&world["society"], "s")), 1).is_empty());
    }
}

#[cfg(test)]
mod roster_tests {
    use super::*;
    use crate::{households, profiling, scheduler, util};
    use std::io::Read;
    fn preparation() -> (Value, Value) {
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(
            include_bytes!("../../tests/fixtures/world-forest-16-30.json.gz").as_slice(),
        )
        .read_to_end(&mut raw)
        .unwrap();
        let fixture: Value = serde_json::from_slice(&raw).unwrap();
        let mut world = fixture["before"].clone();
        scheduler::initialize(&mut world).unwrap();
        let mut checked = -1;
        for _ in 0..20_000 {
            let day = i(&world["regional_graph"]["simulation_day"]) + 1;
            if world["regional_graph"]["day_work"]["stage"] == 4 && checked != day {
                checked = day;
                let mut trial = world.clone();
                households::run_stage(&mut trial, "crop_work", day).unwrap();
                for id in util::keys(&trial["society"]["people"]) {
                    let p = propose(
                        &trial["society"],
                        &trial["regional_graph"],
                        &trial["regional_plan"],
                        &id,
                        day,
                    );
                    if p["kind"] == "farm_prepare"
                        && commit(&mut trial.clone(), &p).unwrap()["committed"] == true
                    {
                        return (trial, p);
                    }
                }
            }
            scheduler::process_job(&mut world).unwrap();
        }
        panic!("source forest must produce an actual accepted farm preparation");
    }
    fn ordinary(world: &mut Value, day: i64) -> Result<(), String> {
        let mut ids = util::keys(&world["society"]["people"]);
        ids.sort();
        for id in ids {
            let p = propose(
                &world["society"],
                &world["regional_graph"],
                &world["regional_plan"],
                &id,
                day,
            );
            if p.is_null() || p == json!({}) {
                continue;
            }
            match commit(world, &p) {
                Ok(_) => (),
                Err(e) if e == "decision_declined" || e == "workers_unavailable" => (),
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
    #[test]
    fn farming_pass_matches_ordinary_commits_across_all_field_phases_and_reload() {
        let (mut fast, p) = preparation();
        let start = i(&p["day"]);
        let mut slow = fast.clone();
        let mut kinds = std::collections::BTreeSet::new();
        // This is a farming-domain calendar harness, not a complete-world year:
        // other domains stay fixed while real public crop/commit rules execute.
        for day in start..=start + 220 {
            for w in [&mut fast, &mut slow] {
                w["regional_graph"]["simulation_day"] = json!(day - 1);
                grow(w, day);
            }
            assert_eq!(run_work_stage(&mut fast, day), ordinary(&mut slow, day));
            assert_eq!(fast, slow, "day{day}");
            for d in fast["society"]["decisions"].as_object().unwrap().values() {
                if i(&d["day"]) == day && s(&d["action"]).starts_with("farm_") {
                    kinds.insert(s(&d["action"]).to_owned());
                }
            }
            for person in fast["society"]["people"]
                .as_object()
                .unwrap()
                .values()
                .filter(|p| p["farming"].is_object())
            {
                let kit = &person["farming"];
                assert!(i(&kit["uses"]) >= 0 && i(&kit["seeds"]) >= 0);
                assert_eq!(
                    i(&kit["uses"]) + i(&kit["spent_uses"]),
                    i(&kit["opening_uses"])
                );
                assert_eq!(
                    i(&kit["seeds"]) + i(&kit["sown_seeds"]),
                    i(&kit["opening_seeds"]) + i(&kit["harvested_seeds"])
                );
            }
            if (day - start) % 37 == 0 {
                fast = serde_json::from_slice(&serde_json::to_vec(&fast).unwrap()).unwrap();
                slow = serde_json::from_slice(&serde_json::to_vec(&slow).unwrap()).unwrap();
            }
        }
        assert_eq!(
            kinds,
            ["farm_prepare", "farm_sow", "farm_tend", "farm_harvest"]
                .into_iter()
                .map(str::to_owned)
                .collect()
        );
    }
    #[test]
    fn warmed_candidates_recheck_current_life_labor_service_and_roster_authority() {
        let (base, p) = preparation();
        let owner = s(&p["owner"]);
        let site = s(&p["site"]);
        let day = i(&p["day"]);
        for mode in ["death", "labor", "service", "excluded", "duplicates"] {
            let index = super::super::farming_rosters::FarmingResidents::default();
            index.at(&base["society"], site);
            let mut fast = base.clone();
            match mode {
                "death" => fast["society"]["people"][owner]["alive"] = json!(false),
                "labor" => {
                    fast["society"]["labor"] = json!({"day":day,"claims":{owner:"earlier work"}})
                }
                "service" => {
                    fast["society"]["militia"] = json!({"assignments":{owner:"held/unit"},"records":{"held/unit":{"person_id":owner,"status":"enlisted"}}})
                }
                "excluded" => {
                    fast["society"]["frontier"]["parties"][site] = json!({"household_members":[]})
                }
                "duplicates" => {
                    fast["society"]["frontier"]["parties"][site] =
                        json!({"household_members":[owner,owner,"missing"]})
                }
                _ => unreachable!(),
            }
            let mut slow = fast.clone();
            let a = commit_with_index(&mut fast, &p, Some(&index));
            let b = commit(&mut slow, &p);
            assert_eq!(a, b, "{mode}");
            assert_eq!(fast, slow, "{mode}");
            if mode != "duplicates" {
                assert_ne!(a.unwrap()["committed"], true);
                assert_eq!(
                    fast["society"]["people"][owner]["farming"],
                    base["society"]["people"][owner]["farming"]
                );
            }
        }
    }
    #[test]
    fn cached_decisions_and_stale_proposals_do_not_build_an_unused_address_index() {
        let (base, p) = preparation();
        for cached in [false, true] {
            let mut fast = base.clone();
            if cached {
                crate::residents::prepare_decision(&mut fast, &p).unwrap();
            } else {
                fast["society"]["people"][s(&p["owner"])]["farming"]["uses"] = json!(0);
            }
            let mut slow = fast.clone();
            let index = super::super::farming_rosters::FarmingResidents::default();
            let session = profiling::Session::start().unwrap();
            let a = commit_with_index(&mut fast, &p, Some(&index));
            let report = session.finish();
            let b = commit(&mut slow, &p);
            assert_eq!(a, b);
            assert_eq!(fast, slow);
            assert!(report["components"]
                .get("farming.index_resident_addresses")
                .is_none());
            assert!(report["components"]
                .get("farming.indexed_physical_members")
                .is_none());
            if !cached {
                assert_eq!(a.unwrap_err(), "stale_inputs");
            }
        }
    }
}
