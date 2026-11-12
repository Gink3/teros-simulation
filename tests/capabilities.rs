#[path = "../build_support.rs"]
mod build_support;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);
struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "teros-capabilities-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn report(binary: &Path, cwd: &Path) -> Value {
    let output = Command::new(binary)
        .arg("capabilities")
        .current_dir(cwd)
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output);
    assert!(output.stderr.is_empty());
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn report_identifies_current_build_inputs_and_explicit_feature_limits() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let result = report(Path::new(env!("CARGO_BIN_EXE_teros-simulation")), root);
    let (hash, count) = build_support::source_identity(root).unwrap();
    assert_eq!(result["kind"], "teros_simulation_capabilities");
    assert_eq!(result["format_version"], 1);
    assert_eq!(result["protocols"]["function_callers"], 1);
    assert_eq!(result["build"]["source_sha256"], hash);
    assert_eq!(result["build"]["source_file_count"], count);
    assert_eq!(hash.len(), 64);
    assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(result["package_version"], env!("CARGO_PKG_VERSION"));
    for field in ["profile", "target", "rustc"] {
        assert!(!result["build"][field].as_str().unwrap().is_empty());
    }
    assert_eq!(result["magic"]["latent_potential"], true);
    assert_eq!(result["magic"]["awakening"], false);
    assert_eq!(result["magic"]["spell_casting"], false);
    assert_eq!(
        result["compatibility"]["all_godot_exports_supported"],
        false
    );
    assert_eq!(result["compatibility"]["validate_each_world"], true);
    assert!(result["optional_features"]
        .as_array()
        .unwrap()
        .contains(&Value::from("established_catchments_v1")));
}

#[test]
fn copied_binary_reports_without_checkout_world_or_filesystem_side_effects() {
    let dir = Directory::new();
    let original = Path::new(env!("CARGO_BIN_EXE_teros-simulation"));
    let expected = report(original, &dir.0);
    let copy = dir.0.join("standalone");
    fs::copy(original, &copy).unwrap();
    assert_eq!(report(&copy, &dir.0), expected);
    assert_eq!(report(&copy, &dir.0), expected);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn capabilities_rejects_options_without_overwriting_files() {
    let dir = Directory::new();
    let sentinel = dir.0.join("saved.json");
    fs::write(&sentinel, "existing world").unwrap();
    for key in ["output", "input", "unknown"] {
        let output = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args(["capabilities", &format!("--{key}={}", sentinel.display())])
            .current_dir(&dir.0)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("Unknown option"));
        assert_eq!(fs::read_to_string(&sentinel).unwrap(), "existing world");
    }
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

fn fixture(root: &Path, reverse: bool) {
    fs::create_dir_all(root.join("src/domain")).unwrap();
    fs::create_dir_all(root.join("data/rules")).unwrap();
    let mut entries = vec![
        ("Cargo.toml", "manifest"),
        ("Cargo.lock", "lock"),
        ("build.rs", "build"),
        ("build_support.rs", "helper"),
        ("src/main.rs", "main"),
        ("src/domain/mod.rs", "domain"),
        ("data/rules/default.json", "{}"),
    ];
    if reverse {
        entries.reverse();
    }
    for (path, content) in entries {
        fs::write(root.join(path), content).unwrap();
    }
}

#[test]
fn source_identity_tracks_execution_inputs_and_ignores_documentation_and_artifacts() {
    let a = Directory::new();
    let b = Directory::new();
    fixture(&a.0, false);
    fixture(&b.0, true);
    let baseline = build_support::source_identity(&a.0).unwrap();
    assert_eq!(baseline, build_support::source_identity(&b.0).unwrap());
    for path in [
        "README.md",
        "src/notes.md",
        "tests/example.rs",
        "target/output",
        "build/run.json",
    ] {
        fs::create_dir_all(a.0.join(path).parent().unwrap()).unwrap();
        fs::write(a.0.join(path), "not an execution input").unwrap();
    }
    assert_eq!(baseline, build_support::source_identity(&a.0).unwrap());
    for path in [
        "Cargo.toml",
        "Cargo.lock",
        "build.rs",
        "build_support.rs",
        "src/main.rs",
        "src/domain/mod.rs",
        "data/rules/default.json",
    ] {
        let original = fs::read(a.0.join(path)).unwrap();
        fs::write(a.0.join(path), "changed").unwrap();
        assert_ne!(
            baseline.0,
            build_support::source_identity(&a.0).unwrap().0,
            "{path}"
        );
        fs::write(a.0.join(path), original).unwrap();
    }
    fs::rename(
        a.0.join("src/domain/mod.rs"),
        a.0.join("src/domain/renamed.rs"),
    )
    .unwrap();
    assert_ne!(baseline.0, build_support::source_identity(&a.0).unwrap().0);
    fs::write(b.0.join("src/new.rs"), "new input").unwrap();
    let added = build_support::source_identity(&b.0).unwrap();
    assert_ne!(baseline.0, added.0);
    assert_eq!(added.1, baseline.1 + 1);
    fs::remove_file(b.0.join("src/new.rs")).unwrap();
    assert_eq!(baseline, build_support::source_identity(&b.0).unwrap());
}

#[cfg(unix)]
#[test]
fn source_identity_rejects_external_symlink_inputs() {
    let dir = Directory::new();
    fixture(&dir.0, false);
    std::os::unix::fs::symlink("../Cargo.toml", dir.0.join("src/linked.rs")).unwrap();
    assert!(build_support::source_identity(&dir.0).is_err());
    fs::remove_file(dir.0.join("src/linked.rs")).unwrap();
    fs::remove_file(dir.0.join("Cargo.toml")).unwrap();
    std::os::unix::fs::symlink("Cargo.lock", dir.0.join("Cargo.toml")).unwrap();
    assert!(build_support::source_identity(&dir.0).is_err());
    fs::remove_file(dir.0.join("Cargo.toml")).unwrap();
    fs::write(dir.0.join("Cargo.toml"), "manifest").unwrap();
    fs::rename(dir.0.join("data"), dir.0.join("actual-data")).unwrap();
    std::os::unix::fs::symlink("actual-data", dir.0.join("data")).unwrap();
    assert!(build_support::source_identity(&dir.0).is_err());
}
