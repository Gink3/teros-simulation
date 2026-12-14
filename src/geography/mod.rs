//! Deterministic world geography, regional atlas generation, names, and wildlife.
//!
//! The JSON boundary is deliberate: generated worlds and saved worlds retain
//! the field names and numeric values used by the original export contract.

pub mod climate;
pub mod watershed;
pub mod names;
pub mod regional_graph;
pub mod regional_world;
pub mod wildlife;
pub mod husbandry;

use serde_json::{json, Value};

/// Build the full export envelope for a new setting world.
pub fn generate(options: &Value) -> Result<Value, String> {
    let allowed = [
        "seed",
        "profile",
        "scope",
        "width",
        "height",
        "biome",
        "landscape",
        "width-km",
        "latitude-north",
        "latitude-south",
        "initialization",
        "settler-parties",
        "arrival-layout",
        "food-support",
        "established-catchments",
        "founding-communities",
        "frontier-farming",
        "household-planning",
        "recovery-planning",
        "recovery-danger-scale",
        "food-aid","food-aid-offered-meals","food-aid-retained-meals","food-aid-offer-days",
        "food-requests","food-request-days","food-request-contacts","store-food-responses",
        "founding-spacing",
        "founding-households",
        "social-friction",
    ];
    if let Some(obj) = options.as_object() {
        for k in obj.keys() {
            if !allowed.contains(&k.as_str()) {
                return Err(format!("Unknown generation option: {k}"));
            }
        }
    }
    let seed = option_i(options, "seed", 42)?;
    if !(0..=i32::MAX as i64).contains(&seed) {
        return Err("Seed must be an integer in the supported range".into());
    }
    let profile = option_s(options, "profile", "quiet_valley:level2");
    if profile.is_empty() {
        return Err("Profile ID cannot be empty".into());
    }
    let scope = option_s(options, "scope", "planet");
    if !["planet", "region"].contains(&scope.as_str()) {
        return Err("Choose planet or region scope".into());
    }
    let mut grid = if scope == "planet" {
        [256, 128]
    } else {
        [8, 8]
    };
    grid[0] = option_i(options, "width", grid[0])?;
    grid[1] = option_i(options, "height", grid[1])?;
    let biome = option_s(options, "biome", "mixed");
    let mut config = json!({"version":1,"scope":scope,"chunk_grid":grid,"region_biome":biome});
    if let Some(v) = options.get("landscape") {
        if v != "watershed_v1" && v != "living_v1" && v != "living_v2" && v != "living_v3" {return Err("Unknown landscape model".into());}
        config["landscape"] = v.clone();
    }
    if let Some(v) = options.get("width-km") {
        config["width_km"] = parse_number(v, "width-km")?;
    }
    if let Some(v) = options.get("latitude-north") {
        config["latitude_north"] = parse_number(v, "latitude-north")?;
    }
    if let Some(v) = options.get("latitude-south") {
        config["latitude_south"] = parse_number(v, "latitude-south")?;
    }
    let errors = regional_world::config_errors(&config);
    if !errors.is_empty() {
        return Err(format!(
            "Invalid generation settings: {}",
            errors.join("; ")
        ));
    }
    let initialization = option_s(options, "initialization", "settlers");
    if !["settlers", "established"].contains(&initialization.as_str()) {
        return Err("Choose initialization=settlers|established".into());
    }
    let parties = option_i(options, "settler-parties", 16)?;
    if !(1..=3584).contains(&parties) {
        return Err("Settler parties must be 1..3584".into());
    }
    let arrival = option_s(options, "arrival-layout", "clustered");
    if !["clustered", "scattered"].contains(&arrival.as_str()) {
        return Err("Choose arrival-layout=clustered|scattered".into());
    }
    let food = option_s(options, "food-support", "catchment");
    if !["catchment", "legacy"].contains(&food.as_str()) {
        return Err("Choose food-support=catchment|legacy".into());
    }
    if config.get("landscape").is_some() && food!="catchment" {
        return Err("Watershed worlds require catchment food support".into());
    }
    let catchments = option_s(options,"established-catchments","legacy");
    if !["legacy","habitat_v1"].contains(&catchments.as_str()) || (options.get("established-catchments").is_some() && initialization!="established")
        || (catchments=="habitat_v1" && food!="catchment") { return Err("Established catchments require initialization=established, food-support=catchment and legacy|habitat_v1".into()); }
    let communities = option_s(options,"founding-communities","legacy");
    if !["legacy","cooperative_v1","cofounding_v4"].contains(&communities.as_str())
        || (options.get("founding-communities").is_some() && initialization!="settlers") {
        return Err("Founding communities require settlers and legacy|cooperative_v1|cofounding_v4".into());
    }
    if communities=="cofounding_v4" && food!="catchment" {return Err("Cofounding V4 requires food-support=catchment".into());}
    let frontier_farming=option_s(options,"frontier-farming","legacy");
    if !["legacy","household_v1"].contains(&frontier_farming.as_str()) || (frontier_farming=="household_v1" && (initialization!="settlers" || food!="catchment")){return Err("Frontier farming requires settlers, catchment support and legacy|household_v1".into());}
    let household_planning = match options.get("household-planning") {
        None => "legacy",
        Some(value) => value.as_str().ok_or("Choose household-planning=legacy|food_work_v1")?,
    };
    if !["legacy", crate::residents::household_planning::MODEL].contains(&household_planning)
        || (household_planning != "legacy" && (initialization != "settlers" || food != "catchment"
            || communities != "cofounding_v4" || frontier_farming != "household_v1"))
    { return Err("Household planning requires settlers, catchment support, cofounding_v4, household_v1 farming and legacy|food_work_v1".into()); }
    let recovery_model=options.get("recovery-planning").map_or(Some("legacy"),Value::as_str)
        .ok_or("Choose recovery-planning=legacy|recovery_planning_v1")?;
    let recovery=match recovery_model {
        "legacy"=>{if options.get("recovery-danger-scale").is_some(){return Err("Recovery scale requires explicit recovery_planning_v1".into());}None},
        crate::residents::recovery_planning::MODEL=>{
            if household_planning!=crate::residents::household_planning::MODEL{return Err("Recovery planning requires food_work_v1".into());}
            let value=options.get("recovery-danger-scale").ok_or("Choose an explicit recovery-danger-scale=16|64|256")?;
            let factor=value.as_i64().or_else(||value.as_str().and_then(|s|s.parse().ok())).ok_or("Recovery danger scale must be an integer")?;
            Some(crate::residents::recovery_planning::requested(factor)?)
        },
        _=>return Err("Choose recovery-planning=legacy|recovery_planning_v1".into()),
    };
    let food_aid=crate::residents::food_aid::policy::generation_request(options)?;
    let store_food=crate::residents::food_aid::stores::policy::generation_request(options)?;
    let food_requests=crate::residents::food_aid::requests::policy::generation_request(options)?;
    if store_food&&(food_requests.is_none()||food_aid.is_none()){return Err("Store food responses require explicit food requests and aid".into());}
    if food_requests.is_some()&&food_aid.is_none(){return Err("Food requests require explicit household_food_aid_v1".into());}
    if food_aid.is_some()&&household_planning!=crate::residents::household_planning::MODEL{
        return Err("Food aid generation requires explicit food_work_v1 dependencies".into());
    }
    let households = option_s(options, "founding-households", "fixed_four");
    if !["fixed_four", "varied_v1"].contains(&households.as_str())
        || (options.get("founding-households").is_some() && initialization != "settlers")
    {
        return Err("Founding households require settlers and fixed_four|varied_v1".into());
    }
    let spacing = option_s(options, "founding-spacing", "legacy");
    if !["legacy", "local_claims_v1"].contains(&spacing.as_str())
        || (options.get("founding-spacing").is_some() && initialization != "settlers")
    {
        return Err("Founding spacing requires settlers and legacy|local_claims_v1".into());
    }
    let friction=option_s(options,"social-friction","legacy");
    if !["legacy","neighbors_v1"].contains(&friction.as_str()) {return Err("Choose social-friction=legacy|neighbors_v1".into());}
    let plan = regional_world::build(seed, &config, &profile);
    if plan.is_null() {
        return Err("Regional atlas generation failed".into());
    }
    let mut graph = if initialization == "settlers" {
        empty_graph(&plan)
    } else {
        regional_graph::build(&plan)
    };
    if catchments=="habitat_v1" {crate::economy::established_catchments::initialize_graph(&mut graph,&plan)?;}
    let mut settings = config.clone();
    settings["arrival_layout"] = json!(arrival);
    settings["food_support"] = json!(food);
    settings["settler_parties"] = json!(parties);
    if initialization == "settlers" {
        if spacing == "local_claims_v1" {
            settings["founding_spacing"] = json!(spacing);
        }
        if households == "varied_v1" {
            settings["founding_households"] = json!(households);
            settings["family_composition"] = json!("two adult parents and one to six children");
        } else {
            settings["family_composition"] = json!("two adult parents and two children");
        }
    }
    if frontier_farming=="household_v1" {settings["frontier_farming"]=json!(frontier_farming);}
    if household_planning != "legacy" { settings["household_planning"] = json!(household_planning); }
    if let Some(recovery)=recovery { settings["recovery_planning"] = recovery; }
    if let Some(food_aid)=food_aid { settings["food_aid"]=json!(food_aid); }
    if store_food{settings["store_food_responses"]=json!({"model":crate::residents::food_aid::stores::policy::MODEL});}
    if let Some(food_requests)=food_requests{settings["food_requests"]=json!(food_requests);}
    settings["initial_residents"] = json!(0);
    if options.get("social-friction").is_some() {settings["social_friction"]=json!(friction);}
    if options.get("founding-communities").is_some() { settings["founding_communities"] = json!(communities); }
    if options.get("established-catchments").is_some(){settings["established_catchments"]=json!(catchments);}
    let world_id = graph["world"].as_str().unwrap_or("");
    let export = json!({"kind":"teros_setting_export","format_version":1,"profile_id":profile,"seed":seed,"initialization":initialization,"generation_settings":settings,"regional_plan":plan,"regional_graph":graph,"society":{},"setting_history":crate::history::empty(world_id),"regional_wildlife":wildlife::initialize(&plan,0),"regional_wildlife_version":1,"food_support_version":if food=="catchment"{2}else{0}});
    Ok(export)
}

/// Initialize geography-owned state on a loaded world.
pub fn initialize(_world: &mut Value) -> Result<(), String> {
    if _world.get("regional_wildlife").is_none() {
        _world["regional_wildlife"] = wildlife::initialize(
            &_world["regional_plan"],
            crate::util::i(&_world["regional_graph"]["simulation_day"]),
        );
    }
    Ok(())
}

/// Advance geography-owned simulation for a stage.
pub fn run_stage(world: &mut Value, stage: &str, day: i64) -> Result<(), String> {
    if stage == "finish" && world.get("regional_wildlife").is_some() {
        let last = crate::util::i(&world["regional_wildlife"]["last_day"]);
        if last < day {
            crate::infestations::food::hunt(world,day)?;
            if living(&world["regional_plan"]) { wildlife::feed(world, day); }
            let mut model = world["regional_wildlife"].take();
            wildlife::advance(&mut model, &world["regional_plan"], day);
            world["regional_wildlife"] = model;
        }
    }
    Ok(())
}

/// Validate geography-owned persisted state.
pub fn validate(world: &Value) -> Vec<String> {
    let mut errors = regional_world::validate(&world["regional_plan"]);
    // Native exports often use `initialization` for a human-readable scenario
    // note. A resident-founded settlement can also have been created from an
    // established atlas and then saved after its generated sites were replaced
    // by the actual founder graph. Presence of the frontier registry is the
    // stable source signal that opening atlas sites are no longer mandatory.
    let established = world
        .get("society")
        .and_then(|s| s.get("frontier"))
        .is_none()
        && world
            .get("generation_settings")
            .and_then(|s| s.get("initialization"))
            .and_then(Value::as_str)
            .or_else(|| world.get("initialization").and_then(Value::as_str))
            != Some("settlers");
    errors.extend(regional_graph::validate(
        &world["regional_graph"],
        &world["regional_plan"],
        established,
    ));
    if world.get("regional_wildlife").is_some() {
        errors.extend(wildlife::errors(
            &world["regional_wildlife"],
            &world["regional_plan"],
            crate::util::i(&world["regional_graph"]["simulation_day"]),
        ))
    }
    errors
}

fn empty_graph(plan: &Value) -> Value {
    json!({"version":18,"world":format!("{}/seed/{}",plan["profile_id"].as_str().unwrap_or(""),plan["seed"].as_i64().unwrap_or(0)),"seed":plan["seed"],"chunk_grid":plan["chunk_grid"],"simulation_day":0,"action_day":0,"committed_actions":{},"sites":[],"factions":[],"roads":[],"groups":[]})
}
fn option_s(v: &Value, k: &str, default: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| default.into())
}
fn option_i(v: &Value, k: &str, default: i64) -> Result<i64, String> {
    let Some(x) = v.get(k) else {
        return Ok(default);
    };
    let n = x
        .as_i64()
        .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
        .ok_or_else(|| format!("{k} must be an integer"))?;
    Ok(n)
}
fn parse_number(v: &Value, key: &str) -> Result<Value, String> {
    let n = v
        .as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("{key} must be a number"))?;
    Ok(json!(n))
}

/// Matches TerosGeography._seed's stable SHA-256 channel and positive modulo.
pub fn roll(seed: i64, identity: &str, salt: &str, count: usize) -> usize {
    assert!(count > 0, "roll count must be positive");
    let seed = geography_seed(seed, &format!("{identity}/{salt}"));
    seed as usize % count
}

pub(crate) fn geography_seed(seed: i64, channel: &str) -> u32 {
    let digest = sha2::Sha256::digest(format!("{seed}/geography/v1/{channel}").as_bytes());
    u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) & 0x7fff_ffff
}

use sha2::Digest;

/// A distinct profile hash keeps the new rules opt-in on physical atlases.
pub fn living(plan: &Value) -> bool {
    agrarian(plan) || plan["climate"]["landscape"] == "living_v1"
}

pub fn wraps(plan: &Value) -> bool {
    living(plan) && plan["climate"]["scope"] == "planet"
}

/// Domestication and climate-adapted cultivation require a distinct atlas.
pub fn agrarian(plan: &Value) -> bool {
    developed(plan) || plan["climate"]["landscape"] == "living_v2"
}

pub fn developed(plan: &Value) -> bool {
    plan["climate"]["landscape"] == "living_v3"
}
