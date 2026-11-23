use serde_json::{json,Value};
use teros_simulation::{chronicle,codec,history,native_document::NativeDocument,
    residents::{recovery_intention::{Status,journal::{self,Journal}},recovery_review::MODEL},util::{array,i}};
#[path="common/recovery_intention.rs"]mod setup;
use setup::{investment,next_choice,actual_meal};

fn completed()->(Value,Journal,Vec<i64>) {
    let (mut w,a)=investment(); let mut j=Journal::new("w/seed/42");
    let opening=j.publish_open(&mut w,&a,101).unwrap();
    // Real crop observations contain whole-valued floating climate fields.
    // History uses the same canonical numeric meaning as native reloads.
    assert_eq!(j.book.active["h"].origin.decision["cofounding_context"]["frontier_farm"]["climate"]["temperature"].as_i64(),Some(15));
    let (r,d)=next_choice(&mut w,102,"forage");
    let review=j.publish_review(&mut w,"h",&r,&d,0).unwrap();
    actual_meal(&mut w,&r,&d);
    let completion=j.publish_completion(&mut w,"h",&d,1).unwrap();
    (w,j,vec![opening,review,completion])
}

fn row(w:&Value,id:i64)->Value {
    chronicle::rows(&w["setting_history"]).unwrap().into_iter().find(|r|r["id"]==id).unwrap()
}

// Repack a declared corrupt semantic archive with correct codec integrity so
// the test exercises event/link validation rather than only a broken checksum.
fn rewrite(w:&mut Value,edit:impl Fn(&mut Value)) {
    let mut rows=chronicle::rows(&w["setting_history"]).unwrap();
    for r in &mut rows {edit(r);}
    let mut archive=chronicle::empty(1,0);
    archive["through_sequence"]=w["setting_history"]["sequence"].clone();
    archive["count"]=json!(rows.len());
    archive["blocks"]=json!(rows.chunks(64).map(|r|codec::pack(r).unwrap()).collect::<Vec<_>>());
    for (index,r) in rows.iter().enumerate(){archive["index"][i(&r["id"]).to_string()]=json!(index/64);}
    w["setting_history"]["chronicle"]=archive;
    for r in w["setting_history"]["events"].as_array_mut().unwrap(){edit(r);}
}

#[test]
fn explicit_publication_keeps_real_action_budget_and_food_unchanged() {
    let (mut w,a)=investment();let mut j=Journal::new("w/seed/42");
    let graph=w["regional_graph"].clone();let people=w["society"]["people"].clone();let frontier=w["society"]["frontier"].clone();let labor=w["society"]["labor"].clone();
    let original_receipt=w["regional_graph"]["committed_actions"][&a].clone();
    let opening=j.publish_open(&mut w,&a,101).unwrap();
    assert_eq!(w["regional_graph"],graph);assert_eq!(w["society"]["people"],people);
    assert_eq!(w["society"]["frontier"],frontier);assert_eq!(w["society"]["labor"],labor);
    assert_ne!(original_receipt,opening);assert_eq!(w["regional_graph"]["committed_actions"][&a],original_receipt);
    assert_eq!(journal::replay(&w).unwrap(),j);j.check_against_history(&w).unwrap();
    let before=(w.clone(),j.clone());assert!(j.publish_open(&mut w,&a,101).is_err());assert_eq!((w,j),before);
}

#[test]
fn named_chain_replays_and_retains_actual_food_completion_evidence() {
    let (w,j,ids)=completed();let before=w.clone();assert_eq!(journal::replay(&w).unwrap(),j);assert_eq!(w,before);
    assert!(j.book.active.is_empty());assert_eq!(j.heads["h"].status,Status::Completed);
    let opened=row(&w,ids[0]);let reviewed=row(&w,ids[1]);let done=row(&w,ids[2]);
    assert_eq!(opened["data"]["attribution"]["actor_name"],"Named a");
    assert_eq!(reviewed["data"]["attribution"]["actor_name"],"Named c");
    assert_eq!(done["data"]["recovery_event"]["previous_event"],ids[1]);
    let result=&done["data"]["recovery_event"]["transition"]["result"];
    assert_eq!(result["acquired_food"],12);assert_eq!(result["consumed"],3);assert_eq!(result["closing_food"],9);
    assert_eq!(result["allocations"].as_object().unwrap().len(),3);
    assert_ne!(done["id"],result["action_receipt"]);
}

#[test]
fn archive_rollover_preserves_opening_links_without_current_decisions() {
    let (mut w,j,ids)=completed();
    let action=w["society"]["decisions"].as_object().unwrap().keys().last().unwrap().clone();
    for n in 0..64 {history::record(&mut w,"household","fixture_annotation","h",json!({"action_id":action,"n":n}),102,"declared archive fixture",json!([0,0]));}
    for n in 0..2050 {history::record(&mut w,"diagnostic","minor","h",json!({"n":n}),102,"declared rollover fixture",json!([0,0]));}
    w["society"]["decisions"]=json!({});
    assert!(!w["setting_history"]["chronicle"]["blocks"].as_array().unwrap().is_empty());
    assert!(ids.iter().all(|id|!array(&w["setting_history"]["events"]).iter().any(|r|r["id"]==*id)));
    let restored:Value=serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();
    assert_eq!(journal::replay(&restored).unwrap(),j);j.check_against_history(&restored).unwrap();
    for id in ids {assert!(journal::event_valid(&row(&restored,id)));}
}

#[test]
fn corrupted_shapes_markers_actors_quotes_and_parent_links_refuse() {
    let (w,j,ids)=completed();
    for variant in 0..7 {
        let mut bad=w.clone();rewrite(&mut bad,|r| {if r["id"]!=ids[2]{return;}
            match variant {
                0=>r["data"]["recovery_planning"]=json!("unknown"),
                1=>{r["data"].as_object_mut().unwrap().remove("recovery_planning");},
                2=>r["data"]["attribution"]["actor_id"]=json!("a"),
                3=>r["data"]["recovery_event"]["plan"]["latest_transition"]["review"]["appraisal"]["actions"]["rest"]["adjusted_weight"]=json!(99),
                4=>r["data"]["recovery_event"]["previous_event"]=json!(ids[0]),
                5=>r["data"]["recovery_event"]["extra_food"]=json!(999),
                _=>r["data"]["recovery_event"]["world"]=json!("foreign/seed/42"),
            }
        });
        let error=journal::replay(&bad).unwrap_err();
        if variant==4 {assert!(error.contains("broken_parent_link"),"{error}");}
        assert!(j.check_against_history(&bad).is_err());
    }
}

#[test]
fn warm_writes_check_durable_parent_before_any_journal_or_world_change() {
    let (mut w,a)=investment();let mut j=Journal::new("w/seed/42");let opening=j.publish_open(&mut w,&a,101).unwrap();
    let (r,d)=next_choice(&mut w,102,"forage");
    w["setting_history"]["chronicle"]["index"][opening.to_string()]=json!(999);
    let before=(w.clone(),j.clone());assert!(j.publish_review(&mut w,"h",&r,&d,0).is_err());assert_eq!((w,j),before);
}

#[test]
fn native_owner_save_reload_between_open_and_review_preserves_all_census_and_history() {
    let (mut ordinary,a)=investment();
    // Declared census fixture: not a natural population history. Every row meets
    // the history schema; both old rows must remain outside the borrowed view.
    ordinary["setting_history"]["snapshots"]=json!([0,99,100].map(|d|json!({"day":d,"at":d*teros_simulation::DAY,
        "population":3,"settlements":{},"regions":{},"factions":{}})));
    ordinary["setting_history"]["last_sample_day"]=json!(100);
    let mut j=Journal::new("w/seed/42");j.publish_open(&mut ordinary,&a,101).unwrap();
    // Explicit fixture storage, not an enabled production policy or automatic
    // loading upgrade. Future adapter owns the real current-state field.
    ordinary["fixture_recovery_journal"]=serde_json::to_value(&j).unwrap();
    let initial=serde_json::to_vec(&ordinary).unwrap();
    teros_simulation::util::canonicalize_in_place(&mut ordinary);
    let mut native=NativeDocument::read(initial.as_slice()).unwrap();
    let run=|w:&mut Value| {
        let mut j:Journal=serde_json::from_value(w["fixture_recovery_journal"].clone()).unwrap();
        j.check_against_history(w).unwrap();let (r,d)=next_choice(w,102,"forage");
        j.publish_review(w,"h",&r,&d,0).unwrap();actual_meal(w,&r,&d);
        j.publish_completion(w,"h",&d,1).unwrap();j.check_against_history(w).unwrap();
        w["fixture_recovery_journal"]=serde_json::to_value(j).unwrap();
    };
    run(&mut ordinary);native.with_world(run).unwrap();
    let complete=serde_json::to_value(&native).unwrap();assert_eq!(complete,ordinary);
    assert_eq!(complete["setting_history"]["snapshots"].as_array().unwrap().len(),3);
    let mut reload=NativeDocument::read(serde_json::to_vec(&native).unwrap().as_slice()).unwrap();
    reload.with_world(|w|{assert_eq!(array(&w["setting_history"]["snapshots"]).len(),1);
        let j:Journal=serde_json::from_value(w["fixture_recovery_journal"].clone()).unwrap();j.check_against_history(w).unwrap();}).unwrap();
    let mut expected_reload=complete;
    // Input normalization also canonicalizes newly computed whole-valued meal
    // fractions (received=1.0). Preserve that established native boundary.
    teros_simulation::util::canonicalize_in_place(&mut expected_reload);
    assert!(serde_json::to_value(reload).unwrap()==expected_reload);
}

#[test]
fn old_unmarked_events_never_create_recovery_records_and_foreign_worlds_refuse() {
    let (w,_)=investment();let before=w.clone();let j=journal::replay(&w).unwrap();assert!(j.heads.is_empty());assert_eq!(w,before);
    let mut old=row(&w,1);old["data"]["unrelated"] = json!({"model":"old"});assert!(journal::event_valid(&old));
    let mut bad=w;bad["society"]["world"]=json!("foreign/seed/42");assert!(journal::replay(&bad).is_err());
    assert_eq!(MODEL,"recovery_planning_v1");
}

#[test]
fn publishing_after_ring_rollover_reads_the_durable_indexed_parent() {
    let (mut w,a)=investment();let mut j=Journal::new("w/seed/42");let opening=j.publish_open(&mut w,&a,101).unwrap();
    for n in 0..64 {history::record(&mut w,"household","fixture_annotation","h",json!({"action_id":a,"n":n}),101,"declared packing fixture",json!([0,0]));}
    for n in 0..2050 {history::record(&mut w,"diagnostic","minor","h",json!({"n":n}),101,"declared rollover fixture",json!([0,0]));}
    assert!(!array(&w["setting_history"]["events"]).iter().any(|r|r["id"]==opening));
    assert!(i(&w["setting_history"]["chronicle"]["index"][opening.to_string()])
        < array(&w["setting_history"]["chronicle"]["blocks"]).len() as i64);
    let (r,d)=next_choice(&mut w,102,"forage");j.publish_review(&mut w,"h",&r,&d,0).unwrap();
    j.check_against_history(&w).unwrap();assert_eq!(j.book.active["h"].revision,1);
}

#[test]
fn a_persisted_journal_detects_deletion_of_its_entire_chain() {
    let (mut w,j,_)=completed();
    let rows:Vec<_>=chronicle::rows(&w["setting_history"]).unwrap().into_iter().filter(|r|!journal::marked(r)).collect();
    let mut archive=chronicle::empty(1,0);archive["through_sequence"]=w["setting_history"]["sequence"].clone();
    archive["count"]=json!(rows.len());archive["blocks"]=json!(rows.chunks(64).map(|r|codec::pack(r).unwrap()).collect::<Vec<_>>());
    for (index,r) in rows.iter().enumerate(){archive["index"][i(&r["id"]).to_string()]=json!(index/64);}
    w["setting_history"]["chronicle"]=archive;
    w["setting_history"]["events"].as_array_mut().unwrap().retain(|r|!journal::marked(r));
    assert!(journal::replay(&w).unwrap().heads.is_empty(),"a reader must not invent missing events");
    assert!(j.check_against_history(&w).unwrap_err().contains("current_journal_history_mismatch"));
}

#[test]
fn malformed_or_future_clocks_refuse_without_overflow_or_state_mutation() {
    let (w,_)=investment();
    for variant in 0..4 {let mut bad=w.clone();match variant {
        0=>bad["regional_graph"]["simulation_day"]=json!(i64::MAX),
        1=>bad["regional_graph"]["day_work"]["day"]=json!(i64::MAX),
        2=>bad["regional_graph"]["day_work"]["version"]=json!(999),
        _=>bad["regional_graph"]["day_work"]["stage"]=json!(-1),
    }let before=bad.clone();assert!(journal::replay(&bad).is_err());assert_eq!(bad,before);}
}

#[test]
fn optional_function_and_caller_profiles_preserve_all_world_and_journal_results() {
    assert!(teros_simulation::profiling::scope("disabled_probe").is_none());
    let plain=completed();
    let session=teros_simulation::profiling::Session::start_with_callers(true).unwrap();
    let measured=completed();assert_eq!(journal::replay(&measured.0).unwrap(),measured.1);
    let report=session.finish();assert_eq!(plain,measured);
    for name in ["recovery.journal.open","recovery.journal.review","recovery.journal.complete","recovery.journal.replay"] {
        assert_eq!(report["components"][name]["calls"],1,"missing {name}");
    }
    assert_eq!(report["components"]["recovery.journal.parent"]["calls"],2);
    assert!(report.get("callers").is_some());
    assert!(teros_simulation::profiling::scope("disabled_again").is_none());
}

#[test]
fn cold_replay_preserves_numeric_order_archive_precedence_and_valid_storage_variants() {
    let (mut original, expected, _) = completed();
    let action = original["society"]["decisions"].as_object().unwrap().keys().last().unwrap().clone();
    for n in 0..150 {
        history::record(&mut original,"household","fixture_annotation","h",
            json!({"action_id":action,"n":n,"extension":{"unicode":"雪","fraction":0.25}}),
            102,"declared storage-order fixture",json!([0,0]));
    }
    for n in 0..8 {
        history::record(&mut original,"diagnostic","minor","h",json!({"n":n}),
            102,"declared unarchived fixture",json!([0,0]));
    }
    let expected_rows = chronicle::rows(&original["setting_history"]).unwrap();
    let packed: Vec<Vec<Value>> = array(&original["setting_history"]["chronicle"]["blocks"])
        .iter().map(|block|codec::decode(block,64).unwrap()).collect();
    assert!(packed.len() >= 2);
    for variant in 0..4 {
        let mut world = original.clone();
        let mut blocks = packed.clone();
        match variant {
            0 => { blocks.reverse(); for rows in &mut blocks { rows.reverse(); } }
            1 => {
                // Valid interleaved IDs require the conservative collector path.
                let all: Vec<_> = blocks.into_iter().flatten().collect();
                let first: Vec<_> = all[..128].iter().step_by(2).cloned().collect();
                let second: Vec<_> = all[1..128].iter().step_by(2).cloned().collect();
                blocks = vec![first,second];
                blocks.extend(all[128..].chunks(64).map(|rows|rows.to_vec()));
            }
            _ => {}
        }
        let archive = &mut world["setting_history"]["chronicle"];
        archive["blocks"] = json!(blocks.iter().map(|rows|codec::pack(rows).unwrap()).collect::<Vec<_>>());
        archive["index"] = json!({});
        for (position, rows) in blocks.iter().enumerate() {
            for row in rows { archive["index"][i(&row["id"]).to_string()] =
                if variant == 2 { json!(position as f64) } else { json!(position) }; }
        }
        for row in array(&archive["tail"]).to_vec() {
            archive["index"][i(&row["id"]).to_string()] = json!(blocks.len());
        }
        if variant == 3 {
            // The ring may contain a different valid payload for an archived ID.
            // Existing collector semantics preserve the archive's version.
            let ring = world["setting_history"]["events"].as_array_mut().unwrap();
            let duplicate = ring.iter_mut().find(|r|r["kind"]=="fixture_annotation").unwrap();
            duplicate["data"]["ring_only_extension"] = json!("must not replace archive");
        }
        assert!(history::validate(&world["setting_history"],102*teros_simulation::DAY).is_empty(),"variant {variant}");
        assert_eq!(chronicle::rows(&world["setting_history"]).unwrap(),expected_rows,"reference meaning {variant}");
        let before = world.clone();
        assert_eq!(journal::replay(&world).unwrap(),expected,"replay {variant}");
        expected.check_against_history(&world).unwrap();
        assert_eq!(world,before,"read-only {variant}");
    }
}
