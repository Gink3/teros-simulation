use serde_json::{json, Value};
use std::{fs, process::Command};
#[test]
fn optional_internal_timings_preserve_full_state_and_reject_invalid_flags() {
    let dir = std::env::temp_dir().join(format!("teros-function-profile-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let binary = env!("CARGO_BIN_EXE_teros-simulation");
    let input = dir.join("opening.json");
    let result = Command::new(binary)
        .args([
            "generate",
            "--seed=42",
            "--scope=region",
            "--width=8",
            "--height=8",
            "--biome=forest",
            "--settler-parties=4",
            "--founding-households=fixed_four",
            "--founding-spacing=legacy",
            &format!("--output={}", input.display()),
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let original = fs::read(&input).unwrap();
    let run = |name: &str, flags: &[&str]| {
        let output = dir.join(format!("{name}.json"));
        let profile = dir.join(format!("{name}-profile.json"));
        let result = Command::new(binary)
            .current_dir(&dir)
            .args([
                "advance",
                &format!("--input={}", input.display()),
                &format!("--output={}", output.display()),
                &format!("--profile-output={}", profile.display()),
                "--days=30",
            ])
            .args(flags)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        (
            fs::read(output).unwrap(),
            serde_json::from_slice::<Value>(&fs::read(profile).unwrap()).unwrap(),
        )
    };
    let (plain, p) = run("plain", &[]);
    assert_eq!(p["functions"], json!({"enabled":false,"components":{}}));
    assert_eq!(p["models"]["founding_communities"], "cooperative_v1");
    assert_eq!(p["models"]["frontier_farming"], "legacy");
    let (measured, p) = run("measured", &["--profile-functions", "--profile-stages"]);
    assert_eq!(
        measured, plain,
        "Instrumentation changed persisted state/history"
    );
    assert_eq!(p["features"]["functions"], true);
    assert_eq!(
        p["functions"]["components"]["frontier.advance"]["calls"],
        30
    );
    for name in [
        "frontier.choose",
        "frontier.options",
        "frontier.execute",
        "frontier.meal",
        "frontier.patch",
        "history.record",
        "history.archive",
        "residents.remember_decision",
        "residents.members",
        "residents.prepare_decision",
        "residents.food_work",
        "food_support.evidence",
        "food_support.prepare_food",
        "food_support.advance_settlements",
        "food_support.select_sites",
        "food_support.site_lookup",
        "food_support.harvest",
        "food_support.needs_contacts",
        "food_support.food_action",
        "food_support.condition_update",
        "politics.meal",
        "reproduction.meal",
        "connections.advance",
        "government.advance",
    ] {
        assert!(
            p["functions"]["components"][name]["calls"]
                .as_u64()
                .unwrap()
                > 0,
            "missing {name}"
        );
        assert!(
            p["functions"]["components"][name]["seconds"]
                .as_f64()
                .unwrap()
                >= 0.0
        );
    }
    let counters = p["functions"]["counters"].clone();
    assert_eq!(p["functions"]["counters_saturated"], false);
    let count = |name: &str| counters[name].as_u64().unwrap_or(0);
    let quote_outcomes: u64 = counters.as_object().unwrap().iter()
        .filter(|(name, _)| name.starts_with("admission_quote.") && name.as_str() != "admission_quote.attempts")
        .map(|(_, value)| value.as_u64().unwrap()).sum();
    assert!(count("admission_quote.attempts") > 0);
    assert_eq!(count("admission_quote.attempts"), quote_outcomes);
    assert!(count("resident_decision.fresh_records") > 0);
    assert!(count("frontier_choice.evaluations") > 0);
    assert_eq!(
        count("resident_decision.fresh_records"),
        count("resident_decision.accepted_records") + count("resident_decision.declined_records")
    );
    assert_eq!(
        count("action_lease.attempts"),
        count("action_lease.granted")
            + count("action_lease.duplicate_refusals")
            + count("action_lease.capacity_refusals")
            + count("action_lease.invalid_index")
    );
    let (independent, p) = run("functions-only", &["--profile-functions=true"]);
    assert_eq!(independent, plain);
    assert_eq!(p["functions"]["counters"], counters);
    assert_eq!(p["features"]["stages"], false);
    assert_eq!(
        p["functions"]["components"]["frontier.advance"]["calls"],
        30
    );
    for flags in [
        vec!["--profile-functions"],
        vec!["--profile-functions=false", "--profile-output=unused.json"],
    ] {
        let output = dir.join("rejected.json");
        let result = Command::new(binary)
            .current_dir(&dir)
            .args([
                "advance",
                &format!("--input={}", input.display()),
                &format!("--output={}", output.display()),
                "--days=1",
            ])
            .args(flags)
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(!output.exists());
    }
    assert_eq!(original, fs::read(&input).unwrap());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn shared_camp_profiles_identify_active_models_and_registry_cost_without_changing_state() {
    let dir=std::env::temp_dir().join(format!("teros-shared-camp-profile-{}",std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let binary=env!("CARGO_BIN_EXE_teros-simulation");let input=dir.join("opening.json");
    let generated=Command::new(binary).args(["generate","--seed=42","--scope=region","--width=8","--height=8",
        "--biome=forest","--settler-parties=4","--founding-communities=cofounding_v4","--frontier-farming=household_v1",
        &format!("--output={}",input.display())]).output().unwrap();
    assert!(generated.status.success(),"{}",String::from_utf8_lossy(&generated.stderr));
    let original=fs::read(&input).unwrap();let mut outputs=vec![];
    for measured in [false,true] {
        let output=dir.join(format!("world-{measured}.json"));let profile=dir.join(format!("profile-{measured}.json"));
        let mut command=Command::new(binary);
        command.args(["advance",&format!("--input={}",input.display()),"--days=3",
            &format!("--output={}",output.display()),&format!("--profile-output={}",profile.display())]);
        if measured {command.args(["--profile-functions","--profile-callers"]);}
        let result=command.output().unwrap();assert!(result.status.success(),"{}",String::from_utf8_lossy(&result.stderr));
        let p:Value=serde_json::from_slice(&fs::read(profile).unwrap()).unwrap();
        assert_eq!(p["models"]["founding_communities"],"cofounding_v4");
        assert_eq!(p["models"]["frontier_farming"],"household_v1");
        assert_eq!(p["models"]["cooperative_founding"],false,"legacy boolean describes V1 only");
        if measured {
            let load=p["functions"]["components"]["cofounding.registry.load"]["calls"].as_u64().unwrap();
            assert!(load>0);
            assert!(p["functions"]["components"].get("cofounding.registry.copy").is_none(),
                "borrowed decoding must not perform or report a stored JSON copy");
            assert!(!p["functions"]["callers"]["edges"].as_array().unwrap().iter()
                .any(|edge|edge["callee"]=="cofounding.registry.copy"));
            let functions=&p["functions"];let counters=&functions["counters"];
            let decode=functions["components"]["cofounding.registry.decode"]["calls"].as_u64().unwrap();
            let hits=counters["cofounding.registry.scoped_hits"].as_u64().unwrap();
            let stores=counters["cofounding.registry.scoped_stores"].as_u64().unwrap();
            // Every read still validates. Only immutable parsed DATA can avoid
            // another decode, and every such read must be accounted as a hit.
            assert_eq!(functions["components"]["cofounding.registry.validate"]["calls"],load);
            assert_eq!(decode+hits,load);
            assert!(decode>0 && hits>0 && stores>0 && stores<=decode);
            assert!(counters["cofounding.registry.scoped_reused_records"].as_u64().unwrap()>0);
            let callers=&functions["callers"];
            assert_eq!(functions["counters_saturated"],false);
            assert_eq!(callers["dropped_edge_observations"],0);
            assert_eq!(callers["unfinished_scopes"],0);
            for (name,calls) in [("cofounding.registry.load",load),("cofounding.registry.decode",decode),("cofounding.registry.validate",load)] {
                assert_eq!(callers["edges"].as_array().unwrap().iter().filter(|e|e["callee"]==name)
                    .map(|e|e["calls"].as_u64().unwrap()).sum::<u64>(),calls);
                assert!(functions["components"][name]["seconds"].as_f64().unwrap()>=0.0);
            }
            assert!(p["functions"]["counters"]["cofounding.registry.records_examined"].as_u64().unwrap()>0);
        } else {
            assert_eq!(p["functions"],json!({"enabled":false,"components":{}}));
        }
        outputs.push(fs::read(&output).unwrap());
        let validated=Command::new(binary).args(["validate",&format!("--input={}",output.display())]).output().unwrap();
        assert!(validated.status.success(),"{}",String::from_utf8_lossy(&validated.stderr));
    }
    assert_eq!(outputs[0],outputs[1],"registry instrumentation changed complete saved state/history");
    assert_eq!(fs::read(&input).unwrap(),original);
    fs::remove_dir_all(dir).unwrap();
}
