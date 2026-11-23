use serde_json::{json,Value};
use teros_simulation::{history,residents::{self,cofounding::{construction,Proposal}}};
use super::shared::book;

pub fn work_action(w:&mut Value,p:&Proposal,h:&str,day:i64,unit:i64,members:&[&str])->String {
    w["regional_graph"]["simulation_day"]=json!(day-1);
    let a=format!("{}/{h}/cofounding_build/day/{day}",p.id);
    let workers:Vec<_>=members.iter().map(|id|id.to_string()).collect();
    let decision=json!({"id":a,"day":day,"accepted":true,"action":"cofounding_build","chosen":"cofounding_build",
        "actor_id":workers[0],"actor_name":w["society"]["people"][&workers[0]]["name"],"group_id":h,
        "group_name":format!("House {h}"),"member_ids":workers,"cofounding_context":{"proposal":p,"unit":unit}});
    w["society"]["decisions"][&a]=decision.clone();
    let _=residents::reserve_labor_in_state(&mut w["society"],day,&a,"cofounding_build",h,&workers);
    history::record(w,"decision","cofounding_build",h,json!({"action_id":a,"decision":decision}),day,"signed shared project",json!(p.chunk));a
}
pub fn build(w:&mut Value,p:&Proposal,h:&str,day:i64,unit:i64,members:&[&str])->Value {
    let a=work_action(w,p,h,day,unit,members);construction::build(w,&p.id,&a,day).unwrap()
}
pub fn progress(w:&Value,p:&Proposal,day:i64)->construction::Progress {
    let b=book(w,day);construction::replay(b.records[&p.id].camp.as_ref().unwrap(),p,day).unwrap()
}
pub fn finish_first(w:&mut Value,p:&Proposal) {
    for (h,day,crew) in [("a",5,vec!["a/0","a/1"]),("b",5,vec!["b/0","b/1"]),
        ("a",6,vec!["a/0","a/1"]),("b",6,vec!["b/0","b/1"])] {
        assert!(build(w,p,h,day,0,&crew).get("history_id").is_some());
    }
}
