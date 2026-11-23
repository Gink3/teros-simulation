use serde_json::{json, Value};
use teros_simulation::{chronicle, codec, history, replay};
fn world() -> Value {
    json!({"kind":"teros_setting_export","regional_plan":{"version":1,"generator_version":2,"profile_id":"test","seed":42,"chunk_grid":[2,2],"dimensions":[256,256]},"regional_graph":{"world":"test/42","simulation_day":0,"sites":[],"roads":[],"factions":[],"groups":[]},"society":{"people":{},"sites":{},"groups":{},"decisions":{}}})
}
#[test]
fn portable_blocks_reject_corruption() {
    let rows = vec![json!({"day":0,"name":"Ada Ålder","n":1.0})];
    let mut block = codec::pack(&rows).unwrap();
    assert_eq!(
        codec::decode(&block, 32).unwrap(),
        vec![json!({"day":0,"name":"Ada Ålder","n":1})]
    );
    block["payload_sha256"] = json!("broken");
    assert!(codec::decode(&block, 32).is_err());
}
#[test]
fn causal_archive_survives_diagnostic_eviction() {
    let mut w = world();
    history::record(
        &mut w,
        "decision",
        "work",
        "town",
        json!({"action_id":"a","decision":{"id":"a","actor_id":"p","actor_name":"Ada","group_id":"town","group_name":"Town","day":0,"action":"build","accepted":true}}),
        0,
        "weighted_choice",
        json!([]),
    );
    history::record(
        &mut w,
        "development",
        "shelter_completed",
        "town",
        json!({"action_id":"a"}),
        0,
        "history/1",
        json!([]),
    );
    for day in 1..=2100 {
        history::record(
            &mut w,
            "diagnostic",
            "sample",
            "town",
            json!({}),
            day,
            "calendar",
            json!([]),
        );
    }
    let rows = chronicle::rows(&w["setting_history"]).unwrap();
    assert!(rows.iter().any(|r| r["id"] == 1));
    assert!(rows.iter().any(|r| r["id"] == 2));
    assert_eq!(
        w["setting_history"]["events"].as_array().unwrap().len(),
        2048
    );
    assert_eq!(w["setting_history"]["chronicle"]["through_sequence"], 2102);
}
#[test]
fn causal_siblings_and_missing_ancestors_keep_ordered_named_evidence() {
    let scenario = || {
        let mut w = world();
        for (domain, kind, data, cause) in [
            (
                "decision",
                "work",
                json!({"action_id":"a","decision":{"id":"a","actor_id":"p","actor_name":"Ada Ålder","day":0,"action":"build","accepted":true}}),
                "weighted_choice",
            ),
            (
                "diagnostic",
                "preparation",
                json!({"action_id":"a","decision_id":"a"}),
                "work",
            ),
            ("diagnostic", "prerequisite", json!({}), "history/999"),
            (
                "government",
                "charter",
                json!({"action_id":"a","decision_id":"a"}),
                "history/3",
            ),
            (
                "control",
                "confirmed",
                json!({"action_id":"a","decision_id":"a"}),
                "history/4",
            ),
        ] {
            history::record(&mut w, domain, kind, "town", data, 0, cause, json!([]));
        }
        w
    };
    let w = scenario();
    // Independent retention calls use independent temporary lookup seeds.
    assert_eq!(w, scenario());
    let reloaded: Value = serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();
    let rows = reloaded["setting_history"]["chronicle"]["tail"]
        .as_array()
        .unwrap();
    assert_eq!(
        rows.iter()
            .map(|r| r["id"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        vec![2, 3, 4, 5]
    );
    for id in [2, 4, 5] {
        let row = rows.iter().find(|r| r["id"] == id).unwrap();
        assert_eq!(
            row["data"]["archive_evidence"]["decisions"]["a"]["actor_name"],
            "Ada Ålder"
        );
    }
    assert_eq!(
        rows[1]["data"]["archive_evidence"]["unresolved"],
        json!(["history/999"])
    );
    assert!(history::validate(&reloaded["setting_history"], 0).is_empty());
}
#[test]
fn sealed_major_archive_has_valid_count_and_indices() {
    let mut w = world();
    for day in 0..130 {
        history::record(
            &mut w,
            "population",
            "birth",
            "town",
            json!({"mother_id":"p","mother_name":"Ada","quantity":1}),
            day,
            "recorded pregnancy",
            json!([]),
        );
    }
    let h = &w["setting_history"];
    assert_eq!(h["chronicle"]["blocks"].as_array().unwrap().len(), 2);
    assert_eq!(h["chronicle"]["tail"].as_array().unwrap().len(), 2);
    assert_eq!(h["chronicle"]["count"], 130);
    assert_eq!(chronicle::rows(h).unwrap().len(), 130);
}
#[test]
fn exact_observations_resume_across_blocks_and_json() {
    let mut w = world();
    for day in 0..45 {
        w["regional_graph"]["simulation_day"] = json!(day);
        history::sample(&mut w, day);
    }
    let reloaded: Value = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
    let h = &reloaded["setting_history"];
    assert!(replay::binding_errors(h, "test/42", &w["regional_plan"]).is_empty());
    for day in [0, 1, 31, 32, 44] {
        assert_eq!(
            replay::at_day(h, "test/42", day).unwrap().unwrap()["snapshot"]["day"],
            day
        );
    }
    assert!(replay::at_day(h, "test/42", 100).unwrap().is_none());
}
#[test]
fn sparse_chart_keeps_opening_and_last_month() {
    let mut w = world();
    for day in 0..550 {
        history::sample(&mut w, day);
    }
    let rows = w["setting_history"]["snapshots"].as_array().unwrap();
    assert_eq!(rows.len(), 512);
    assert_eq!(rows[0]["day"], 0);
    for day in 518..550 {
        assert!(rows.iter().any(|r| r["day"] == day));
    }
}
#[test]
fn replay_delta_rejects_missing_paths() {
    let mut state = json!({"a":{"b":1}});
    let next = json!({"a":{"c":2},"v":[1,2]});
    let ops = replay::delta(&state, &next);
    replay::apply_delta(&mut state, &json!(ops)).unwrap();
    assert_eq!(state, next);
    assert!(replay::apply_delta(&mut state, &json!([{"path":["missing","a"],"value":3}])).is_err());
}

#[test]
fn imported_replay_rejects_corrupt_blocks_indices_and_saved_bases() {
    let mut w = world();
    for day in 0..35 {
        history::sample(&mut w, day);
    }
    let h = w["setting_history"].clone();
    assert!(history::validate(&h, 34 * teros_simulation::DAY).is_empty());
    for (label, path, value) in [
        (
            "index",
            vec!["replay", "streams", "test/42", "index", "0"],
            json!(1),
        ),
        (
            "checksum",
            vec![
                "replay",
                "streams",
                "test/42",
                "blocks",
                "0",
                "payload_sha256",
            ],
            json!("corrupt"),
        ),
        (
            "active tail size",
            vec!["replay", "streams", "test/42", "tail_bytes"],
            json!(
                h["replay"]["streams"]["test/42"]["tail_bytes"]
                    .as_i64()
                    .unwrap()
                    + 1
            ),
        ),
        (
            "saved base",
            vec![
                "replay",
                "streams",
                "test/42",
                "last_frame",
                "snapshot",
                "population",
            ],
            json!(999),
        ),
    ] {
        let mut broken = h.clone();
        let mut target = &mut broken;
        for key in path {
            target = if let Ok(index) = key.parse::<usize>() {
                if target.is_array() {
                    &mut target[index]
                } else {
                    &mut target[key]
                }
            } else {
                &mut target[key]
            };
        }
        *target = value;
        assert!(
            !history::validate(&broken, 34 * teros_simulation::DAY).is_empty(),
            "{label}"
        );
    }
}

#[test]
fn decision_causes_keep_full_supported_ids_without_expanding_free_text_limits() {
    let mut row = json!({"id":1,"at":0,"domain":"population","kind":"conception","subject":"mother","cause":"","location":[],"data":{}});
    row["cause"] = json!(format!("decision/{}", "x".repeat(256)));
    assert!(history::valid_event(&row, 0, 1));
    let reloaded: Value = serde_json::from_str(&row.to_string()).unwrap();
    assert_eq!(row, reloaded);
    for cause in [
        "x".repeat(129),
        format!("decision/{}", "x".repeat(257)),
        "decision/".into(),
    ] {
        row["cause"] = json!(cause);
        assert!(!history::valid_event(&row, 0, 1));
    }
    row["cause"] = json!("x".repeat(128));
    assert!(history::valid_event(&row, 0, 1));
}

fn food_world() -> Value {
    let mut w = world();
    w["regional_graph"]["sites"] = json!([
        {"id":"settlement/1/2","kind":"settlement","population":3,"chunk":[0,0],"forage_rate":20,"food_ecology":{"area_km2":50}},
        {"id":"other","kind":"settlement","population":1,"chunk":[1,0],"forage_rate":5},
        {"id":"empty","kind":"settlement","population":0,"chunk":[0,1],"forage_rate":0},
        {"id":"resource","kind":"resource","chunk":[1,1]}]);
    w["regional_graph"]["groups"] =
        json!([{"id":"travelers","location":"settlement/1/2","population":1}]);
    w["society"]["food_support"] = json!({"version":2,"started_day":0,"sites":{
        "settlement/1/2":{"imports":[[0,4],[100,8],[300,12]],"farm":[[0,8],[100,12],[300,16]],"exports":[[0,2]],"returns":[[0,1]],"losses":[[100,1]],"spoiled":7}}});
    w["society"]["frontier"] =
        json!({"parties":{"settlement/1/2":{"household_members":["adult"]}}});
    w["society"]["people"] = json!({
        "adult":{"alive":true,"location":"settlement/1/2","born_day":-5840,"weights":{"work":100,"wait":0}},
        "visitor":{"alive":true,"location":"settlement/1/2","born_day":-7300,"weights":{"work":60,"wait":40}},
        "child":{"alive":true,"location":"settlement/1/2","born_day":0,"weights":{"work":100,"wait":0}},
        "dead":{"alive":false,"location":"settlement/1/2","born_day":-7300,"weights":{"work":100,"wait":0}},
        "elsewhere":{"alive":true,"location":"other","born_day":-7300,"weights":{"work":100,"wait":0}},
        "traveler":{"alive":true,"location":"travelers","born_day":-7300,"weights":{"work":100,"wait":0}},
        "no-address":{"alive":true,"born_day":-7300,"weights":{"work":100,"wait":0}}});
    w
}

fn check_food_sample(w: &mut Value, day: i64) -> Value {
    let mut expected = serde_json::Map::new();
    for site in w["regional_graph"]["sites"].as_array().unwrap() {
        if site["kind"] == "settlement" {
            expected.insert(
                site["id"].as_str().unwrap().to_owned(),
                teros_simulation::economy::food_support::snapshot(&w["society"], site, day),
            );
        }
    }
    w["regional_graph"]["simulation_day"] = json!(day);
    let row = history::sample(w, day);
    for (id, food) in expected {
        assert_eq!(
            row["regional_sites"][&id]["food_support"], food,
            "{id} {day}"
        );
    }
    assert!(w["rust_execution"].get("error").is_none());
    row
}

#[test]
fn food_samples_keep_complete_physical_rosters_and_exact_site_observations() {
    for version in [1, 2] {
        let mut w = food_world();
        w["society"]["food_support"]["version"] = json!(version);
        for day in [0, 90, 359, 360, 400] {
            let profile = teros_simulation::profiling::Session::start().unwrap();
            let row = check_food_sample(&mut w, day);
            let profile = profile.finish();
            assert_eq!(profile["components"]["history.sample"]["calls"], 1);
            assert_eq!(
                profile["components"]["history.index_food_people"]["calls"],
                1
            );
            assert_eq!(profile["components"]["food_support.evidence"]["calls"], 6);
            let food = &row["regional_sites"]["settlement/1/2"]["food_support"];
            assert_eq!(food["adults"], 2); // The visitor counts; the traveler does not.
            assert_eq!(food["labor_milli"], 1600);
            assert_eq!(food["spoiled_total"], 7);
            assert_eq!(food["area_km2"], 50);
            assert_eq!(row["regional_sites"]["other"]["food_support"]["adults"], 1);
            assert_eq!(row["regional_sites"]["empty"]["food_support"]["adults"], 0);
            w = serde_json::from_str(&w.to_string()).unwrap();
        }
        // Each duplicate graph row still observes its own site properties;
        // the final row for an ID retains the original last-write behavior.
        let mut duplicate = w["regional_graph"]["sites"][0].clone();
        duplicate["forage_rate"] = json!(99);
        w["regional_graph"]["sites"]
            .as_array_mut()
            .unwrap()
            .push(duplicate);
        let row = check_food_sample(&mut w, 401);
        assert_eq!(
            row["regional_sites"]["settlement/1/2"]["food_support"]["renewal"],
            99
        );
    }
}

#[test]
fn food_sample_indices_rebuild_after_moves_births_deaths_and_model_changes() {
    let mut w = food_world();
    check_food_sample(&mut w, 0);
    w["society"]["people"]["visitor"]["location"] = json!("other");
    w["society"]["people"]["adult"]["alive"] = json!(false);
    w["society"]["people"]["arriving-adult"] = json!({"alive":true,"location":"settlement/1/2","born_day":-7300,"weights":{"work":80,"wait":20}});
    w["society"]["people"]["newborn"] = json!({"alive":true,"location":"settlement/1/2","born_day":1,"weights":{"work":100,"wait":0}});
    let row = check_food_sample(&mut w, 1);
    assert_eq!(
        row["regional_sites"]["settlement/1/2"]["food_support"]["labor_milli"],
        800
    );
    assert_eq!(row["regional_sites"]["other"]["food_support"]["adults"], 2);
    w["society"]["people"] = json!({});
    check_food_sample(&mut w, 2);
    w["society"].as_object_mut().unwrap().remove("food_support");
    let profile = teros_simulation::profiling::Session::start().unwrap();
    let row = history::sample(&mut w, 3);
    let profile = profile.finish();
    assert!(profile["components"]
        .get("history.index_food_people")
        .is_none());
    assert!(row["regional_sites"]["settlement/1/2"]
        .get("food_support")
        .is_none());
    w["society"]["food_support"] = json!({"version":2,"started_day":3,"sites":{}});
    w["regional_graph"]["sites"] = json!([]);
    let profile = teros_simulation::profiling::Session::start().unwrap();
    history::sample(&mut w, 4);
    assert!(profile.finish()["components"]
        .get("history.index_food_people")
        .is_none());
}

#[test]
fn archived_replay_rows_are_checked_after_integrity_verified_repacking() {
    let mut w = world();
    for day in 0..35 {
        history::sample(&mut w, day);
    }
    let history = &w["setting_history"];
    let block = &history["replay"]["streams"]["test/42"]["blocks"][0];
    let rows = codec::decode(block, 32).unwrap();
    assert!(replay::validate(history, 34 * teros_simulation::DAY).is_empty());
    for (case, expected) in [
        ("chain", "Broken replay delta chain"),
        ("census", "Invalid replay census or atlas"),
    ] {
        let mut changed = rows.clone();
        if case == "chain" {
            changed[1]["base_day"] = json!(-1);
        } else {
            changed[0]["keyframe"]["snapshot"]["day"] = json!(999);
        }
        let mut repacked = codec::pack(&changed).unwrap();
        repacked["days"] = block["days"].clone();
        // The payload is intact and decodes successfully: only its historical
        // meaning is invalid, so row/chain validation must still reject it.
        assert!(codec::decode(&repacked, 32).is_ok());
        let mut broken = history.clone();
        broken["replay"]["streams"]["test/42"]["blocks"][0] = repacked;
        let errors = replay::validate(&broken, 34 * teros_simulation::DAY);
        assert!(
            errors.iter().any(|error| error == expected),
            "{case}: {errors:?}"
        );
    }
}

#[test]
fn saved_fractional_receipts_preserve_bits_and_chronicle_tail_size() {
    // Actual mature-world farming temperature: the default fast JSON parser
    // rounded this to 20.64925, losing ten bytes from the archived receipt.
    let temperature = 20.649250000000002_f64;
    let mut w = world();
    history::record(
        &mut w,
        "decision",
        "work",
        "town",
        json!({"action_id":"a","decision":{"id":"a","actor_id":"p",
            "actor_name":"Ada","group_id":"town","group_name":"Town",
            "day":0,"action":"build","accepted":true,
            "cofounding_context":{"frontier_farm":{"climate":{"temperature":temperature}}}}}),
        0,
        "weighted_choice",
        json!([]),
    );
    history::record(
        &mut w,
        "development",
        "shelter_completed",
        "town",
        json!({"action_id":"a"}),
        0,
        "history/1",
        json!([]),
    );
    assert!(history::validate(&w["setting_history"], 0).is_empty());
    let saved = serde_json::to_vec(&w).unwrap();
    let reloaded: Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(
        w, reloaded,
        "save/load must preserve fractional decision evidence"
    );
    assert!(history::validate(&reloaded["setting_history"], 0).is_empty());
    assert_eq!(serde_json::to_vec(&reloaded).unwrap(), saved);
    let block = codec::pack(&[json!({"temperature":temperature})]).unwrap();
    assert_eq!(
        codec::decode(&block, 1).unwrap(),
        vec![json!({"temperature":temperature})]
    );
}
