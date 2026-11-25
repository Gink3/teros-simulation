//! Explicit municipal allowance votes. An allowance is neither stock nor an
//! offer/transfer, and does not teach the beneficiary that it exists.
use super::food_authority::{self,Authority};
use crate::{residents::food_aid::Member,util::{array,canonical,s}};
use serde::{Serialize,Deserialize};
use serde_json::{json,Value};
use std::collections::{BTreeMap};
pub const MODEL:&str="municipal_food_grants_v1";
pub const ACTION:&str="municipal_food_grant_vote";
const DECLARATION:&str="municipal_food_grants_model";
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration{version:u32,model:String,world:String,started_day:i64,first_sequence:i64,
    #[serde(default,skip_serializing_if="Option::is_none")]public_food:Option<super::food_stores::Declaration>}
fn declaration(history:&Value,now:i64)->Result<Declaration,Error>{
    let d:Declaration=serde_json::from_value(history[DECLARATION].clone()).map_err(|_|Error::Proof)?;
    if d.version!=1||d.model!=MODEL||d.world.is_empty()||history["world"]!=d.world||d.started_day<0||d.started_day>now/crate::DAY
        ||d.first_sequence<0||d.first_sequence==0&&d.public_food.is_none()||history["sequence"].as_i64().map_or(true,|n|d.first_sequence>n){return Err(Error::Proof);}Ok(d)
}
pub(crate) fn declaration_valid(history:&Value,now:i64)->bool{history.get(DECLARATION).is_none()||(declaration(history,now).is_ok()&&super::food_stores::declaration_valid(history,now))}
pub(crate) fn proof_context(history:&Value)->Option<Value>{history.get(DECLARATION).cloned()}
pub(crate) fn event_declared(row:&Value,history:&Value)->bool{
    if row["data"].get("municipal_food_grants").is_none(){return true;}
    let Some(at)=row["at"].as_i64()else{return false;};let Ok(d)=declaration(history,at)else{return false;};
    row["id"].as_i64().is_some_and(|id|id>=d.first_sequence)&&at>=d.started_day*crate::DAY
}
pub(crate) fn errors(world:&Value)->Vec<String>{
    if world["setting_history"].get(DECLARATION).is_none(){return Vec::new();}
    match load(world){Ok(_)=>Vec::new(),Err(e)=>vec![format!("Invalid municipal food grants: {e:?}")]}
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Error{Authority(food_authority::Error),Frame,Proof,History,Source,Stale,Unavailable,NoPreference,Expired,Unknown,Closed,AlreadyVoted,Work,Overflow,Action(String)}
pub fn is_refusal(error:&Error)->bool{match error{
    Error::Stale|Error::Unavailable|Error::NoPreference|Error::Expired|Error::Unknown|Error::Closed|Error::AlreadyVoted|Error::Authority(food_authority::Error::Unavailable|food_authority::Error::Stale)=>true,
    Error::Action(reason)=>["duplicate_action","action_capacity"].contains(&reason.as_str()),_=>false,
}}
impl From<food_authority::Error> for Error{fn from(e:food_authority::Error)->Self{Self::Authority(e)}}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beneficiary{pub person:Member,pub household:String,pub location:String}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum Purpose{Issue{beneficiary:Beneficiary,quantity:i64},Revoke{grant:String,receipt:i64}}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposal{pub version:u32,pub id:String,pub authority:Authority,pub chunk:[i64;2],pub created_day:i64,pub after_sequence:i64,pub expires_day:i64,pub purpose:Purpose}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Outcome{Voting,Allowed,Refused}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent{pub proposal:Proposal,pub opening:Option<i64>,pub voter:Member,pub location:String,pub decision:Value}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Ballot{voter:Member,location:String,source:Value}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
enum Change{Open{proposal:Proposal,ballot:Ballot},Cast{proposal:String,opening:i64,ballot:Ballot}}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope{version:u32,world:String,change:Change}
#[derive(Clone,Debug,PartialEq)]
struct Agenda{opening:i64,proposal:Proposal,ballots:BTreeMap<String,String>,outcome:Outcome,closing:Option<i64>,closing_actor:Option<Member>}
/// Derived only from actual history; there is no deserializable valid/active map.
#[derive(Clone,Debug,PartialEq)]
pub struct Book{world:String,agendas:BTreeMap<String,Agenda>,revoked:BTreeMap<String,i64>}
fn hash(value:&Value)->String{crate::codec::digest(crate::codec::text(&canonical(value)).as_bytes())}
fn member(state:&Value,id:&str,day:i64)->Result<Member,Error>{
    let p=&state["people"][id];let born=p["born_day"].as_i64().ok_or(Error::Proof)?;
    if p["id"]!=id||p["alive"]!=true||s(&p["name"]).is_empty()||day.checked_sub(born).map_or(true,|n|n<16*365){return Err(Error::Unavailable);}
    Ok(Member{id:id.into(),name:s(&p["name"]).into(),born_day:born})
}
fn site<'a>(world:&'a Value,id:&str)->Result<&'a Value,Error>{
    let mut found=array(&world["regional_graph"]["sites"]).iter().filter(|r|r["id"]==id);let row=found.next().ok_or(Error::Unavailable)?;
    if found.next().is_some(){return Err(Error::Proof);}Ok(row)
}
pub(super) fn chunk(world:&Value,location:&str)->Result<[i64;2],Error>{
    let graph=&world["regional_graph"];let state=&world["society"];
    let value=if let Ok(town)=site(world,location){
        if town["kind"]!="settlement"||["ruined","abandoned"].contains(&s(&town["status"])){return Err(Error::Unavailable);}town["chunk"].clone()
    }else if let Some(party)=state["frontier"]["parties"].get(location){
        if !["searching","camped"].contains(&s(&party["status"]))||!party["travel"].as_object().is_some_and(|m|m.is_empty()){return Err(Error::Unavailable);}party["chunk"].clone()
    }else{
        let physical=crate::residents::organizations::physical_place(graph,location);
        if physical==location{return Err(Error::Unavailable);}site(world,&physical)?["chunk"].clone()
    };
    let chunk:[i64;2]=serde_json::from_value(value).map_err(|_|Error::Proof)?;let grid:[i64;2]=serde_json::from_value(graph["chunk_grid"].clone()).map_err(|_|Error::Proof)?;
    if (0..2).any(|n|chunk[n]<0||chunk[n]>=grid[n]){return Err(Error::Proof);}Ok(chunk)
}
fn beneficiary(world:&Value,id:&str,town_chunk:[i64;2],day:i64)->Result<Beneficiary,Error>{
    let person=member(&world["society"],id,day)?;let p=&world["society"]["people"][id];let location=s(&p["location"]);
    if chunk(world,location)?!=town_chunk{return Err(Error::Unavailable);}
    let household=s(&p["household_id"]);Ok(Beneficiary{person,household:household.into(),location:location.into()})
}
impl Proposal{
    fn identity(&self)->String{let mut value=json!(self);value.as_object_mut().unwrap().remove("id");hash(&value)}
    fn check(&self)->Result<(),Error>{
        if self.version!=1||self.id!=self.identity()||self.created_day<0||self.authority.observed_day!=self.created_day
            ||self.after_sequence<0||self.expires_day<self.created_day||self.expires_day>self.authority.term_end||self.authority.world.is_empty(){return Err(Error::Proof);}
        self.expires_day.checked_mul(crate::DAY).ok_or(Error::Overflow)?;
        match &self.purpose{
            Purpose::Issue{beneficiary,quantity}=>{if *quantity<1||beneficiary.person.id.is_empty()||beneficiary.person.name.is_empty()||self.created_day.checked_sub(beneficiary.person.born_day).map_or(true,|n|n<16*365){return Err(Error::Proof);}},
            Purpose::Revoke{grant,receipt}=>{if grant.is_empty()||*receipt<1{return Err(Error::Proof);}},
        }Ok(())
    }
    fn recheck(&self,world:&Value,book:&Book)->Result<i64,Error>{
        self.check()?;self.authority.recheck(world)?;let day=food_authority::clock(world)?;
        let sequence=world["setting_history"]["sequence"].as_i64().ok_or(Error::History)?;
        if self.after_sequence>sequence{return Err(Error::Stale);}
        if !book.agendas.contains_key(&self.id){
            let rows=crate::chronicle::rows(&world["setting_history"]).map_err(|_|Error::History)?;
            self.authority.check_history(&world["setting_history"],&rows,self.after_sequence)?;
        }
        if day<self.created_day{return Err(Error::Frame);}if day>self.expires_day{return Err(Error::Expired);}
        let observed_chunk=chunk(world,&self.authority.settlement)?;if observed_chunk!=self.chunk{return Err(Error::Stale);}
        match &self.purpose{
            Purpose::Issue{beneficiary:old,..}=>{if beneficiary(world,&old.person.id,self.chunk,day)?!=*old{return Err(Error::Stale);}},
            Purpose::Revoke{grant,receipt}=>{
                let old=book.agendas.get(grant).ok_or(Error::Unknown)?;
                if old.outcome!=Outcome::Allowed||old.closing!=Some(*receipt)||!matches!(old.proposal.purpose,Purpose::Issue{..})
                    ||old.proposal.authority.settlement!=self.authority.settlement||book.revoked.contains_key(grant){return Err(Error::Closed);}
                if day>old.proposal.expires_day{return Err(Error::Expired);}
            },
        }Ok(day)
    }
    /// Public allowance terms only; no private source choices or birth dates.
    pub fn public_view(&self)->Value{
        let purpose=match &self.purpose{
            Purpose::Issue{beneficiary,quantity}=>json!({"kind":"issue","recipient":beneficiary.person.id,"recipient_name":beneficiary.person.name,"household":beneficiary.household,"quantity_cap":quantity}),
            Purpose::Revoke{grant,receipt}=>json!({"kind":"revoke","grant":grant,"receipt":receipt}),
        };
        json!({"id":self.id,"authority":self.authority.public_view(),"created_day":self.created_day,"expires_day":self.expires_day,"purpose":purpose})
    }
}
fn proposal(world:&Value,town:&str,purpose:Purpose,expires_day:i64)->Result<Proposal,Error>{
    let authority=food_authority::observe(world,town)?;let created_day=authority.observed_day;let chunk=chunk(world,town)?;
    let mut p=Proposal{version:1,id:String::new(),authority,chunk,created_day,after_sequence:world["setting_history"]["sequence"].as_i64().ok_or(Error::History)?,expires_day,purpose};p.id=p.identity();p.check()?;Ok(p)
}
pub fn draft_issue(world:&Value,town:&str,recipient:&str,quantity:i64,expires_day:i64)->Result<Proposal,Error>{
    let day=food_authority::clock(world)?;let target=beneficiary(world,recipient,chunk(world,town)?,day)?;
    proposal(world,town,Purpose::Issue{beneficiary:target,quantity},expires_day)
}
pub fn draft_revoke(world:&Value,grant:&str,expires_day:i64)->Result<Proposal,Error>{
    let book=load(world)?;let old=book.agendas.get(grant).ok_or(Error::Unknown)?;
    let p=proposal(world,&old.proposal.authority.settlement,Purpose::Revoke{grant:grant.into(),receipt:old.closing.ok_or(Error::Closed)?},expires_day)?;
    p.recheck(world,&book)?;Ok(p)
}
fn choose(world:&Value,proposal:&Proposal,voter:&Member,day:i64,opening:Option<i64>)->Result<Value,Error>{
    let state=&world["society"];let seed=state["seed"].as_i64().ok_or(Error::Proof)?;
    let counter=state["people"][&voter.id]["decision_counter"].as_i64().filter(|n|*n>=0).ok_or(Error::Proof)?;counter.checked_add(1).ok_or(Error::Overflow)?;
    let prefix=if matches!(proposal.purpose,Purpose::Issue{..}){"food_grant"}else{"food_grant_revoke"};
    let mut weights=BTreeMap::new();let mut total=0_i64;
    for choice in ["abstain","approve","refuse"]{
        let key=format!("{prefix}_{choice}");let weight=state["people"][&voter.id]["weights"].get(&key).map_or(Ok(0),|v|v.as_i64().filter(|n|*n>=0).ok_or(Error::Proof))?;
        total=total.checked_add(weight).ok_or(Error::Overflow)?;weights.insert(choice,weight);
    }
    if total==0{return Err(Error::NoPreference);}let bound=usize::try_from(total).map_err(|_|Error::Overflow)?;
    let draw=crate::geography::roll(seed,&voter.id,&format!("municipal-food-grant/{}/{day}/{counter}",proposal.id),bound);
    let mut cursor=i64::try_from(draw).map_err(|_|Error::Overflow)?;let mut chosen="";
    for (choice,weight) in &weights{if cursor<*weight{chosen=choice;break;}cursor-=weight;}
    let id=format!("{}/food-grant/{}/{}/{day}",proposal.authority.world,proposal.id,voter.id);
    Ok(json!({"id":id,"day":day,"action":ACTION,"chosen":chosen,"accepted":true,"actor_id":voter.id,"actor_name":voter.name,
        "group_id":proposal.authority.settlement,"group_name":proposal.authority.settlement_name,"member_ids":[voter.id],"options":weights,
        "food_grant_context":{"model":MODEL,"proposal":proposal.id,"opening":opening,"seed":seed,"counter":counter,"draw":draw}}))
}
/// Internal source-backed approval. Public notices are not authority tokens.
#[derive(Clone,Debug,PartialEq)]
pub(super) struct Approval{pub proposal:Proposal,pub receipt:i64,pub closer:Member}
impl Book{
    pub(super) fn approved_before(&self,id:&str,before:i64)->Result<Approval,Error>{
        let a=self.agendas.get(id).ok_or(Error::Unknown)?;
        let receipt=a.closing.ok_or(Error::Closed)?;
        if a.outcome!=Outcome::Allowed||!matches!(a.proposal.purpose,Purpose::Issue{..})||receipt>=before
            ||self.revoked.get(id).is_some_and(|revoked|*revoked<before){return Err(Error::Closed);}
        Ok(Approval{proposal:a.proposal.clone(),receipt,closer:a.closing_actor.clone().ok_or(Error::Proof)?})
    }
    pub(super) fn current_approval(&self,world:&Value,id:&str)->Result<Approval,Error>{
        if world["regional_graph"]["world"]!=self.world{return Err(Error::Frame);}
        let before=world["setting_history"]["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
        let a=self.approved_before(id,before)?;a.proposal.recheck(world,self)?;Ok(a)
    }
    fn open_for_vote(&self,p:&Proposal,voter:&str)->Result<Option<i64>,Error>{
        if self.world!=p.authority.world{return Err(Error::Frame);}
        let Some(agenda)=self.agendas.get(&p.id)else{return Ok(None);};
        if agenda.proposal!=*p{return Err(Error::Proof);}if agenda.outcome!=Outcome::Voting{return Err(Error::Closed);}
        if agenda.ballots.contains_key(voter){return Err(Error::AlreadyVoted);}Ok(Some(agenda.opening))
    }
    /// Historical vote result; current effectiveness requires `allowances`.
    pub fn outcome(&self,id:&str)->Result<Outcome,Error>{Ok(self.agendas.get(id).ok_or(Error::Unknown)?.outcome)}
    fn apply(&mut self,envelope:&Envelope,receipt:i64)->Result<Outcome,Error>{
        if envelope.version!=1||envelope.world!=self.world{return Err(Error::Proof);}
        let (id,ballot)=match &envelope.change{
            Change::Open{proposal,ballot}=>{
                proposal.check()?;if self.agendas.contains_key(&proposal.id){return Err(Error::Proof);}
                if let Purpose::Revoke{grant,receipt:original}=&proposal.purpose{
                    let old=self.agendas.get(grant).ok_or(Error::Source)?;
                    if old.outcome!=Outcome::Allowed||old.closing!=Some(*original)||!matches!(old.proposal.purpose,Purpose::Issue{..})
                        ||old.proposal.authority.settlement!=proposal.authority.settlement||self.revoked.contains_key(grant){return Err(Error::Source);}
                }
                self.agendas.insert(proposal.id.clone(),Agenda{opening:receipt,proposal:proposal.clone(),ballots:BTreeMap::new(),outcome:Outcome::Voting,closing:None,closing_actor:None});(&proposal.id,ballot)
            },
            Change::Cast{proposal,opening,ballot}=>{
                if self.agendas.get(proposal).ok_or(Error::Source)?.opening!=*opening{return Err(Error::Source);}(proposal,ballot)
            },
        };
        let agenda=self.agendas.get_mut(id).ok_or(Error::Source)?;
        ballot.check(&agenda.proposal,match &envelope.change{Change::Open{..}=>None,Change::Cast{opening,..}=>Some(*opening)})?;
        if agenda.outcome!=Outcome::Voting||agenda.ballots.contains_key(&ballot.voter.id){return Err(Error::Proof);}
        let choice=s(&ballot.source["data"]["decision"]["chosen"]).to_owned();agenda.ballots.insert(ballot.voter.id.clone(),choice);
        let yes=agenda.ballots.values().filter(|v|*v=="approve").count();let possible=yes+agenda.proposal.authority.electorate.len()-agenda.ballots.len();
        agenda.outcome=if yes>=agenda.proposal.authority.required{Outcome::Allowed}else if possible<agenda.proposal.authority.required{Outcome::Refused}else{Outcome::Voting};
        if agenda.outcome!=Outcome::Voting{agenda.closing=Some(receipt);agenda.closing_actor=Some(ballot.voter.clone());}
        if agenda.outcome==Outcome::Allowed{if let Purpose::Revoke{grant,..}=&agenda.proposal.purpose{if self.revoked.insert(grant.clone(),receipt).is_some(){return Err(Error::Proof);}}}
        Ok(agenda.outcome)
    }
    /// Effective conditional allowances, not available stock, escrow or a
    /// beneficiary's knowledge. Reconstruct before calling on another world.
    pub fn allowances(world:&Value)->Result<Vec<Value>,Error>{
        let book=load(world)?;let day=food_authority::clock(world)?;let mut result=Vec::new();
        for (id,agenda) in &book.agendas{
            if agenda.outcome!=Outcome::Allowed||book.revoked.contains_key(id)||!matches!(agenda.proposal.purpose,Purpose::Issue{..})||day>agenda.proposal.expires_day{continue;}
            match agenda.proposal.recheck(world,&book){
                Ok(_)=>result.push(json!({"grant":agenda.proposal.public_view(),"receipt":agenda.closing})),
                Err(Error::Stale|Error::Unavailable|Error::Expired|Error::Authority(food_authority::Error::Stale|food_authority::Error::Unavailable))=>{},
                Err(e)=>return Err(e),
            }
        }Ok(result)
    }
}
pub fn prepare_vote(world:&Value,p:&Proposal,voter_id:&str)->Result<Intent,Error>{
    let book=load(world)?;prepare_in(world,p,voter_id,&book)
}
fn prepare_in(world:&Value,p:&Proposal,voter_id:&str,book:&Book)->Result<Intent,Error>{
    let _scope=crate::profiling::scope("food_grant.prepare_vote");let day=p.recheck(world,book)?;
    let voter=member(&world["society"],voter_id,day)?;
    if !p.authority.electorate.contains(&voter){return Err(Error::Unavailable);}
    let location=s(&world["society"]["people"][voter_id]["location"]).to_owned();
    if crate::residents::organizations::physical_place(&world["regional_graph"],&location)!=p.authority.settlement
        ||!crate::residents::worker_available_in_state(&world["society"],voter_id,&location,day,ACTION){return Err(Error::Unavailable);}
    if let Some(labor)=world["society"].get("labor"){
        if !labor.is_object()||labor["version"]!=1||labor["day"].as_i64().map_or(true,|n|n<0||n>day)||!labor["claims"].is_object()||!labor["actions"].is_object(){return Err(Error::Work);}
    }
    if !world["society"]["decisions"].is_object()||!world["society"]["decision_order"].is_array(){return Err(Error::Proof);}
    let opening=book.open_for_vote(p,voter_id)?;let decision=choose(world,p,&voter,day,opening)?;
    if world["society"]["decisions"].get(s(&decision["id"])).is_some(){return Err(Error::Action("duplicate_action".into()));}
    Ok(Intent{proposal:p.clone(),opening,voter,location,decision})
}
fn selection(d:&Value,p:&Proposal,voter:&Member,opening:Option<i64>)->Result<(),Error>{
    let day=d["day"].as_i64().ok_or(Error::Proof)?;let context=&d["food_grant_context"];
    let seed=context["seed"].as_i64().ok_or(Error::Proof)?;let counter=context["counter"].as_i64().filter(|n|*n>=0).ok_or(Error::Proof)?;counter.checked_add(1).ok_or(Error::Overflow)?;
    let options=d["options"].as_object().ok_or(Error::Proof)?;if options.len()!=3{return Err(Error::Proof);}
    let mut total=0_i64;for name in ["abstain","approve","refuse"]{total=total.checked_add(options.get(name).and_then(Value::as_i64).filter(|n|*n>=0).ok_or(Error::Proof)?).ok_or(Error::Overflow)?;}
    if total<1{return Err(Error::Proof);}
    let draw=crate::geography::roll(seed,&voter.id,&format!("municipal-food-grant/{}/{day}/{counter}",p.id),usize::try_from(total).map_err(|_|Error::Overflow)?);
    let mut cursor=i64::try_from(draw).map_err(|_|Error::Overflow)?;let mut chosen="";
    for name in ["abstain","approve","refuse"]{let weight=options[name].as_i64().unwrap();if cursor<weight{chosen=name;break;}cursor-=weight;}
    if day<p.created_day||day>p.expires_day||d["id"]!=format!("{}/food-grant/{}/{}/{day}",p.authority.world,p.id,voter.id)
        ||d["action"]!=ACTION||d["chosen"]!=chosen||d["accepted"]!=true||d["actor_id"]!=voter.id||d["actor_name"]!=voter.name
        ||d["group_id"]!=p.authority.settlement||d["group_name"]!=p.authority.settlement_name||d["member_ids"]!=json!([voter.id])
        ||context["model"]!=MODEL||context["proposal"]!=p.id||context["opening"]!=json!(opening)||context["draw"]!=json!(draw){return Err(Error::Proof);}Ok(())
}
impl Ballot{
    fn check(&self,p:&Proposal,opening:Option<i64>)->Result<(),Error>{
        let d=&self.source["data"]["decision"];selection(d,p,&self.voter,opening)?;
        if !p.authority.electorate.contains(&self.voter)||self.location.is_empty(){return Err(Error::Proof);}
        let at=d["day"].as_i64().and_then(|n|n.checked_mul(crate::DAY)).ok_or(Error::Overflow)?;
        let id=self.source["id"].as_i64().ok_or(Error::Proof)?;
        if !crate::history::valid_event(&self.source,at,id)||self.source["domain"]!="decision"||self.source["kind"]!=ACTION
            ||self.source["subject"]!=p.authority.settlement||self.source["at"]!=at||self.source["location"]!=json!(p.chunk)
            ||self.source["cause"]!="municipal_food_grant_vote"||self.source["data"]["action_id"]!=d["id"]
            ||id<=p.after_sequence{return Err(Error::Proof);}Ok(())
    }
    fn work(&self)->Value{json!({"kind":ACTION,"location":self.location,"workers":[self.voter.id]})}
}
fn envelope(row:&Value)->Result<Envelope,Error>{
    if row["domain"]!="government"||row["kind"]!="municipal_food_grant_ballot"||row["data"]["municipal_food_grants"]!=MODEL{return Err(Error::Proof);}
    let e:Envelope=serde_json::from_value(row["data"]["food_grant_event"].clone()).map_err(|_|Error::Proof)?;
    if e.version!=1||e.world.is_empty(){return Err(Error::Proof);}
    let (proposal,ballot,opening)=match &e.change{Change::Open{proposal,ballot}=>{proposal.check()?;(Some(proposal),ballot,None)},Change::Cast{opening,ballot,..}=>(None,ballot,Some(*opening))};
    let d=&ballot.source["data"]["decision"];let parent=ballot.source["id"].as_i64().ok_or(Error::Proof)?;
    if row["id"].as_i64().map_or(true,|id|id<=parent)||row["at"]!=ballot.source["at"]||row["location"]!=ballot.source["location"]
        ||row["subject"]!=d["group_id"]||row["data"]["action_id"]!=d["id"]||row["cause"]!=format!("history/{parent}")
        ||row["data"]["work"]!=ballot.work()||row["data"]["effects"]["labor"]!=1||row["data"]["effects"]["food_transferred"]!=0
        ||row["data"]["effects"]["vote"]!=d["chosen"]||row["data"]["effects"].as_object().map_or(0,|m|m.len())!=4
        ||serde_json::from_value::<Outcome>(row["data"]["effects"]["outcome"].clone()).is_err(){return Err(Error::Proof);}
    if let Some(p)=proposal{if p.authority.world!=e.world{return Err(Error::Proof);}ballot.check(p,None)?;}
    else if opening.map_or(true,|id|id<1){return Err(Error::Proof);}
    if row["data"]["attribution"]!=json!({"actor_id":d["actor_id"],"actor_name":d["actor_name"],"group_id":d["group_id"],"group_name":d["group_name"]}){return Err(Error::Proof);}Ok(e)
}
pub fn event_valid(row:&Value)->bool{row["data"].get("municipal_food_grants").is_none()||envelope(row).is_ok()}
fn same_source(a:&Value,b:&Value)->bool{
    let mut a=a.clone();let mut b=b.clone();for r in [&mut a,&mut b]{if let Some(data)=r["data"].as_object_mut(){data.remove("archive_evidence");}}canonical(&a)==canonical(&b)
}
pub fn load(world:&Value)->Result<Book,Error>{
    let _scope=crate::profiling::scope("food_grant.replay");crate::profiling::counts(||[("food_grant.book_replays",1)]);
    let day=food_authority::clock(world)?;let history=&world["setting_history"];let world_id=s(&world["regional_graph"]["world"]);
    let seq=history["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    if world_id.is_empty()||history["world"]!=world_id||world["society"]["world"]!=world_id{return Err(Error::Frame);}
    let now=day.checked_mul(crate::DAY).ok_or(Error::Overflow)?;
    if !crate::chronicle::validate(history,now).is_empty(){return Err(Error::History);}
    let rows=crate::chronicle::rows(history).map_err(|_|Error::History)?;let indexed:BTreeMap<_,_>=rows.iter().filter_map(|r|r["id"].as_i64().map(|id|(id,r))).collect();
    if indexed.len()!=rows.len(){return Err(Error::History);}let mut book=Book{world:world_id.into(),agendas:BTreeMap::new(),revoked:BTreeMap::new()};
    let mut first=true;
    for row in &rows{
        if row["data"].get("municipal_food_grants").is_none(){continue;}
        if first{let declared=declaration(history,now)?;if row["id"]!=declared.first_sequence||row["at"]!=declared.started_day*crate::DAY{return Err(Error::Proof);}first=false;}
        if !crate::history::valid_event(row,now,seq-1){return Err(Error::Proof);}let e=envelope(row)?;
        let ballot=match &e.change{Change::Open{proposal,ballot}=>{proposal.authority.check_history(history,&rows,proposal.after_sequence)?;ballot},Change::Cast{ballot,..}=>ballot};
        let parent=ballot.source["id"].as_i64().ok_or(Error::Source)?;
        if !same_source(indexed.get(&parent).ok_or(Error::Source)?,&ballot.source){return Err(Error::Source);}
        let id=row["id"].as_i64().ok_or(Error::Proof)?;let outcome=book.apply(&e,id)?;
        if row["data"]["effects"]["outcome"]!=json!(outcome){return Err(Error::Proof);}
    }if first&&history.get(DECLARATION).is_some(){let d=declaration(history,now)?;if d.first_sequence!=0||d.public_food.is_none(){return Err(Error::Proof);}}Ok(book)
}
fn poison(world:&mut Value,error:Error)->Error{world["rust_execution"]["error"]=json!(format!("Municipal food grant failed after mutation: {error:?}"));error}
/// Atomic cold ballot writer. No client-chosen answer, free work or stock move.
pub fn cast(world:&mut Value,intent:&Intent)->Result<i64,Error>{
    let _scope=crate::profiling::scope("food_grant.cast");
    let mut book=load(world)?;let fresh=prepare_in(world,&intent.proposal,&intent.voter.id,&book)?;
    if canonical(&json!(fresh))!=canonical(&json!(intent)){return Err(Error::Stale);}
    let day=intent.decision["day"].as_i64().ok_or(Error::Proof)?;let action=s(&intent.decision["id"]);let voter=&intent.voter.id;
    let seq=world["setting_history"]["sequence"].as_i64().ok_or(Error::History)?;let source_id=seq.checked_add(1).ok_or(Error::Overflow)?;let next=seq.checked_add(2).ok_or(Error::Overflow)?;
    crate::residents::food_aid::offers::request_lease_preflight(&world["regional_graph"],action,day).map_err(|e|match e{crate::residents::food_aid::offers::Error::Action(reason)=>Error::Action(reason),crate::residents::food_aid::offers::Error::Frame=>Error::Frame,_=>Error::Proof})?;
    let labor=&world["society"]["labor"];
    if labor["day"]==day&&(!labor["claims"].is_object()||!labor["actions"].is_object()||labor["actions"].get(action).is_some()){return Err(Error::Work);}
    let counter=intent.decision["food_grant_context"]["counter"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    crate::actions::claim_action(&mut world["regional_graph"],action,day).map_err(|e|poison(world,Error::Action(e)))?;
    if !crate::residents::reserve_labor_in_state(&mut world["society"],day,action,ACTION,&intent.location,&[voter.clone()]){return Err(poison(world,Error::Work));}
    world["society"]["people"][voter]["decision_counter"]=json!(counter);
    let limit=crate::actions::receipt_limit(&world["regional_graph"]);crate::residents::remember_decision_with_limit(&mut world["society"],&intent.decision,limit);
    let recorded=crate::history::record(world,"decision",ACTION,&intent.proposal.authority.settlement,json!({"action_id":action,"decision":intent.decision}),day,"municipal_food_grant_vote",json!(intent.proposal.chunk));
    if recorded!=source_id||world["rust_execution"].get("error").is_some(){return Err(poison(world,Error::History));}
    let source=match array(&world["setting_history"]["events"]).iter().find(|r|r["id"]==recorded){Some(row)=>row.clone(),None=>return Err(poison(world,Error::History))};
    let ballot=Ballot{voter:intent.voter.clone(),location:intent.location.clone(),source};let work=ballot.work();
    let change=if let Some(opening)=intent.opening{Change::Cast{proposal:intent.proposal.id.clone(),opening,ballot}}else{Change::Open{proposal:intent.proposal.clone(),ballot}};
    let e=Envelope{version:1,world:book.world.clone(),change};
    let outcome=match book.apply(&e,next){Ok(outcome)=>outcome,Err(e)=>return Err(poison(world,e))};
    if world["setting_history"].get(DECLARATION).is_none(){world["setting_history"][DECLARATION]=json!(Declaration{version:1,model:MODEL.into(),world:book.world.clone(),started_day:day,first_sequence:next,public_food:None});}
    if world["setting_history"][DECLARATION]["first_sequence"]==0{world["setting_history"][DECLARATION]["first_sequence"]=json!(next);world["setting_history"][DECLARATION]["started_day"]=json!(day);}
    let id=crate::history::record(world,"government","municipal_food_grant_ballot",&intent.proposal.authority.settlement,
        json!({"action_id":action,"municipal_food_grants":MODEL,"food_grant_event":e,"work":work,"effects":{"vote":intent.decision["chosen"],"outcome":outcome,"labor":1,"food_transferred":0}}),day,&format!("history/{recorded}"),json!(intent.proposal.chunk));
    if id!=next||world["rust_execution"].get("error").is_some(){return Err(poison(world,Error::History));}
    crate::actions::complete_action(&mut world["regional_graph"],action,id);
    let Some(row)=array(&world["setting_history"]["events"]).iter().find(|r|r["id"]==id)else{return Err(poison(world,Error::History));};
    if !event_valid(row){return Err(poison(world,Error::Proof));}
    crate::profiling::counts(||[("food_grant.ballots_cast",1)]);Ok(id)
}

#[cfg(test)]mod tests{
    use super::*;
    fn setup(name:&str)->(Value,Proposal,Vec<String>){
        let(mut w,town)=if name=="personal"{let(w,p)=crate::government::food_authority::tests::before("reform");(w,s(&p["place"]).to_owned())}else{crate::government::food_authority::tests::enacted(name)};
        let day=w["regional_graph"]["simulation_day"].as_i64().unwrap()+1;w["regional_graph"]["day_work"]=json!({"version":15,"day":day,"stage":20});
        let authority=food_authority::observe(&w,&town).unwrap();let voters:Vec<_>=authority.electorate.iter().map(|m|m.id.clone()).collect();
        for id in &voters{for prefix in ["food_grant","food_grant_revoke"]{for (choice,weight) in [("approve",1),("refuse",0),("abstain",0)]{w["society"]["people"][id]["weights"][format!("{prefix}_{choice}")]=json!(weight);}}}
        let p=draft_issue(&w,&town,&voters[0],3,day+3).unwrap();(w,p,voters)
    }
    fn vote(w:&mut Value,p:&Proposal,actor:&str)->i64{let intent=prepare_vote(w,p,actor).unwrap();cast(w,&intent).unwrap()}
    fn allow(w:&mut Value,p:&Proposal,voters:&[String]){for actor in voters.iter().take(p.authority.required){vote(w,p,actor);}}
    fn advance_boundary(w:&mut Value){let day=food_authority::clock(w).unwrap();w["regional_graph"]["simulation_day"]=json!(day);w["regional_graph"]["day_work"]["day"]=json!(day+1);}
    #[test]fn real_independent_votes_spend_work_and_issue_only_after_the_recorded_majority(){
        let(mut w,p,voters)=setup("charter");assert_eq!(p.authority.template,"assembly");let original=w.clone();
        for (n,actor) in voters.iter().take(p.authority.required).enumerate(){
            let before=w.clone();let intent=prepare_vote(&w,&p,actor).unwrap();assert!(w==before);assert_eq!(intent.decision["chosen"],"approve");
            let profile=crate::profiling::Session::start().unwrap();let receipt=cast(&mut w,&intent).unwrap();let measured=profile.finish();assert_eq!(measured["counters"]["food_grant.book_replays"],1);
            assert_eq!(w["society"]["people"][actor]["decision_counter"].as_i64(),before["society"]["people"][actor]["decision_counter"].as_i64().map(|v|v+1));
            assert_eq!(w["society"]["labor"]["claims"][actor],intent.decision["id"]);assert_eq!(w["regional_graph"]["committed_actions"][s(&intent.decision["id"])],receipt);
            let book=load(&w).unwrap();assert_eq!(book.outcome(&p.id).unwrap(),if n+1==p.authority.required{Outcome::Allowed}else{Outcome::Voting});
            assert_eq!(Book::allowances(&w).unwrap().len(),usize::from(n+1==p.authority.required));
        }
        assert_eq!(w["regional_graph"]["sites"],original["regional_graph"]["sites"]);assert_eq!(w["society"]["institutions"]["treasuries"],original["society"]["institutions"]["treasuries"]);
        assert!(w["society"].get("food_grants").is_none());assert!(crate::history::validate(&w["setting_history"],food_authority::clock(&w).unwrap()*crate::DAY).is_empty());
    }
    #[test]fn an_actual_reformed_single_ruler_still_must_cast_their_own_ballot(){
        let(mut w,p,voters)=setup("personal");assert_eq!(p.authority.template,"personal_rule");assert_eq!(voters.len(),1);assert!(Book::allowances(&w).unwrap().is_empty());
        vote(&mut w,&p,&voters[0]);assert_eq!(Book::allowances(&w).unwrap().len(),1);
    }
    #[test]fn refusal_and_abstention_are_named_paid_choices_not_approval(){
        for choice in ["refuse","abstain"]{
            let(mut w,p,voters)=setup("charter");for actor in &voters{w["society"]["people"][actor]["weights"]["food_grant_approve"]=json!(0);w["society"]["people"][actor]["weights"][format!("food_grant_{choice}")]=json!(1);}
            for actor in voters.iter().take(voters.len()-p.authority.required+1){vote(&mut w,&p,actor);}
            assert_eq!(load(&w).unwrap().outcome(&p.id),Ok(Outcome::Refused));assert!(Book::allowances(&w).unwrap().is_empty());
            let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();assert!(rows.iter().any(|r|r["kind"]=="municipal_food_grant_ballot"&&r["data"]["effects"]["vote"]==choice&&r["data"]["effects"]["labor"]==1));
        }
    }
    #[test]fn missing_and_malformed_preferences_do_not_force_an_approval_or_mutate_state(){
        let(w,p,voters)=setup("charter");let actor=&voters[0];
        for weight in [Value::Null,json!(0),json!(-1),json!(1.5),json!("approve")]{
            let mut x=w.clone();for choice in ["approve","refuse","abstain"]{x["society"]["people"][actor]["weights"].as_object_mut().unwrap().remove(&format!("food_grant_{choice}"));}
            if !weight.is_null(){x["society"]["people"][actor]["weights"]["food_grant_approve"]=weight;}
            let old=x.clone();assert!(prepare_vote(&x,&p,actor).is_err());assert!(x==old);
        }
    }
    #[test]fn stale_selection_cannot_override_changed_actual_personal_weights(){
        let(mut w,p,voters)=setup("charter");let actor=&voters[0];let intent=prepare_vote(&w,&p,actor).unwrap();
        w["society"]["people"][actor]["weights"]["food_grant_approve"]=json!(0);w["society"]["people"][actor]["weights"]["food_grant_refuse"]=json!(1);let before=w.clone();
        assert_eq!(cast(&mut w,&intent),Err(Error::Stale));assert!(w==before);let fresh=prepare_vote(&w,&p,actor).unwrap();assert_eq!(fresh.decision["chosen"],"refuse");cast(&mut w,&fresh).unwrap();
    }
    #[test]fn a_separate_current_majority_can_revoke_an_issued_allowance_without_touching_food(){
        let(mut w,p,voters)=setup("charter");allow(&mut w,&p,&voters);let food=w["regional_graph"]["sites"].clone();advance_boundary(&mut w);
        let r=draft_revoke(&w,&p.id,food_authority::clock(&w).unwrap()+1).unwrap();
        for (n,actor) in voters.iter().take(r.authority.required).enumerate(){vote(&mut w,&r,actor);assert_eq!(Book::allowances(&w).unwrap().len(),usize::from(n+1<r.authority.required));}
        assert_eq!(load(&w).unwrap().outcome(&p.id),Ok(Outcome::Allowed));assert_eq!(load(&w).unwrap().outcome(&r.id),Ok(Outcome::Allowed));assert_eq!(w["regional_graph"]["sites"],food);
    }
    #[test]fn expiry_control_changes_or_recipient_movement_remove_effectiveness_without_new_events(){
        let(mut w,p,voters)=setup("charter");allow(&mut w,&p,&voters);
        for change in ["expired","control","recipient"]{
            let mut x=w.clone();match change{
                "expired"=>{x["regional_graph"]["simulation_day"]=json!(p.expires_day);x["regional_graph"]["day_work"]["day"]=json!(p.expires_day+1);},
                "control"=>{x["regional_graph"]["sites"].as_array_mut().unwrap().iter_mut().find(|v|v["id"]==p.authority.settlement).unwrap()["controller"]=json!("foreign");crate::government::reconcile(&mut x,p.created_day).unwrap();},
                _=>{let Purpose::Issue{beneficiary,..}=&p.purpose else{unreachable!()};x["society"]["people"][&beneficiary.person.id]["location"]=json!("away");},
            }
            let old=x.clone();assert!(Book::allowances(&x).unwrap().is_empty(),"{change}");assert!(x==old);
        }
    }
    #[test]fn unavailable_or_remote_voters_and_changed_authority_refuse_before_writes(){
        let(w,p,voters)=setup("charter");let actor=&voters[0];
        for change in ["work","remote","dead","control","counter","sequence","labor"]{
            let mut x=w.clone();let expected=match change{
                "work"=>{assert!(crate::residents::reserve_labor_in_state(&mut x["society"],p.created_day,"other",ACTION,&s(&w["society"]["people"][actor]["location"]),&[actor.clone()]));None},
                "remote"=>{x["society"]["people"][actor]["location"]=json!("away");None},
                "dead"=>{x["society"]["people"][actor]["alive"]=json!(false);None},
                "control"=>{x["regional_graph"]["sites"].as_array_mut().unwrap().iter_mut().find(|v|v["id"]==p.authority.settlement).unwrap()["controller"]=json!("other");None},
                "counter"=>{x["society"]["people"][actor]["decision_counter"]=json!(i64::MAX);Some(Error::Overflow)},
                "sequence"=>{x["setting_history"]["sequence"]=json!(i64::MAX);Some(Error::Overflow)},
                _=>{x["society"]["labor"]["day"]=json!("bad");Some(Error::Work)},
            };
            let before=x.clone();let error=prepare_vote(&x,&p,actor).unwrap_err();if let Some(expected)=expected{assert_eq!(error,expected,"{change}");}assert!(x==before);
        }
    }
    #[test]fn unpublished_proposals_validate_the_recorded_authority_cursor_before_any_work(){
        let(mut w,p,voters)=setup("charter");
        for offset in [-1,1]{let mut bad=p.clone();bad.after_sequence+=offset;bad.id=bad.identity();let before=w.clone();assert!(prepare_vote(&w,&bad,&voters[0]).is_err());assert!(w==before);}
        let pending=prepare_vote(&w,&p,&voters[1]).unwrap();
        let Purpose::Issue{beneficiary,..}=&p.purpose else{unreachable!()};let other=draft_issue(&w,&p.authority.settlement,&beneficiary.person.id,4,p.expires_day).unwrap();vote(&mut w,&other,&voters[0]);
        // Unrelated real actions do not invalidate unchanged authority/terms.
        let before=w["society"]["people"][&voters[1]]["decision_counter"].as_i64().unwrap();cast(&mut w,&pending).unwrap();
        assert_eq!(w["society"]["people"][&voters[1]]["decision_counter"],before+1);assert_eq!(load(&w).unwrap().outcome(&p.id),Ok(Outcome::Voting));
    }
    #[test]fn duplicate_and_capacity_refusals_cannot_replay_work_or_overwrite_source_choices(){
        let(w,p,voters)=setup("charter");for duplicate in [true,false]{
            let mut x=w.clone();let intent=prepare_vote(&x,&p,&voters[0]).unwrap();let action=s(&intent.decision["id"]);
            x["regional_graph"]["action_day"]=json!(p.created_day);x["regional_graph"]["committed_actions"]=json!({});
            if duplicate{x["regional_graph"]["committed_actions"][action]=json!(77);}else{for n in 0..crate::actions::receipt_limit(&x["regional_graph"]){x["regional_graph"]["committed_actions"][format!("busy/{n}")]=json!(1);}}
            let old=x.clone();let err=cast(&mut x,&intent).unwrap_err();assert!(is_refusal(&err));assert!(x==old);
        }
    }
    #[test]fn archived_receipts_and_complete_native_owner_reload_preserve_the_allowance(){
        use crate::native_document::NativeDocument;
        let(mut w,p,voters)=setup("charter");crate::history::sample(&mut w,p.created_day-1);allow(&mut w,&p,&voters);crate::history::sample(&mut w,p.created_day);
        let before=load(&w).unwrap();w["setting_history"]["events"]=json!([]);assert_eq!(load(&w).unwrap(),before);let expected=canonical(&w);
        let mut owner=NativeDocument::read(serde_json::to_vec(&w).unwrap().as_slice()).unwrap();let mut cloned=owner.clone();
        for document in [&mut owner,&mut cloned]{document.with_world(|v|assert_eq!(load(v).unwrap(),before)).unwrap();assert!(canonical(&serde_json::to_value(&*document).unwrap())==expected);}
        let mut reloaded=NativeDocument::read(serde_json::to_vec(&owner).unwrap().as_slice()).unwrap();reloaded.with_world(|v|assert_eq!(Book::allowances(v).unwrap().len(),1)).unwrap();assert!(canonical(&serde_json::to_value(&reloaded).unwrap())==expected);
    }
    #[test]fn a_later_recorded_vacancy_cannot_be_backdated_as_issuing_authority(){
        let(mut w,p,voters)=setup("charter");allow(&mut w,&p,&voters);
        w["society"]["people"][&p.authority.leader.id]["alive"]=json!(false);crate::government::reconcile(&mut w,p.created_day).unwrap();
        assert_eq!(load(&w).unwrap().outcome(&p.id),Ok(Outcome::Allowed));assert!(Book::allowances(&w).unwrap().is_empty());
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();
        assert!(p.authority.check_history(&w["setting_history"],&rows,p.after_sequence).is_ok());
        assert!(p.authority.check_history(&w["setting_history"],&rows,w["setting_history"]["sequence"].as_i64().unwrap()).is_err());
    }
    #[test]fn warmed_native_proofs_cannot_hide_changed_declarations_actual_sources_or_quorum_results(){
        use crate::{native_document::{NativeDocument,with_aid_history_proofs},validation_profile::{Report,Phase}};
        let(mut w,p,voters)=setup("charter");allow(&mut w,&p,&voters);w["setting_history"]["events"]=json!([]);
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let source=rows.iter().find(|r|r["domain"]=="decision"&&r["kind"]==ACTION).unwrap()["id"].as_i64().unwrap();
        let first=rows.iter().find(|r|r["kind"]=="municipal_food_grant_ballot").unwrap()["id"].as_i64().unwrap();
        let arc=&mut w["setting_history"]["chronicle"];arc["blocks"]=json!([]);arc["tail"]=json!([]);arc["tail_bytes"]=json!(0);arc["index"]=json!({});
        for (n,chunk) in rows.chunks(64).enumerate(){arc["blocks"].as_array_mut().unwrap().push(crate::codec::pack(chunk).unwrap());for row in chunk{arc["index"][row["id"].as_i64().unwrap().to_string()]=json!(n);}}
        for change in ["declaration","source","quorum"]{
            let mut owner=NativeDocument::read(serde_json::to_vec(&w).unwrap().as_slice()).unwrap();
            owner.with_world(|v|with_aid_history_proofs(v,||load(v))).unwrap().unwrap();let mut report=Report::new(true);
            owner.with_world(|v|report.measure(Phase::Checkpoint,||with_aid_history_proofs(v,||load(v)))).unwrap().unwrap().unwrap();
            assert!(crate::util::i(&report.finish()["phases"]["checkpoint"]["counters"]["archive.reused_blocks"])>0);
            owner.with_world(|v|{
                if change=="declaration"{v["setting_history"][DECLARATION]["started_day"]=json!(p.created_day-1);}else{
                    let mut changed=false;for block in v["setting_history"]["chronicle"]["blocks"].as_array_mut().unwrap(){
                        let mut rows=crate::codec::decode(block,64).unwrap();let mut edited=false;
                        for row in &mut rows{if change=="source"&&row["id"]==source{row["data"]["authority_extension"]=json!("changed");edited=true;}if change=="quorum"&&row["id"]==first{row["data"]["effects"]["outcome"]=json!("allowed");edited=true;}}
                        if edited{*block=crate::codec::pack(&rows).unwrap();changed=true;}
                    }assert!(changed);
                }
            }).unwrap();
            assert!(owner.with_world(|v|crate::chronicle::validate(&v["setting_history"],p.created_day*crate::DAY)).unwrap().is_empty());
            let mut report=Report::new(true);let result=owner.with_world(|v|report.measure(Phase::Checkpoint,||with_aid_history_proofs(v,||load(v)))).unwrap().unwrap();assert!(result.is_err(),"{change}");
            if change=="declaration"{assert_eq!(crate::util::i(&report.finish()["phases"]["checkpoint"]["counters"]["archive.reused_blocks"]),0);}
        }
    }
    #[test]fn forged_grant_terms_work_effects_and_missing_declarations_are_not_authority(){
        let(mut w,p,voters)=setup("charter");allow(&mut w,&p,&voters);let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let row=rows.iter().find(|r|r["data"].get("municipal_food_grants").is_some()).unwrap();
        for change in ["quantity","work","effect","source"]{let mut bad=row.clone();match change{
            "quantity"=>bad["data"]["food_grant_event"]["change"]["proposal"]["purpose"]["quantity"]=json!(999),
            "work"=>bad["data"]["work"]["workers"]=json!(["fake"]),"effect"=>bad["data"]["effects"]["food_transferred"]=json!(3),
            _=>bad["data"]["food_grant_event"]["change"]["ballot"]["source"]["data"]["decision"]["chosen"]=json!("refuse"),
        }assert!(!event_valid(&bad),"{change}");}
        w["setting_history"]["events"]=json!([]);w["setting_history"].as_object_mut().unwrap().remove(DECLARATION);assert!(load(&w).is_err());
    }
}

pub(super) fn attach_public_food(world:&mut Value,public:super::food_stores::Declaration)->Result<(),Error>{
    let mut d=if let Some(v)=world["setting_history"].get(DECLARATION){serde_json::from_value::<Declaration>(v.clone()).map_err(|_|Error::Proof)?}else{Declaration{version:1,model:MODEL.into(),world:crate::util::s(&world["society"]["world"]).into(),started_day:super::food_authority::clock(world)?,first_sequence:0,public_food:None}};
    if d.public_food.is_some(){return Err(Error::Proof);}d.public_food=Some(public);world["setting_history"][DECLARATION]=json!(d);Ok(())
}
