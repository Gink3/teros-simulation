//! Read-only acceptance analysis; all execution remains in the pinned Rust CLI.
use serde_json::{json,Value};
use sha2::Digest;
use std::{collections::BTreeMap,fs::File};
use teros_simulation::{native_document::NativeDocument,util::{i,s,array}};
fn decisions(v:&Value,rows:&mut BTreeMap<String,Value>)->Result<(),String> {
 if let Some(m)=v.as_object() {
  if v.get("recovery_review").is_some()&&v.get("chosen").is_some(){
   let id=s(&v["id"]);if id.is_empty(){return Err("Recovery choice missing decision ID".into());}
   let mut core=serde_json::Map::new();
   // Ordinary execution can enrich its context with lease/result details.
   // Compare the immutable actual choice proof, not that later transaction context.
   for key in ["id","day","actor_id","actor_name","group_id","accepted","chosen","action","member_ids","options","recovery_review","recovery_policy","recovery_intention"] {
    if let Some(value)=v.get(key){core.insert(key.into(),value.clone());}
   }
   let proof=teros_simulation::util::canonical(&Value::Object(core));
   if let Some(old)=rows.insert(id.into(),proof.clone()){if old!=proof{return Err(format!("Different retained choice proof {id}"));}}
  }
  for value in m.values(){decisions(value,rows)?;}
 }else if let Some(a)=v.as_array(){for value in a{decisions(value,rows)?;}}
 Ok(())
}
// A safe option existing is ordinary, and does not itself imply danger.
fn current_risk(a:&teros_simulation::residents::recovery_appraisal::Appraisal,chosen:&str)->Option<Value> {
 let fatal:Vec<_>=a.actions.iter().filter(|(_,r)|r.original_weight>0&&r.projection.as_ref().is_some_and(|p|p.would_starve)).map(|(k,_)|k.clone()).collect();
 let adjusted:Vec<_>=a.actions.iter().filter(|(_,r)|r.adjusted_weight!=r.original_weight).map(|(k,_)|k.clone()).collect();
 let selected=a.actions.get(chosen).is_some_and(|r|r.projection.as_ref().is_some_and(|p|p.would_starve));
 if !selected&&fatal.is_empty()&&adjusted.is_empty(){return None;}
 Some(json!({"selected_projected_starvation":selected,"positive_fatal_options":fatal,"adjusted_options":adjusted}))
}
// Count execution receipts, not plans, projections, dissolution or reconciliation.
// Group starvation is emitted as group/starvation, not its proposal kind.
fn mortality_receipts(rows:&[Value])->Vec<Value> {
 rows.iter().filter(|r|matches!((s(&r["domain"]),s(&r["kind"])),
  ("population","frontier_starvation"|"armed_casualty"|"border_casualty")
  |("settlement","famine_death")|("group","starvation"))).cloned().collect()
}
fn read_report(path:&str)->Result<Value,String> {
 let(mut owner,stats)=NativeDocument::read_hashed(File::open(path).map_err(|e|e.to_string())?)?;
 let errors=owner.with_world(teros_simulation::scheduler::validate_checkpoint)?;if !errors.is_empty(){return Err(errors.join("; "));}
 let report=owner.with_world(|w|->Result<Value,String>{
  let st=&w["society"];let rows=teros_simulation::chronicle::rows(&w["setting_history"])?;let mut ds=BTreeMap::new();
  decisions(&st["decisions"],&mut ds)?;for row in &rows{decisions(&row["data"],&mut ds)?;}
  let mut selected=BTreeMap::<String,usize>::new();let mut reasons=BTreeMap::<String,usize>::new();let mut risky=vec![];
  for d in ds.values(){
   let r:teros_simulation::residents::recovery_review::Review=serde_json::from_value(d["recovery_review"].clone()).map_err(|e|e.to_string())?;r.check_in_world(st,d).map_err(|e|format!("Invalid named review: {e:?}"))?;
   let chosen=s(&d["chosen"]);let a=&r.appraisal.actions[chosen];*selected.entry(chosen.into()).or_default()+=1;
   *reasons.entry(serde_json::to_value(a.reason).unwrap().as_str().unwrap().into()).or_default()+=1;
   if let Some(risk)=current_risk(&r.appraisal,chosen) {
    risky.push(json!({"decision_id":d["id"],"day":d["day"],"actor_id":d["actor_id"],"actor_name":d["actor_name"],"household":d["group_id"],
     "chosen":chosen,"current_risk":risk,"has_safer_alternative":r.appraisal.has_safer_alternative,"selected_review":a,"observation":r.observation.meal,
     "counter":r.counter,"options":d["options"]}));
   }
  }
  let journal_events:Vec<_>=rows.iter().filter(|r|r["data"]["recovery_planning"]=="recovery_planning_v1").map(|r|{
   let e=&r["data"]["recovery_event"];json!({"id":r["id"],"day":i(&r["at"])/teros_simulation::DAY,"kind":r["kind"],"actor":r["data"]["attribution"],
    "intention":e["plan"]["id"],"author_id":e["plan"]["origin"]["author_id"],"author_name":e["plan"]["origin"]["author_name"],
    "source_action":e["plan"]["origin"]["decision"]["id"],"work":e["plan"]["origin"]["work"],"revision":e["plan"]["revision"],
    "previous_event":e["previous_event"],"status":e["plan"]["status"],"transition":e["transition"]})}).collect();
  let people=st["people"].as_object().unwrap();let dead:Vec<_>=people.values().filter(|p|p["alive"]==false).map(|p|json!({"id":p["id"],"name":p["name"],"household":p["household_id"],"born_day":p["born_day"],"died_day":p["died_day"]})).collect();
  let deaths=mortality_receipts(&rows);
  let sum=|k:&str|people.values().map(|p|i(&p["farming"][k])).sum::<i64>();
  Ok(json!({"day":w["regional_graph"]["simulation_day"],"living":people.values().filter(|p|p["alive"]==true).count(),"recorded_people":people.len(),"sites":array(&w["regional_graph"]["sites"]).len(),
   "selected_actions":selected,"selected_reasons":reasons,"unique_retained_recovery_choices":ds.len(),"risk_choices":risky,"risk_definition":"Selected projected starvation, positive offered projected starvation, or changed weights; a safe alternative alone is not danger.","journal_events":journal_events,
   "current_policy":st["frontier"]["recovery_planning"],"dead_people":dead,"death_events":deaths,
   "death_event_definition":"Retained execution receipts: population/frontier_starvation, armed_casualty, border_casualty; settlement/famine_death; group/starvation. Full rows preserve named attribution and causal links. Aggregate receipts may cover multiple people; event count is not a resident death count. Plans, projections, reconciliation and group dissolution are excluded.",
   "farmer_totals":{"spent_tool_uses":sum("spent_uses"),"sown_seeds":sum("sown_seeds"),"harvested_seeds":sum("harvested_seeds"),"food_contributed":sum("food_contributed")},
   "coverage":"Every retained current/archived recovery choice, deduplicated by actual decision ID; all durable journal events and current person/farming records. Legacy unmarked ordinary daily actions may have expired and are not invented. This audit does not create authority or prove forecasted work occurred."}))
 })??;
 Ok(json!({"kind":"teros_recovery_audit","format_version":1,"input":path,"input_sha256":stats.sha256,"input_bytes":stats.bytes,"audit_source_sha256":format!("{:x}",sha2::Sha256::digest(include_bytes!("recovery_audit.rs"))),
  "analysis_build":teros_simulation::capabilities::report()["build"],"report":report}))
}
fn run()->Result<(),String> {
 let args:Vec<_>=std::env::args().skip(1).collect();
 if args.len()!=1{return Err("Usage: recovery_audit WHOLE_WORLD.json".into());}
 let report=read_report(&args[0])?;
 let mut out=std::io::BufWriter::new(std::io::stdout().lock());
 serde_json::to_writer_pretty(&mut out,&report).map_err(|e|e.to_string())?;
 use std::io::Write;out.write_all(b"\n").and_then(|_|out.flush()).map_err(|e|e.to_string())
}
fn main(){if let Err(e)=run(){eprintln!("RECOVERY_AUDIT_ERROR {e}");std::process::exit(1);}}

#[cfg(test)]
mod tests {
 use super::*;
 fn world(active:bool)->Value {
  let mut o=json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,"biome":"forest",
   "initialization":"settlers","settler-parties":4,"arrival-layout":"clustered","food-support":"catchment",
   "founding-households":"varied_v1","founding-spacing":"local_claims_v1","founding-communities":"cofounding_v4",
   "frontier-farming":"household_v1","household-planning":"food_work_v1"});
  if active{o["recovery-planning"]=json!("recovery_planning_v1");o["recovery-danger-scale"]=json!(64);}
  let mut w=teros_simulation::geography::generate(&o).unwrap();teros_simulation::scheduler::initialize(&mut w).unwrap();
  teros_simulation::history::sample(&mut w,0);w
 }
 fn path(name:&str)->std::path::PathBuf {
  let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("build/recovery-audit-tests");std::fs::create_dir_all(&root).unwrap();
  root.join(format!("{}-{name}.json",std::process::id()))
 }
 #[test]
 fn natural_month_audit_deduplicates_named_proofs_and_reports_actual_work_without_mutation() {
  let mut w=world(true);for _ in 0..30{teros_simulation::scheduler::process_day(&mut w).unwrap();}
  let file=path("month");let bytes=serde_json::to_vec(&w).unwrap();std::fs::write(&file,&bytes).unwrap();
  let result=read_report(file.to_str().unwrap()).unwrap();let report=&result["report"];
  assert_eq!(report["living"],20);assert_eq!(report["day"],30);assert_eq!(result["input_bytes"],bytes.len());
  assert_eq!(result["audit_source_sha256"].as_str().unwrap().len(),64);
  let sum: i64=report["selected_actions"].as_object().unwrap().values().map(i).sum();
  assert_eq!(i(&report["unique_retained_recovery_choices"]),sum);assert!(sum>0);
  let actual=teros_simulation::chronicle::rows(&w["setting_history"]).unwrap();
  let journal=actual.iter().filter(|r|r["data"]["recovery_planning"]=="recovery_planning_v1").count();
  assert_eq!(array(&report["journal_events"]).len(),journal);assert!(journal>0);
  for event in array(&report["journal_events"]){assert!(!s(&event["author_name"]).is_empty());assert!(!s(&event["source_action"]).is_empty());}
  assert_eq!(std::fs::read(&file).unwrap(),bytes);
  w["setting_history"].as_object_mut().unwrap().remove("recovery_model");let bad=path("invalid");std::fs::write(&bad,serde_json::to_vec(&w).unwrap()).unwrap();
  assert!(read_report(bad.to_str().unwrap()).is_err());assert_eq!(std::fs::read(file).unwrap(),bytes);
 }
 #[test]
 fn disabled_world_has_no_invented_recovery_records_or_input_upgrade() {
  let w=world(false);let file=path("disabled");let bytes=serde_json::to_vec(&w).unwrap();std::fs::write(&file,&bytes).unwrap();
  let result=read_report(file.to_str().unwrap()).unwrap();assert_eq!(result["report"]["unique_retained_recovery_choices"],0);
  assert!(array(&result["report"]["journal_events"]).is_empty());assert!(result["report"]["current_policy"].is_null());
  assert_eq!(std::fs::read(file).unwrap(),bytes);
 }
 fn appraisal(carried:i64,hunger:i64,rest:i64,forage:i64)->teros_simulation::residents::recovery_appraisal::Appraisal {
  use teros_simulation::residents::recovery_appraisal::{self as math,MealContext,OfferedAction,Effect};
  math::appraise(&MealContext{day:1,observed_day:1,population:4,carried_food:carried,underfed_days:hunger,fatigue:0},
   &[OfferedAction{action:"rest".into(),weight:rest,effect:Effect::Rest},
     OfferedAction{action:"forage".into(),weight:forage,effect:Effect::Forage{workers:2,yield_per_worker:4,accessible_food:40}}],16).unwrap()
 }
 #[test]
 fn healthy_safe_choices_do_not_become_risk_rows() {
  let a=appraisal(4,0,100,100);assert!(a.has_safer_alternative);
  assert!(current_risk(&a,"rest").is_none());assert!(current_risk(&a,"forage").is_none());
 }
 #[test]
 fn imminent_meal_risk_identifies_dangerous_offer_and_actual_selected_projection() {
  let a=appraisal(0,2,100,100);let r=current_risk(&a,"forage").unwrap();
  assert_eq!(r["selected_projected_starvation"],false);assert_eq!(r["positive_fatal_options"],json!(["rest"]));
  assert_eq!(r["adjusted_options"],json!(["rest"]));
  assert_eq!(current_risk(&a,"rest").unwrap()["selected_projected_starvation"],true);
 }
 #[test]
 fn zero_preference_is_not_an_offered_risk_but_selected_zero_total_fallback_still_is() {
  assert!(current_risk(&appraisal(0,2,0,100),"forage").is_none());
  let r=current_risk(&appraisal(0,2,0,0),"rest").unwrap();assert_eq!(r["selected_projected_starvation"],true);
  assert!(array(&r["positive_fatal_options"]).is_empty());assert!(array(&r["adjusted_options"]).is_empty());
 }

 #[test]
 fn observed_famine_receipt_retains_its_named_person_link_without_counting_it_twice() {
  let capture:Value=serde_json::from_str(include_str!("../tests/fixtures/recovery-mortality-day300.json")).unwrap();
  let rows=array(&capture["events"]);let receipts=mortality_receipts(rows);
  assert_eq!(receipts.len(),1);
  let death=&receipts[0];let link=rows.iter().find(|r|r["kind"]=="people_changed").unwrap();
  assert_eq!(death["id"],153867);assert_eq!(death["domain"],"settlement");
  assert_eq!(death["data"]["population_before"],8);assert_eq!(death["data"]["population_after"],7);
  assert_eq!(link["cause"],format!("history/{}",death["id"]));
  assert_eq!(link["data"]["people"],json!([capture["person"]["id"]]));
  assert_eq!(link["data"]["names"],json!(["Rowan Juniperborne"]));
  assert_eq!(death["data"]["attribution"]["group_name"],"Rowanhollow 7");
  assert!(death["data"]["archive_evidence"]["decisions"].as_object().unwrap().is_empty());
  assert_eq!(death,rows.iter().find(|r|r["id"]==153867).unwrap());
 }

}
