mod common;
use serde_json::{json, Value};
use std::io::Read;
use teros_simulation::{
    residents::{self, learned_values as learned, politics, social_learning as social},
    scheduler, util,
};
fn opening() -> Value {
    let mut text = String::new();
    flate2::read::GzDecoder::new(&include_bytes!("fixtures/world-forest-16-30.json.gz")[..])
        .read_to_string(&mut text)
        .unwrap();
    let mut row: Value = serde_json::from_str(&text).unwrap();
    util::canonicalize_in_place(&mut row);
    row["before"].clone()
}
fn setup() -> (Value, String, String) {
    let mut w = opening();
    learned::enable(&mut w).unwrap();
    social::enable(&mut w).unwrap();
    let learner = "person/founder/0/2".to_string();
    let teacher = "person/founder/0/0".to_string();
    for axis in w["society"]["people"][&teacher]["politics"]["learned"]["axes"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        axis["importance"] = json!(0);
    }
    w["society"]["people"][&teacher]["politics"]["learned"]["axes"]["force"] =
        json!({"position":8500,"importance":10000,"conviction":5000,"remainder":0});
    w["society"]["people"][&teacher]["weights"]["teach_values"] = json!(100);
    w["society"]["people"][&teacher]["weights"]["wait"] = json!(0);
    w["society"]["people"][&learner]["weights"]["learn_values"] = json!(100);
    w["society"]["people"][&learner]["weights"]["wait"] = json!(0);
    (w, teacher, learner)
}
fn talk(w: &mut Value, teacher: &str, learner: &str, day: i64) -> Value {
    w["regional_graph"]["simulation_day"] = json!(day - 1);
    let p = social::propose(w, teacher, learner, day).unwrap();
    assert_eq!(p["kind"], "political_conversation");
    social::commit(w, &p).unwrap()
}
fn validate(w: &Value, day: i64) {
    assert!(
        learned::errors(&w["society"], day).is_empty(),
        "{:?}",
        learned::errors(&w["society"], day)
    );
    assert!(
        learned::world_errors(w).is_empty(),
        "{:?}",
        learned::world_errors(w)
    );
}
#[test]
fn social_activation_is_explicit_idempotent_and_does_not_assign_unknown_values() {
    let mut w = opening();
    let same = w.clone();
    assert!(social::enable(&mut w).is_err());
    assert_eq!(w, same);
    learned::enable(&mut w).unwrap();
    let before = w["society"]["people"].clone();
    let history = w["setting_history"].clone();
    social::enable(&mut w).unwrap();
    assert_eq!(w["society"]["people"], before);
    assert_eq!(w["setting_history"], history);
    let mut orphan = opening();
    orphan["society"]["politics"]["social_learning"] =
        w["society"]["politics"]["social_learning"].clone();
    assert!(!politics::errors(&orphan["society"], 0).is_empty());
    let same = w.clone();
    social::enable(&mut w).unwrap();
    assert_eq!(w, same);
    assert!(
        scheduler::validate(&w).is_empty(),
        "{:?}",
        scheduler::validate(&w)
    );
    let mut partial = opening();
    learned::enable(&mut partial).unwrap();
    scheduler::process_job(&mut partial).unwrap();
    let same = partial.clone();
    assert!(social::enable(&mut partial).is_err());
    assert_eq!(partial, same);
}
#[test]
fn a_child_learns_an_unknown_topic_only_after_two_actual_consents() {
    let (mut w, teacher, learner) = setup();
    let sites = w["regional_graph"]["sites"].clone();
    let parties = w["society"]["frontier"].clone();
    let labor = w["society"]["labor"].clone();
    assert!(learned::position(&w["society"], &learner, "force").is_none());
    let result = talk(&mut w, &teacher, &learner, 7);
    assert_eq!(result["accepted"], true);
    assert_eq!(
        learned::position(&w["society"], &learner, "force"),
        Some(5052)
    );
    let proof = &w["society"]["people"][&learner]["politics"]["learned"]["latest_review"];
    assert_eq!(proof["source"]["teacher_decision"]["actor_id"], teacher);
    assert_eq!(proof["decision"]["actor_id"], learner);
    assert_eq!(proof["observation"]["received"], true);
    assert_eq!(proof["changes"]["force"]["introduced"], true);
    assert_eq!(
        proof["source"]["proposal"]["relationship"]["kind"],
        "caregiver"
    );
    assert_eq!(w["regional_graph"]["sites"], sites);
    assert_eq!(w["society"]["frontier"], parties);
    assert_eq!(w["society"]["labor"], labor);
    validate(&w, 7);
    let same = w.clone();
    assert!(social::propose(&w, &teacher, &learner, 7)
        .unwrap()
        .as_object()
        .unwrap()
        .is_empty());
    assert_eq!(w, same);
}
#[test]
fn either_participant_can_refuse_without_transmitting_a_private_value() {
    for refusing in ["teacher", "learner"] {
        let (mut w, teacher, learner) = setup();
        let (id, key) = if refusing == "teacher" {
            (&teacher, "teach_values")
        } else {
            (&learner, "learn_values")
        };
        w["society"]["people"][id]["weights"][key] = json!(0);
        let result = talk(&mut w, &teacher, &learner, 7);
        assert_eq!(result["accepted"], false);
        assert!(learned::position(&w["society"], &learner, "force").is_none());
        let proof = &w["society"]["people"][&learner]["politics"]["learned"]["latest_review"];
        assert_eq!(proof["observation"]["received"], false);
        assert!(proof["changes"].as_object().unwrap().is_empty());
        validate(&w, 7);
    }
}
#[test]
fn remote_traveling_dead_unknown_and_too_young_people_are_not_opportunities() {
    let (mut w, teacher, learner) = setup();
    w["regional_graph"]["simulation_day"] = json!(6);
    for case in [
        "remote",
        "traveling",
        "registered_travel",
        "unlocated",
        "dead",
        "young",
        "stranger",
        "self",
    ] {
        let mut x = w.clone();
        let mut candidate = teacher.clone();
        match case {
            "remote" => x["society"]["people"][&teacher]["location"] = json!("founders/1"),
            "traveling" => {
                x["society"]["frontier"]["parties"]["founders/0"]["travel"] =
                    json!({"target":[3,7],"remaining_days":1})
            }
            "registered_travel" => {
                x["society"]["people"][&teacher]["location"] = json!("scout/test");
                x["regional_graph"]["groups"] =
                    json!([{"id":"scout/test","status":"traveling","location":"founders/0"}]);
            }
            "unlocated" => {
                x["society"]["people"][&teacher]["location"] = json!("unknown");
                x["society"]["people"][&learner]["location"] = json!("unknown");
            }
            "dead" => x["society"]["people"][&teacher]["alive"] = json!(false),
            "young" => x["society"]["people"][&learner]["born_day"] = json!(-365),
            "stranger" => {
                candidate = "person/founder/1/0".into();
                x["society"]["people"][&candidate]["location"] = json!("founders/0");
            }
            "self" => candidate = learner.clone(),
            _ => unreachable!(),
        }
        assert!(
            social::propose(&x, &candidate, &learner, 7)
                .unwrap()
                .as_object()
                .unwrap()
                .is_empty(),
            "{case}"
        );
    }
}
#[test]
fn stale_dispositions_knowledge_or_relationship_cannot_be_committed() {
    let (mut w, teacher, learner) = setup();
    w["regional_graph"]["simulation_day"] = json!(6);
    let proposal = social::propose(&w, &teacher, &learner, 7).unwrap();
    for case in ["opinion", "weight", "relation"] {
        let mut x = w.clone();
        match case {
            "opinion" => {
                x["society"]["people"][&teacher]["politics"]["learned"]["axes"]["force"]
                    ["position"] = json!(4000)
            }
            "weight" => x["society"]["people"][&learner]["weights"]["learn_values"] = json!(0),
            "relation" => {
                x["society"]["people"][&learner]["caregiver_ids"] = json!([]);
                x["society"]["organizations"]["contacts"][&learner] = json!({});
            }
            _ => unreachable!(),
        }
        let before = x.clone();
        assert_eq!(
            social::commit(&mut x, &proposal).unwrap()["reason"],
            "stale_inputs"
        );
        assert_eq!(x, before);
    }
    let result = social::commit(&mut w, &proposal).unwrap();
    assert_eq!(result["committed"], true);
    let before = w.clone();
    assert_eq!(
        social::commit(&mut w, &proposal).unwrap()["committed"],
        false
    );
    assert_eq!(w, before);
}
#[test]
fn small_social_changes_accumulate_through_saves_and_stop_at_the_teachers_position() {
    let (mut w, teacher, learner) = setup();
    w["society"]["people"][&learner]["politics"]["learned"]["axes"]["force"] =
        json!({"position":5000,"importance":100,"conviction":10000,"remainder":0});
    for n in 1..=20 {
        talk(&mut w, &teacher, &learner, n * 7);
        w = serde_json::from_str(&w.to_string()).unwrap();
    }
    assert_eq!(
        learned::position(&w["society"], &learner, "force"),
        Some(5002)
    );
    validate(&w, 140);
    w["society"]["people"][&teacher]["politics"]["learned"]["axes"]["force"]["position"] =
        json!(5003);
    w["society"]["people"][&learner]["politics"]["learned"]["axes"]["force"]["importance"] =
        json!(10000);
    w["society"]["people"][&learner]["politics"]["learned"]["axes"]["force"]["conviction"] =
        json!(0);
    talk(&mut w, &teacher, &learner, 147);
    assert_eq!(
        learned::position(&w["society"], &learner, "force"),
        Some(5003)
    );
    validate(&w, 147);
}
#[test]
fn saved_consent_topic_and_result_bind_to_durable_source_after_people_move() {
    let (mut w, teacher, learner) = setup();
    talk(&mut w, &teacher, &learner, 7);
    w["society"]["people"][&teacher]["location"] = json!("founders/1");
    w["society"]["people"][&learner]["caregiver_ids"] = json!([]);
    w["setting_history"]["events"] = json!([]);
    validate(&w, 7);
    let mut later = w.clone();
    later["society"]["people"][&teacher]["alive"] = json!(false);
    later["society"]["people"][&teacher]["died_day"] = json!(8);
    validate(&later, 8);
    let mut earlier = later.clone();
    earlier["society"]["people"][&teacher]["died_day"] = json!(3);
    assert!(!learned::errors(&earlier["society"], 7).is_empty());
    let mut moving = w.clone();
    moving["society"]["people"][&learner]["politics"]["learned"]["latest_review"]["source"]
        ["proposal"]["teacher_venue"]["reference"]["travel"] = json!({"remaining_days":1});
    assert!(!learned::errors(&moving["society"], 7).is_empty());
    let mut bad = w.clone();
    bad["society"]["people"][&learner]["politics"]["learned"]["latest_review"]["source"]
        ["teacher_decision"]["accepted"] = json!(false);
    assert!(!learned::errors(&bad["society"], 7).is_empty());
    let mut bad = w.clone();
    bad["society"]["people"][&learner]["politics"]["learned"]["latest_review"]["source"]
        ["proposal"]["teacher_axis"]["position"] = json!(100);
    assert!(!learned::world_errors(&bad).is_empty());
    let mut bad = w.clone();
    bad["society"]["politics"]["social_learning"]["participants"][&teacher]["receipt"] = json!(99);
    assert!(!social::errors(&bad["society"], 7).is_empty());
}
#[test]
fn personal_and_social_reviews_share_cadence_without_invalidating_each_other() {
    let (mut w, teacher, _child) = setup();
    let learner = "person/founder/0/1".to_string();
    w["society"]["people"][&learner]["weights"]["learn_values"] = json!(100);
    w["society"]["people"][&learner]["weights"]["reconsider"] = json!(100);
    w["society"]["people"][&learner]["weights"]["wait"] = json!(0);
    talk(&mut w, &teacher, &learner, 7);
    let learned_force = learned::position(&w["society"], &learner, "force");
    w["regional_graph"]["simulation_day"] = json!(13);
    let profile = w["society"]["people"][&learner]["politics"]["profile"]
        .as_str()
        .unwrap()
        .to_owned();
    w["society"]["politics"]["profiles"][profile]["food_response"] = json!({"redistribution":2});
    let loc = w["society"]["people"][&learner]["location"]
        .as_str()
        .unwrap()
        .to_owned();
    let pop = residents::members(&w, &loc).len() as i64;
    politics::meal(
        &mut w["society"],
        &loc,
        14,
        0,
        pop,
        "declared incomplete test meal",
    );
    learned::review(&mut w, &learner, 14).unwrap();
    social::advance(&mut w, 14).unwrap();
    assert!(
        w["society"]["people"][&learner]["politics"]["learned"]["latest_review"]["source"]
            .is_null()
    );
    assert_eq!(
        learned::position(&w["society"], &learner, "force"),
        learned_force
    );
    validate(&w, 14);
    talk(&mut w, &teacher, &learner, 21);
    validate(&w, 21);
}
#[test]
fn autonomous_conversations_match_full_and_serialized_atomic_job_execution() {
    let mut full = opening();
    learned::enable(&mut full).unwrap();
    social::enable(&mut full).unwrap();
    for person in full["society"]["people"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        person["weights"]["teach_values"] = json!(100);
        person["weights"]["learn_values"] = json!(100);
        person["weights"]["wait"] = json!(0);
    }
    let mut interrupted = full.clone();
    for _ in 0..14 {
        scheduler::process_day(&mut full).unwrap();
    }
    let mut n = 0;
    while util::i(&interrupted["regional_graph"]["simulation_day"]) < 14 {
        scheduler::process_job(&mut interrupted).unwrap();
        n += 1;
        if n % 13 == 0 {
            let bad = scheduler::validate_checkpoint(&mut interrupted);
            assert!(bad.is_empty(), "{bad:?}");
            interrupted = serde_json::from_str(&interrupted.to_string()).unwrap();
        }
    }
    assert!(
        scheduler::validate(&full).is_empty(),
        "{:?}",
        scheduler::validate(&full)
    );
    assert!(scheduler::validate(&interrupted).is_empty());
    for field in [
        "regional_plan",
        "regional_graph",
        "society",
        "regional_wildlife",
        "setting_history",
    ] {
        assert_eq!(
            common::semantic_blocks(&full[field]),
            common::semantic_blocks(&interrupted[field]),
            "{field}"
        );
    }
    let events = teros_simulation::chronicle::rows(&full["setting_history"]).unwrap();
    assert!(events.iter().any(|e| e["kind"] == "political_conversation"
        && e["data"]["source"]["teacher_decision"]["accepted"] == true
        && e["data"]["decision"]["accepted"] == true));
}
