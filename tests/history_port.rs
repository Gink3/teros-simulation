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
