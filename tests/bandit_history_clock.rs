use serde_json::{json,Value};
use teros_simulation::{conflict::{bandit_plans as plans,bandit_scouting as scouts},history,chronicle,
 native_document::NativeDocument,util::{array,i,s}};
// Declared domain transactions: old reports, named adults, finite food and
// already published route/raid outcomes. Not a generated-world acceptance run.
fn camp()->Value {
 let mut w=json!({"kind":"teros_setting_export","regional_graph":{"world":"clock/seed/42","simulation_day":34,
  "sites":[{"id":"ruin/camp","name":"Old Keep","kind":"settlement","status":"ruined","condition":40,"frontier_claim":"","occupant_group":"bandit/camp","population":0,"food_reserve":24,"forage_stock":0,"chunk":[2,3]},
   {"id":"settlement/a","name":"Wheatford","kind":"settlement","status":"stable","population":10,"food_reserve":1500,"forage_stock":0,"condition":60,"housing_capacity":20,"occupant_group":"","chunk":[3,3]}],
  "roads":[{"id":"road/1","from":"ruin/camp","to":"settlement/a","condition":90}],
  "groups":[{"id":"bandit/camp","kind":"bandit","status":"settled","location":"ruin/camp","population":2,"provisions":24,"provision_batches":{"camp/food":24}}]},
 "society":{"world":"clock/seed/42","seed":42,"people":{},"groups":{"bandit/camp":{"name":"Keep Folk","bandit_plan_policy":1}},
  "bandit_plans":{"version":1,"started_day":0,"sequence":0,"revision":0,"records":{}},
  "bandit_scouting":{"version":1,"started_day":0,"origin":"declared transaction fixture"}},
 "setting_history":history::empty("clock/seed/42")});
 for (id,name) in [("p1","Ada"),("p2","Bex")] {w["society"]["people"][id]=json!({"id":id,"name":name,"alive":true,"location":"bandit/camp","born_day":-7300,
  "weights":{"work":100,"wait":0},"decision_counter":0,"knowledge":{}});}
 w["society"]["people"]["p1"]["knowledge"]["settlement/a"]=json!({"site_id":"settlement/a","observed_day":1,"food_status":"surplus","occupied":true});w
}
fn clock_and_cold(w:&Value,kind:&str,day:i64)->Value {
 let row=array(&w["setting_history"]["events"]).iter().find(|e|e["kind"]==kind).unwrap().clone();
 assert_eq!(row["at"],day*teros_simulation::DAY);assert!(history::validate(&w["setting_history"],day*teros_simulation::DAY).is_empty());
 let mut bad=row.clone();bad["at"]=json!(day*teros_simulation::DAY*teros_simulation::DAY);
 assert!(!history::valid_event(&bad,day*teros_simulation::DAY,i(&w["setting_history"]["sequence"])));
 let bytes=serde_json::to_vec(w).unwrap();let mut owner=NativeDocument::read(bytes.as_slice()).unwrap();
 assert!(owner.with_world(|w|history::validate(&w["setting_history"],day*teros_simulation::DAY)).unwrap().is_empty());
 assert!(serde_json::to_value(&owner).unwrap()==*w);row
}
#[test]
fn actual_dispatch_keeps_finite_packing_named_choice_and_departure_meal() {
 let mut w=camp();let before=w.clone();scouts::dispatch(&mut w,35).unwrap();
 assert_eq!(array(&w["regional_graph"]["groups"]).len(),2);
 let scout=&w["regional_graph"]["groups"][1];assert_eq!(scout["population"],1);assert_eq!(scout["provisions"],15);
 assert_eq!(w["regional_graph"]["groups"][0]["population"],1);assert_eq!(w["regional_graph"]["groups"][0]["provisions"],8);
 assert_eq!(w["regional_graph"]["sites"],before["regional_graph"]["sites"]);
 let id=s(&scout["id"]);let mission=&w["society"]["groups"][id]["scouting"];
 assert_eq!(mission["packing"]["allocated"],json!({"camp/food":16}));
 let d=&mission["packing"]["decision"];assert_eq!(d["accepted"],true);assert!(!s(&d["actor_name"]).is_empty());
 assert_eq!(w["society"]["labor"]["claims"][s(&d["actor_id"])],d["id"]);
 assert_eq!(w["society"]["people"][s(&d["actor_id"])]["location"],id);
 let row=clock_and_cold(&w,"camp_scout_departed",35);assert_eq!(row["cause"],format!("decision/{}",s(&d["id"])));
 assert_eq!(row["data"]["attribution"]["actor_id"],d["actor_id"]);
 // Declared archive padding tests codec retention, not extra simulated actions.
 for _ in 0..65 {history::record(&mut w,"population","fixture_padding","bandit/camp",json!({"fixture":true}),35,"declared_fixture",json!([]));}
 let rows=chronicle::rows(&w["setting_history"]).unwrap();assert!(rows.iter().any(|e|e["id"]==row["id"]&&e["at"]==35*teros_simulation::DAY));
 assert!(!array(&w["setting_history"]["chronicle"]["blocks"]).is_empty());clock_and_cold(&w,"camp_scout_departed",35);
}
#[test]
fn scout_dispatch_without_enough_owned_rations_is_an_exact_no_op() {
 let mut w=camp();w["regional_graph"]["groups"][0]["provisions"]=json!(19);w["regional_graph"]["groups"][0]["provision_batches"]=json!({"camp/food":19});
 let before=w.clone();scouts::dispatch(&mut w,35).unwrap();assert!(w==before);
}
#[test]
fn raid_observation_uses_actual_named_result_without_moving_more_food() {
 let mut w=camp();let action="clock/seed/42/raid/p1/day/35";
 let d=json!({"id":action,"day":35,"accepted":true,"action":"bandit_food_raid","chosen":"bandit_food_raid","actor_id":"p1","actor_name":"Ada",
  "group_id":"bandit/camp","group_name":"Keep Folk","member_ids":["p1","p2"],"options":{"work":100,"wait":0}});
 w["society"]["decisions"][action]=d;
 let receipt=history::record(&mut w,"settlement","raid_loss","settlement/a",json!({"action_id":action,"quantity":4}),35,"declared_prior_raid",json!([3,3]));
 let stocks=w["regional_graph"].clone();let result=json!({"committed":true,"action_id":action,"receipt":receipt,"quantity":4});
 plans::after_raid(&mut w,"bandit/camp","settlement/a",35,&result).unwrap();assert_eq!(w["regional_graph"],stocks);
 for p in ["p1","p2"]{assert_eq!(w["society"]["people"][p]["knowledge"]["settlement/a"]["learned_day"],35);assert_eq!(w["society"]["people"][p]["decision_counter"],0);}
 let row=clock_and_cold(&w,"raid_observation",35);assert_eq!(row["data"]["actor_name"],"Ada");assert_eq!(row["cause"],format!("history/{receipt}"));
 let before=w.clone();plans::after_raid(&mut w,"bandit/camp","settlement/a",35,&json!({"committed":false})).unwrap();assert!(w==before);
}
#[test]
fn actual_plan_return_and_loss_keep_published_cause_and_do_not_reclose() {
 for lost in [false,true] {
  let mut w=camp();let day=35;let group="bandit/camp";
  w["society"]["bandit_plans"]["records"]["bandit-plan/1"]=json!({"id":"bandit-plan/1","group":group,"phase":"traveling","camp":"ruin/camp"});
  w["society"]["groups"][group]["bandit_plan_id"]=json!("bandit-plan/1");
  if lost {w["regional_graph"]["groups"][0]["status"]=json!("dissolved");w["regional_graph"]["groups"][0]["population"]=json!(0);}
  let kind=if lost{"group-starvation"}else{"group-arrival"};let action=format!("clock/seed/42/regional/{kind}/{group}/day/{day}");
  let receipt=history::record(&mut w,"group",if lost{"starvation"}else{"arrived"},group,json!({"action_id":action}),day,"declared_prior_outcome",json!([2,3]));
  w["regional_graph"]["committed_actions"][&action]=json!(receipt);let before=w["regional_graph"].clone();
  plans::finish(&mut w,group,day).unwrap();assert_eq!(w["regional_graph"],before);
  let phase=if lost{"lost"}else{"returned"};assert_eq!(w["society"]["bandit_plans"]["records"]["bandit-plan/1"]["phase"],phase);
  let row=clock_and_cold(&w,&format!("bandit_plan_{phase}"),day);assert_eq!(row["cause"],format!("history/{receipt}"));
  let before=w.clone();plans::finish(&mut w,group,day).unwrap();assert!(w==before);
 }
}
