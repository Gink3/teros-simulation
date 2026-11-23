use serde_json::{json,Value};
use teros_simulation::{history,residents::{self,cofounding::{Proposal,registry::{self,Registry}}}};

pub fn fixture() -> (Value, Vec<String>) {
    let mut world=json!({"regional_graph":{"world":"w","simulation_day":0,"sites":[]},
        "society":{"world":"w","seed":42,"people":{},"groups":{},"decisions":{},
        "frontier":{"parties":{}},"admissions":{"pending":{},"records":{}},"labor":{}}});
    for h in ["a","b","c"] {
        let ids:Vec<_>=(0..3).map(|n|format!("{h}/{n}")).collect();
        world["society"]["frontier"]["parties"][h]=json!({"id":h,"name":format!("House {h}"),
            "status":"searching","household_members":ids,"arrival_group":"cohort","chunk":[4,5],
            "travel":{},"project":{"reserved_timber":0,"labor":0},"food":42,"timber":0,
            "tools":{"axe":1},"tool_uses":40,"known":{"4,5":{"viable":true,"water":true,"observed_day":0}}});
        world["society"]["groups"][h]=json!({"name":format!("House {h}")});
        for (n,id) in ids.iter().enumerate() {
            world["society"]["people"][id]=json!({"id":id,"name":format!("Named {id}"),"alive":true,
                "household_id":h,"location":h,"born_day":if n<2 {-30*365} else {-5*365},
                "decision_counter":n,"weights":{"settlement_join":100,"wait":0},"reproductive":{"pregnancy":{}}});
        }
    }
    world["setting_history"]=history::empty("w");
    (world,vec!["a".into(),"b".into()])
}

pub fn proposal(world:&Value,id:&str,proposer:&str,ids:&[String],day:i64)->Proposal {
    Proposal::local(&world["society"],&world["regional_graph"],id,proposer,ids,day).unwrap()
}

pub fn action(world:&mut Value,p:&Proposal,h:&str,kind:&str,day:i64)->String {
    world["regional_graph"]["simulation_day"]=json!(day-1);
    let id=format!("{}/{h}/{kind}/day/{day}",p.id);
    let workers=if kind=="cofounding_consent" {p.households[h].adults.clone()}
        else {vec![p.households[h].adults[0].clone()]};
    let actor=&workers[0];
    let counters:serde_json::Map<String,Value>=workers.iter().map(|id|
        (id.clone(),world["society"]["people"][id]["decision_counter"].clone())).collect();
    let decision=json!({"id":id,"day":day,"accepted":true,"action":kind,"chosen":kind,
        "actor_id":actor,"actor_name":world["society"]["people"][actor]["name"],
        "group_id":h,"group_name":format!("House {h}"),"member_ids":workers,
        "cofounding_context":{"proposal":p,"counters":counters}});
    world["society"]["decisions"][&id]=decision.clone();
    assert!(residents::reserve_labor_in_state(&mut world["society"],day,&id,kind,h,&workers));
    history::record(world,"decision",kind,h,json!({"action_id":id,"decision":decision}),day,
        "known co-arrival opportunity",json!(p.chunk));
    id
}

pub fn register(world:&mut Value,p:&Proposal,day:i64) {
    let a=action(world,p,&p.proposer,"cofounding_propose",day);
    registry::register_draft(world,p.clone(),&a,day).unwrap();
}

pub fn respond(world:&mut Value,p:&Proposal,h:&str,day:i64) {
    let a=action(world,p,h,"cofounding_consent",day);
    registry::respond_draft(world,&p.id,h,&a,day).unwrap();
}

pub fn book(world:&Value,day:i64)->Registry {
    registry::load(&world["society"],&world["regional_graph"],day).unwrap()
}
