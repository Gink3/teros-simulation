//! Actual community founding from completed shelters and conserved capital.
use super::{camp,construction,registry::{self,Entry,Evidence,Registry},FOUND_TERMS};
use crate::{economy::food_support,util::{array,i,s}};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Goods {pub axe:i64,pub tool_uses:i64,pub timber:i64,pub food:i64}
impl Goods {
    fn zero()->Self {Self{axe:0,tool_uses:0,timber:0,food:0}}
    fn valid(&self)->bool {self.axe>=0&&self.tool_uses>=0&&self.timber>=0&&self.food>=0}
    fn add(&self,other:&Self)->Option<Self> {Some(Self{axe:self.axe.checked_add(other.axe)?,
        tool_uses:self.tool_uses.checked_add(other.tool_uses)?,timber:self.timber.checked_add(other.timber)?,food:self.food.checked_add(other.food)?})}
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transfer {pub name:String,pub members:Vec<String>,pub goods:Goods,pub ledger_before:Goods,pub ledger_after:Goods}

#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Founder {pub name:String,pub born_day:i64,pub work:i64,pub wait:i64}
impl Founder {
    fn willingness(&self,day:i64)->Option<i64> {
        if self.name.is_empty(){return None;}
        if day.saturating_sub(self.born_day)<16*365 || self.work<=0 {return Some(0);}
        let value=self.work.checked_mul(1000)?/self.work.checked_add(self.wait)?.max(1);
        (0..=1000).contains(&value).then_some(value)
    }
}

#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Foundation {
    pub evidence:Evidence,pub labor:camp::Labor,pub site:Value,pub support:Value,
    pub founders:BTreeMap<String,Founder>,pub transfers:BTreeMap<String,Transfer>,
    pub patch_before:Value,pub patch_after:Value,
}

fn structures(progress:&construction::Progress)->Value {
    json!(progress.finished.iter().map(|shelter|json!({"id":shelter.id,"kind":"lean_to","capacity":4,
        "labor":8,"timber":4,"condition":75,"completed_day":shelter.completed_day,"owners":shelter.owners,
        "material_sources":shelter.material_sources,"person_days":shelter.person_days})).collect::<Vec<_>>())
}
fn transferred(patch:&Value)->Value {
    let mut after=patch.clone();after["transferred_food"]=patch["food"].clone();after["transferred_timber"]=patch["timber"].clone();
    for field in ["food","capacity","rate","timber"] {after[field]=json!(0);}after
}
fn valid_patch(patch:&Value,day:i64)->bool {
    ["food","capacity","rate","timber","last_day"].iter().all(|k|patch[k].as_i64().is_some_and(|n|n>=0))
        && i(&patch["last_day"])==day && i(&patch["food"])<=i(&patch["capacity"])
        && patch.get("transferred_food").is_none() && patch.get("transferred_timber").is_none()
}
fn charter(pact:&str,foundation:&Foundation)->Value {
    json!({"pact":pact,"action_id":foundation.evidence.decision["id"],"households":foundation.transfers.keys().collect::<Vec<_>>()})
}

impl Foundation {
    pub fn valid(&self,entry:&Entry,through:i64)->bool {
        self.valid_with(entry,through,&super::proposal_json::Expected::new(&entry.agreement.proposal))
    }
    pub(super) fn valid_with(&self,entry:&Entry,through:i64,expected:&super::proposal_json::Expected<'_>)->bool {
        let p=&entry.agreement.proposal;let day=self.evidence.day;
        let Some(camp)=&entry.camp else{return false;};
        if p.terms!=FOUND_TERMS || entry.ending.is_some() || camp.release.is_some() || day>through
            || !entry.agreement.consent_complete_with(expected) || !registry::proof_valid_with(&self.evidence,p,"cofounding_found",expected)
            || !self.labor.valid(&self.evidence) || !valid_patch(&self.patch_before,day)
            || self.patch_after!=transferred(&self.patch_before) || !food_support::evidence_errors(&self.support).is_empty()
        {return false;}
        let Ok(progress)=construction::replay_with(camp,p,day,expected) else{return false;};
        if progress.finished.len() as i64!=p.structures || progress.labor!=0 || !progress.escrow.is_empty() {return false;}
        let expected:Vec<_>=p.households.keys().cloned().collect();
        if self.transfers.keys().cloned().collect::<Vec<_>>()!=expected{return false;}
        let mut total=Goods::zero();let mut members=BTreeSet::new();
        for (h,t) in &self.transfers {
            let adults:Vec<_>=t.members.iter().filter(|id|self.founders.get(*id)
                .is_some_and(|f|day.saturating_sub(f.born_day)>=18*365)).cloned().collect();
            if adults!=p.households[h].adults || t.name.is_empty() || t.members!=p.households[h].members || !t.goods.valid() || !t.ledger_before.valid()
                || t.ledger_before.add(&t.goods)!=Some(t.ledger_after.clone()) {return false;}
            let Some(sum)=total.add(&t.goods) else{return false;};total=sum;members.extend(t.members.iter().cloned());
        }
        let ids:Vec<_>=members.into_iter().collect();
        if self.founders.keys().cloned().collect::<Vec<_>>()!=ids{return false;}
        let mut adults=0;let mut willingness=0i64;
        for f in self.founders.values() {
            let Some(work)=f.willingness(day) else{return false;};
            if day.saturating_sub(f.born_day)>=16*365 && f.work>0 {adults+=1;willingness+=work;}
        }
        let needed=p.planned_places;
        self.site["id"]==format!("settlement/{}/{}",p.chunk[0],p.chunk[1]) && !s(&self.site["name"]).is_empty()
            && self.site["kind"]=="settlement" && self.site["chunk"]==json!(p.chunk)
            && self.site["founding_day"]==day && super::string_arrays::strings_equal(&self.site["founder_ids"], &ids)
            && super::string_arrays::strings_equal(&self.site["founder_households"], &expected) && self.site["owner_household"]==""
            && self.site["population"]==self.founders.len() as i64 && self.site["housing_capacity"]==progress.capacity()
            && self.site["structures"]==structures(&progress) && self.site["food_reserve"]==total.food
            && total.food>=needed*4 && self.support["adults"]==adults && self.support["labor_milli"]==willingness
            && self.support["renewal"]==self.patch_before["rate"] && self.support["farm_365"]==0
            && self.support["imports_90"]==0 && self.support["exports_90"]==0
            && food_support::from_evidence(&self.support)>=needed
            && self.site["forage_stock"]==self.patch_before["food"] && self.site["forage_capacity"]==self.patch_before["capacity"]
            && self.site["forage_rate"]==self.patch_before["rate"] && self.site["forage_last_day"]==day
    }
}

fn err(reason:&str)->String {format!("cofounding_foundation:{reason}")}
fn ledger(party:&Value)->Result<Goods,String> {
    Ok(Goods{axe:camp::nonnegative(&party["ledger"]["transferred_axe"])?,
        tool_uses:camp::nonnegative(&party["ledger"]["transferred_tool_uses"])?,
        timber:camp::nonnegative(&party["ledger"]["transferred_timber"])?,food:camp::nonnegative(&party["ledger"]["transferred_food"])?})
}

pub fn found(world:&mut Value,id:&str,action:&str,day:i64)->Result<Value,String> {
    let mut book=registry::ready(world,day)?;
    let Some(entry)=book.records.get(id) else{return Ok(camp::unavailable("missing_agreement"));};
    if entry.foundation.is_some() || book.action_used(action){return Ok(camp::unavailable("already_founded"));}
    let p=&entry.agreement.proposal;
    if p.terms!=FOUND_TERMS{return Ok(camp::unavailable("founding_terms_not_signed"));}
    if entry.ending.is_some() || !camp::present(&world["society"],entry){return Ok(camp::unavailable("camp_authority_changed"));}
    let Some(camp)=&entry.camp else{return Ok(camp::unavailable("no_camp"));};
    let progress=construction::replay(camp,p,day)?;
    if progress.finished.len() as i64!=p.structures || progress.labor!=0 || !progress.escrow.is_empty() {
        return Ok(camp::unavailable("housing_incomplete"));
    }
    let state=&world["society"];let graph=&world["regional_graph"];let plan=&world["regional_plan"];
    if !food_support::enabled(state){return Err(err("food_support_capability_missing"));}
    let [x,y]=p.chunk;let cols=i(&plan["chunk_grid"][0]);let rows=i(&plan["chunk_grid"][1]);
    if cols<=0 || rows<=0 || x<0 || y<0 || x>=cols || y>=rows || !plan["chunks"].is_array() {return Err(err("invalid_geography"));}
    let near=if state["frontier"]["founding_spacing"]=="local_claims_v1" {1}else{0};
    let nearby=|c:&Value|i(&c[0]).saturating_sub(x).saturating_abs()<=near && i(&c[1]).saturating_sub(y).saturating_abs()<=near;
    if array(&graph["sites"]).iter().any(|site|site["kind"]=="settlement" && (site["chunk"]==json!(p.chunk)
        || (i(&site["population"])>0 && !["abandoned","ruined"].contains(&s(&site["status"])) && nearby(&site["chunk"]))))
        || state["frontier"]["parties"].as_object().is_some_and(|parties|parties.iter().any(|(h,peer)|
            !p.households.contains_key(h) && peer["status"]=="camped" && nearby(&peer["chunk"])))
    {return Ok(camp::unavailable("competing_claim"));}
    for roster in p.households.values() {
        let adults:Vec<_>=roster.members.iter().filter(|id|day.saturating_sub(i(&state["people"][*id]["born_day"]))>=18*365).cloned().collect();
        if adults!=roster.adults{return Ok(camp::unavailable("adult_consent_changed"));}
    }
    let sid=format!("settlement/{x}/{y}");let key=format!("{x},{y}");
    if array(&graph["sites"]).iter().any(|site|site["id"]==sid) || state["sites"].get(&sid).is_some()
        || state["food_support"]["sites"].get(&sid).is_some()
        || state["people"].as_object().is_some_and(|people|people.values().any(|person|person["alive"]==true && person["location"]==sid))
    {return Ok(camp::unavailable("site_identity_occupied"));}
    let patch=&state["frontier"]["patches"][&key];
    if !valid_patch(patch,day){return Ok(camp::unavailable("habitat_not_current"));}
    let chunk=&plan["chunks"][(y*cols+x) as usize];
    if array(&chunk["biomes"]).iter().any(|b|b=="ocean"){return Ok(camp::unavailable("uninhabitable_site"));}
    let theme=crate::geography::names::theme(&json!({"biomes":chunk["biomes"]}));
    let candidate=crate::geography::names::settlement(p.seed,&sid,theme);
    let mut names:BTreeSet<String>=array(&graph["sites"]).iter().map(|v|s(&v["name"]).into()).collect();
    let name=crate::geography::names::unique(&candidate,&mut names);
    let mut transfers=BTreeMap::new();let mut founders=BTreeMap::new();let mut total=Goods::zero();let mut adults=0;let mut willingness=0;
    for (h,roster) in &p.households {
        let party=&state["frontier"]["parties"][h];
        if !party["tools"].as_object().is_some_and(|tools|tools.keys().all(|kind|kind=="axe")) {
            return Err(err("unsupported_household_tool_schema"));
        }
        let goods=Goods{axe:camp::nonnegative(&party["tools"]["axe"])?,tool_uses:camp::nonnegative(&party["tool_uses"])?,
            timber:camp::nonnegative(&party["timber"])?,food:camp::nonnegative(&party["food"])?};
        total=total.add(&goods).ok_or_else(||err("capital_overflow"))?;
        let before=ledger(party)?;let after=before.add(&goods).ok_or_else(||err("ledger_overflow"))?;
        let household_name=s(&party["name"]).to_owned();if household_name.is_empty(){return Err(err("unnamed_household"));}
        transfers.insert(h.clone(),Transfer{name:household_name,members:roster.members.clone(),goods,ledger_before:before,ledger_after:after});
        for member in &roster.members {
            let person=&state["people"][member];let observed=Founder{name:s(&person["name"]).into(),born_day:i(&person["born_day"]),
                work:i(&person["weights"]["work"]),wait:person["weights"].get("wait").map(i).unwrap_or(10)};
            let work=observed.willingness(day).ok_or_else(||err("invalid_food_work_profile"))?;
            if day.saturating_sub(observed.born_day)>=16*365 && observed.work>0 {adults+=1;willingness+=work;}
            founders.insert(member.clone(),observed);
        }
    }
    if total.food<p.planned_places*4{return Ok(camp::unavailable("food_buffer_insufficient"));}
    let mut site=crate::geography::regional_graph::settlement_record(plan,x as usize,y as usize,founders.len() as i64,&name);
    site["founding_day"]=json!(day);site["founder_ids"]=json!(founders.keys().collect::<Vec<_>>());
    site["founder_households"]=json!(p.households.keys().collect::<Vec<_>>());site["owner_household"]=json!("");
    site["structures"]=structures(&progress);site["housing_capacity"]=json!(progress.capacity());site["food_reserve"]=json!(total.food);
    site["food_workers"]=json!(adults);site["food_ecology"]=food_support::ecology(plan,x,y);
    for (target,source) in [("forage_stock","food"),("forage_capacity","capacity"),("forage_rate","rate")] {site[target]=patch[source].clone();}
    site["forage_last_day"]=json!(day);
    let support=food_support::evidence(state,&site,day,adults,willingness);
    if !food_support::evidence_errors(&support).is_empty(){return Err(err("invalid_support_evidence"));}
    if food_support::from_evidence(&support)<p.planned_places{return Ok(camp::unavailable("food_capacity_insufficient"));}
    let evidence=match registry::current_proof(state,graph,p,"cofounding_found",action,day) {
        Ok(proof)=>proof,Err(e) if e=="cofounding_registry:missing_named_work_decision"=>return Ok(camp::unavailable("workers_unavailable")),Err(e)=>return Err(e),
    };
    let Some(labor)=camp::labor(state,&evidence)? else{return Ok(camp::unavailable("fatigued"));};
    let foundation=Foundation{evidence,labor,site:site.clone(),support,founders,transfers,patch_before:patch.clone(),patch_after:transferred(patch)};
    if !foundation.valid(entry,day){return Err(err("invalid_prepared_foundation"));}
    let deed=charter(id,&foundation);let mut meta=json!({"name":name,"theme":theme,"tools":{"axe":total.axe},
        "tool_uses":total.tool_uses,"timber":total.timber,"standing_timber":patch["timber"],"founding_day":day,
        "cofounding_charter":deed,"household_assets":{}});
    for (h,t) in &foundation.transfers {meta["household_assets"][h]=json!({"axe":t.goods.axe,"tool_uses":t.goods.tool_uses,"timber":t.goods.timber});}
    if !world["regional_graph"]["sites"].is_array(){return Err(err("invalid_site_collection"));}
    let state=&mut world["society"];state["sites"][&sid]=meta;
    state["frontier"]["patches"][&key]=foundation.patch_after.clone();
    for (h,t) in &foundation.transfers {
        crate::economy::commerce::wallet_move(state,h,h,&sid);
        for member in &t.members {state["people"][member]["location"]=json!(sid);}
        let party=&mut state["frontier"]["parties"][h];
        for (field,n) in [("transferred_axe",t.ledger_after.axe),("transferred_tool_uses",t.ledger_after.tool_uses),
            ("transferred_timber",t.ledger_after.timber),("transferred_food",t.ledger_after.food)] {party["ledger"][field]=json!(n);}
        party["tools"]=json!({});for field in ["tool_uses","timber","food"] {party[field]=json!(0);}
        party["status"]=json!("established");party["settlement_id"]=json!(sid);party["review_day"]=json!(day);
        party["project"]["completed"]=json!(true);party["project"]["cofounding_source"]=json!(id);
        party.as_object_mut().unwrap().remove("cofounding_camp");
    }
    camp::apply_labor(state,&foundation.evidence,&foundation.labor);
    world["regional_graph"]["sites"].as_array_mut().unwrap().push(site);
    book.records.get_mut(id).unwrap().foundation=Some(foundation.clone());book.commitments.retain(|_,pact|pact!=id);
    registry::publish(world,book,id,action,"cofounding_settlement_founded",day,json!({"foundation":foundation}))
}

/// Current residence under a real retained founding charter, not a synthetic
/// admission event or a persisted validation flag.
pub fn resident_rights(state:&Value,site:&str,household:&str)->bool {
    let deed=&state["sites"][site]["cofounding_charter"];let id=s(&deed["pact"]);
    let entry=&state["frontier"]["cofounding_drafts"]["records"][id];let f=&entry["foundation"];
    let party=&state["frontier"]["parties"][household];
    !id.is_empty() && entry["agreement"]["proposal"]["terms"]==FOUND_TERMS
        && f["site"]["id"]==site && deed["action_id"]==f["evidence"]["decision"]["id"]
        && f["transfers"].get(household).is_some() && entry["ending"].is_null()
        && party["status"]=="established" && party["settlement_id"]==site
        && array(&party["household_members"]).iter().any(|person|state["people"][s(person)]["alive"]==true
            && state["people"][s(person)]["household_id"]==household && state["people"][s(person)]["location"]==site)
}

pub(super) fn world_errors(state:&Value,graph:&Value,book:&Registry)->Vec<String> {
    for entry in book.records.values() {
        let Some(f)=&entry.foundation else{continue;};
        for (id,person) in &f.founders {
            if state["people"][id]["born_day"]!=person.born_day{return vec![err("founder_birth_record_mismatch")];}
        }
        for household in f.transfers.keys() {
            let party=&state["frontier"]["parties"][household];
            let Ok(current)=ledger(party) else{return vec![err("invalid_transfer_ledger")];};
            let recorded=&f.transfers[household].ledger_after;
            if current.axe<recorded.axe || current.tool_uses<recorded.tool_uses || current.timber<recorded.timber || current.food<recorded.food {
                return vec![err("founding_transfer_ledger_lost")];
            }
            if party["status"]=="established" && party["settlement_id"]==f.site["id"]
                && (!party["tools"].as_object().is_some_and(|m|m.is_empty()) || i(&party["tool_uses"])!=0
                    || i(&party["timber"])!=0 || i(&party["food"])!=0 || party.get("cofounding_camp").is_some())
            {return vec![err("founder_capital_still_carried")];}
        }
        let c=&entry.agreement.proposal.chunk;let key=format!("{},{}",c[0],c[1]);
        if let Some(patch)=state["frontier"]["patches"].get(&key) {
            if ["food","capacity","rate","timber"].iter().any(|field|patch[field]!=0) {
                return vec![err("transferred_habitat_duplicated")];
            }
        }
    }
    if let Some(sites)=state["sites"].as_object() {
        for (site,meta) in sites {
            let Some(deed)=meta.get("cofounding_charter") else{continue;};
            let Some(entry)=book.records.get(s(&deed["pact"])) else{return vec![err("missing_charter_origin")];};
            let Some(f)=&entry.foundation else{return vec![err("unfounded_charter")];};
            if f.site["id"]!=*site || *deed!=charter(s(&deed["pact"]),f)
                || !array(&graph["sites"]).iter().any(|row|row["id"]==*site && row["kind"]=="settlement")
            {return vec![err("invalid_current_charter")];}
            let mut total=Goods::zero();
            for account in meta["household_assets"].as_object().into_iter().flat_map(|m|m.values()) {
                let goods=Goods{axe:i(&account["axe"]),tool_uses:i(&account["tool_uses"]),timber:i(&account["timber"]),food:0};
                if !goods.valid(){return vec![err("invalid_owned_assets")];}
                let Some(sum)=total.add(&goods) else{return vec![err("asset_overflow")];};total=sum;
            }
            if total.axe>i(&meta["tools"]["axe"]) || total.tool_uses>i(&meta["tool_uses"]) || total.timber>i(&meta["timber"]) {
                return vec![err("depot_ownership_overdraw")];
            }
        }
    }
    vec![]
}
