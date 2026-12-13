//! Current municipal decision authority for future purpose-specific food grants.
//! This witness authorizes no withdrawal, work, reservation or transfer.
use crate::{util::{array,canonical,s},residents::food_aid::Member};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use std::collections::BTreeMap;
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Error{Frame,Institution,Unavailable,Unsupported,History,Source,Stale,Overflow}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Authority{
    pub version:u32,pub world:String,pub observed_day:i64,pub settlement:String,pub settlement_name:String,
    pub polity:String,pub polity_name:String,pub template:String,pub leader:Member,pub term_end:i64,
    pub constitution:Value,pub selection:Value,pub electorate:Vec<Member>,pub required:usize,
    // Internal validation material, not a public request or food-access token.
    sources:Vec<Value>,decision_sources:BTreeMap<String,Value>,
}
pub(crate) fn clock(world:&Value)->Result<i64,Error>{
    let graph=&world["regional_graph"];let completed=graph["simulation_day"].as_i64().filter(|n|*n>=0).ok_or(Error::Frame)?;
    if world.get("rust_execution").is_some_and(|v|!v.is_null()&&!v.is_object())||world["rust_execution"].get("error").is_some(){return Err(Error::Frame);}
    if let Some(work)=graph.get("day_work"){
        let day=work["day"].as_i64().ok_or(Error::Frame)?;
        if completed.checked_add(1)!=Some(day){return Err(Error::Frame);}Ok(day)
    }else{Ok(completed)}
}
fn member(state:&Value,id:&str,day:i64)->Result<Member,Error>{
    let p=&state["people"][id];let born=p["born_day"].as_i64().ok_or(Error::Institution)?;
    if p["id"]!=id||p["alive"]!=true||s(&p["name"]).is_empty()||day.checked_sub(born).map_or(true,|age|age<16*365){return Err(Error::Unavailable);}
    Ok(Member{id:id.into(),name:s(&p["name"]).into(),born_day:born})
}
// Only source formats actually emitted by the civic writers are eligible.
// The archive deliberately embeds signed choices rather than retaining a
// second original decision row when the receipt already contains the proof.
fn embedded_decisions(row:&Value)->Vec<&Value>{
    let data=&row["data"];let mut out:Vec<_>=data["archive_evidence"]["decisions"].as_object().into_iter().flat_map(|m|m.values()).collect();
    if row["domain"]!="government"{return out;}
    let bill=match s(&row["kind"]){
        "proposal_posted"|"constitution_reformed"=>&data["proposal"],
        "charter_enacted"=>&data["polity"]["charter"],
        "office_accepted"=>&data["selection"],
        _=>&Value::Null,
    };
    out.extend(bill["votes"].as_object().into_iter().flat_map(|m|m.values()).map(|vote|&vote["decision"]));
    if bill["response"].is_object(){out.push(&bill["response"]["decision"]);}
    if row["kind"]=="ballot_cast"{out.push(&data["ballot"]["decision"]);}
    if row["kind"]=="office_handover_enacted"{out.push(&data["handover"]["offer"]["decision"]);out.push(&data["handover"]["acceptance"]["decision"]);}
    if row["kind"]=="office_seizure_resolved"{
        out.push(&data["attempt"]["opening"]["decision"]);
        out.extend(data["attempt"]["responses"].as_object().into_iter().flat_map(|m|m.values()).map(|response|&response["signature"]["decision"]));
    }out
}
fn decision_in_rows<'a>(rows:impl IntoIterator<Item=&'a Value>,decision:&Value)->Result<(),Error>{
        if !decision["accepted"].is_boolean()||s(&decision["id"]).is_empty()||s(&decision["actor_id"]).is_empty()||s(&decision["actor_name"]).is_empty(){return Err(Error::Source);}
        let action=s(&decision["id"]);let expected=canonical(decision);let mut found=false;let mut originals=0;
        for row in rows{
            if row["domain"]=="decision"&&row["data"]["action_id"]==action{
                originals+=1;if canonical(&row["data"]["decision"])!=expected{return Err(Error::Source);}found=true;
            }
            for proof in embedded_decisions(row).into_iter().filter(|proof|proof["id"]==action){
                if !crate::chronicle::decision_proof(proof,row["at"].as_i64().ok_or(Error::Source)?)||canonical(proof)!=expected{return Err(Error::Source);}found=true;
            }
        }
        if !found||originals>1{return Err(Error::Source);}
    Ok(())
}
// Index each distinct source row once per action. A receipt can embed
// the same decision in both the ballot and the archive evidence. The
// verifier below must still inspect every proof on that row, in order.
#[derive(Default)]
struct CivicRows<'a> {
    government: Vec<&'a Value>,
    actions: BTreeMap<&'a str, Vec<&'a Value>>,
}

impl<'a> CivicRows<'a> {
    fn index(rows: impl IntoIterator<Item=&'a Value>) -> Self {
        let mut index = Self::default();
        for row in rows {
            if row["domain"] == "government" {
                index.government.push(row);
            }
            let mut add = |action: &'a str| {
                if !action.is_empty() {
                    let matches = index.actions.entry(action).or_default();
                    if !matches.last().is_some_and(|last| std::ptr::eq(*last, row)) {
                        matches.push(row);
                    }
                }
            };
            if row["domain"] == "decision" {
                add(s(&row["data"]["action_id"]));
            }
            for proof in embedded_decisions(row) {
                add(s(&proof["id"]));
            }
        }
        index
    }

    fn for_action(&self, action: &str) -> impl Iterator<Item=&'a Value> + '_ {
        self.actions.get(action).into_iter().flatten().copied()
    }
}

struct Evidence<'a>{rows:CivicRows<'a>,retained:BTreeMap<i64,Value>,decisions:BTreeMap<String,Value>,state:&'a Value}
impl<'a> Evidence<'a>{
    fn new(rows:impl Iterator<Item=&'a Value>,state:&'a Value)->Self{
        Self{rows:CivicRows::index(rows),retained:BTreeMap::new(),decisions:BTreeMap::new(),state}
    }
    fn keep(&mut self,row:&Value)->Result<(),Error>{
        let id=row["id"].as_i64().ok_or(Error::Source)?;let mut value=row.clone();
        if let Some(data)=value["data"].as_object_mut(){data.remove("archive_evidence");}
        self.retained.insert(id,canonical(&value));Ok(())
    }
    fn unique(&mut self,predicate:impl Fn(&Value)->bool)->Result<Value,Error>{
        let mut found=self.rows.government.iter().copied().filter(|r|predicate(r));let row=found.next().ok_or(Error::Source)?.clone();
        if found.next().is_some(){return Err(Error::Source);}self.keep(&row)?;Ok(row)
    }
    fn decision(&mut self,decision:&Value)->Result<(),Error>{
        decision_in_rows(self.rows.for_action(s(&decision["id"])),decision)?;self.decisions.insert(s(&decision["id"]).into(),canonical(decision));Ok(())
    }

    fn enacted(&mut self,kind:&str,subject:&str,predicate:impl Fn(&Value)->bool)->Result<Value,Error>{
        let row=self.unique(|r|r["domain"]=="government"&&r["kind"]==kind&&r["subject"]==subject&&predicate(r))?;
        let action=s(&row["cause"]).strip_prefix("decision/").filter(|s|!s.is_empty()).ok_or(Error::Source)?;
        if row["data"].get("action_id").is_some_and(|value|value!=action){return Err(Error::Source);}
        let originals:Vec<_>=self.rows.for_action(action).filter(|r|r["domain"]=="decision"&&r["data"]["action_id"]==action).collect();
        let decision=if originals.len()==1{
            let source=originals[0];if source["id"].as_i64().map_or(true,|id|id>=row["id"].as_i64().unwrap_or(0)){return Err(Error::Source);}source["data"]["decision"].clone()
        }else if originals.is_empty(){
            embedded_decisions(&row).into_iter().find(|proof|proof["id"]==action).ok_or(Error::Source)?.clone()
        }else{return Err(Error::Source);};
        let actions:&[&str]=match kind{
            "charter_enacted"|"office_accepted"=>&["institution_enact"],"constitution_reformed"=>&["institution_respond"],
            "proposal_posted"=>&["institution_propose","institution_reform"],"ballot_cast"=>&["institution_vote"],
            "office_handover_enacted"=>&["office_accept"],"office_seizure_resolved"=>&["office_seize"],_=>return Err(Error::Unsupported),
        };
        if decision["id"]!=action||decision["accepted"]!=true||!actions.contains(&s(&decision["action"])){return Err(Error::Source);}
        if decision["day"].as_i64().and_then(|day|day.checked_mul(crate::DAY)).map_or(true,|at|at>row["at"].as_i64().unwrap_or(-1)){return Err(Error::Source);}
        self.decision(&decision)?;Ok(row)
    }
    fn bill(&mut self,bill:&Value)->Result<(),Error>{
        let place=s(&bill["site"]);
        for (person,vote) in bill["votes"].as_object().ok_or(Error::Source)?{
            if bill["initiator_id"]==*person{
                self.enacted("proposal_posted",place,|row|row["data"]["proposal"]["id"]==bill["id"]&&row["data"]["proposal"]["votes"][person]==*vote)?;
            }else{self.enacted("ballot_cast",place,|row|row["data"]["proposal_id"]==bill["id"]&&row["data"]["ballot"]==*vote)?;}
            self.decision(&vote["decision"])?;
        }
        if bill["bill_kind"]=="reform"{self.decision(&bill["response"]["decision"])?;}Ok(())
    }
    fn selection(&mut self,selection:&Value,polity:&str,depth:usize)->Result<(),Error>{
        if depth>16{return Err(Error::Unsupported);}
        match s(&selection["bill_kind"]){
            "charter"=>{self.enacted("charter_enacted",polity,|r|r["data"]["polity"]["selection"]==*selection)?;self.bill(selection)?;},
            "election"=>{self.enacted("office_accepted",polity,|r|r["data"]["selection"]==*selection)?;self.bill(selection)?;},
            "handover"=>{
                let record=self.state["handovers"]["records"][s(&selection["id"])].clone();
                self.enacted("office_handover_enacted",polity,|r|r["data"]["handover"]==record)?;
                self.selection(&record["prior_selection"],polity,depth+1)?;
            },
            "seizure"=>{
                let record=self.state["seizures"]["records"][s(&selection["id"])].clone();
                self.enacted("office_seizure_resolved",polity,|r|r["data"]["attempt"]==record)?;
                self.selection(&record["basis"]["prior_selection"],polity,depth+1)?;
            },
            _=>return Err(Error::Unsupported),
        }Ok(())
    }
}
/// Cold, read-only observation. Only actual current control and retained named
/// enactments/choices establish who could approve a future specific food grant.
pub fn observe(world:&Value,settlement:&str)->Result<Authority,Error>{
    let _scope=crate::profiling::scope("food_authority.observe");let day=clock(world)?;
    let state=&world["society"];let graph=&world["regional_graph"];let history=&world["setting_history"];let id=s(&graph["world"]);
    if id.is_empty()||state["world"]!=id||history["world"]!=id{return Err(Error::Frame);}
    day.checked_mul(crate::DAY).ok_or(Error::Overflow)?;
    // Existing civic validators use source age arithmetic. Reject impossible
    // birth operands before invoking those unchanged checks.
    if state["people"].as_object().ok_or(Error::Institution)?.values().any(|p|p["born_day"].as_i64().and_then(|born|day.checked_sub(born)).is_none()){return Err(Error::Institution);}
    if !super::validate_at(state,graph,day).is_empty(){return Err(Error::Institution);}
    let mut sites=array(&graph["sites"]).iter().filter(|v|v["id"]==settlement);let site=sites.next().ok_or(Error::Unavailable)?;
    if sites.next().is_some(){return Err(Error::Institution);}
    if site["kind"]!="settlement"||["abandoned","ruined"].contains(&s(&site["status"]))||site["population"].as_i64().map_or(true,|n|n<1){return Err(Error::Unavailable);}
    let polities:Vec<_>=state["institutions"]["polities"].as_object().ok_or(Error::Institution)?.values().filter(|p|p["status"]=="active"&&p["seat"]==settlement).collect();
    if polities.len()!=1{return Err(Error::Unavailable);}let polity=polities[0];let pid=s(&polity["id"]);
    if site["controller"]!=pid{return Err(Error::Unavailable);}
    if s(&site["name"]).is_empty()||s(&polity["name"]).is_empty(){return Err(Error::Institution);}
    let term=polity["term_end"].as_i64().ok_or(Error::Institution)?;if day>term{return Err(Error::Unavailable);}
    let leader=member(state,s(&polity["leader_id"]),day)?;
    if super::home(state,graph,&state["people"][&leader.id])!=settlement{return Err(Error::Unavailable);}
    let template=s(&polity["template"]);let electorate=match template{
        "personal_rule"=>vec![leader.clone()],
        "assembly"=>super::citizens(state,graph,settlement,day).iter().map(|id|member(state,id,day)).collect::<Result<Vec<_>,_>>()?,
        _=>return Err(Error::Unsupported),
    };
    if electorate.is_empty(){return Err(Error::Unavailable);}let required=electorate.len()/2+1;
    let now=day.checked_mul(crate::DAY).ok_or(Error::Overflow)?;
    history["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    let receipts=crate::chronicle::ReceiptIndex::validated(history,now).map_err(|_|Error::History)?;
    let mut evidence=Evidence::new(receipts.iter(),state);
    let charter=&polity["charter"];evidence.enacted("charter_enacted",pid,|r|r["data"]["polity"]["charter"]==*charter)?;evidence.bill(charter)?;
    for amendment in array(&polity["amendments"]){evidence.enacted("constitution_reformed",pid,|r|r["data"]["proposal"]==*amendment)?;evidence.bill(amendment)?;}
    evidence.selection(&polity["selection"],pid,0)?;
    Ok(Authority{version:1,world:id.into(),observed_day:day,settlement:settlement.into(),settlement_name:s(&site["name"]).into(),
        polity:pid.into(),polity_name:s(&polity["name"]).into(),template:template.into(),leader,term_end:term,
        constitution:super::municipal_reform::constitution(polity),selection:polity["selection"].clone(),electorate,required,sources:evidence.retained.into_values().collect(),decision_sources:evidence.decisions})
}
impl Authority{
    /// Bind a historical observation to actual receipts through its recorded
    /// proposal cursor. This does not require the old government to still rule.
    pub(crate) fn check_history(&self,history:&Value,rows:&[Value],through:i64)->Result<(),Error>{
        self.check_receipts(history,rows.iter(),through)
    }
    pub(super) fn check_receipts<'a>(&self,history:&Value,rows:impl Iterator<Item=&'a Value>,through:i64)->Result<(),Error>{
        let at=self.observed_day.checked_mul(crate::DAY).filter(|n|*n>=0).ok_or(Error::Overflow)?;
        if self.version!=1||history["world"]!=self.world||self.term_end<self.observed_day||through<0
            ||history["sequence"].as_i64().map_or(true,|n|through>n)||self.constitution["template"]!=self.template
            ||self.selection["candidate"]!=self.leader.id||self.term_end!=crate::households::handover::selection_term(&self.selection){return Err(Error::Source);}
        let mut ids=std::collections::BTreeSet::new();
        for member in &self.electorate{
            if member.id.is_empty()||member.name.is_empty()||self.observed_day.checked_sub(member.born_day).map_or(true,|n|n<16*365)||!ids.insert(member.id.clone()){return Err(Error::Source);}
        }
        if self.electorate.is_empty()||self.required!=self.electorate.len()/2+1||!self.electorate.contains(&self.leader)
            ||self.template=="personal_rule"&&self.electorate!=vec![self.leader.clone()]
            ||!["personal_rule","assembly"].contains(&self.template.as_str()){return Err(Error::Source);}
        let prefix:Vec<_>=rows.filter(|r|r["id"].as_i64().is_some_and(|id|id<=through)).collect();
        let indexed:BTreeMap<_,_>=prefix.iter().copied().filter_map(|r|r["id"].as_i64().map(|id|(id,r))).collect();
        for source in &self.sources{
            if source["at"].as_i64().map_or(true,|n|n>at){return Err(Error::Source);}
            let id=source["id"].as_i64().ok_or(Error::Source)?;let mut actual=(*indexed.get(&id).ok_or(Error::Source)?).clone();
            if let Some(data)=actual["data"].as_object_mut(){data.remove("archive_evidence");}
            if canonical(&actual)!=*source{return Err(Error::Source);}
        }
        if self.sources.is_empty()||self.decision_sources.is_empty(){return Err(Error::Source);}
        let sources=CivicRows::index(prefix.iter().copied());
        for decision in self.decision_sources.values(){decision_in_rows(sources.for_action(s(&decision["id"])),decision)?;}
        let polity_rows:Vec<_>=sources.government.iter().copied().filter(|r|r["domain"]=="government"&&r["subject"]==self.polity&&r["at"].as_i64().is_some_and(|n|n<=at)).collect();
        let constitution=polity_rows.iter().rev().find_map(|r|match s(&r["kind"]){"charter_enacted"=>Some(&r["data"]["polity"]["charter"]),"constitution_reformed"=>Some(&r["data"]["proposal"]),_=>None}).ok_or(Error::Source)?;
        if canonical(constitution)!=canonical(&self.constitution){return Err(Error::Source);}
        let selection=polity_rows.iter().rev().find_map(|r|match s(&r["kind"]){
            "charter_enacted"=>Some(r["data"]["polity"]["selection"].clone()),"office_accepted"=>Some(r["data"]["selection"].clone()),
            "office_vacant"=>Some(Value::Null),
            "office_handover_enacted"=>{let v=&r["data"]["handover"];Some(json!({"bill_kind":"handover","id":v["id"],"polity":v["polity"],"site":v["site"],"candidate":v["candidate"],"status":"enacted","closed_day":v["closed_day"],"term_end":v["term_end"]}))},
            "office_seizure_resolved" if r["data"]["office_changed"]==true=>{let v=&r["data"]["attempt"];Some(json!({"bill_kind":"seizure","id":v["id"],"polity":v["basis"]["polity"],"site":v["site"],"candidate":v["basis"]["candidate"],"status":"enacted","closed_day":r["at"].as_i64().map(|n|n/crate::DAY),"term_end":v["basis"]["term_end"]}))},_=>None,
        }).ok_or(Error::Source)?;
        if canonical(&selection)!=canonical(&self.selection){return Err(Error::Source);}Ok(())
    }
    /// Fresh reconstruction even after deserialize/native reload. Changes to
    /// office, electorate, constitution, control or actual sources make it stale.
    pub fn recheck(&self,world:&Value)->Result<(),Error>{
        let current=observe(world,&self.settlement)?;
        let observed_at=self.observed_day.checked_mul(crate::DAY).filter(|at|*at>=0).ok_or(Error::Stale)?;
        if self.version!=1||current.observed_day<self.observed_day||self.sources.iter().any(|row|row["at"].as_i64().map_or(true,|at|at>observed_at)){return Err(Error::Stale);}
        let mut original=self.clone();original.observed_day=current.observed_day;
        if original!=current{return Err(Error::Stale);}Ok(())
    }
    /// Minimal political identity for a future public notice, without private
    /// historical decision inputs. This is not a permission/availability claim.
    pub fn public_view(&self)->Value{
        json!({"world":self.world,"settlement":self.settlement,"settlement_name":self.settlement_name,"polity":self.polity,"polity_name":self.polity_name,
            "template":self.template,"leader":{"id":self.leader.id,"name":self.leader.name},"term_end":self.term_end,"electorate":self.electorate.iter().map(|m|json!({"id":m.id,"name":m.name})).collect::<Vec<_>>(),"required":self.required,"observed_day":self.observed_day})
    }
}

#[cfg(test)]pub(super) mod tests{
    use super::*;use std::io::Read;
    pub(in crate::government) fn before(name:&str)->(Value,Value){
        let bytes:&[u8]=match name{
            "charter"=>include_bytes!("../../tests/fixtures/government-charter-enact.json.gz"),
            "reform"=>include_bytes!("../../tests/fixtures/government-reform-accept.json.gz"),
            _=>unreachable!(),
        };
        let mut raw=String::new();flate2::read::GzDecoder::new(bytes).read_to_string(&mut raw).unwrap();let mut f:Value=serde_json::from_str(&raw).unwrap();crate::util::canonicalize_in_place(&mut f);
        (f["before"].clone(),f["proposal"].clone())
    }
    pub(in crate::government) fn enacted(name:&str)->(Value,String){
        let(mut w,p)=before(name);assert_eq!(super::super::commit(&mut w,&p).unwrap()["committed"],true);
        w["regional_graph"]["simulation_day"]=p["day"].clone();w["regional_graph"].as_object_mut().unwrap().remove("day_work");let site=s(&p["place"]).to_owned();(w,site)
    }
    #[test]fn actual_charter_ballots_and_enactment_bind_a_read_only_current_council(){
        let(w,site)=enacted("charter");let before=w.clone();let a=observe(&w,&site).unwrap();assert_eq!(w,before);
        assert_eq!(a.template,"assembly");assert_eq!(a.required,a.electorate.len()/2+1);assert!(a.sources.iter().any(|r|r["kind"]=="charter_enacted"));assert!(a.sources.iter().any(|r|r["kind"]=="ballot_cast"));a.recheck(&w).unwrap();
        let view=serde_json::to_string(&a.public_view()).unwrap();for private in ["sources","decision_sources","born_day","weights","civic_context","food_reserve","merchant_purse"]{assert!(!view.contains(private),"{private}");}
    }
    #[test]fn a_real_ratified_reform_changes_the_current_approval_rule(){
        let(w,site)=enacted("reform");let a=observe(&w,&site).unwrap();assert_eq!(a.constitution["bill_kind"],"reform");assert_eq!(a.template,a.constitution["template"].as_str().unwrap());assert!(a.sources.iter().any(|r|r["kind"]=="constitution_reformed"));
        if a.template=="personal_rule"{assert_eq!(a.electorate,vec![a.leader.clone()]);assert_eq!(a.required,1);}a.recheck(&w).unwrap();
    }
    #[test]fn control_loss_dead_or_departed_leader_and_expired_term_refuse_without_mutation(){
        let(w,site)=enacted("charter");let a=observe(&w,&site).unwrap();
        for change in ["controller","dead","departed","term","ruined","error"]{
            let mut x=w.clone();match change{
                "controller"=>{x["regional_graph"]["sites"].as_array_mut().unwrap().iter_mut().find(|r|r["id"]==site).unwrap()["controller"]=json!("foreign");},
                "dead"=>x["society"]["people"][&a.leader.id]["alive"]=json!(false),
                "departed"=>{x["society"]["people"][&a.leader.id]["location"]=json!("elsewhere");x["society"]["people"][&a.leader.id]["household_id"]=json!("departed-family");},
                "term"=>x["regional_graph"]["simulation_day"]=json!(a.term_end+1),
                "ruined"=>{x["regional_graph"]["sites"].as_array_mut().unwrap().iter_mut().find(|r|r["id"]==site).unwrap()["status"]=json!("ruined");},
                _=>x["rust_execution"]["error"]=json!("failed"),
            }let before=x.clone();assert!(a.recheck(&x).is_err(),"{change}");assert_eq!(x,before);
        }
    }
    #[test]fn a_new_or_departed_adult_invalidates_the_original_electorate(){
        let(w,site)=enacted("charter");let a=observe(&w,&site).unwrap();let mut x=w.clone();let other=a.electorate.iter().find(|m|m.id!=a.leader.id).unwrap();x["society"]["people"][&other.id]["location"]=json!("elsewhere");x["society"]["people"][&other.id]["household_id"]=json!("departed-family");assert_eq!(a.recheck(&x),Err(Error::Stale));
        let mut x=w.clone();let mut person=x["society"]["people"][&other.id].clone();person["id"]=json!("new-citizen");person["name"]=json!("New Citizen");person["location"]=json!(site);x["society"]["people"]["new-citizen"]=person;assert_eq!(a.recheck(&x),Err(Error::Stale));
    }
    #[test]fn food_stock_money_and_work_are_not_granted_by_this_witness(){
        let(mut w,site)=enacted("charter");let a=observe(&w,&site).unwrap();let town=w["regional_graph"]["sites"].as_array_mut().unwrap().iter_mut().find(|r|r["id"]==site).unwrap();town["food_reserve"]=json!(0);a.recheck(&w).unwrap();
        let old=w.clone();assert_eq!(observe(&w,&site).unwrap(),a);assert_eq!(w,old);assert!(a.public_view().get("quantity").is_none());assert!(a.public_view().get("permission").is_none());
    }
    #[test]fn copied_valid_flags_foreign_worlds_and_overflow_do_not_establish_authority(){
        let(w,site)=enacted("charter");let a=observe(&w,&site).unwrap();let mut raw=json!(a);raw["valid"]=json!(true);assert!(serde_json::from_value::<Authority>(raw).is_err());
        for field in ["version","required","observed_day","world"]{
            let mut value=json!(a);value[field]=match field{"version"=>json!(2),"required"=>json!(0),"observed_day"=>json!(0),_=>json!("foreign")};
            let forged:Authority=serde_json::from_value(value).unwrap();assert!(forged.recheck(&w).is_err(),"{field}");
        }
        for field in ["society","regional_graph","setting_history"]{let mut x=w.clone();x[field]["world"]=json!("other");assert!(a.recheck(&x).is_err());}
        let mut x=w.clone();x["setting_history"]["sequence"]=json!(i64::MAX);assert_eq!(observe(&x,&site),Err(Error::Overflow));
        let mut x=w.clone();x["society"]["people"][&a.leader.id]["born_day"]=json!(i64::MIN);assert_eq!(observe(&x,&site),Err(Error::Institution));
    }
    #[test]fn archive_only_actual_sources_and_complete_native_census_survive_reload_and_clone(){
        use crate::native_document::NativeDocument;
        let(mut w,site)=enacted("charter");let a=observe(&w,&site).unwrap();w["setting_history"]["events"]=json!([]);assert_eq!(observe(&w,&site).unwrap(),a);
        let original=canonical(&w);let mut owner=NativeDocument::read(serde_json::to_vec(&w).unwrap().as_slice()).unwrap();let mut cloned=owner.clone();
        for document in [&mut owner,&mut cloned]{document.with_world(|v|a.recheck(v)).unwrap().unwrap();assert!(canonical(&serde_json::to_value(&*document).unwrap())==original);}
        let mut reloaded=NativeDocument::read(serde_json::to_vec(&owner).unwrap().as_slice()).unwrap();reloaded.with_world(|v|a.recheck(v)).unwrap().unwrap();assert!(canonical(&serde_json::to_value(&reloaded).unwrap())==original);
    }
    #[test]fn changed_actual_ballot_or_archived_signature_refuses_without_trusting_the_witness(){
        let(w,site)=enacted("charter");let a=observe(&w,&site).unwrap();let action=a.decision_sources.iter().find(|(_,d)|d["action"]=="institution_vote").unwrap().0.clone();
        for archived in [false,true]{
            let mut x=w.clone();let mut changed=false;
            if archived{
                x["setting_history"]["events"]=json!([]);let arc=&mut x["setting_history"]["chronicle"];
                fn edit(rows:&mut [Value],action:&str)->bool{let mut changed=false;for row in rows{if row["data"]["archive_evidence"]["decisions"].get(action).is_some(){row["data"]["archive_evidence"]["decisions"][action]["authority_extension"]=json!("changed");changed=true;}
                    if row["kind"]=="ballot_cast"&&row["data"]["ballot"]["decision_id"]==action{row["data"]["ballot"]["decision"]["authority_extension"]=json!("changed");changed=true;}}changed}
                for block in arc["blocks"].as_array_mut().unwrap(){let mut rows=crate::codec::decode(block,64).unwrap();if edit(&mut rows,&action){*block=crate::codec::pack(&rows).unwrap();changed=true;}}
                changed|=edit(arc["tail"].as_array_mut().unwrap(),&action);
                // Same receipt payload lengths may change; the canonical tail
                // byte counter must match the actual changed rows.
                arc["tail_bytes"]=json!(array(&arc["tail"]).iter().map(|r|crate::codec::text(r).len()).sum::<usize>());
            }else{for row in x["setting_history"]["events"].as_array_mut().unwrap(){if row["domain"]=="decision"&&row["data"]["action_id"]==action{row["data"]["decision"]["authority_extension"]=json!("changed");changed=true;}}}
            assert!(changed);assert!(a.recheck(&x).is_err());
        }
    }
    #[test]fn a_different_accepted_decision_cannot_stand_in_for_a_civic_enactment(){
        let(w,site)=enacted("charter");let a=observe(&w,&site).unwrap();let mut rows=crate::chronicle::rows(&w["setting_history"]).unwrap();
        let wrong=a.decision_sources.values().find(|d|d["action"]=="institution_vote").unwrap();
        for row in &mut rows{if row["kind"]=="charter_enacted"{row["cause"]=json!(format!("decision/{}",s(&wrong["id"])));row["data"]["action_id"]=wrong["id"].clone();}}
        let mut evidence=Evidence::new(rows.iter(),&w["society"]);
        // All decisions are real accepted source choices; the role mismatch
        // alone must reject using a ballot as an enactment.
        assert_eq!(evidence.enacted("charter_enacted",&a.polity,|_|true),Err(Error::Source));
    }
    #[test]fn an_opened_day_uses_the_actual_phase_clock_without_changing_completed_validation(){
        let(mut w,site)=enacted("charter");let completed=w["regional_graph"]["simulation_day"].as_i64().unwrap();let old=super::super::validate(&w);w["regional_graph"]["day_work"]=json!({"day":completed+1,"stage":20});let a=observe(&w,&site).unwrap();assert_eq!(a.observed_day,completed+1);assert_eq!(super::super::validate(&w),old);
        w["regional_graph"]["day_work"]["day"]=json!(completed+2);assert_eq!(observe(&w,&site),Err(Error::Frame));
        // The actual enactment was committed at `completed`; expose that
        // same open-day boundary, without advancing the completed clock.
        w["regional_graph"]["simulation_day"]=json!(completed-1);w["regional_graph"]["day_work"]["day"]=json!(completed);
        assert!(!super::super::validate(&w).is_empty());assert_eq!(observe(&w,&site).unwrap().observed_day,completed);
    }
}

#[test]
fn action_index_retains_duplicate_and_conflicting_proofs() {
    let decision = json!({"id":"vote","actor_id":"p","actor_name":"A","day":0,"accepted":true,"action":"institution_vote"});
    let original = json!({"domain":"decision","at":0,"data":{"action_id":"vote","decision":decision,
        "archive_evidence":{"decisions":{"vote":decision}}}});
    let mut conflicting = original.clone();
    conflicting["domain"]=json!("population");
    conflicting["data"]["archive_evidence"]["decisions"]["vote"]["actor_name"]=json!("B");
    let rows = [original.clone(), conflicting, original];
    for subset in [vec![&rows[0]], vec![&rows[0],&rows[1]], vec![&rows[0],&rows[2]]] {
        let index = CivicRows::index(subset.iter().copied());
        let indexed = decision_in_rows(index.for_action("vote"), &decision);
        assert_eq!(indexed,decision_in_rows(subset.iter().copied(), &decision));
        assert_eq!(indexed.is_ok(),subset.len()==1);
    }
}
