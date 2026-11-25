//! Retained starvation evidence, never a survival policy or inferred permission.
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{collections::BTreeMap,fs::File,io::{self,Write},time::Instant};
use teros_simulation::{native_document::NativeDocument,util::s};

fn meal(row:&Value)->Value{
    let v=&row["data"]["meal"];
    if v.is_null(){return json!({"status":"not_recorded"});}
    let numbers:Option<Vec<i64>>=["needed","opening_food","consumed","closing_food"].iter()
        .map(|k|v[*k].as_i64().filter(|n|*n>=0)).collect();
    let Some(n)=numbers else{return json!({"status":"invalid_retained_meal","record":v});};
    if n[0]==0||n[2]!=n[0].min(n[1])||n[1].checked_sub(n[2])!=Some(n[3]){
        return json!({"status":"invalid_retained_meal","record":v});
    }
    json!({"status":if n[2]<n[0]{"recorded_short_meal"}else{"recorded_full_meal"},
        "needed":n[0],"opening_food":n[1],"consumed":n[2],"closing_food":n[3],"shortfall":n[0]-n[2]})
}
fn inspect_rows(rows:&[Value])->Result<Value,String>{
    let mut ids=std::collections::BTreeSet::new();
    let mut by_action:BTreeMap<&str,Vec<&Value>>=BTreeMap::new();
    for row in rows{
        let id=row["id"].as_i64().filter(|n|*n>0).ok_or("Invalid retained event ID")?;
        if !ids.insert(id){return Err("Duplicate retained event ID".into());}
        let action=s(&row["data"]["action_id"]);
        if !action.is_empty(){by_action.entry(action).or_default().push(row);}
    }
    let mut incidents=Vec::new();let mut totals:BTreeMap<String,usize>=BTreeMap::new();
    for row in rows.iter().filter(|r|["frontier_starvation","famine_death"].contains(&s(&r["kind"]))){
        let at=row["at"].as_i64().filter(|n|*n>=0&&*n%teros_simulation::DAY==0).ok_or("Invalid incident day")?;
        let action=s(&row["data"]["action_id"]);let household=s(&row["subject"]);
        let proof=&row["data"]["archive_evidence"]["decisions"][action];
        let decision_status=if action.is_empty(){"no_character_decision_recorded"}
            else if proof.is_null(){"retained_decision_unavailable"}
            else if proof["id"]!=action||!teros_simulation::chronicle::decision_proof(proof,at)
                ||proof["day"].as_i64().and_then(|d|d.checked_mul(teros_simulation::DAY))!=Some(at)
                ||proof["group_id"]!=household||proof["accepted"]!=true
                ||s(&row["cause"])!=format!("decision/{action}") {"retained_decision_binding_invalid"}
            else{"retained_named_decision_bound"};
        let siblings:Vec<_>=by_action.get(action).into_iter().flatten()
            .filter(|r|r["at"]==at&&r["subject"]==household&&r["id"]!=row["id"])
            .map(|r|json!({"id":r["id"],"kind":r["kind"],"domain":r["domain"],"effects":r["data"]["effects"],"people":r["data"]["people"],"names":r["data"]["names"],"process":r["data"]["process"],"cause":r["cause"]})).collect();
        let mut victims=Vec::new();
        if !s(&row["data"]["person_id"]).is_empty(){victims.push(json!({"id":row["data"]["person_id"],"name":row["data"]["person_name"],"source_event":row["id"]}));}
        for receipt in &siblings {
            if receipt["kind"]!="people_changed"||receipt["domain"]!="population"||receipt["process"]!=row["kind"]
                ||receipt["cause"]!=format!("history/{}",row["id"].as_i64().unwrap()){continue;}
            if let (Some(people),Some(names))=(receipt["people"].as_array(),receipt["names"].as_array()){
                if people.len()!=names.len(){return Err("Inconsistent retained victim names".into());}
                for (id,name) in people.iter().zip(names){
                    if id.as_str().map_or(true,str::is_empty)||name.as_str().map_or(true,str::is_empty){return Err("Invalid retained victim identity".into());}
                    victims.push(json!({"id":id,"name":name,"source_event":receipt["id"]}));
                }
            }
        }
        let balance=meal(row);let key=format!("{}:{}:{}",s(&row["kind"]),decision_status,s(&balance["status"]));
        *totals.entry(key).or_default()+=1;
        incidents.push(json!({"event_id":row["id"],"kind":row["kind"],"day":at/teros_simulation::DAY,
            "subject_id":row["subject"],"cause":row["cause"],"attribution":row["data"]["attribution"],
            "victims":victims,
            "decision_status":decision_status,"decision":if decision_status=="retained_named_decision_bound"{proof.clone()}else{Value::Null},
            "meal":balance,"same_action_retained_receipts":siblings}));
    }
    incidents.sort_by_key(|v|v["event_id"].as_i64().unwrap());
    Ok(json!({"retained_event_rows":rows.len(),"incident_count":incidents.len(),"counts":totals,"incidents":incidents,
        "limits":"All starvation/famine incidents in decoded retained archive plus current ring, not all historical meals. Missing meal/decision/name stays unknown. Same-action receipts are retained effects, not proof that they preceded the meal or that a different action could save anyone. Current residents, stocks, permissions, preferences and names are never substituted. Shortfall is physical retained meal arithmetic, not an executable help request or donor surplus. No simulation, RNG, policy or world mutation. Use full CLI validation separately."}))
}
struct Writer{hash:Sha256,bytes:u64}
impl Write for Writer{
    fn write(&mut self,b:&[u8])->io::Result<usize>{self.hash.update(b);self.bytes+=b.len()as u64;Ok(b.len())}
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
fn digest(owner:&NativeDocument)->Result<Value,String>{
    let mut w=Writer{hash:Sha256::new(),bytes:0};serde_json::to_writer(&mut w,owner).map_err(|e|e.to_string())?;
    Ok(json!({"bytes":w.bytes,"sha256":format!("{:x}",w.hash.finalize())}))
}
fn report(path:&str)->Result<Value,String>{
    let started=Instant::now();let(mut owner,input)=NativeDocument::read_hashed(File::open(path).map_err(|e|e.to_string())?)?;
    let before=digest(&owner)?;
    let data=owner.with_world(|w|->Result<Value,String>{
        let rows=teros_simulation::chronicle::rows(&w["setting_history"])?;inspect_rows(&rows)
    })??;
    let after=digest(&owner)?;if before!=after{return Err("Read-only history inspection changed complete owner".into());}
    Ok(json!({"kind":"teros_food_deficit_history","format_version":2,"input":path,"input_bytes":input.bytes,"input_sha256":input.sha256,
        "source_sha256":format!("{:x}",Sha256::digest(include_bytes!("food_deficit_history.rs"))),
        "analysis_build":teros_simulation::capabilities::report()["build"],"whole_owner_before":before,"whole_owner_after":after,
        "data":data,"read_observe_digest_seconds":started.elapsed().as_secs_f64()}))
}
fn main(){let args:Vec<_>=std::env::args().collect();let result=if args.len()==2{report(&args[1])}else{Err("Usage: food_deficit_history WHOLE_WORLD.json".into())};
    match result{Ok(v)=>println!("{}",serde_json::to_string_pretty(&v).unwrap()),Err(e)=>{eprintln!("FOOD_DEFICIT_HISTORY_ERROR {e}");std::process::exit(1)}}}
#[cfg(test)]mod tests{
    use super::*;
    fn row()->Value{json!({"id":1,"kind":"frontier_starvation","subject":"h","at":10*teros_simulation::DAY,"cause":"decision/a",
        "data":{"action_id":"a","person_id":"child","person_name":"Retained Child","meal":{"needed":7,"opening_food":4,"consumed":4,"closing_food":0},
        "archive_evidence":{"decisions":{"a":{"id":"a","actor_id":"adult","actor_name":"Retained Adult","action":"forage","chosen":"forage","accepted":true,"group_id":"h","day":10}}}}})}
    #[test]fn exact_meal_shortfall_and_named_cause_survive_without_current_registry(){
        let r=row();let report=inspect_rows(&[r]).unwrap();let x=&report["incidents"][0];assert_eq!(x["meal"]["shortfall"],3);
        assert_eq!(x["decision_status"],"retained_named_decision_bound");assert_eq!(x["decision"]["actor_name"],"Retained Adult");
        assert_eq!(x["victims"][0]["name"],"Retained Child");
    }
    #[test]fn absent_proof_and_meal_never_become_zero_or_named_decisions(){
        let mut r=row();r["data"].as_object_mut().unwrap().remove("meal");r["data"].as_object_mut().unwrap().remove("archive_evidence");
        let x=inspect_rows(&[r]).unwrap();assert_eq!(x["incidents"][0]["meal"]["status"],"not_recorded");
        assert_eq!(x["incidents"][0]["decision_status"],"retained_decision_unavailable");assert!(x["incidents"][0]["decision"].is_null());
    }
    #[test]fn foreign_day_household_cause_and_refused_proofs_are_not_bound(){
        for (key,value)in [("day",json!(9)),("group_id",json!("other")),("accepted",json!(false)),("id",json!("other"))]{
            let mut r=row();r["data"]["archive_evidence"]["decisions"]["a"][key]=value;
            assert_eq!(inspect_rows(&[r]).unwrap()["incidents"][0]["decision_status"],"retained_decision_binding_invalid");
        }
        let mut r=row();r["cause"]=json!("another_cause");assert_eq!(inspect_rows(&[r]).unwrap()["incidents"][0]["decision_status"],"retained_decision_binding_invalid");
    }
    #[test]fn invalid_balances_are_exposed_not_repaired(){
        for (key,value)in [("needed",json!(0)),("consumed",json!(5)),("opening_food",json!(-1)),("closing_food",json!(1)),("needed",json!("7"))]{
            let mut r=row();r["data"]["meal"][key]=value;assert_eq!(meal(&r)["status"],"invalid_retained_meal");
        }
    }
    #[test]fn siblings_require_exact_action_day_and_household_and_events_are_unique(){
        let r=row();let mut good=r.clone();good["id"]=json!(2);good["kind"]=json!("foraged");good["data"]["effects"]=json!({"food":4});
        let mut foreign=good.clone();foreign["id"]=json!(3);foreign["subject"]=json!("other");
        let mut later=good.clone();later["id"]=json!(4);later["at"]=json!(11*teros_simulation::DAY);
        assert_eq!(inspect_rows(&[r.clone(),good,foreign,later]).unwrap()["incidents"][0]["same_action_retained_receipts"].as_array().unwrap().len(),1);
        assert!(inspect_rows(&[r.clone(),r]).is_err());
    }
    #[test]fn famine_victims_require_retained_named_population_receipt_with_exact_parent(){
        let mut root=row();root["kind"]=json!("famine_death");root["data"].as_object_mut().unwrap().remove("person_id");
        let child=json!({"id":2,"at":root["at"],"subject":"h","domain":"population","kind":"people_changed","cause":"history/1",
            "data":{"action_id":"a","process":"famine_death","people":["victim"],"names":["Old Name"]}});
        let x=inspect_rows(&[root.clone(),child.clone()]).unwrap();assert_eq!(x["incidents"][0]["victims"][0]["name"],"Old Name");
        let mut foreign=child.clone();foreign["cause"]=json!("history/other");assert!(inspect_rows(&[root.clone(),foreign]).unwrap()["incidents"][0]["victims"].as_array().unwrap().is_empty());
        let mut invalid=child;invalid["data"]["names"]=json!([]);assert!(inspect_rows(&[root,invalid]).is_err());
    }
    #[test]fn process_attribution_stays_process_attribution(){
        let mut r=row();r["kind"]=json!("famine_death");r["data"].as_object_mut().unwrap().remove("action_id");r["data"].as_object_mut().unwrap().remove("meal");
        let x=inspect_rows(&[r]).unwrap();assert_eq!(x["incidents"][0]["decision_status"],"no_character_decision_recorded");
    }
}
