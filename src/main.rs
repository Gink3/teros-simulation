use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    time::Instant,
};
use teros_simulation::{
    geography, history, scheduler,
    util::{array, i, s, whole},
    Result,
};
mod daemon;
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
fn load_document(value: &str) -> Result<teros_simulation::native_document::NativeDocument> {
    let file = fs::File::open(path(value)).map_err(|e| format!("Read {value}: {e}"))?;
    teros_simulation::native_document::NativeDocument::read(file)
        .map_err(|e| format!("Parse {value}: {e}"))
}
fn publish_atomic<T>(destination: &Path, write: impl FnOnce(&mut fs::File) -> Result<T>) -> Result<T> {
    let parent = destination.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temporary = parent.join(format!(".teros-simulation-{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|e| e.to_string())?;
    let result = (|| {
        let result = write(&mut file)?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&temporary, destination).map_err(|e| e.to_string())?;
        Ok(result)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}
fn write_export(value: &Value, writer: impl Write) -> Result<()> {
    let mut buffered = BufWriter::with_capacity(256 * 1024, writer);
    serde_json::to_writer(&mut buffered, &teros_simulation::native_document::portable(value))
        .map_err(|e| e.to_string())?;
    buffered.write_all(b"\n").map_err(|e| e.to_string())?;
    buffered.flush().map_err(|e| e.to_string())
}
fn save(value: &Value, destination: &str) -> Result<()> {
    publish_atomic(&path(destination), |file| write_export(value, file))
}
struct DigestWriter<W> { writer: W, digest: Sha256, bytes: u64 }
impl<W: Write> DigestWriter<W> {
    fn new(writer: W) -> Self { Self { writer, digest: Sha256::new(), bytes: 0 } }
}
impl<W: Write> Write for DigestWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let written = self.writer.write(bytes)?;
        self.digest.update(&bytes[..written]);
        self.bytes += written as u64;
        Ok(written)
    }
    fn flush(&mut self) -> std::io::Result<()> { self.writer.flush() }
}
// Track only files published by this invocation, never scan a user directory.
// Evict after atomic publication so a failed write leaves the last save intact.
struct CheckpointRetention {
    files: std::collections::VecDeque<(PathBuf, u64)>,
    keep: u64,
    limit: u64,
    total: u64,
}
impl CheckpointRetention {
    fn new(opts: &BTreeMap<String,String>, enabled: bool) -> Result<Self> {
        let bound = |key: &str| -> Result<u64> {
            if !opts.contains_key(key) { return Ok(u64::MAX); }
            let n = number(opts, key, 0)?;
            if !enabled || n < 1 {
                return Err(format!("--{key} requires --checkpoint-directory and a positive integer"));
            }
            Ok(n as u64)
        };
        Ok(Self { files: Default::default(), keep: bound("checkpoint-keep")?,
            limit: bound("checkpoint-max-bytes")?, total: 0 })
    }
    fn published(&mut self, path: &Path) -> Result<u64> {
        let bytes = fs::metadata(path).map_err(|e|e.to_string())?.len();
        if self.keep == u64::MAX && self.limit == u64::MAX { return Ok(bytes); }
        self.files.push_back((path.to_owned(), bytes));
        self.total += bytes;
        while self.files.len() as u64 > self.keep || self.total > self.limit {
            let (old, size) = self.files.pop_front().ok_or("Invalid checkpoint accounting")?;
            fs::remove_file(&old).map_err(|e|format!("Cannot retire {}: {e}", old.display()))?;
            self.total -= size;
        }
        Ok(bytes)
    }
}
struct LimitedWriter<W>(W, u64);
impl<W: Write> Write for LimitedWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if buf.len() as u64 > self.1 {
            return Err(std::io::Error::other("Checkpoint exceeds --checkpoint-max-bytes. Increase the budget or omit checkpoints."));
        }
        let n = self.0.write(buf)?;
        self.1 -= n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> { self.0.flush() }
}
/// Private publication receipt for bytes serialized immediately after terminal
/// validation. Never constructed from an existing file or supplied by a caller.
struct ValidatedCheckpoint { path: PathBuf, digest: [u8; 32], bytes: u64 }
impl ValidatedCheckpoint {
    #[cfg(test)]
    fn save(world: &Value, destination: &Path) -> Result<Self> {
        Self::save_limited(world, destination, u64::MAX)
    }
    fn save_limited(world: &Value, destination: &Path, limit: u64) -> Result<Self> {
        let (digest, bytes) = publish_atomic(destination, |file| {
            let mut writer = DigestWriter::new(LimitedWriter(file, limit));
            write_export(world, &mut writer)?;
            Ok((writer.digest.finalize().into(), writer.bytes))
        })?;
        Ok(Self { path: destination.to_owned(), digest, bytes })
    }
    fn publish(&self, destination: &str) -> Result<()> {
        let mut source = fs::File::open(&self.path).map_err(|e| e.to_string())?;
        publish_atomic(&path(destination), |file| {
            let mut writer = DigestWriter::new(file);
            std::io::copy(&mut source, &mut writer).map_err(|e| e.to_string())?;
            let digest: [u8; 32] = writer.digest.finalize().into();
            if writer.bytes != self.bytes || digest != self.digest {
                return Err("Terminal checkpoint changed after validation; final output was not published".into());
            }
            Ok(())
        })
    }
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
            println!("teros-simulation daemon  (private campaign JSON lines over stdin/stdout)");
            println!("teros-simulation construction-export --input=FILE --campaign=auto|ID --output=FILE");
            println!("teros-simulation construction-export --input=FILE --output=FILE (--site=ID|--region=ID) [--physical=terrain_v1]");
            println!("teros-simulation generate --seed=N --profile=ID --output=FILE [--pack-limit=96] [--resident-races=human:8,elf:1,dwarf:1] [world options] [--landscape=watershed_v1|living_v1|living_v2|living_v3] [--values-model=legacy_v1|learned_v2] [--enable-social-learning] [--enable-value-salience] [--enable-upbringing] [--cultures=frontier_v1|--culture-definitions=FILE] [--magic=low_magic|off|--magic-rules=FILE] [--established-catchments=legacy|habitat_v1] [--founding-communities=legacy|cooperative_v1|cofounding_v4] [--frontier-farming=legacy|household_v1] [--household-planning=legacy|food_work_v1] [--recovery-planning=legacy|recovery_planning_v1 --recovery-danger-scale=16|64|256] [--food-aid=legacy|household_food_aid_v1 --food-aid-offered-meals=N --food-aid-retained-meals=N --food-aid-offer-days=N] [--food-requests=household_food_requests_v1 --food-request-days=N [--food-request-contacts=settlement_residents_v1]] [--store-food-responses=settlement_food_responses_v1] [--founding-spacing=legacy|local_claims_v1] [--founding-households=fixed_four|varied_v1] [--social-friction=legacy|neighbors_v1] [--world-capacity=legacy|atlas_v1]\nteros-simulation advance --input=FILE --days=N --output=FILE [--pack-limit=96] [--player-save=FILE] [--enable-infestations] [--hunt-pack=ID] [--live] [--telemetry] [--profile-output=FILE] [--profile-stages] [--profile-functions] [--profile-callers] [--profile-validation] [--checkpoint-directory=DIR] [--checkpoint-interval=100] [--checkpoint-keep=N] [--checkpoint-max-bytes=N] [--reuse-final-checkpoint] [--enable-cooperative-founding] [--enable-household-planning] [--enable-recovery-planning=16|64|256] [--enable-food-aid --food-aid-offered-meals=N --food-aid-retained-meals=N --food-aid-offer-days=N] [--enable-food-requests --food-request-days=N [--food-request-contacts=settlement_residents_v1]] [--enable-store-food-responses] [--enable-social-friction] [--enable-atlas-capacity] [--enable-learned-values] [--enable-social-learning] [--enable-value-salience] [--enable-upbringing]\nteros-simulation construction-export --input=FILE (--site=ID | --region=ID | --history=ID) --output=FILE\nteros-simulation capabilities\nteros-simulation validate --input=FILE\nteros-simulation probe --input=REFERENCE_FIXTURES --output=RESULT\nteros-simulation step --input=FILE --jobs=N --output=FILE\nteros-simulation inspect --input=FILE [--workload | --decision=ID | --event=N]\nteros-simulation inspect-session --input=FILE\nteros-simulation benchmark --input=FILE --days=N --trials=N --output=REPORT [--profile-functions] [--profile-callers] [--profile-workload]");
            Ok(())
        }
        "capabilities" => {
            reject_unknown(&opts, &[])?;
            println!("{}", teros_simulation::capabilities::report());
            Ok(())
        }
        "construction-export" => {
            reject_unknown(&opts,&["input","output","site","region","history","physical","campaign"])?;
            let physical = match opts.get("physical").map(String::as_str) {
                None => false,
                Some("terrain_v1") if !opts.contains_key("history") => true,
                _ => return Err("Use --physical=terrain_v1 with --site or --region".into()),
            };
            let input=required(&opts,"input")?;
            let output=required(&opts,"output")?;
            if resolved_path(input)?==resolved_path(output)? {return Err("Export must preserve input".into());}
            if let Some(start)=opts.get("campaign"){
                if ["site","region","history"].iter().any(|k|opts.contains_key(*k)){return Err("Choose only --campaign".into());}
                let mut document=load_document(input)?;
                let bundle=document.with_world(|mut world| -> Result<Value>{
                    let errors=scheduler::validate_checkpoint(&mut world);
                    if !errors.is_empty(){return Err(errors.join("; "));}
                    teros_simulation::campaign::export(&world,start)
                })??;
                return save(&bundle,output);
            }
            let (start,regional)=match (opts.get("site"),opts.get("region"),opts.get("history")) {
                (Some(s),None,None)|(None,None,Some(s))=>(s,false),(None,Some(s),None)=>(s,true),
                _=>return Err("Choose exactly one of --site, --region or --history".into()),
            };
            let mut document=load_document(input)?;
            let bundle=document.with_world(|mut world| -> Result<Value> {
                let errors=scheduler::validate_checkpoint(&mut world);
                if !errors.is_empty(){return Err(errors.join("; "));}
                if opts.contains_key("history"){return teros_simulation::projection::community_history(&world,start);}
                teros_simulation::projection::export_layout(&world, start, regional, physical)
            })??;
            save(&bundle,output)
        }
        "daemon" => {
            reject_unknown(&opts, &[])?;
            daemon::serve()
        }
        "generate" => generate(&opts),
        "advance" => advance(&opts),
        "step" => step(&opts),
        "probe" => probe(&opts),
        "benchmark" => benchmark(&opts),
        "validate" => {
            reject_unknown(&opts, &["input"])?;
            let mut document = load_document(required(&opts, "input")?)?;
            document.with_world(|mut world| -> Result<()> {
                let errors = scheduler::validate_checkpoint(&mut world);
                if errors.is_empty() {
                    println!("SETTING_VALIDATE_OK");
                    Ok(())
                } else {
                    Err(errors.join("; "))
                }
            })?
        }
        "inspect-session" => {
            reject_unknown(&opts, &["input"])?;
            teros_simulation::inspection_session::serve(
                required(&opts, "input")?,
                &mut std::io::stdin().lock(),
                &mut std::io::stdout().lock(),
            )
        }
        "inspect" => {
            reject_unknown(&opts, &["input", "workload", "decision", "event"])?;
            if ["workload", "decision", "event"]
                .iter()
                .filter(|key| opts.contains_key(**key))
                .count()
                > 1
            {
                return Err("Choose --workload or --decision or --event".into());
            }
            let event =
                opts.get("event")
                    .map(|value| {
                        value.parse::<i64>().ok().filter(|id| *id > 0).ok_or(
                            "Event inspection requires a positive integer event ID".to_owned(),
                        )
                    })
                    .transpose()?;
            if opts.get("decision").is_some_and(|id| id.is_empty()) {
                return Err("Decision inspection requires a nonempty decision ID".into());
            }
            let workload = enabled_flag(&opts, "workload")?;
            let mut document = load_document(required(&opts, "input")?)?;
            document.with_world(|w| -> Result<()> {
                if let Some(id) = event {
                    println!("{}", teros_simulation::event_inspection::report(&w, id)?);
                    return Ok(());
                }
                if let Some(id) = opts.get("decision") {
                    println!("{}", teros_simulation::decision_inspection::report(&w, id)?);
                    return Ok(());
                }
                if workload {
                    println!("{}", teros_simulation::workload::report(&w)?);
                    return Ok(());
                }
                println!("{}", teros_simulation::inspection_session::summary(&w));
                Ok(())
            })?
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
            "world-capacity",
            "resident-races",
            "pack-limit",
            "action-budget",
            "values-model",
            "enable-social-learning",
            "enable-value-salience",
            "enable-upbringing",
            "cultures",
            "culture-definitions",
            "magic",
            "magic-rules",
        ],
    )?;
    let mut settings = Map::new();
    for (k, v) in opts {
        if k == "pack-limit" || k == "resident-races" || k == "world-capacity" || k == "output" || k == "action-budget" || k == "values-model" || k == "enable-social-learning" || k == "enable-value-salience" || k == "enable-upbringing" || k == "cultures" || k == "culture-definitions" || k == "magic" || k == "magic-rules" {
            continue;
        }
        settings.insert(k.clone(), json!(v));
    }
    if opts.get("initialization").is_some_and(|v|v=="established")
        && !opts.contains_key("established-catchments")
        && opts.get("food-support").map_or(true,|v|v=="catchment") {
        settings.insert("established-catchments".into(),json!("habitat_v1"));
    }
    if opts.get("initialization").map_or(true,|v|v=="settlers")
        && opts.get("arrival-layout").map_or(true,|v|v=="clustered")
        && !opts.contains_key("founding-communities") {
        settings.insert("founding-communities".into(),json!("cooperative_v1"));
    }
    if opts.get("initialization").map_or(true, |v| v == "settlers") {
        if !opts.contains_key("founding-spacing") {
            settings.insert("founding-spacing".into(), json!("local_claims_v1"));
        }
        if !opts.contains_key("founding-households") {
            settings.insert("founding-households".into(), json!("varied_v1"));
        }
    }
    if !opts.contains_key("social-friction") {settings.insert("social-friction".into(),json!("neighbors_v1"));}
    let world_capacity=opts.get("world-capacity").map_or("atlas_v1",String::as_str);
    if !["legacy","atlas_v1"].contains(&world_capacity) {return Err("Choose --world-capacity=legacy|atlas_v1".into());}
    let budget = opts.get("action-budget").map_or("resident", String::as_str);
    if !["resident", "legacy"].contains(&budget) {
        return Err("Choose action-budget=resident|legacy".into());
    }
    if settings.get("founding-communities")==Some(&json!("cofounding_v4")) && budget!="resident" {
        return Err("Cofounding V4 requires --action-budget=resident".into());
    }
    let values_model = opts.get("values-model").map_or("legacy_v1", String::as_str);
    if !["legacy_v1", "learned_v2"].contains(&values_model) {
        return Err("Choose values-model=legacy_v1|learned_v2".into());
    }
    if let Some(value) = opts.get("enable-social-learning") {
        if value!="true" || values_model!="learned_v2" {return Err("Social learning requires --values-model=learned_v2 and --enable-social-learning[=true]".into());}
    }
    if let Some(value) = opts.get("enable-value-salience") {
        if value != "true" || values_model != "learned_v2" { return Err("Value salience requires --values-model=learned_v2 and --enable-value-salience[=true]".into()); }
    }
    if let Some(value) = opts.get("enable-upbringing") {
        if value != "true" || values_model != "learned_v2" { return Err("Upbringing requires --values-model=learned_v2 and --enable-upbringing[=true]".into()); }
    }
    if opts.contains_key("cultures") && opts.contains_key("culture-definitions") { return Err("Choose either --cultures or --culture-definitions".into()); }
    let culture_definitions = if let Some(name) = opts.get("cultures") {
        if name != "frontier_v1" { return Err("Choose --cultures=frontier_v1, or supply --culture-definitions=FILE".into()); }
        Some(teros_simulation::residents::cultures::builtin())
    } else if let Some(path) = opts.get("culture-definitions") {
        let raw = fs::read_to_string(path).map_err(|e| format!("Cannot read culture definitions: {e}"))?;
        Some(serde_json::from_str::<Value>(&raw).map_err(|e| format!("Invalid culture definition JSON: {e}"))?)
    } else { None };
    if let Some(definitions) = &culture_definitions {
        if values_model != "learned_v2" { return Err("Opening cultures require --values-model=learned_v2".into()); }
        let bad = teros_simulation::residents::cultures::definition_errors(definitions);
        if !bad.is_empty() { return Err(bad.join("; ")); }
    }
    if opts.contains_key("magic") && opts.contains_key("magic-rules") { return Err("Choose either --magic or --magic-rules".into()); }
    let magic_rules = if let Some(profile) = opts.get("magic") {
        match profile.as_str() {
            "low_magic" => Some(teros_simulation::residents::magic::builtin()),
            "off" => None,
            _ => return Err("Choose --magic=low_magic|off, or supply --magic-rules=FILE".into()),
        }
    } else if let Some(path) = opts.get("magic-rules") {
        let raw = fs::read_to_string(path).map_err(|e| format!("Cannot read magic rules: {e}"))?;
        Some(serde_json::from_str::<Value>(&raw).map_err(|e| format!("Invalid magic rule JSON: {e}"))?)
    } else if opts.get("landscape").is_some_and(|v| v == "living_v3") {
        Some(teros_simulation::residents::magic::builtin())
    } else { None };
    if let Some(rules) = &magic_rules {
        let bad = teros_simulation::residents::magic::rule_errors(rules);
        if !bad.is_empty() { return Err(bad.join("; ")); }
    }
    let mut world = geography::generate(&Value::Object(settings))?;
    let body_errors = teros_simulation::embodiment::portable_errors(&world["society"]);
    if !body_errors.is_empty() {
        return Err(body_errors.join("; "));
    }
    scheduler::initialize(&mut world)?;
    if world["initialization"] == "settlers" {
        let count = i(&world["generation_settings"]["settler_parties"]);
        let varied = world["generation_settings"]["founding_households"] == "varied_v1";
        let parties = world["society"]["frontier"]["parties"].as_object().map_or(0, Map::len);
        let mut expected = 0;
        for n in 0..count {
            let id = format!("founders/{n}");
            let size = teros_simulation::residents::frontier::opening_household_size(
                i(&world["seed"]), &id, varied,
            );
            if array(&world["society"]["frontier"]["parties"][&id]["household_members"]).len() != size {
                return Err("Founding roster does not match its seeded household size".into());
            }
            expected += size;
        }
        let people = world["society"]["people"].as_object().map_or(0, Map::len);
        if parties != count as usize || people != expected
            || i(&world["generation_settings"]["initial_residents"]) != expected as i64
        {
            return Err("Founding census does not match the requested households; no partial world was saved".into());
        }
    }
    if budget == "resident" {
        teros_simulation::actions::enable_resident_budget(&mut world);
        world["generation_settings"]["action_budget"] = json!("resident");
    }
    if world_capacity=="atlas_v1" {teros_simulation::capacity::enable(&mut world)?;}
    world["generation_settings"]["world_capacity"]=json!(world_capacity);
    if values_model == "learned_v2" {
        teros_simulation::residents::learned_values::enable(&mut world)?;
        world["generation_settings"]["values_model"] = json!(values_model);
    }
    if opts.contains_key("enable-social-learning") {
        teros_simulation::residents::social_learning::enable(&mut world)?;
    }
    if opts.contains_key("enable-value-salience") {
        teros_simulation::residents::value_salience::enable(&mut world)?;
    }
    if opts.contains_key("enable-upbringing") || culture_definitions.is_some() {
        teros_simulation::residents::upbringing::enable(&mut world)?;
        teros_simulation::residents::upbringing::initialize_opening_children(&mut world)?;
    }
    if let Some(definitions) = culture_definitions {
        teros_simulation::residents::cultures::initialize(&mut world, &definitions)?;
    }
    if let Some(rules) = magic_rules { teros_simulation::residents::magic::initialize(&mut world, &rules)?; }
    if teros_simulation::geography::developed(&world["regional_plan"]) {
        teros_simulation::projection::persistence::enable(&mut world)?;
        teros_simulation::infestations::enable(&mut world)?;
    }
    if opts.contains_key("pack-limit") {
        teros_simulation::infestations::set_limit(&mut world, number(opts, "pack-limit", 96)?)?;
    }
    if let Some(weights) = opts.get("resident-races") { teros_simulation::resident_races::enable(&mut world, weights)?; }
    history::sample(&mut world, 0);
    let errors = scheduler::validate(&world);
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    save(&world, required(opts, "output")?)?;
    println!("SETTING_EXPORT_OK {}", required(opts, "output")?);
    Ok(())
}
// A small read-only projection for remote observers. Report only the current
// census and a bounded selection of new receipts from the recent event ring.
fn telemetry(sample: &Value, events: &[Value], cursor: i64) {
    let mut inhabited = 0;
    let mut meals = 0i64;
    if let Some(sites) = sample["regional_sites"].as_object() {
        for site in sites.values() {
            inhabited += i32::from(i(&site["population"]) > 0);
            meals = meals.saturating_add(i(&site["food_reserve"]));
        }
    }
    let mut notices = Vec::new();
    let mut famine = 0;
    for event in events.iter().rev().take_while(|row| i(&row["id"]) > cursor) {
        let kind = s(&event["kind"]);
        if matches!(kind, "famine_death" | "group_starvation" | "starved" | "starvation") {
            famine += 1;
        }
        if notices.len() < 8 && teros_simulation::chronicle::major(event) {
            let subject = event["data"]["subject_name"].as_str().unwrap_or_else(|| s(&event["subject"]));
            notices.push(json!({
                "kind": kind.chars().take(64).collect::<String>(),
                "subject": subject.chars().take(96).collect::<String>(),
            }));
        }
    }
    println!(
        "SETTING_TELEMETRY {}",
        json!({"day":sample["day"], "population":sample["population"],
               "settlements":inhabited, "food":meals, "famine":famine, "events":notices})
    );
}

fn advance(opts: &BTreeMap<String, String>) -> Result<()> {
    reject_unknown(
        opts,
        &[
            "input",
            "output",
            "days",
            "live",
            "telemetry",
            "profile-output",
            "profile-stages",
            "profile-functions",
            "profile-callers",
            "profile-validation",
            "checkpoint-directory",
            "checkpoint-interval",
            "checkpoint-keep",
            "checkpoint-max-bytes",
            "reuse-final-checkpoint",
            "enable-food-support",
            "enable-settlement-layouts",
            "enable-infestations",
            "hunt-pack",
            "player-save",
            "pack-limit",
            "enable-cooperative-founding",
            "enable-household-planning",
            "enable-recovery-planning",
            "enable-food-aid","food-aid-offered-meals","food-aid-retained-meals","food-aid-offer-days",
            "enable-food-requests","food-request-days","food-request-contacts","enable-store-food-responses",
            "enable-social-friction",
            "enable-atlas-capacity",
            "enable-scalable-actions",
            "enable-learned-values",
            "enable-social-learning",
            "enable-value-salience",
            "enable-upbringing",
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
    let stage_timings = match opts.get("profile-stages") {
        None => false,
        Some(v) if v == "true" && opts.contains_key("profile-output") => true,
        _ => return Err("Use --profile-stages with --profile-output=FILE".into()),
    };
    let function_timings = match opts.get("profile-functions") {
        None => false,
        Some(v) if v == "true" && opts.contains_key("profile-output") => true,
        _ => return Err("Use --profile-functions with --profile-output=FILE".into()),
    };
    let validation_timings = match opts.get("profile-validation") {
        None => false,
        Some(v) if v == "true" && opts.contains_key("profile-output") => true,
        _ => return Err("Use --profile-validation with --profile-output=FILE".into()),
    };
    let caller_timings = enabled_flag(opts, "profile-callers")?;
    if caller_timings && !function_timings {
        return Err(
            "Use --profile-callers with --profile-functions and --profile-output=FILE".into(),
        );
    }
    let mut validation_profile =
        teros_simulation::validation_profile::Report::new(validation_timings);
    let mut validator = teros_simulation::validation_reuse::Validator::default();
    let checkpoint_interval = number(opts, "checkpoint-interval", 100)?;
    if checkpoint_interval < 1
        || (opts.contains_key("checkpoint-interval") && !opts.contains_key("checkpoint-directory"))
    {
        return Err(
            "Checkpoint interval requires a directory and a positive number of days".into(),
        );
    }
    let checkpoint_directory = opts
        .get("checkpoint-directory")
        .map(|p| resolved_path(p))
        .transpose()?;
    let mut retention = CheckpointRetention::new(opts, checkpoint_directory.is_some())?;
    let reuse_final = enabled_flag(opts, "reuse-final-checkpoint")?;
    if reuse_final && checkpoint_directory.is_none() {
        return Err("Reusing the final checkpoint requires --checkpoint-directory".into());
    }
    if let Some(directory) = &checkpoint_directory {
        if directory.exists()
            || [
                Some(input),
                Some(output),
                opts.get("profile-output").map(String::as_str),
            ]
            .into_iter()
            .flatten()
            .any(|p| resolved_path(p).is_ok_and(|p| p.starts_with(directory)))
        {
            return Err(
                "Checkpoint directory must be new and separate from input/output/profile paths"
                    .into(),
            );
        }
    }
    let food_aid_rules=if enabled_flag(opts,"enable-food-aid")?{
        Some(teros_simulation::residents::food_aid::policy::rules_from_options(&json!(opts))?)
    }else{
        if teros_simulation::residents::food_aid::policy::OPTION_KEYS.iter().any(|key|opts.contains_key(*key)){
            return Err("Food aid parameters require --enable-food-aid; existing saved rules resume without flags".into());
        }
        None
    };
    let food_request_rules=if enabled_flag(opts,"enable-food-requests")?{
        Some(teros_simulation::residents::food_aid::requests::policy::rules_from_options(&json!(opts))?)
    }else{
        if teros_simulation::residents::food_aid::requests::policy::OPTION_KEYS.iter().any(|key|opts.contains_key(*key))||opts.contains_key(teros_simulation::residents::food_aid::requests::policy::CONTACT_OPTION){
            return Err("Food request parameters require --enable-food-requests; saved rules resume without flags".into());
        }None
    };
    let enable_store_food=enabled_flag(opts,"enable-store-food-responses")?;
    let started = Instant::now();
    let reading = Instant::now();
    let mut document = load_document(input)?;
    let read_seconds = reading.elapsed().as_secs_f64();
    let (mut profile_data,start_day,days,event_count)=document.with_world(|mut world| -> Result<_> {
    let start_day = i(&world["regional_graph"]["simulation_day"]);
    let days = number(opts, "days", 0)?;
    if !(1..=1_000_000).contains(&days) || start_day + days > 1_000_000 {
        return Err("Requested dates must fit day0..1000000".into());
    }
    let initial_validation = Instant::now();
    let errors = validation_profile.measure(teros_simulation::validation_profile::Phase::Initial, || validator.initial(&mut world))??;
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let initial_validation_seconds = initial_validation.elapsed().as_secs_f64();
    if enabled_flag(opts,"enable-infestations")? {
        teros_simulation::infestations::enable(&mut world)?;
    }
    if opts.contains_key("pack-limit") {
        teros_simulation::infestations::set_limit(&mut world, number(opts, "pack-limit", 96)?)?;
    }
    if let Some(slot) = opts.get("player-save") {
        teros_simulation::infestations::player::apply(&mut world, &load(slot)?)?;
    }
    if let Some(pack)=opts.get("hunt-pack"){
        teros_simulation::infestations::request(&mut world,pack)?;
    }
    if enabled_flag(opts, "enable-settlement-layouts")? {
        teros_simulation::projection::persistence::enable(&mut world)?;
    }
    if let Some(value) = opts.get("enable-food-support") {
        if value != "true" { return Err("Use --enable-food-support without a value, or =true".into()); }
        if world["regional_graph"].get("day_work").is_some() { return Err("Enable food support only at a completed-day boundary".into()); }
        if world["society"].get("frontier").is_none() && world["initialization"] != "settlers" {
            teros_simulation::economy::established_catchments::enable(&mut world)?;
        } else {
            let plan = world["regional_plan"].take();
            let mut graph = world["regional_graph"].take();
            teros_simulation::economy::food_support::activate(&mut world["society"],&mut graph,&plan,start_day);
            world["regional_plan"] = plan;
            world["regional_graph"] = graph;
        }
        world["food_support_version"] = json!(2);
    }
    let body_errors = teros_simulation::embodiment::portable_errors(&world["society"]);
    if !body_errors.is_empty() {
        return Err(body_errors.join("; "));
    }
    if opts.contains_key("enable-scalable-actions") {
        if world["regional_graph"].get("day_work").is_some() {
            return Err("Upgrade the action budget only at a completed-day boundary".into());
        }
        teros_simulation::actions::enable_resident_budget(&mut world);
    }
    scheduler::initialize(&mut world)?;
    if let Some(value) = opts.get("enable-learned-values") {
        if value != "true" { return Err("Use --enable-learned-values without a value, or =true".into()); }
        teros_simulation::residents::learned_values::enable(&mut world)?;
    }
    if let Some(value) = opts.get("enable-social-learning") {
        if value!="true" {return Err("Use --enable-social-learning without a value, or =true".into());}
        teros_simulation::residents::social_learning::enable(&mut world)?;
    }
    if let Some(value) = opts.get("enable-value-salience") {
        if value != "true" { return Err("Use --enable-value-salience without a value, or =true".into()); }
        teros_simulation::residents::value_salience::enable(&mut world)?;
    }
    if let Some(value) = opts.get("enable-upbringing") {
        if value != "true" { return Err("Use --enable-upbringing without a value, or =true".into()); }
        teros_simulation::residents::upbringing::enable(&mut world)?;
    }
    if let Some(value) = opts.get("enable-cooperative-founding") {
        if value != "true" { return Err("Use --enable-cooperative-founding without a value, or =true".into()); }
        teros_simulation::residents::communities::enable(&mut world)?;
    }
    if let Some(value) = opts.get("enable-household-planning") {
        if value != "true" { return Err("Use --enable-household-planning without a value, or =true".into()); }
        teros_simulation::residents::household_planning::enable(&mut world)?;
    }
    if let Some(value)=opts.get("enable-recovery-planning") {
        let scale=value.parse::<i64>().map_err(|_|"Choose --enable-recovery-planning=16|64|256")?;
        teros_simulation::residents::recovery_planning::enable(&mut world,scale)?;
    }
    if let Some(rules)=&food_aid_rules{teros_simulation::residents::food_aid::policy::enable(&mut world,rules)?;}
    if let Some(rules)=&food_request_rules{teros_simulation::residents::food_aid::requests::policy::enable(&mut world,rules)?;}
    if enable_store_food{teros_simulation::residents::food_aid::stores::policy::enable(&mut world)?;}
    if let Some(value)=opts.get("enable-social-friction") {
        if value!="true" {return Err("Use --enable-social-friction without a value, or =true".into());}
        teros_simulation::residents::neighborhoods::enable(&mut world)?;
    }
    if let Some(value)=opts.get("enable-atlas-capacity") {
        if value!="true" {return Err("Use --enable-atlas-capacity without a value, or =true".into());}
        teros_simulation::capacity::enable(&mut world)?;
    }
    if let Some(directory) = &checkpoint_directory {
        fs::create_dir_all(directory.parent().ok_or("Checkpoint directory has no parent")?).map_err(|e|e.to_string())?;
        fs::create_dir(directory).map_err(|e|e.to_string())?;
    }
    let setup = started.elapsed().as_secs_f64();
    let function_profile = if function_timings { Some(teros_simulation::profiling::Session::start_with_callers(caller_timings)?) } else {None};
    let simulate = Instant::now();
    let mut stage_profile = scheduler::StageProfile::new();
    let mut checkpoint_seconds = 0.0;
    let mut checkpoint_validation_seconds = 0.0;
    let mut checkpoint_count = 0;
    let mut final_checkpoint = None;
    let live = opts.contains_key("live");
    let observe = opts.contains_key("telemetry");
    let mut event_cursor = i(&world["setting_history"]["sequence"]);
    println!(
        "SETTING_ADVANCE_PROGRESS {}",
        json!({"completed":0,"day":start_day,"total":days})
    );
    // Match the source live protocol: the opening point must come from a
    // recorded census, never from an in-progress partial-day observation.
    if live || observe {
        if let Some(sample) = array(&world["setting_history"]["snapshots"])
            .last()
            .filter(|sample| i(&sample["day"]) == start_day)
        {
            if live {
                println!("SETTING_ADVANCE_SAMPLE {sample}");
            }
            if observe {
                telemetry(sample, &[], event_cursor);
            }
        }
    }
    let mut last_report = Instant::now();
    let mut sequence = scheduler::DaySequence::new(world);
    for completed in 1..=days {
        let sample = sequence.step(stage_timings.then_some(&mut stage_profile))?;
        let day = start_day + completed;
        if observe {
            let events = sequence.recent_events();
            telemetry(&sample, events, event_cursor);
            if let Some(last) = events.last() {
                event_cursor = i(&last["id"]);
            }
        }
        if live || completed == days || last_report.elapsed().as_millis() >= 100 {
            println!(
                "SETTING_ADVANCE_PROGRESS {}",
                json!({"completed":completed,"day":day,"total":days})
            );
            if live {
                println!("SETTING_ADVANCE_SAMPLE {sample}");
            }
            last_report = Instant::now();
        }
        if let Some(directory) = &checkpoint_directory {
            if completed % checkpoint_interval == 0 || completed == days {
                let world = sequence.checkpoint();
                let checking = Instant::now();
                let errors = validation_profile.measure(teros_simulation::validation_profile::Phase::Checkpoint, || validator.validate(world))??;
                if !errors.is_empty() { return Err(errors.join("; ")); }
                checkpoint_validation_seconds += checking.elapsed().as_secs_f64();
                let writing = Instant::now();
                let destination = directory.join(format!("day-{day:010}.json"));
                if reuse_final && completed == days {
                    final_checkpoint = Some(ValidatedCheckpoint::save_limited(world, &destination, retention.limit)?);
                } else {
                    publish_atomic(&destination, |file| write_export(world, LimitedWriter(file, retention.limit)))?;
                }
                let bytes = retention.published(&destination)?;
                let write_seconds = writing.elapsed().as_secs_f64();
                checkpoint_seconds += write_seconds;
                checkpoint_count += 1;
                println!("SETTING_ADVANCE_CHECKPOINT {}",json!({"day":day,"path":destination,"bytes":bytes,"seconds":{"write":write_seconds,"validate":checking.elapsed().as_secs_f64()-write_seconds}}));
                std::io::stdout().flush().map_err(|e|e.to_string())?;
            }
        }
    }
    let loop_seconds = simulate.elapsed().as_secs_f64();
    let function_report = function_profile.map(|profile|profile.finish()).unwrap_or_else(||json!({"enabled":false,"components":{}}));
    let simulation = (loop_seconds - checkpoint_seconds - checkpoint_validation_seconds).max(0.0);
    let (validation_seconds, save_seconds, publication) = if let Some(checkpoint) = final_checkpoint {
        // No world changes after the terminal checkpoint. Its full owner-aware
        // validation and serialization already happened above. Check the exact
        // serialized bytes again while copying; disk tampering must fail closed.
        let writing = Instant::now();
        checkpoint.publish(output)?;
        let seconds = writing.elapsed().as_secs_f64();
        (0.0, seconds, Some(json!({"mode":"validated_terminal_checkpoint_v1",
            "day":start_day+days,"source":checkpoint.path,"bytes":checkpoint.bytes,
            "sha256":checkpoint.digest.iter().map(|b|format!("{b:02x}")).collect::<String>(),"independent_file":true})))
    } else {
        refresh_export_metadata(&mut world);
        let final_checks = Instant::now();
        let errors = validation_profile.measure(teros_simulation::validation_profile::Phase::Final, || validator.validate(&world))??;
        if !errors.is_empty() { return Err(errors.join("; ")); }
        let validation_seconds = final_checks.elapsed().as_secs_f64();
        let writing = Instant::now();
        save(&world, output)?;
        (validation_seconds, writing.elapsed().as_secs_f64(), None)
    };
    let event_count = array(&world["setting_history"]["events"]).len();
    let profile_models = if opts.contains_key("profile-output") {
        let state = &world["society"];
        let cooperative_v1 = state["frontier"].get("cooperation").is_some();
        let founding = if teros_simulation::residents::cofounding::policy::enabled(state) {
            teros_simulation::residents::cofounding::policy::MODEL
        } else if cooperative_v1 { "cooperative_v1" } else { "legacy" };
        let farming = if teros_simulation::economy::frontier_farming::enabled(state) {
            teros_simulation::economy::frontier_farming::MODEL
        } else { "legacy" };
        let mut models = json!({"cooperative_founding":cooperative_v1,"founding_communities":founding,
            "frontier_farming":farming,"neighborhood_friction":state.get("neighborhoods").is_some(),
            "food_support":state["food_support"]["version"]});
        if teros_simulation::residents::household_planning::enabled(state) {
            models["household_planning"] = json!(teros_simulation::residents::household_planning::MODEL);
        }
        if teros_simulation::residents::recovery_planning::enabled(state) {
            models["recovery_planning"]=json!({"model":teros_simulation::residents::recovery_planning::MODEL,
                "danger_scale":state["frontier"]["recovery_planning"]["danger_scale"]});
        }
        if teros_simulation::residents::food_aid::policy::enabled(&world){
            models["food_aid"]=world["generation_settings"]["food_aid"].clone();
        }
        if teros_simulation::residents::food_aid::requests::policy::enabled(&world){models["food_requests"]=world["generation_settings"]["food_requests"].clone();}
        if teros_simulation::residents::food_aid::stores::policy::enabled(&world){models["store_food_responses"]=world["generation_settings"]["store_food_responses"].clone();}
        models
    } else {Value::Null};
    let reuse_report = if opts.contains_key("profile-output") { validator.report() } else { Value::Null };
    let profile_data=if opts.contains_key("profile-output") {json!({"kind":"teros_rust_pipeline_profile","format_version":1,"start_day":start_day,"end_day":start_day+days,"requested_days":days,"native_total_seconds":0.0,"build_identity":teros_simulation::capabilities::report()["build"],"features":{"pipeline":true,"stages":stage_timings,"functions":function_timings,"callers":caller_timings,"validation":validation_timings},"functions":function_report,"validation":validation_profile.finish(),"validation_reuse":reuse_report,"models":profile_models,"checkpoints":checkpoint_count,"stages":stage_profile.into_iter().map(|(name,(jobs,seconds))|(name.to_owned(),json!({"jobs":jobs,"seconds":seconds}))).collect::<Map<String,Value>>(),"seconds":{"setup":setup,"read_parse":read_seconds,"validate_initial":initial_validation_seconds,"initialize_upgrade":(setup-read_seconds-initial_validation_seconds).max(0.0),"simulate":simulation,"checkpoint_validate":checkpoint_validation_seconds,"checkpoint_write":checkpoint_seconds,"validate_final":validation_seconds,"serialize_write":save_seconds,"teardown":0.0}})} else {Value::Null};
    let mut profile_data = profile_data;
    if !profile_data.is_null() {
        if let Some(publication) = publication { profile_data["publication"] = publication; }
    }
    Ok((profile_data,start_day,days,event_count))
    })??;
    if !profile_data.is_null() {
        profile_data["native_history_storage"] = document.storage_report();
    }
    let teardown = Instant::now();
    drop(document);
    drop(validator);
    let teardown_seconds = teardown.elapsed().as_secs_f64();
    if let Some(profile) = opts.get("profile-output") {
        profile_data["native_total_seconds"] = json!(started.elapsed().as_secs_f64());
        profile_data["seconds"]["teardown"] = json!(teardown_seconds);
        save(&profile_data, profile)?;
    }
    println!(
        "SETTING_ADVANCE_OK day={} events={}",
        start_day + days,
        event_count
    );
    Ok(())
}
fn step(opts: &BTreeMap<String, String>) -> Result<()> {
    reject_unknown(opts, &["input", "output", "jobs"])?;
    let input = required(opts, "input")?;
    let output = required(opts, "output")?;
    if resolved_path(input)? == resolved_path(output)? {
        return Err("Input and output paths must differ".into());
    }
    let jobs = number(opts, "jobs", 1)?;
    if jobs < 1 {
        return Err("Job count must be positive".into());
    }
    let mut document = load_document(input)?;
    document.with_world(|mut world| -> Result<()> {
    let errors = scheduler::validate_checkpoint(&mut world);
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let body_errors = teros_simulation::embodiment::portable_errors(&world["society"]);
    if !body_errors.is_empty() {
        return Err(body_errors.join("; "));
    }
    scheduler::initialize(&mut world)?;
    let mut completed_days = 0;
    for _ in 0..jobs {
        if scheduler::process_job(&mut world)?.is_some() {
            completed_days += 1;
        }
    }
    let errors = scheduler::validate_checkpoint(&mut world);
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let day = i(&world["regional_graph"]["simulation_day"]);
    let pending = world["regional_graph"].get("day_work").cloned();
    refresh_export_metadata(&mut world);
    save(&world, output)?;
    println!(
        "SETTING_STEP_OK {}",
        json!({"jobs":jobs,"completed_days":completed_days,"day":day,"pending_day":pending.as_ref().map(|w|i(&w["day"])),"stage":pending.as_ref().map(|w|i(&w["stage"]))})
    );
    Ok(())
    })?
}
fn enabled_flag(opts: &BTreeMap<String, String>, name: &str) -> Result<bool> {
    match opts.get(name).map(String::as_str) {
        None => Ok(false),
        Some("true") => Ok(true),
        _ => Err(format!("Use --{name} without a value, or =true")),
    }
}
/// Bounded output hashing keeps benchmark trials from retaining a second full
/// JSON world. Hash work is timed per buffered chunk, separate from encoding.
struct BenchmarkDigest {
    hash: Sha256,
    bytes: u64,
    seconds: f64,
}
impl Write for BenchmarkDigest {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let started = Instant::now();
        self.hash.update(bytes);
        self.seconds += started.elapsed().as_secs_f64();
        self.bytes += bytes.len() as u64;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn benchmark(opts: &BTreeMap<String, String>) -> Result<()> {
    reject_unknown(
        opts,
        &[
            "input",
            "output",
            "days",
            "trials",
            "profile-functions",
            "profile-callers",
            "profile-workload",
        ],
    )?;
    let workload_observations = enabled_flag(opts, "profile-workload")?;
    let function_timings = match opts.get("profile-functions").map(String::as_str) {
        None => false,
        Some("true") => true,
        _ => return Err("Use --profile-functions without a value, or =true".into()),
    };
    let caller_timings = enabled_flag(opts, "profile-callers")?;
    if caller_timings && !function_timings {
        return Err("Use --profile-callers with --profile-functions".into());
    }
    let input = required(opts, "input")?;
    let output = required(opts, "output")?;
    if resolved_path(input)? == resolved_path(output)? {
        return Err("Input and output paths must differ".into());
    }
    let days = number(opts, "days", 0)?;
    let trials = number(opts, "trials", 3)?;
    if !(1..=1_000_000).contains(&days) || !(1..=20).contains(&trials) {
        return Err("Use days1..1000000 and trials1..20".into());
    }
    let reading = Instant::now();
    let file = fs::File::open(path(input)).map_err(|e| format!("Read {input}: {e}"))?;
    let (mut source, input_stats) =
        teros_simulation::native_document::NativeDocument::read_hashed(file)
            .map_err(|e| format!("Parse {input}: {e}"))?;
    let read_seconds = input_stats.read_seconds;
    let input_hash_seconds = input_stats.digest_seconds;
    let parse_seconds =
        (reading.elapsed().as_secs_f64() - read_seconds - input_hash_seconds).max(0.0);
    let input_sha256 = input_stats.sha256;
    let input_byte_count = input_stats.bytes;
    let input_buffer_teardown_seconds = 0.0; // streaming buffers are released by read_hashed
    let initial_validation = Instant::now();
    let (start, residents, retained_records) = source.with_world(|world| -> Result<_> {
        if world["regional_graph"].get("day_work").is_some() {
            return Err("Benchmark requires a completed-day export".into());
        }
        let errors = scheduler::validate(world);
        if !errors.is_empty() {
            return Err(errors.join("; "));
        }
        let body_errors = teros_simulation::embodiment::portable_errors(&world["society"]);
        if !body_errors.is_empty() {
            return Err(body_errors.join("; "));
        }
        let start = i(&world["regional_graph"]["simulation_day"]);
        if start + days > 1_000_000 {
            return Err("Benchmark dates exceed the calendar".into());
        }
        let people = world["society"]["people"].as_object();
        Ok((
            start,
            people.map_or(0, |p| p.values().filter(|p| p["alive"] == true).count()),
            people.map_or(0, |p| p.len()),
        ))
    })??;
    let initial_validation_seconds = initial_validation.elapsed().as_secs_f64();
    let mut rows = Vec::new();
    let mut expected_digest = None;
    for trial in 1..=trials {
        let setup = Instant::now();
        let mut document = source.clone();
        let (
            setup,
            functions,
            stage_profile,
            simulate,
            metadata_seconds,
            closing_residents,
            closing_records,
            population_seconds,
            end_day,
            validate_seconds,
            workload,
            opening_workload_seconds,
            closing_workload_seconds,
        ) = document.with_world(|mut world| -> Result<_> {
            let body_errors = teros_simulation::embodiment::portable_errors(&world["society"]);
            if !body_errors.is_empty() {
                return Err(body_errors.join("; "));
            }
            scheduler::initialize(&mut world)?;
            let setup = setup.elapsed().as_secs_f64();
            let (opening_workload, opening_workload_seconds) = if workload_observations {
                let started = Instant::now();
                let snapshot = teros_simulation::workload::report(&world)?;
                (snapshot, started.elapsed().as_secs_f64())
            } else {
                (Value::Null, 0.0)
            };
            let function_profile = if function_timings {
                Some(teros_simulation::profiling::Session::start_with_callers(
                    caller_timings,
                )?)
            } else {
                None
            };
            let sim = Instant::now();
            let mut stage_profile = scheduler::StageProfile::new();
            let mut sequence = scheduler::DaySequence::new(world);
            for _ in 0..days {
                sequence.step(Some(&mut stage_profile))?;
            }
            let simulate = sim.elapsed().as_secs_f64();
            let functions = match function_profile {
                Some(session) => session.finish(),
                None => json!({"enabled":false,"components":{}}),
            };
            let metadata = Instant::now();
            refresh_export_metadata(&mut world);
            let metadata_seconds = metadata.elapsed().as_secs_f64();
            let population = Instant::now();
            // Registry counts include residents outside settlements and retain dead identities.
            let people = world["society"]["people"].as_object();
            let closing_residents =
                people.map_or(0, |m| m.values().filter(|p| p["alive"] == true).count());
            let closing_records = people.map_or(0, |m| m.len());
            let population_seconds = population.elapsed().as_secs_f64();
            let end_day = i(&world["regional_graph"]["simulation_day"]);
            let validation = Instant::now();
            let errors = scheduler::validate(&world);
            if !errors.is_empty() {
                return Err(errors.join("; "));
            }
            let validate_seconds = validation.elapsed().as_secs_f64();
            let (workload, closing_workload_seconds) = if workload_observations {
                let started = Instant::now();
                let closing = teros_simulation::workload::report(&world)?;
                (
                    json!({"enabled":true,"opening":opening_workload,"closing":closing}),
                    started.elapsed().as_secs_f64(),
                )
            } else {
                (json!({"enabled":false}), 0.0)
            };
            Ok((
                setup,
                functions,
                stage_profile,
                simulate,
                metadata_seconds,
                closing_residents,
                closing_records,
                population_seconds,
                end_day,
                validate_seconds,
                workload,
                opening_workload_seconds,
                closing_workload_seconds,
            ))
        })??;
        let serial = Instant::now();
        let mut writer = BufWriter::with_capacity(
            256 * 1024,
            BenchmarkDigest {
                hash: Sha256::new(),
                bytes: 0,
                seconds: 0.0,
            },
        );
        serde_json::to_writer(&mut writer, &document).map_err(|e| e.to_string())?;
        writer.flush().map_err(|e| e.to_string())?;
        let writer = writer.into_inner().map_err(|e| e.to_string())?;
        let serialize_seconds = (serial.elapsed().as_secs_f64() - writer.seconds).max(0.0);
        let hashing = Instant::now();
        let hash = format!("{:x}", writer.hash.finalize());
        let digest_seconds = writer.seconds + hashing.elapsed().as_secs_f64();
        if expected_digest.as_ref().is_some_and(|old| old != &hash) {
            return Err("Benchmark trials produced different world state".into());
        }
        expected_digest = Some(hash.clone());
        let byte_count = writer.bytes;
        let teardown = Instant::now();
        drop(document);
        let teardown_seconds = teardown.elapsed().as_secs_f64();
        let stage_profile: Map<String, Value> = stage_profile
            .into_iter()
            .map(|(name, (jobs, seconds))| {
                (name.to_owned(), json!({"jobs":jobs,"seconds":seconds}))
            })
            .collect();
        let row = json!({"workload":workload,"functions":functions,"start_day":start,"end_day":end_day,"population":{"opening_living":residents,"closing_living":closing_residents,"opening_records":retained_records,"closing_records":closing_records},"stages":stage_profile,"trial":trial,"days":days,"seconds":{"workload_opening":opening_workload_seconds,"workload_closing":closing_workload_seconds,"setup":setup,"simulate":simulate,"validate":validate_seconds,"serialize":serialize_seconds,"digest":digest_seconds,"metadata":metadata_seconds,"population":population_seconds,"teardown":teardown_seconds},"output_bytes":byte_count,"state_sha256":hash});
        println!("SETTING_BENCHMARK_TRIAL {row}");
        rows.push(row);
    }
    let teardown = Instant::now();
    drop(source);
    let source_teardown_seconds = teardown.elapsed().as_secs_f64();
    save(
        &json!({"kind":"teros_rust_benchmark","format_version":1,"start_day":start,"days":days,"opening_residents":residents,"read_parse_seconds":read_seconds+parse_seconds,"input_sha256":input_sha256,"input_bytes":input_byte_count,"build_identity":teros_simulation::capabilities::report()["build"],"seconds":{"read":read_seconds,"parse_normalize":parse_seconds,"input_digest":input_hash_seconds,"input_buffer_teardown":input_buffer_teardown_seconds,"initial_validate":initial_validation_seconds,"source_teardown":source_teardown_seconds},"trials":rows,"build":if cfg!(debug_assertions){"debug"}else{"release"},"crate_version":env!("CARGO_PKG_VERSION"),"input_mode":"streaming_native_history","serialization_mode":"buffered_streaming_digest","digest_timing_scope":"incremental output hash updates plus finalization; encoding excludes measured hash work"}),
        output,
    )?;
    println!("SETTING_BENCHMARK_OK trials={trials} days={days}");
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

use teros_simulation::scheduler::refresh_export_metadata;

#[cfg(test)]
mod terminal_publication_tests {
    use super::*;
    fn directory() -> PathBuf {
        let root=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("build").join(format!(
            "terminal-publication-unit-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(&root).unwrap();root
    }
    #[test]
    fn copied_publication_is_byte_exact_and_independent() {
        let root=directory();let checkpoint=root.join("checkpoint.json");let output=root.join("final.json");
        let receipt=ValidatedCheckpoint::save(&json!({"number":1.0}),&checkpoint).unwrap();
        receipt.publish(output.to_str().unwrap()).unwrap();
        let original=fs::read(&checkpoint).unwrap();assert_eq!(fs::read(&output).unwrap(),original);
        fs::write(&output,b"changed final file").unwrap();assert_eq!(fs::read(&checkpoint).unwrap(),original);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn changed_missing_or_truncated_checkpoint_never_replaces_existing_output() {
        let root=directory();let checkpoint=root.join("checkpoint.json");let output=root.join("final.json");
        let receipt=ValidatedCheckpoint::save(&json!({"number":1.0}),&checkpoint).unwrap();
        let original=fs::read(&checkpoint).unwrap();fs::write(&output,b"keep existing output").unwrap();
        let mut changed=original.clone();let digit=changed.iter().position(|b|*b==b'1').unwrap();changed[digit]=b'2';
        for bytes in [changed,original[..original.len()-1].to_vec()] {
            fs::write(&checkpoint,bytes).unwrap();assert!(receipt.publish(output.to_str().unwrap()).unwrap_err().contains("changed after validation"));
            assert_eq!(fs::read(&output).unwrap(),b"keep existing output");
            assert!(!root.join(format!(".teros-simulation-{}.tmp",std::process::id())).exists());
        }
        fs::remove_file(&checkpoint).unwrap();assert!(receipt.publish(output.to_str().unwrap()).is_err());
        assert_eq!(fs::read(&output).unwrap(),b"keep existing output");fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn partial_write_and_rename_failures_keep_prior_files_and_clean_temporary_output() {
        let root=directory();let output=root.join("final.json");fs::write(&output,b"keep prior").unwrap();
        let failure:Result<()> = publish_atomic(&output,|file|{file.write_all(b"partial").unwrap();Err("injected write failure".into())});
        assert!(failure.is_err());assert_eq!(fs::read(&output).unwrap(),b"keep prior");
        let checkpoint=root.join("checkpoint.json");let receipt=ValidatedCheckpoint::save(&json!({"number":1.0}),&checkpoint).unwrap();
        let blocked=root.join("blocked");fs::create_dir(&blocked).unwrap();assert!(receipt.publish(blocked.to_str().unwrap()).is_err());
        assert!(checkpoint.exists());assert!(!root.join(format!(".teros-simulation-{}.tmp",std::process::id())).exists());
        fs::remove_dir_all(root).unwrap();
    }
}
