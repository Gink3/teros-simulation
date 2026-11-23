use flate2::read::GzDecoder;
use serde_json::{json,Value};
use std::io::Read;
use teros_simulation::{conflict::campaigns,history,chronicle,native_document::NativeDocument,util::{self,i,s}};

// Declared ending observations on the existing source campaign checkpoint.
// These are reconciliation transactions, not simulated deaths, travel or a year.
fn world()->Value {
 let mut raw=String::new();GzDecoder::new(include_bytes!("fixtures/campaign-day90-120-reference.json.gz").as_slice()).read_to_string(&mut raw).unwrap();
 let mut w=serde_json::from_str::<Value>(&raw).unwrap()["before"].clone();util::canonicalize_in_place(&mut w);w
}
#[test]
fn unavailable_leader_station_and_expiry_use_days_at_the_history_boundary() {
 for variant in 0..5 {
  let mut w=world();let id="campaign/1";let c=w["society"]["campaigns"]["records"][id].clone();
  let leader=s(&c["leader"]).to_owned();let station=s(&c["site"]).to_owned();
  let day=if variant==4{i(&c["expires"])+1}else{i(&w["regional_graph"]["simulation_day"])+1};
  match variant {
   0=>w["society"]["people"][&leader]["alive"]=json!(false),
   1=>w["society"]["people"][&leader]["location"]=json!("elsewhere"),
   2=>{let site=w["regional_graph"]["sites"].as_array_mut().unwrap().iter_mut().find(|v|v["id"]==station).unwrap();site["status"]=json!("abandoned");},
   3=>w["regional_graph"]["sites"].as_array_mut().unwrap().retain(|v|v["id"]!=station),_=>{},
  }
  let before=w["society"].clone();let old_sequence=i(&w["setting_history"]["sequence"]);
  campaigns::reconcile_all(&mut w,day);
  let ended=&w["society"]["campaigns"]["records"][id];
  assert_eq!(ended["status"],"ended");assert_eq!(ended["closed_day"],day);
  assert_eq!(ended["opening"],c["opening"]);assert_eq!(ended["ending"]["day"],day);
  for key in ["people","militia","labor","decisions"]{assert_eq!(w["society"][key],before[key],"variant{variant} changed {key}");}
  let rows=chronicle::rows(&w["setting_history"]).unwrap();let event=rows.iter().find(|e|e["kind"]=="campaign_ended"&&i(&e["id"])>old_sequence).unwrap();
  assert_eq!(event["at"],day*teros_simulation::DAY);
  assert_eq!(event["cause"],format!("decision/{}",s(&c["opening"]["decision_id"])));
  assert_eq!(event["data"]["leader_name"],w["society"]["people"][&leader]["name"]);
  assert!(history::valid_event(event,day*teros_simulation::DAY,i(&w["setting_history"]["sequence"])));
  assert!(history::validate(&w["setting_history"],day*teros_simulation::DAY).is_empty());
  let mut future=event.clone();future["at"]=json!(day*teros_simulation::DAY*teros_simulation::DAY);
  assert!(!history::valid_event(&future,day*teros_simulation::DAY,i(&w["setting_history"]["sequence"])));
  let bytes=serde_json::to_vec(&w).unwrap();let mut owner=NativeDocument::read(bytes.as_slice()).unwrap();
  assert!(owner.with_world(|w|history::validate(&w["setting_history"],day*teros_simulation::DAY)).unwrap().is_empty());
  assert!(serde_json::to_value(&owner).unwrap()==w,"complete native owner differs");
  let before=w.clone();campaigns::reconcile_all(&mut w,day);assert!(w==before,"repeated ending created another event");
 }
}
#[test]
fn current_campaign_reconciliation_is_an_exact_no_op() {
 let mut w=world();let c=&w["society"]["campaigns"]["records"]["campaign/1"];
 let day=i(&w["regional_graph"]["simulation_day"]);
 assert!(campaigns::current(&w["society"],&w["regional_graph"],c,day));
 let before=w.clone();campaigns::reconcile_all(&mut w,day);assert!(w==before);
}
