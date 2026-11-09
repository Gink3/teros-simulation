use serde_json::{json, Map, Value};
use std::{
    collections::BTreeMap,
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    time::Instant,
};
use teros_simulation::{
    geography, history, scheduler,
    util::{array, i, s, whole},
    Result,
};
fn main() {
    if let Err(error) = run() {
        eprintln!("TEROS_SIMULATION_ERROR {error}");
        std::process::exit(1);
    }
}
fn options(args: &[String]) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    let mut cursor = 0;
    while cursor < args.len() {
        let arg = &args[cursor];
        if arg == "--" {
            cursor += 1;
            continue;
        }
        let raw = arg
            .strip_prefix("--")
            .ok_or_else(|| format!("Expected an option, received {arg}"))?;
        let (key, value) = if let Some((k, v)) = raw.split_once('=') {
            (k.to_owned(), v.to_owned())
        } else if cursor + 1 < args.len() && !args[cursor + 1].starts_with("--") {
            cursor += 1;
            (raw.to_owned(), args[cursor].clone())
        } else {
            (raw.to_owned(), "true".into())
        };
        if out.insert(key.clone(), value).is_some() {
            return Err(format!("Duplicate option --{key}"));
        }
        cursor += 1;
    }
    Ok(out)
}
fn path(value: &str) -> PathBuf {
    PathBuf::from(value.strip_prefix("res://").unwrap_or(value))
}
fn resolved_path(value: &str) -> Result<PathBuf> {
    let candidate = path(value);
    let absolute = if candidate.is_absolute() {
        candidate
    } else {
        env::current_dir()
            .map_err(|e| e.to_string())?
            .join(candidate)
    };
    let mut ancestor = absolute.clone();
    let mut missing = Vec::new();
    while !ancestor.exists() {
        let name = ancestor
            .components()
            .next_back()
            .ok_or("Cannot resolve destination path")?
            .as_os_str()
            .to_os_string();
        missing.push(name);
        if !ancestor.pop() {
            return Err("Cannot resolve destination path".into());
        }
    }
    let mut resolved = fs::canonicalize(ancestor).map_err(|e| e.to_string())?;
    for name in missing.into_iter().rev() {
        resolved.push(name);
    }
    let mut normalized = PathBuf::new();
    for part in resolved.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                normalized.pop();
            }
            _ => normalized.push(part.as_os_str()),
        }
    }
    Ok(normalized)
}
fn load(value: &str) -> Result<Value> {
    let text = fs::read_to_string(path(value)).map_err(|e| format!("Read {value}: {e}"))?;
    let mut parsed = serde_json::from_str(&text).map_err(|e| format!("Parse {value}: {e}"))?;
    teros_simulation::util::canonicalize_in_place(&mut parsed);
    Ok(parsed)
}
fn save(value: &Value, destination: &str) -> Result<()> {
    let destination = path(destination);
    let parent = destination.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temporary = parent.join(format!(".teros-simulation-{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|e| e.to_string())?;
    let result = (|| {
        serde_json::to_writer(&mut file, value).map_err(|e| e.to_string())?;
        file.write_all(b"\n").map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&temporary, &destination).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}
fn required<'a>(opts: &'a BTreeMap<String, String>, key: &str) -> Result<&'a str> {
    opts.get(key)
        .map(String::as_str)
        .ok_or_else(|| format!("Missing --{key}"))
}
fn number(opts: &BTreeMap<String, String>, key: &str, default: i64) -> Result<i64> {
    opts.get(key)
        .map(|v| {
            v.parse::<i64>()
                .map_err(|_| format!("--{key} must be an integer"))
        })
        .unwrap_or(Ok(default))
}
fn reject_unknown(opts: &BTreeMap<String, String>, allowed: &[&str]) -> Result<()> {
    for key in opts.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!("Unknown option --{key}"));
        }
    }
    Ok(())
}
fn run() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("help");
    let opts = options(args.get(1..).unwrap_or(&[]))?;
    match command {
        "help" | "--help" | "-h" => {
            println!("teros-simulation generate --seed=N --profile=ID --output=FILE [world options]\nteros-simulation advance --input=FILE --days=N --output=FILE [--live] [--profile-output=FILE]\nteros-simulation validate --input=FILE\nteros-simulation probe --input=REFERENCE_FIXTURES --output=RESULT\nteros-simulation inspect --input=FILE");
            Ok(())
        }
        "generate" => generate(&opts),
        "advance" => advance(&opts),
        "probe" => probe(&opts),
        "validate" => {
            reject_unknown(&opts, &["input"])?;
            let world = load(required(&opts, "input")?)?;
            let errors = scheduler::validate(&world);
            if errors.is_empty() {
                println!("SETTING_VALIDATE_OK");
                Ok(())
            } else {
                Err(errors.join("; "))
            }
        }
        "inspect" => {
            reject_unknown(&opts, &["input"])?;
            let w = load(required(&opts, "input")?)?;
            let population = w["society"]["people"]
                .as_object()
                .map(|m| m.values().filter(|p| p["alive"] == true).count())
                .unwrap_or(0);
            println!(
                "{}",
                json!({"day":w["regional_graph"]["simulation_day"],"living_residents":population,"sites":array(&w["regional_graph"]["sites"]).len(),"seed":w["seed"],"world":w["regional_graph"]["world"]})
            );
            Ok(())
        }
        _ => Err(format!("Unknown command {command}")),
    }
}
fn generate(opts: &BTreeMap<String, String>) -> Result<()> {
    reject_unknown(
        opts,
        &[
            "seed",
            "profile",
            "output",
            "scope",
            "width",
            "height",
            "biome",
            "width-km",
            "latitude-north",
            "latitude-south",
            "initialization",
            "settler-parties",
            "arrival-layout",
            "food-support",
        ],
    )?;
    let mut settings = Map::new();
    for (k, v) in opts {
        if k == "output" {
            continue;
        }
        settings.insert(k.clone(), json!(v));
    }
    let mut world = geography::generate(&Value::Object(settings))?;
    scheduler::initialize(&mut world)?;
    if world["initialization"] == "settlers" {
        let expected = i(&world["generation_settings"]["settler_parties"]) * 4;
        let people = world["society"]["people"]
            .as_object()
            .map(|m| m.len())
            .unwrap_or(0) as i64;
        if expected < 4 || people != expected {
            return Err("Founding census does not match the requested households; no partial world was saved".into());
        }
    }
    history::sample(&mut world, 0);
    let errors = scheduler::validate(&world);
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    save(&world, required(opts, "output")?)?;
    println!("SETTING_EXPORT_OK {}", required(opts, "output")?);
    Ok(())
}
fn advance(opts: &BTreeMap<String, String>) -> Result<()> {
    reject_unknown(
        opts,
        &[
            "input",
            "output",
            "days",
            "live",
            "profile-output",
            "enable-food-support",
        ],
    )?;
    let input = required(opts, "input")?;
    let output = required(opts, "output")?;
    let absolute = resolved_path;
    if absolute(input)? == absolute(output)? {
        return Err("Input and output paths must differ".into());
    }
    if let Some(profile) = opts.get("profile-output") {
        if absolute(profile)? == absolute(input)? || absolute(profile)? == absolute(output)? {
            return Err("Input, output and profile paths must differ".into());
        }
    }
    let started = Instant::now();
    let mut world = load(input)?;
    let start_day = i(&world["regional_graph"]["simulation_day"]);
    let days = number(opts, "days", 0)?;
    if !(1..=1_000_000).contains(&days) || start_day + days > 1_000_000 {
        return Err("Requested dates must fit day0..1000000".into());
    }
    let errors = scheduler::validate(&world);
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    if world["regional_graph"].get("day_work").is_some() {
        return Err("Legacy in-flight regional cursors require a verified cursor migration before Rust execution".into());
    }
    if opts.contains_key("enable-food-support") {
        let plan = world["regional_plan"].take();
        let mut graph = world["regional_graph"].take();
        teros_simulation::economy::food_support::activate(
            &mut world["society"],
            &mut graph,
            &plan,
            start_day,
        );
        world["regional_plan"] = plan;
        world["regional_graph"] = graph;
        world["food_support_version"] = json!(2);
    }
    scheduler::initialize(&mut world)?;
    let setup = started.elapsed().as_secs_f64();
    let simulate = Instant::now();
    let live = opts.contains_key("live");
    println!(
        "SETTING_ADVANCE_PROGRESS {}",
        json!({"completed":0,"day":start_day,"total":days})
    );
    let mut last_report = Instant::now();
    for completed in 1..=days {
        let sample = scheduler::process_day(&mut world)?;
        let day = start_day + completed;
        if completed == days || last_report.elapsed().as_millis() >= 100 {
            println!(
                "SETTING_ADVANCE_PROGRESS {}",
                json!({"completed":completed,"day":day,"total":days})
            );
            if live {
                println!("SETTING_ADVANCE_SAMPLE {sample}");
            }
            last_report = Instant::now();
        }
    }
    let simulation = simulate.elapsed().as_secs_f64();
    let errors = scheduler::validate(&world);
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    save(&world, output)?;
    if let Some(profile) = opts.get("profile-output") {
        save(
            &json!({"kind":"teros_rust_pipeline_profile","format_version":1,"start_day":start_day,"end_day":start_day+days,"requested_days":days,"native_total_seconds":started.elapsed().as_secs_f64(),"seconds":{"setup":setup,"simulate":simulation}}),
            profile,
        )?;
    }
    println!(
        "SETTING_ADVANCE_OK day={} events={}",
        start_day + days,
        array(&world["setting_history"]["events"]).len()
    );
    Ok(())
}
fn probe(opts: &BTreeMap<String, String>) -> Result<()> {
    reject_unknown(opts, &["input", "output"])?;
    let fixture = load(required(opts, "input")?)?;
    let mut result = json!({"version":1,"names":[],"food":[],"food_days":[],"founders":[],"reproduction":[],"environment":[],"worlds":[]});
    for row in array(&fixture["names"]) {
        let seed = i(&row["seed"]);
        let id = s(&row["identity"]);
        result["names"].as_array_mut().unwrap().push(json!({"seed":seed,"identity":id,"roll":geography::roll(seed,id,"sample",10000),"character":geography::names::character(seed,id),"settlement":geography::names::settlement(seed,id,"forest"),"faction":geography::names::faction(seed,id,"republican","Alderford")}));
    }
    for row in array(&fixture["food"]) {
        if !whole(&row["evidence"]["adults"], 0, 100_000_000) {
            return Err("Invalid food probe".into());
        }
        result["food"].as_array_mut().unwrap().push(json!({"evidence":row["evidence"],"capacity":teros_simulation::economy::food_support::from_evidence(&row["evidence"])}));
    }
    for row in array(&fixture["food_days"]) {
        let proposal = teros_simulation::economy::food_support::propose_settlement_food_day(
            &row["site"],
            i(&row["graph_day"]),
            i(&row["day"]),
            s(&row["world"]),
            &row["harvest"],
        );
        let mut output = row.clone();
        output["proposal"] = proposal;
        result["food_days"].as_array_mut().unwrap().push(output);
    }
    for row in array(&fixture["worlds"]) {
        let plan = geography::regional_world::build(42, &row["config"], "quiet_valley:level2");
        let digest = teros_simulation::replay::plan_digest(&plan);
        result["worlds"]
            .as_array_mut()
            .unwrap()
            .push(json!({"config":row["config"],"plan":plan,"digest":digest}));
    }
    for row in array(&fixture["founders"]) {
        let plan = &fixture["worlds"][i(&row["world_index"]) as usize]["plan"];
        let mut world = json!({"kind":"teros_setting_export","seed":plan["seed"],"initialization":"settlers","regional_plan":plan,"regional_graph":row["graph"],"generation_settings":{"settler_parties":row["parties"],"arrival_layout":row["layout"],"food_support":if row["food"]==true{"catchment"}else{"legacy"}},"food_support_version":if row["food"]==true{2}else{0}});
        teros_simulation::residents::initialize(&mut world)?;
        let mut output = row.clone();
        output["graph"] = world["regional_graph"].clone();
        output["state"] = world["society"].clone();
        result["founders"].as_array_mut().unwrap().push(output);
    }
    for row in array(&fixture["reproduction"]) {
        let mut world = row["before"].clone();
        for _ in 0..i(&row["days"]) {
            let day = i(&world["regional_graph"]["simulation_day"]) + 1;
            let meals: Vec<_> = array(&world["regional_graph"]["sites"])
                .iter()
                .map(|site| (s(&site["id"]).to_owned(), i(&site["population"])))
                .collect();
            for (id, population) in meals {
                teros_simulation::residents::politics::meal(
                    &mut world["society"],
                    &id,
                    day,
                    population,
                    population,
                    "declared test meal",
                );
            }
            teros_simulation::residents::reproduction::advance(&mut world, day)?;
            world["regional_graph"]["simulation_day"] = json!(day);
        }
        let mut output = row.clone();
        output["after"] = json!({"regional_graph":world["regional_graph"],"society":world["society"],"events":world["setting_history"]["events"]});
        result["reproduction"].as_array_mut().unwrap().push(output);
    }
    for row in array(&fixture["environment"]) {
        use teros_simulation::environment as env;
        let day = i(&row["day"]);
        let proposal = match s(&row["function"]) {
            "resource_regrowth" => {
                env::propose_resource_regrowth(&row["resource"], day - 1, day, "fixture-world")
            }
            "ruin_weathering" => {
                env::propose_ruin_weathering(&row["site"], day - 1, day, "fixture-world")
            }
            "road_construction" => env::propose_road_construction(
                &row["graph"],
                &fixture["worlds"][i(&row["world_index"]) as usize]["plan"],
                &row["road"],
                s(&row["timber"]),
                s(&row["owner"]),
                &row["labor"],
                day - 1,
                day,
                "fixture-world",
            ),
            "road_activity" => env::propose_road_activity(
                &row["graph"],
                &row["road"],
                day - 1,
                day,
                "fixture-world",
            ),
            "road_accumulation" => env::propose_road_activity_accumulation(
                &row["graph"],
                &json!({}),
                &history::empty("fixture-world"),
                day - 1,
                day,
                "fixture-world",
            ),
            "road_maintenance" => env::propose_road_maintenance(
                &row["road"],
                &row["timber"],
                &row["labor"],
                s(&row["owner"]),
                1,
                day - 1,
                day,
                "fixture-world",
                "history/1",
                &row["receipt_data"],
            ),
            _ => return Err("Unknown environment probe".into()),
        };
        let mut output = row.clone();
        output["proposal"] = proposal;
        result["environment"].as_array_mut().unwrap().push(output);
    }
    save(&result, required(opts, "output")?)?;
    println!("PARITY_PROBE_OK");
    Ok(())
}
