//! Settlement infrastructure is paid once, including across a mid-day resume.
use serde_json::{json, Value};
use std::{fs, process::Command};
use teros_simulation::{projection, residents::works, util::array};

#[test]
fn built_services_control_classification_and_a_vacant_town_loses_them() {
    let mut w = json!({"regional_plan":{"climate":{"landscape":"living_v3"}},
        "society":{"works":{"day":89,"sites":{"s":{"vacant_days":89,"buildings":{}}}}},
        "regional_graph":{"sites":[{"id":"s","kind":"settlement","population":100}]}});
    for (kind, tier) in [
        ("well", "homestead"),
        ("granary", "hamlet"),
        ("workshop", "hamlet"),
        ("market", "village"),
        ("hall", "village"),
        ("warehouse", "town"),
        ("administration", "city"),
    ] {
        w["society"]["works"]["sites"]["s"]["buildings"][kind] = json!({"status":"complete"});
        assert_eq!(
            works::tier(&w["society"], &w["regional_graph"]["sites"][0]),
            tier
        );
    }
    w["regional_graph"]["sites"][0]["population"] = json!(0);
    works::advance(&mut w, 90).unwrap();
    assert!(!works::has(&w["society"], "s", "administration"));
    assert!(works::has(&w["society"], "s", "warehouse"));
    assert_eq!(
        works::tier(&w["society"], &w["regional_graph"]["sites"][0]),
        "abandoned"
    );
    let frozen = w.clone();
    works::advance(&mut w, 90).unwrap();
    assert_eq!(w, frozen);
}

#[test]
fn construction_resume_utility_and_export() {
    let dir = format!("build/works-{}", std::process::id());
    fs::create_dir_all(&dir).unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args(args)
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{args:?} {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run(&[
        "generate",
        "--landscape=living_v3",
        "--scope=region",
        "--width=8",
        "--height=8",
        "--width-km=128",
        "--biome=tundra",
        "--seed=42",
        "--settler-parties=4",
        "--output=start.json",
    ]);
    run(&[
        "advance",
        "--input=start.json",
        "--days=150",
        "--output=early.json",
    ]);
    run(&[
        "advance",
        "--input=early.json",
        "--days=70",
        "--output=direct.json",
    ]);
    run(&[
        "step",
        "--input=early.json",
        "--jobs=12",
        "--output=partial.json",
    ]);
    run(&["validate", "--input=partial.json"]);
    run(&[
        "advance",
        "--input=partial.json",
        "--days=70",
        "--output=resumed.json",
    ]);
    run(&["validate", "--input=resumed.json"]);
    let read = |name: &str| fs::read(format!("{dir}/{name}.json")).unwrap();
    assert!(read("direct") == read("resumed"));
    let mut world: Value = serde_json::from_slice(&read("direct")).unwrap();
    let site = "settlement/7/3";
    for k in ["well", "canal", "granary", "barn"] {
        assert!(works::has(&world["society"], site, k));
    }
    let bundle = projection::export(&world, site, false).unwrap();
    let town = &bundle["census"]["development"];
    assert!(town["irrigation"]["withdrawn"].as_i64().unwrap() > 0);
    assert!(town["preservation"]["slots"].as_i64().unwrap() > 0);
    assert!(bundle["census"]["livestock"]["health"].is_number());
    assert!(array(&bundle["buildings"])
        .iter()
        .any(|b| b["building"] == "works_barn" && b["stage"] == "complete"));
    let journal = projection::community_history(&world, site).unwrap();
    assert!(array(&journal["events"])
        .iter()
        .any(|e| e["kind"] == "works_completed" && e["facility"] == "barn"));
    assert!(works::errors(&world).is_empty());
    world["society"]["works"]["sites"][site]["buildings"]["barn"]["slot"] = json!(1);
    assert!(!works::errors(&world).is_empty());
}
