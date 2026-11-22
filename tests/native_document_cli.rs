use flate2::read::GzDecoder;
use serde_json::Value;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};
use teros_simulation::{codec, scheduler, util};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("build/native-document-tests")
            .join(format!(
                "{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
    fn run(&self, args: &[String]) -> Output {
        let out = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        out
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}
fn fixture() -> Value {
    let mut raw = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/world-forest-16-30.json.gz").as_slice())
        .read_to_end(&mut raw)
        .unwrap();
    let mut world = serde_json::from_slice::<Value>(&raw).unwrap()["after"].clone();
    util::canonicalize_in_place(&mut world);
    world
}
fn refresh(world: &mut Value) {
    world["simulated_through_day"] = world["regional_graph"]["simulation_day"].clone();
    if world.get("regional_wildlife").is_some() {
        world["regional_wildlife_version"] = Value::from(1);
    }
}
fn saved(world: &Value) -> Vec<u8> {
    let mut bytes = serde_json::to_vec(world).unwrap();
    bytes.push(b'\n');
    bytes
}
fn equal(actual: &[u8], expected: &[u8]) {
    assert!(
        actual == expected,
        "Complete export differs: {} vs {}",
        codec::digest(actual),
        codec::digest(expected)
    );
}
fn option(name: &str, path: &Path) -> String {
    format!("--{name}={}", path.display())
}
#[test]
fn cli_full_partial_live_and_checkpoint_exports_match_ordinary_public_jobs() {
    let dir = Directory::new();
    let opening = fixture();
    let input = dir.file("input.json");
    let original = serde_json::to_vec(&opening).unwrap();
    fs::write(&input, &original).unwrap();
    let output = dir.file("final.json");
    let profile = dir.file("profile.json");
    let checkpoints = dir.file("checkpoints");
    let out = dir.run(&[
        "advance".into(),
        option("input", &input),
        option("output", &output),
        "--days=2".into(),
        "--live".into(),
        option("profile-output", &profile),
        option("checkpoint-directory", &checkpoints),
        "--checkpoint-interval=1".into(),
    ]);
    let mut plain = opening.clone();
    scheduler::initialize(&mut plain).unwrap();
    let mut samples = vec![format!(
        "SETTING_ADVANCE_SAMPLE {}",
        plain["setting_history"]["snapshots"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
    )];
    for _ in 0..2 {
        let row = scheduler::process_day(&mut plain).unwrap();
        samples.push(format!("SETTING_ADVANCE_SAMPLE {row}"));
        refresh(&mut plain);
        let day = util::i(&plain["regional_graph"]["simulation_day"]);
        equal(
            &fs::read(checkpoints.join(format!("day-{day:010}.json"))).unwrap(),
            &saved(&plain),
        );
    }
    let actual: Vec<_> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .filter(|line| line.starts_with("SETTING_ADVANCE_SAMPLE "))
        .map(str::to_owned)
        .collect();
    assert!(
        actual == samples,
        "Live samples differ from recorded/opening and ordinary samples"
    );
    equal(&fs::read(&output).unwrap(), &saved(&plain));
    assert!(scheduler::validate(&plain).is_empty());
    let report: Value = serde_json::from_slice(&fs::read(&profile).unwrap()).unwrap();
    assert_eq!(
        report["native_history_storage"]["cold_rows"],
        plain["setting_history"]["snapshots"]
            .as_array()
            .unwrap()
            .len()
            - 1
    );
    assert!(
        report["native_history_storage"]["compressed_bytes"]
            .as_u64()
            .unwrap()
            > 0
    );
    dir.run(&["validate".into(), option("input", &output)]);
    let partial = dir.file("partial.json");
    dir.run(&[
        "step".into(),
        option("input", &input),
        option("output", &partial),
        "--jobs=7".into(),
    ]);
    let mut plain = opening;
    scheduler::initialize(&mut plain).unwrap();
    for _ in 0..7 {
        scheduler::process_job(&mut plain).unwrap();
    }
    refresh(&mut plain);
    equal(&fs::read(&partial).unwrap(), &saved(&plain));
    assert!(plain["regional_graph"].get("day_work").is_some());
    util::canonicalize_in_place(&mut plain);
    scheduler::initialize(&mut plain).unwrap();
    scheduler::process_day(&mut plain).unwrap();
    refresh(&mut plain);
    let resumed = dir.file("resumed.json");
    dir.run(&[
        "advance".into(),
        option("input", &partial),
        option("output", &resumed),
        "--days=1".into(),
    ]);
    equal(&fs::read(resumed).unwrap(), &saved(&plain));
    equal(&fs::read(input).unwrap(), &original);
}
#[test]
fn benchmark_clones_complete_owners_and_stream_hashes_match_ordinary_serialization() {
    let dir = Directory::new();
    let mut plain = fixture();
    let input = dir.file("input.json");
    let original = serde_json::to_vec(&plain).unwrap();
    fs::write(&input, &original).unwrap();
    scheduler::initialize(&mut plain).unwrap();
    scheduler::process_day(&mut plain).unwrap();
    refresh(&mut plain);
    let expected = serde_json::to_vec(&plain).unwrap();
    let output = dir.file("benchmark.json");
    dir.run(&[
        "benchmark".into(),
        option("input", &input),
        option("output", &output),
        "--days=1".into(),
        "--trials=2".into(),
        "--profile-functions".into(),
        "--profile-callers".into(),
        "--profile-workload".into(),
    ]);
    let report: Value = serde_json::from_slice(&fs::read(output).unwrap()).unwrap();
    assert_eq!(report["input_sha256"], codec::digest(&original));
    assert_eq!(report["input_bytes"], original.len());
    assert_eq!(report["input_mode"], "streaming_native_history");
    assert_eq!(report["serialization_mode"], "buffered_streaming_digest");
    assert_eq!(report["trials"].as_array().unwrap().len(), 2);
    for row in report["trials"].as_array().unwrap() {
        assert_eq!(row["state_sha256"], codec::digest(&expected));
        assert_eq!(row["output_bytes"], expected.len());
        assert_eq!(
            row["population"]["closing_records"],
            plain["society"]["people"].as_object().unwrap().len()
        );
        assert!(row["seconds"]["digest"].as_f64().unwrap() >= 0.0);
    }
    equal(&fs::read(input).unwrap(), &original);
}
