//! Public encounter evidence for an immediately addressed, already-paid ask.
//! Hearing is an observation, not a listener decision, work claim or consent.
use super::book::PublishedNeed;
use crate::{residents::food_aid::Member,util::s};
use serde::{Serialize,Deserialize};
use serde_json::Value;
pub const RULE:&str="same_macro_chunk_v1";
pub const STORE_RULE:&str="same_macro_chunk_store_v1";
pub const CIVIC_RULE:&str="same_macro_chunk_settlement_resident_v1";
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Error{Frame,Shape,Unavailable}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contact{
    pub version:u32,pub rule:String,pub world:String,pub day:i64,
    pub household:String,pub household_name:String,pub member:Member,pub chunk:[i64;2],
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Communication{pub publication:PublishedNeed,pub contact:Contact}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeardNeed{
    pub receipt:i64,pub publication:PublishedNeed,pub listener:String,pub listener_name:String,pub heard_day:i64,
}
impl HeardNeed{
    pub fn check_shape(&self)->Result<(),Error>{
        self.publication.need.check_shape().map_err(|_|Error::Shape)?;let n=&self.publication.need;
        if self.publication.receipt<=0||self.receipt<=self.publication.receipt||self.listener.is_empty()||self.listener_name.is_empty()
            ||self.listener==n.author||self.heard_day!=n.observed_day||self.heard_day>n.expires_day{return Err(Error::Shape);}Ok(())
    }
}
impl Contact{
    pub fn check_shape(&self)->Result<(),Error>{
        if self.version!=1||![RULE,STORE_RULE,CIVIC_RULE].contains(&self.rule.as_str())||self.world.is_empty()||self.day<1||self.household.is_empty()||self.household_name.is_empty()
            ||self.member.id.is_empty()||self.member.name.is_empty()||self.chunk.iter().any(|n|*n<0)
            ||!self.day.checked_sub(self.member.born_day).is_some_and(|age|age>=16*365){return Err(Error::Shape);}Ok(())
    }
}
impl Communication{
    pub fn check_shape(&self)->Result<(),Error>{
        self.contact.check_shape()?;self.publication.need.check_shape().map_err(|_|Error::Shape)?;
        let n=&self.publication.need;let c=&self.contact;
        if self.publication.receipt<=0||c.world!=n.world||c.day!=n.observed_day||c.day>n.expires_day||c.chunk!=n.chunk
            ||c.household==n.household||c.member.id==n.author{return Err(Error::Shape);}Ok(())
    }
    pub fn public_view(&self,receipt:i64)->HeardNeed{
        HeardNeed{receipt,publication:self.publication.clone(),listener:self.contact.member.id.clone(),
            listener_name:self.contact.member.name.clone(),heard_day:self.contact.day}
    }
}
fn party(state:&Value,graph:&Value,id:&str,day:i64)->Result<([i64;2],String),Error>{
    let p=&state["frontier"]["parties"][id];
    if id.is_empty()||p["id"]!=id||s(&p["name"]).is_empty(){return Err(Error::Frame);}
    match s(&p["status"]){"searching"|"camped"=>{},"established"|"dissolved"=>return Err(Error::Unavailable),_=>return Err(Error::Frame)}
    if p["last_day"].as_i64().map_or(true,|n|n<0||n>day){return Err(Error::Frame);}
    if !p["travel"].as_object().ok_or(Error::Frame)?.is_empty(){return Err(Error::Unavailable);}
    let chunk:[i64;2]=serde_json::from_value(p["chunk"].clone()).map_err(|_|Error::Frame)?;
    let grid:[i64;2]=serde_json::from_value(graph["chunk_grid"].clone()).map_err(|_|Error::Frame)?;
    if(0..2).any(|n|grid[n]<=0||chunk[n]<0||chunk[n]>=grid[n]){return Err(Error::Frame);}
    Ok((chunk,s(&p["name"]).into()))
}
fn member(state:&Value,household:&str,id:&str,day:i64)->Result<Member,Error>{
    let people=state["people"].as_object().ok_or(Error::Frame)?;let p=people.get(id).ok_or(Error::Unavailable)?;
    if p["id"]!=id||s(&p["name"]).is_empty(){return Err(Error::Frame);}
    if !p["alive"].as_bool().ok_or(Error::Frame)?||p["household_id"]!=household||p["location"]!=household{return Err(Error::Unavailable);}
    let roster=crate::residents::food_context::members(state,household).map_err(|_|Error::Frame)?;
    if !roster.iter().any(|p|p==id){return Err(Error::Unavailable);}
    let born=p["born_day"].as_i64().ok_or(Error::Frame)?;
    let age=day.checked_sub(born).filter(|age|*age>=0).ok_or(Error::Frame)?;
    if age<16*365{return Err(Error::Unavailable);}
    Ok(Member{id:id.into(),name:s(&p["name"]).into(),born_day:born})
}
/// Current recorded encounter under the existing coarse same-chunk contact
/// abstraction, not detailed tile LOS or a route/courier promise. Reads names,
/// identity, age, alive/location/roster and travel facts only. Never reads the
/// listener's food, hunger, fatigue, labor, inventory or personal weights.
pub fn observe(world:&Value,household:&str,author:&str,listener:&str,day:i64)->Result<Contact,Error>{
    let _scope=crate::profiling::scope("food_request.contact");let state=&world["society"];let graph=&world["regional_graph"];
    if world["setting_history"]["world"]!=state["world"]{return Err(Error::Frame);}
    let rules=super::policy::saved_rules(world).map_err(|_|Error::Frame)?;
    observe_in_scope(state,graph,household,author,listener,day,rules.as_ref().and_then(|r|r.contact_scope.as_ref()))
}
pub(super) fn observe_in_scope(state:&Value,graph:&Value,household:&str,author:&str,listener:&str,day:i64,scope:Option<&super::choices::ContactScope>)->Result<Contact,Error>{
    super::super::frame(state,graph,day).map_err(|_|Error::Frame)?;
    let(own,_)=party(state,graph,household,day)?;member(state,household,author,day)?;
    let other=s(&state["people"][listener]["household_id"]);
    if other.is_empty()||other==household{return Err(Error::Unavailable);}
    if state["frontier"]["parties"][other]["status"]=="established"{
        let civic=scope.is_some();
        if !civic&&state["food_aid"]["store_food"]["automatic"]["model"]!=crate::residents::food_aid::stores::policy::MODEL{return Err(Error::Unavailable);}
        let p=&state["frontier"]["parties"][other];let place=s(&p["settlement_id"]);let person=&state["people"][listener];
        let site=crate::util::array(&graph["sites"]).iter().find(|t|t["id"]==place).ok_or(Error::Frame)?;
        if site["kind"]!="settlement"||["ruined","abandoned"].contains(&s(&site["status"]))||(!civic&&site["owner_household"]!=other)||site["chunk"]!=serde_json::json!(own)
            ||person["alive"]!=true||person["id"]!=listener||person["location"]!=place||!crate::util::array(&p["household_members"]).iter().any(|id|*id==listener){return Err(Error::Unavailable);}
        let born=person["born_day"].as_i64().ok_or(Error::Frame)?;let age=day.checked_sub(born).filter(|n|*n>=0).ok_or(Error::Frame)?;if age<16*365{return Err(Error::Unavailable);}
        let c=Contact{version:1,rule:if civic{CIVIC_RULE}else{STORE_RULE}.into(),world:s(&state["world"]).into(),day,household:other.into(),household_name:s(&p["name"]).into(),member:Member{id:listener.into(),name:s(&person["name"]).into(),born_day:born},chunk:own};c.check_shape()?;return Ok(c);
    }
    let(chunk,name)=party(state,graph,other,day)?;
    if chunk!=own{return Err(Error::Unavailable);}
    let contact=Contact{version:1,rule:RULE.into(),world:s(&state["world"]).into(),day,household:other.into(),household_name:name,
        member:member(state,other,listener,day)?,chunk};contact.check_shape()?;Ok(contact)
}

#[cfg(test)]mod tests{
    use super::*;
    use super::super::{book::{self,Baseline,Book},Intent,ACTION};
    use serde_json::json;
    // Controlled named choices and source-equation meal, not a naturally
    // selected request or complete generated simulation world.
    fn ready(targeted:bool)->(Value,Intent,i64,Book){
        let(mut w,mut intent,_)=super::super::meal::tests::prepared();
        for(h,id,name)in [("d","listener","Dale"),("u","bystander","Una")]{
            w["society"]["frontier"]["parties"][h]=json!({"id":h,"name":format!("House {name}"),"status":"camped","last_day":9,"travel":{},"chunk":[1,1],"household_members":[id]});
            w["society"]["people"][id]=json!({"id":id,"name":name,"alive":true,"household_id":h,"location":h,"born_day":-9000,"decision_counter":17});
        }
        if targeted{intent.decision["food_request_context"]["contact"]=json!(observe(&w,"h","adult","listener",10).unwrap());}
        let action=intent.decision["id"].as_str().unwrap().to_owned();
        w["setting_history"]=crate::history::empty("world");
        w["society"]["decisions"][&action]=intent.decision.clone();
        intent=super::super::bind(&w,&intent.request,&action).unwrap();
        let receipt=crate::history::record(&mut w,"decision",ACTION,"h",json!({"action_id":action,"decision":intent.decision}),10,"frontier_needs",json!([1,1]));
        super::super::meal::tests::eat(&mut w);
        w["society"]["frontier"]["parties"]["h"]["ledger"]["labor"]=json!(0);
        (w,intent,receipt,Book::empty(Baseline{version:1,world:"world".into(),day:9,sequence:0}).unwrap())
    }
    fn opened()->(Value,Book,i64){
        let(mut w,intent,parent,mut b)=ready(true);
        let publication=book::publish_in(&mut w,&mut b,&intent,parent).unwrap();(w,b,publication)
    }
    #[test]fn contact_reads_public_presence_without_private_stock_or_worker_availability(){
        let(mut w,_,_,_)=ready(true);let before=w.clone();let contact=observe(&w,"h","adult","listener",10).unwrap();assert_eq!(w,before);
        w["society"]["frontier"]["parties"]["d"]["food"]=json!(999999);
        w["society"]["frontier"]["parties"]["d"]["hunger"]=json!(999999);
        w["society"]["frontier"]["parties"]["d"]["fatigue"]=json!(999999);
        w["society"]["people"]["listener"]["weights"]=json!({"charity":0});
        w["society"]["labor"]["day"]=json!(10);w["society"]["labor"]["claims"]["listener"]=json!("working");
        let before=w.clone();assert_eq!(observe(&w,"h","adult","listener",10).unwrap(),contact);assert_eq!(w,before);
        for kind in ["dead","child","travel","chunk","location","malformed"]{
            let mut changed=w.clone();
            match kind{
                "dead"=>changed["society"]["people"]["listener"]["alive"]=json!(false),
                "child"=>changed["society"]["people"]["listener"]["born_day"]=json!(0),
                "travel"=>changed["society"]["frontier"]["parties"]["d"]["travel"]=json!({"remaining":1}),
                "chunk"=>changed["society"]["frontier"]["parties"]["d"]["chunk"]=json!([2,1]),
                "location"=>changed["society"]["people"]["listener"]["location"]=json!("away"),
                _=>changed["society"]["people"]["listener"]["alive"]=json!("invalid"),
            }
            let old=changed.clone();assert!(observe(&changed,"h","adult","listener",10).is_err(),"{kind}");assert_eq!(changed,old);
        }
    }
    #[test]fn only_selected_listener_hears_without_work_food_or_independent_decision(){
        let(mut w,mut b,publication)=opened();
        assert_eq!(b.public_needs(&w,10).unwrap().len(),1);
        assert!(b.known_needs(&w,"listener",10).unwrap().is_empty());assert!(b.known_needs(&w,"bystander",10).unwrap().is_empty());
        w["society"]["labor"]["claims"]["listener"]=json!("working");
        let society=w["society"].clone();let graph=w["regional_graph"].clone();
        let heard=book::communicate_in(&mut w,&mut b,publication,"listener",10).unwrap();
        assert_eq!(w["society"],society);assert_eq!(w["regional_graph"],graph);
        let known=b.known_needs(&w,"listener",10).unwrap();assert_eq!(known.len(),1);assert_eq!(known[0].receipt,heard);assert_eq!(known[0].publication.receipt,publication);
        assert!(b.known_needs(&w,"bystander",10).unwrap().is_empty());
        let encoded=serde_json::to_string(&known).unwrap();
        for private in ["born_day","before_meal","carried_food","consumed_ledger","decision_counter"]{assert!(!encoded.contains(private));}
        let old=(w.clone(),b.clone());assert_eq!(book::communicate_in(&mut w,&mut b,publication,"listener",10),Err(book::Error::AlreadyHeard));assert_eq!((w,b),old);
    }
    #[test]fn changed_contacts_and_unselected_recipients_refuse_before_writes(){
        for kind in ["dead","moved","travel","renamed","malformed","wrong_listener"]{
            let(mut w,mut b,publication)=opened();
            match kind{
                "dead"=>w["society"]["people"]["listener"]["alive"]=json!(false),
                "moved"=>w["society"]["frontier"]["parties"]["d"]["chunk"]=json!([2,1]),
                "travel"=>w["society"]["frontier"]["parties"]["d"]["travel"]=json!({"remaining":1}),
                "renamed"=>w["society"]["people"]["listener"]["name"]=json!("Other"),
                "malformed"=>w["society"]["people"]["listener"]["alive"]=json!("invalid"),_=>{},
            }
            let old=(w.clone(),b.clone());let listener=if kind=="wrong_listener"{"bystander"}else{"listener"};
            let error=book::communicate_in(&mut w,&mut b,publication,listener,10).unwrap_err();
            assert_eq!(book::is_refusal(&error),!["malformed","wrong_listener"].contains(&kind),"{kind}: {error:?}");assert_eq!((w,b),old,"{kind}");
        }
    }
    #[test]fn unaddressed_publication_cannot_be_retrofitted_into_contact_knowledge(){
        let(mut w,intent,parent,mut b)=ready(false);let publication=book::publish_in(&mut w,&mut b,&intent,parent).unwrap();
        let contact=observe(&w,"h","adult","listener",10).unwrap();
        w["society"]["decisions"][intent.decision["id"].as_str().unwrap()]["food_request_context"]["contact"]=json!(contact);
        let old=(w.clone(),b.clone());assert_eq!(book::communicate_in(&mut w,&mut b,publication,"listener",10),Err(book::Error::Proof));assert_eq!((w.clone(),b.clone()),old);
        assert!(b.known_needs(&w,"listener",10).unwrap().is_empty());
    }
    #[test]fn expiry_removes_current_knowledge_without_rewriting_the_hearing(){
        let(mut w,mut b,publication)=opened();book::communicate_in(&mut w,&mut b,publication,"listener",10).unwrap();
        w["regional_graph"]["simulation_day"]=json!(11);w["regional_graph"]["day_work"]["day"]=json!(12);
        assert!(b.known_needs(&w,"listener",12).unwrap().is_empty());let soc=w["society"].clone();let graph=w["regional_graph"].clone();
        assert_eq!(book::expire_due_in(&mut w,&mut b,12).unwrap().len(),1);
        assert!(b.known_needs(&w,"listener",12).unwrap().is_empty());assert_eq!(w["society"],soc);assert_eq!(w["regional_graph"],graph);
        assert!(serde_json::to_value(&b).unwrap().get("heard").is_none());
        assert!(crate::chronicle::rows(&w["setting_history"]).unwrap().iter().any(|r|r["kind"]=="food_request_heard"));
    }
    #[test]fn renewed_publication_requires_a_new_actual_hearing(){
        let(mut w,mut b,first)=opened();book::communicate_in(&mut w,&mut b,first,"listener",10).unwrap();
        // Controlled later entered boundary, not a simulated skipped day.
        w["regional_graph"]["simulation_day"]=json!(11);w["regional_graph"]["day_work"]["day"]=json!(12);
        book::expire_due_in(&mut w,&mut b,12).unwrap();
        w["society"]["frontier"]["parties"]["h"]["last_day"]=json!(12);
        w["society"]["frontier"]["parties"]["h"]["fatigue"]=json!(0);
        let request=super::super::draft(&w["society"],&w["regional_graph"],"h","adult",12,13).unwrap();
        let contact=observe(&w,"h","adult","listener",12).unwrap();let action="world/frontier/h/day/12";
        let decision=json!({"id":action,"day":12,"action":ACTION,"chosen":ACTION,"accepted":true,"actor_id":"adult","actor_name":"adult","group_id":"h","group_name":"Household","member_ids":["adult"],"options":{ACTION:1,"rest":1},"food_request_context":{"request":request,"contact":contact}});
        w["society"]["decisions"][action]=decision.clone();let intent=super::super::bind(&w,&request,action).unwrap();
        let parent=crate::history::record(&mut w,"decision",ACTION,"h",json!({"action_id":action,"decision":decision}),12,"frontier_needs",json!([1,1]));
        w["society"]["frontier"]["parties"]["h"]["hunger"]=json!(2);
        crate::residents::politics::meal(&mut w["society"],"h",12,0,2,"frontier_subsistence/h/day/12");
        let second=book::publish_in(&mut w,&mut b,&intent,parent).unwrap();assert_ne!(first,second);
        assert_eq!(b.public_needs(&w,12).unwrap().len(),1);assert!(b.known_needs(&w,"listener",12).unwrap().is_empty());
        book::communicate_in(&mut w,&mut b,second,"listener",12).unwrap();let known=b.known_needs(&w,"listener",12).unwrap();
        assert_eq!(known.len(),1);assert_eq!(known[0].publication.receipt,second);assert_eq!(known[0].heard_day,12);
    }
    #[test]fn archive_only_replay_binds_knowledge_to_real_receipts_and_complete_owner(){
        let(mut w,mut b,publication)=opened();book::communicate_in(&mut w,&mut b,publication,"listener",10).unwrap();
        let expected=b.known_needs(&w,"listener",10).unwrap();let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();
        let arc=&mut w["setting_history"]["chronicle"];arc["blocks"]=json!([crate::codec::pack(&rows).unwrap()]);arc["tail"]=json!([]);arc["tail_bytes"]=json!(0);arc["index"]=json!({});
        for row in &rows{arc["index"][row["id"].as_i64().unwrap().to_string()]=json!(0);}
        w["setting_history"]["events"]=json!([]);w["society"]["decisions"]=json!({});
        let restored:Value=serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();assert_eq!(b.known_needs(&restored,"listener",10).unwrap(),expected);
        let mut forged=serde_json::to_value(&b).unwrap();forged["heard"]["listener"][publication.to_string()]["communication"]["contact"]["member"]["name"]=json!("Other");
        let forged:Book=serde_json::from_value(forged).unwrap();assert!(forged.known_needs(&restored,"listener",10).is_err());
        let mut owner=crate::native_document::NativeDocument::from_value(restored);let before=serde_json::to_vec(&owner).unwrap();
        assert_eq!(owner.with_world(|world|b.known_needs(world,"listener",10)).unwrap().unwrap(),expected);assert_eq!(serde_json::to_vec(&owner).unwrap(),before);
    }
    #[test]fn failed_execution_and_broken_paid_continuation_cannot_deliver_knowledge(){
        for kind in ["error","malformed","lease","claim","work"]{
            let(mut w,mut b,publication)=opened();let action="world/frontier/h/day/10";
            match kind{
                "error"=>w["rust_execution"]=json!({"error":"failed"}),
                "malformed"=>w["rust_execution"]=json!("invalid"),
                "lease"=>w["regional_graph"]["committed_actions"][action]=json!(0),
                "claim"=>w["society"]["labor"]["claims"]["adult"]=json!("other"),
                _=>w["society"]["labor"]["actions"][action]["workers"]=json!(["listener"]),
            }
            let old=(w.clone(),b.clone());let error=book::communicate_in(&mut w,&mut b,publication,"listener",10).unwrap_err();assert!(!book::is_refusal(&error),"{kind}: {error:?}");assert_eq!((w.clone(),b.clone()),old);
            if ["error","malformed"].contains(&kind){assert!(b.public_needs(&w,10).is_err());assert!(b.known_needs(&w,"listener",10).is_err());}
            else{assert!(b.known_needs(&w,"listener",10).unwrap().is_empty());}
        }
    }
    #[test]fn missing_knowledge_is_backward_compatible_but_foreign_history_is_not(){
        let(mut w,mut b,publication)=opened();let serialized=serde_json::to_value(&b).unwrap();assert!(serialized.get("heard").is_none());
        let restored:Book=serde_json::from_value(serialized).unwrap();assert!(restored.known_needs(&w,"listener",10).unwrap().is_empty());
        book::communicate_in(&mut w,&mut b,publication,"listener",10).unwrap();
        let(other,_,_,_)=ready(true);assert!(b.known_needs(&other,"listener",10).is_err());assert!(b.known_needs(&w,"missing",10).is_err());assert!(b.known_needs(&w,"listener",11).is_err());
        w["society"]["people"]["listener"]["alive"]=json!(false);assert!(b.known_needs(&w,"listener",10).unwrap().is_empty());
    }
}
