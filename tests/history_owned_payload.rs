use serde_json::{json,Value};
use teros_simulation::{history,native_document::NativeDocument,util};
fn world()->Value {json!({"kind":"teros_setting_export","regional_graph":{"world":"w","simulation_day":0},
 "society":{"world":"w","people":{"p":{"id":"p","name":"Ada"},"q":{"id":"q","name":"Bea"}},"groups":{"g":{"name":"Home"}},"decisions":{}},"setting_history":history::empty("w")})}
fn decision(action:&str)->Value {json!({"id":"a","day":0,"actor_id":"p","actor_name":"Ada","group_id":"g","group_name":"Home","accepted":true,"action":action,"chosen":action,"unknown":{"whole":15.0}})}
#[test]
fn current_departure_and_parent_evidence_keep_canonical_payload_and_source_state() {
 for variant in 0..3 {let mut w=world();let mut data=json!({"action_id":"a","extension":{"whole":15.0,"negative_zero":-0.0,"fraction":0.25,"large_float":9007199254740992.0,"large_integer":u64::MAX,"unicode":"Ålder 水","nested":[1.0,{"x":2.0}]}});
  match variant {0=>w["society"]["decisions"]["a"]=decision("build"),
   1=>w["society"]["frontier"]["pending_departures"]["g"]["decision"]=decision("household_departure"),
   _=>{let mut other=decision("family_plan");other["id"]=json!("b");other["actor_id"]=json!("q");other["actor_name"]=json!("Bea");data["parent_decisions"]=json!([decision("family_plan"),other]);}}
  let society=w["society"].clone();let id=history::record(&mut w,"diagnostic","owned","g",data,0,"declared_fixture",json!([]));assert_eq!(id,1);assert_eq!(w["society"],society);
  let d=&w["setting_history"]["events"][0]["data"];let e=&d["extension"];
  assert!(e["whole"].is_i64());assert_eq!(e["negative_zero"],0);assert_eq!(e["fraction"],0.25);assert!(e["large_float"].is_f64());assert_eq!(e["large_integer"],u64::MAX);assert_eq!(e["unicode"],"Ålder 水");assert_eq!(e["nested"],json!([1,{"x":2}]));
  assert_eq!(d["attribution"]["actor_name"],"Ada");assert_eq!(d["decision_id"],"a");
  if variant==1 {assert!(d["departure_decision"]["unknown"]["whole"].is_i64());}
  if variant==2 {assert_eq!(d["parent_decision_ids"],json!(["a","b"]));assert!(d["parent_decisions"][0]["unknown"]["whole"].is_i64());}
  assert!(history::validate(&w["setting_history"],0).is_empty());
  let bytes=serde_json::to_vec(&w).unwrap();let mut owner=NativeDocument::read(bytes.as_slice()).unwrap();let expected=util::canonical(&w);
  assert!(serde_json::to_value(&owner).unwrap()==expected);assert!(owner.with_world(|w|history::validate(&w["setting_history"],0)).unwrap().is_empty());
 }
}
#[test]
fn repeated_identity_reads_current_enriched_context_without_mutating_previous_receipt() {
 let mut w=world();w["society"]["decisions"]["a"]=decision("build");w["society"]["decisions"]["a"]["labor"]=json!({"workers":["p"],"person_days":1});
 history::record(&mut w,"diagnostic","before","g",json!({"action_id":"a"}),0,"declared_fixture",json!([]));let first=w["setting_history"]["events"][0].clone();
 w["society"]["decisions"]["a"]["labor"]=json!({"workers":["p","q"],"person_days":2});let state=w["society"].clone();
 history::record(&mut w,"diagnostic","after","g",json!({"action_id":"a"}),0,"declared_fixture",json!([]));
 assert_eq!(w["setting_history"]["events"][0],first);assert_eq!(w["setting_history"]["events"][1]["data"]["worker_allocation"]["person_days"],2);assert_eq!(w["society"],state);
 assert!(history::validate(&w["setting_history"],0).is_empty());
}
