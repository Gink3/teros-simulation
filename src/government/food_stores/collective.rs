//! Unanimous private-owner contribution proposals and paid local ballots.
//! Quoting spends nothing; casting records work and consent, never a food debit.
use super::*;

#[path="collective/ballots.rs"]mod ballots;
#[path="collective/deposits.rs"]pub mod deposits;
pub use ballots::{cast,inspect};
pub(super) use ballots::{Book as BallotBook,validate_event};
pub const MODEL:&str="municipal_collective_food_v1";
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub struct Declaration{version:u32,model:String,world:String,pub(super) started_day:i64,pub(super) first_sequence:i64}
impl Declaration{pub(super) fn valid(&self,parent:&super::Declaration,sequence:i64)->bool{
    self.version==1&&self.model==MODEL&&self.world==parent.world&&parent.storage.is_some()&&self.started_day>=parent.started_day&&self.first_sequence>=parent.first_sequence&&self.first_sequence<=sequence
}}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
struct Prior{receipt:i64,chosen:String}
pub const ACTION:&str="public_food_collective_vote";
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Household { pub name:String,pub members:Vec<Member> }
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Owners {
    pub authority:Authority,pub households:BTreeMap<String,Household>,
    titles:Vec<Value>,
}
fn original_decision(rows:&[Value],row:&Value)->Result<Value,Error>{
    let id=s(&row["data"]["action_id"]);
    if id.is_empty()||row["cause"]!=format!("decision/{id}"){return Err(Error::Proof);}
    let mut matches=rows.iter().filter(|r|r["domain"]=="decision"&&r["data"]["action_id"]==id);
    let source=matches.next();if matches.next().is_some(){return Err(Error::Proof);}
    let archived=row["data"]["archive_evidence"]["decisions"].get(id);
    let admitted=if row["domain"]=="frontier"&&row["kind"]=="household_admitted"{Some(&row["data"]["effects"]["entry"]["decision"])}else{None};
    // Cofounding retains its original action in the typed foundation evidence;
    // older standalone decision rows need not remain in the chronicle. Both
    // callers also bind that complete foundation to the validated registry.
    let cofounded=if row["domain"]=="action"&&row["kind"]=="cofounding_settlement_founded"{Some(&row["data"]["detail"]["foundation"]["evidence"]["decision"])}else{None};
    let embedded=archived.or(admitted).or(cofounded);
    let decision=source.map(|r|&r["data"]["decision"]).or(embedded).ok_or(Error::Source)?;
    let at=row["at"].as_i64().ok_or(Error::Proof)?;
    let receipt=row["id"].as_i64().ok_or(Error::Proof)?;
    if !crate::history::valid_event(row,at,receipt){return Err(Error::Proof);}
    if decision["id"]!=id||decision["accepted"]!=true||!crate::chronicle::decision_proof(decision,at)
        ||decision["day"].as_i64().and_then(|n|n.checked_mul(crate::DAY))!=Some(at)
        ||source.is_some_and(|r|r["id"].as_i64().zip(row["id"].as_i64()).map_or(true,|(a,b)|a>=b))
        ||embedded.is_some_and(|d|canonical(d)!=canonical(decision))||admitted.is_some_and(|d|canonical(d)!=canonical(decision))||cofounded.is_some_and(|d|canonical(d)!=canonical(decision))
        ||row["data"]["attribution"]["actor_id"]!=decision["actor_id"]||row["data"]["attribution"]["actor_name"]!=decision["actor_name"] {return Err(Error::Source);}
    Ok(decision.clone())
}
fn admission(w:&Value,row:&Value,choice:&Value)->Result<(),Error>{
    let fx=&row["data"]["effects"];let entry=&fx["entry"];
    if choice["action"]!="enter_settlement"||choice["chosen"]!="enter_settlement"||choice["group_id"]!=row["subject"]||entry["admitted"]!=true||entry["decision"]!=*choice||fx["outcome"]!="household_admitted"
        ||number(&entry["before"]["food"])?.checked_add(number(&entry["goods"]["food"])?)!=Some(number(&entry["after"]["food"])?) {return Err(Error::Proof);}
    let members=fx["members"].as_array().ok_or(Error::Proof)?;
    let mut ids=BTreeSet::new();
    for id in members {let id=id.as_str().filter(|s|!s.is_empty()).ok_or(Error::Proof)?;if !ids.insert(id){return Err(Error::Proof);}}
    let workers=choice["member_ids"].as_array().ok_or(Error::Proof)?;
    let votes=entry["votes"].as_array().ok_or(Error::Proof)?;
    if members.is_empty()||workers.is_empty()||votes.len()!=workers.len(){return Err(Error::Proof);}
    let mut voted=BTreeSet::new();let seed=w["society"]["seed"].as_i64().ok_or(Error::Proof)?;
    let d=row["at"].as_i64().ok_or(Error::Proof)?/crate::DAY;
    for (worker,vote) in workers.iter().zip(votes){
        let id=worker.as_str().ok_or(Error::Proof)?;
        if !ids.contains(id)||!voted.insert(id)||vote["person_id"]!=id||s(&vote["person_name"]).is_empty(){return Err(Error::Proof);}
        let born=w["society"]["people"][id]["born_day"].as_i64().ok_or(Error::Proof)?;
        let count=number(&vote["counter"])?;let next=count.checked_add(1).ok_or(Error::Overflow)?;
        if d.checked_sub(born).map_or(true,|age|age<16*365)||number(&w["society"]["people"][id]["decision_counter"])?<next{return Err(Error::Proof);}
        let join=number(&vote["weights"]["join"])?;let stay=number(&vote["weights"]["stay"])?;
        let total=join.checked_add(stay).ok_or(Error::Overflow)?.max(1);
        let draw=crate::geography::roll(seed,id,&format!("{}/consent/{count}",s(&choice["id"])),usize::try_from(total).map_err(|_|Error::Overflow)?);
        if join==0||i64::try_from(draw).map_err(|_|Error::Overflow)?>=join||vote["draw"]!=json!(draw)||vote["chosen"]!="join"{return Err(Error::Proof);}
        if choice["actor_id"]==id&&choice["actor_name"]!=vote["person_name"]{return Err(Error::Proof);}
    }
    let before=number(&entry["before"]["population"])?;let after=number(&entry["after"]["population"])?;
    if before.checked_add(i64::try_from(members.len()).map_err(|_|Error::Overflow)?)!=Some(after){return Err(Error::Proof);}
    Ok(())
}
fn title(row:&Value)->Value{let mut result=row.clone();if let Some(data)=result["data"].as_object_mut(){data.remove("archive_evidence");}canonical(&result)}
fn evidence(w:&Value,site:&str,d:i64,rows:&[Value])->Result<(BTreeSet<String>,Vec<Value>),Error>{
    let t=town(w,site)?;let mut owners=BTreeSet::new();let mut titles=vec![];let mut foundations=0;
    for row in rows {
        if row["domain"]=="frontier"&&row["kind"]=="settlement_founded"&&row["data"]["effects"]["site_id"]==site {
            foundations+=1;let choice=original_decision(rows,row)?;let household=s(&row["subject"]);
            if household.is_empty()||choice["group_id"]!=household||choice["chosen"]!="build"||choice["action"]!="build"
                ||row["data"]["effects"]["outcome"]!="settlement_founded"||row["data"]["effects"]["founder_ids"]!=t["founder_ids"] {return Err(Error::Proof);}
            owners.insert(household.into());titles.push(title(row));
        }
        if row["domain"]=="action"&&row["kind"]=="cofounding_settlement_founded"&&row["data"]["detail"]["foundation"]["site"]["id"]==site {
            foundations+=1;let state=&w["society"];let charter=&state["sites"][site]["cofounding_charter"];let pact=s(&charter["pact"]);
            let registry=crate::residents::cofounding::registry::load(state,&w["regional_graph"],d).map_err(|_|Error::Proof)?;
            let foundation=registry.records.get(pact).and_then(|r|r.foundation.as_ref()).ok_or(Error::Proof)?;
            if row["data"]["detail"]["foundation"]!=json!(foundation)||charter["action_id"]!=foundation.evidence.decision["id"]
                ||row["data"]["action_id"]!=foundation.evidence.decision["id"]||row["data"]["proposal_id"]!=pact {return Err(Error::Proof);}
            original_decision(rows,row)?;
            owners.extend(foundation.transfers.keys().cloned());titles.push(title(row));
        }
        if row["domain"]=="frontier"&&row["kind"]=="household_admitted"&&row["data"]["effects"]["site_id"]==site {
            let fx=&row["data"]["effects"];let entry=&fx["entry"];let choice=original_decision(rows,row)?;let household=s(&row["subject"]);
            admission(w,row,&choice)?;
            if household.is_empty()||choice["group_id"]!=household||entry["admitted"]!=true||entry["decision"]!=choice
                ||fx["outcome"]!="household_admitted"||entry["votes"].as_array().map_or(true,|v|v.is_empty()||v.iter().any(|v|v["chosen"]!="join"))
                ||number(&entry["before"]["food"])?.checked_add(number(&entry["goods"]["food"])?)!=Some(number(&entry["after"]["food"])?)
                ||!owners.insert(household.into()) {return Err(Error::Proof);}
            titles.push(title(row));
        }
    }
    if foundations!=1||owners.len()<2{return Err(Error::Unavailable);}
    Ok((owners,titles))
}
impl Owners {
    /// Every historically contributing household must remain represented. There
    /// is no estate/exit/inheritance shortcut: missing families refuse rather
    /// than silently assigning their remaining private property to a ruler.
    pub fn observe(w:&Value,site:&str)->Result<Self,Error>{
        let authority=food_authority::observe(w,site).map_err(Error::Authority)?;
        if authority.constitution["economy"]["ownership"]!="private_household"{return Err(Error::Unavailable);}
        let rows=crate::chronicle::rows(&w["setting_history"]).map_err(|_|Error::History)?;
        let (owners,titles)=evidence(w,site,authority.observed_day,&rows)?;let state=&w["society"];let mut households=BTreeMap::new();
        for household in &owners {
            let party=&state["frontier"]["parties"][household];
            if party["id"]!=*household||party["status"]!="established"||party["settlement_id"]!=site||s(&party["name"]).is_empty(){return Err(Error::Unavailable);}
            let mut listed=BTreeSet::new();
            for m in party["household_members"].as_array().ok_or(Error::Proof)?{
                let id=m.as_str().filter(|s|!s.is_empty()).ok_or(Error::Proof)?;if !listed.insert(id.to_owned()){return Err(Error::Proof);}
                let p=&state["people"][id];if p["id"]!=id||!p["alive"].is_boolean(){return Err(Error::Proof);}
            }
            let mut members=vec![];
            for(id,p)in state["people"].as_object().ok_or(Error::Frame)?{
                if p["alive"]!=true||p["household_id"]!=*household{continue;}
                if !listed.contains(id){return Err(Error::Proof);}
                if p["location"]!=site||crate::government::home(state,&w["regional_graph"],p)!=site{return Err(Error::Unavailable);}
                if p["id"]!=*id||s(&p["name"]).is_empty(){return Err(Error::Proof);}
                let born_day=p["born_day"].as_i64().ok_or(Error::Proof)?;if born_day>authority.observed_day{return Err(Error::Proof);}
                members.push(Member{id:id.clone(),name:s(&p["name"]).into(),born_day});
            }
            members.sort_by(|a,b|a.id.cmp(&b.id));
            if !members.iter().any(|p|authority.observed_day.checked_sub(p.born_day).is_some_and(|age|age>=18*365)){return Err(Error::Unavailable);}
            households.insert(household.clone(),Household{name:s(&party["name"]).into(),members});
        }
        let roster:BTreeSet<_>=households.values().flat_map(|h|h.members.iter().map(|p|p.id.as_str())).collect();
        for(id,p)in state["people"].as_object().ok_or(Error::Frame)?{
            if p["alive"]==true&&(p["location"]==site||crate::government::home(state,&w["regional_graph"],p)==site)&&!roster.contains(id.as_str()){return Err(Error::Unavailable);}
        }
        if town(w,site)?["population"]!=json!(roster.len()){return Err(Error::Unavailable);}
        Ok(Self{authority,households,titles})
    }
    pub fn adults(&self)->Vec<&Member>{
        let mut result:Vec<_>=self.households.values().flat_map(|h|&h.members).filter(|p|self.authority.observed_day.checked_sub(p.born_day).is_some_and(|age|age>=18*365)).collect();
        result.sort_by(|a,b|a.id.cmp(&b.id));result
    }
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposal { pub id:String,pub owners:Owners,pub quantity:i64,pub retained_meals:i64,pub issued_day:i64,pub expires:i64 }
impl Proposal{
    // Random-choice IDs depend on public terms and the required participants,
    // not on private historical balances or opaque validation evidence.
    fn expected_id(&self)->String{
        let owners:Vec<_>=self.owners.households.iter().map(|(id,h)|json!({"household":id,"members":h.members.iter().map(|p|&p.id).collect::<Vec<_>>()})).collect();
        let voters:Vec<_>=self.owners.adults().iter().map(|p|p.id.clone()).collect();let a=&self.owners.authority;
        format!("{}/public-food-collective/{}",a.world,hash(&json!({"world":a.world,"polity":a.polity,"site":a.settlement,"owners":owners,"voters":voters,"quantity":self.quantity,"retained_meals":self.retained_meals,"issued_day":self.issued_day,"expires":self.expires})))
    }
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoteIntent { pub proposal:Proposal,pub actor:Member,pub decision:Value,opening:Option<i64>,prior:Option<Prior>,storage:storage::Activation,chunk:[i64;2] }
/// A proposed gift is neither escrow nor a debit. Existing private reserve and
/// retained food must cover its terms, but current-day meals need not precede
/// a discussion. Actual release will require fresh accounts and a real meal.
pub fn draft(w:&Value,site:&str,quantity:i64,retained_meals:i64,expires:i64)->Result<Proposal,Error>{
    load(w)?;let d=day(w)?;let owners=Owners::observe(w,site)?;
    if quantity<1||retained_meals<1||expires<d||expires>owners.authority.term_end{return Err(Error::Proof);}
    let t=town(w,site)?;let food=number(&t["food_reserve"])?;let population=number(&t["population"])?;
    if food.checked_sub(quantity).zip(population.checked_mul(retained_meals)).map_or(true,|(food,buffer)|food<buffer){return Err(Error::Unavailable);}
    let mut proposal=Proposal{id:String::new(),owners,quantity,retained_meals,issued_day:d,expires};proposal.id=proposal.expected_id();Ok(proposal)
}
/// Quote one actual adult's independent choice. Voters need not be available
/// simultaneously; later entered ballots can accumulate on separate days.
/// Preparation alone spends nothing and must never count as a cast ballot.
pub fn prepare_vote(w:&Value,p:&Proposal,actor:&str)->Result<VoteIntent,Error>{
    let book=load(w)?;let d=day(w)?;
    if !w["regional_graph"]["day_work"]["stage"].as_i64().is_some_and(|s|(1..25).contains(&s)){return Err(Error::Frame);}
    if p.issued_day<0||p.owners.authority.observed_day!=p.issued_day{return Err(Error::Proof);}
    if d<p.issued_day||d>p.expires{return Err(Error::Unavailable);}
    let site=&p.owners.authority.settlement;
    let(opening,prior)=book.collective.context(p,actor)?;
    if opening.is_none(){
        if d!=p.issued_day{return Err(Error::Stale);}
        let t=town(w,site)?;let food=number(&t["food_reserve"])?;let population=number(&t["population"])?;
        if food.checked_sub(p.quantity).zip(population.checked_mul(p.retained_meals)).map_or(true,|(food,buffer)|food<buffer){return Err(Error::Unavailable);}
    }
    let storage=storage::preview(w)?.ok_or(Error::Unavailable)?;
    let chunk=food_grants::chunk(w,site).map_err(Error::Grant)?;
    let mut current=Owners::observe(w,site)?;
    if current.adults().iter().map(|p|&p.id).collect::<Vec<_>>()!=p.owners.adults().iter().map(|p|&p.id).collect::<Vec<_>>(){return Err(Error::Stale);}
    current.authority.observed_day=p.issued_day;
    if current!=p.owners{return Err(Error::Stale);}
    let expected=p.expected_id();
    if p.id!=expected||p.quantity<1||p.retained_meals<1||p.expires<p.issued_day||p.expires>p.owners.authority.term_end{return Err(Error::Proof);}
    let actor=p.owners.adults().into_iter().find(|p|p.id==actor).ok_or(Error::Unavailable)?.clone();
    if !crate::residents::worker_available_in_state(&w["society"],&actor.id,site,d,ACTION){return Err(Error::Unavailable);}
    let person=&w["society"]["people"][&actor.id];let options=json!({"give":person["weights"].get("public_food_give").cloned().unwrap_or(json!(0)),"keep":person["weights"].get("public_food_keep").cloned().unwrap_or(json!(0))});
    let seed=w["society"]["seed"].as_i64().ok_or(Error::Proof)?;let counter=number(&person["decision_counter"])?;
    let(draw,chosen)=journal::draw(seed,&actor.id,&p.id,d,counter,&options)?;
    let decision=json!({"id":format!("{}/{}/{d}",p.id,actor.id),"day":d,"action":ACTION,"accepted":true,"chosen":chosen,
        "actor_id":actor.id,"actor_name":actor.name,"group_id":p.owners.authority.polity,"group_name":p.owners.authority.polity_name,"member_ids":[actor.id],"options":options,
        "collective_context":{"model":MODEL,"proposal":p.id,"opening":opening,"prior":prior,"seed":seed,"counter":counter,"draw":draw,"quantity":p.quantity,"retained_meals":p.retained_meals}});
    let intent=VoteIntent{proposal:p.clone(),actor,decision,opening,prior,storage,chunk};
    intent.check()?;Ok(intent)
}
#[cfg(test)]mod tests{
    use super::*;
    fn source()->Value {
        let bytes:&[u8]=include_bytes!("../../../tests/fixtures/municipal-shared-private-food-day120.json.gz");
        let mut reader=flate2::read::GzDecoder::new(bytes);
        let mut w:Value=serde_json::from_reader(&mut reader).unwrap();crate::util::canonicalize_in_place(&mut w);w
    }
    fn opened()->Value{let mut w=source();crate::scheduler::process_job(&mut w).unwrap();assert_eq!(w["regional_graph"]["day_work"]["stage"],1);w}
    #[test]fn actual_original_and_admitted_households_keep_separate_named_ownership(){
        let w=source();let before=hash(&w);
        for(site,count,adults)in [("settlement/249/102",2,4),("settlement/252/102",3,6)]{
            let owners=Owners::observe(&w,site).unwrap();assert_eq!(owners.households.len(),count);assert_eq!(owners.adults().len(),adults);
            assert_eq!(owners.titles.len(),count);assert!(owners.households.values().all(|h|h.members.len()==4&&!h.name.is_empty()));
            assert_eq!(owners.authority.constitution["economy"]["ownership"],"private_household");
        }
        assert_eq!(hash(&w),before);
    }
    #[test]fn a_real_away_owner_cannot_disappear_from_the_required_consent(){
        let w=source();let before=hash(&w);assert_eq!(Owners::observe(&w,"settlement/72/59"),Err(Error::Unavailable));assert_eq!(hash(&w),before);
    }
    #[test]fn each_actual_adult_chooses_from_own_weights_without_spending_or_using_old_entry_consent(){
        let mut w=opened();let site="settlement/249/102";let d=day(&w).unwrap();let p=draft(&w,site,1,2,d+2).unwrap();
        let adults:Vec<_>=p.owners.adults().into_iter().map(|p|p.id.clone()).collect();assert_eq!(adults.len(),4);
        for(i,actor)in adults.iter().enumerate(){
            w["society"]["people"][actor]["weights"]["public_food_give"]=json!(if i==0{0}else{1});
            w["society"]["people"][actor]["weights"]["public_food_keep"]=json!(if i==0{1}else{0});
        }
        let before=hash(&w);
        for(i,actor)in adults.iter().enumerate(){let vote=prepare_vote(&w,&p,actor).unwrap();assert_eq!(vote.decision["chosen"],if i==0{"keep"}else{"give"});assert_eq!(vote.decision["collective_context"]["counter"],w["society"]["people"][actor]["decision_counter"]);}
        assert_eq!(hash(&w),before);
    }
    #[test]fn old_join_votes_do_not_fill_missing_new_preferences_and_children_cannot_consent(){
        let w=opened();let site="settlement/249/102";let d=day(&w).unwrap();let p=draft(&w,site,1,2,d+2).unwrap();
        for adult in p.owners.adults(){assert_eq!(prepare_vote(&w,&p,&adult.id),Err(Error::NoPreference));}
        let child=p.owners.households.values().flat_map(|h|&h.members).find(|m|d-m.born_day<18*365).unwrap();assert_eq!(prepare_vote(&w,&p,&child.id),Err(Error::Unavailable));
    }
    #[test]fn missing_current_members_and_changed_terms_refuse_without_appropriation(){
        let mut w=opened();let site="settlement/249/102";let d=day(&w).unwrap();let p=draft(&w,site,1,2,d+2).unwrap();let actor=p.owners.adults()[0].id.clone();
        let mut forged=p.clone();forged.quantity+=1;let before=hash(&w);assert_eq!(prepare_vote(&w,&forged,&actor),Err(Error::Proof));assert_eq!(hash(&w),before);
        let household=p.owners.households.keys().next().unwrap().clone();w["society"]["frontier"]["parties"][&household]["household_members"].as_array_mut().unwrap().pop();
        let before=hash(&w);assert!(Owners::observe(&w,site).is_err());assert_eq!(hash(&w),before);
    }
    #[test]fn repacking_an_admission_cannot_omit_an_original_named_join_voter(){
        let mut w=source();let site="settlement/249/102";Owners::observe(&w,site).unwrap();
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();
        let receipt=rows.iter().find(|r|r["kind"]=="household_admitted"&&r["data"]["effects"]["site_id"]==site).unwrap()["id"].clone();
        let rewrite=|r:&mut Value|{if r["id"]==receipt{let votes=r["data"]["effects"]["entry"]["votes"].as_array_mut().unwrap();assert_eq!(votes.len(),2);votes.pop();}};
        let h=&mut w["setting_history"];
        for block in h["chronicle"]["blocks"].as_array_mut().unwrap(){let mut rows=crate::codec::decode(block,64).unwrap();for row in &mut rows{rewrite(row);}*block=crate::codec::pack(&rows).unwrap();}
        for row in h["chronicle"]["tail"].as_array_mut().unwrap(){rewrite(row);}
        for row in h["events"].as_array_mut().unwrap(){rewrite(row);}
        h["chronicle"]["tail_bytes"]=json!(array(&h["chronicle"]["tail"]).iter().map(|r|crate::codec::text(r).len()).sum::<usize>());
        assert!(Owners::observe(&w,site).is_err(),"a repacked admission missing one original named voter supplied shared ownership evidence");
    }

}

#[cfg(test)]#[path="collective/entered_tests.rs"]mod entered_tests;
