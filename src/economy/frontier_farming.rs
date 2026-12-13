//! Optional household-owned crops at physical camps; no settlement is invented.
use super::farming::{self,SEED,TEND_DAYS,TENDS};
use crate::{residents::cofounding::daily::Offer,util::{i,s,array,whole}};
use serde_json::{json,Value};
use std::collections::{BTreeMap,BTreeSet};
pub const MODEL:&str="household_v1";
pub fn enabled(state:&Value)->bool {state["frontier"].get("farming").is_some()}
fn fail(reason:&str)->String {format!("frontier_farming:{reason}")}
fn unavailable(reason:&str)->Value {json!({"outcome":"frontier_farming_unavailable","reason":reason,"labor":0})}
pub fn enable(world:&mut Value)->Result<(),String> {
    if world["regional_graph"].get("day_work").is_some(){return Err(fail("partial_day_activation"));}
    if enabled(&world["society"]) {
        let bad=errors(world);return if bad.is_empty(){Ok(())}else{Err(bad.join("; "))};
    }
    if !world["society"]["frontier"]["parties"].is_object() || !super::food_support::enabled(&world["society"]){return Err(fail("requires_households_and_food_support"));}
    world["society"]["frontier"]["farming"]=json!({"version":1,"enabled_day":world["regional_graph"]["simulation_day"],"parcels":{}});
    world["generation_settings"]["frontier_farming"]=json!(MODEL);Ok(())
}
pub fn capability_errors(world:&Value)->Vec<String> {
    let state=&world["society"];let row=&state["frontier"]["farming"];
    let requested=world["generation_settings"]["frontier_farming"]==MODEL;
    if !enabled(state){return if requested{vec![fail("missing_model")]}else{vec![]};}
    if !requested || row.as_object().map_or(0,|o|o.len())!=3 || row["version"]!=1
        || !whole(&row["enabled_day"],0,i(&world["regional_graph"]["simulation_day"]))
        || !row["parcels"].is_object() || !state["frontier"]["parties"].is_object() || !super::food_support::enabled(state)
    {return vec![fail("invalid_model_or_capability")];}vec![]
}
fn key(chunk:&Value)->String {format!("{},{}",i(&chunk[0]),i(&chunk[1]))}
fn terrain<'a>(plan:&'a Value,chunk:&Value)->Option<&'a Value> {
    let [x,y]=[chunk[0].as_i64()?,chunk[1].as_i64()?];let cols=i(&plan["chunk_grid"][0]);let rows=i(&plan["chunk_grid"][1]);
    if x<0||y<0||x>=cols||y>=rows{return None;}plan["chunks"].as_array()?.get((y*cols+x) as usize)
}
fn crop_rows<'a>(state:&'a Value,k:&str)->&'a [Value] {array(&state["frontier"]["farming"]["parcels"][k]["plots"])}

pub fn propose(state:&Value,plan:&Value,graph:&Value,household:&str,person_id:&str,day:i64)->Result<Option<Value>,String> {
    if !enabled(state){return Ok(None);}
    let party=&state["frontier"]["parties"][household];let person=&state["people"][person_id];let kit=&person["farming"];
    if i(&graph["simulation_day"])!=day-1 || party["status"]!="camped" || i(&party["fatigue"])>=6
        || !party["travel"].as_object().is_some_and(|o|o.is_empty())
        || person["household_id"]!=household || person["location"]!=household || person["alive"]!=true
        || !array(&party["household_members"]).iter().any(|p|p==person_id)
        || i(&person["skills"]["farming"])<1 || i(&kit["hoe"])<1 || i(&kit["uses"])<1
        || !crate::residents::worker_available_in_state(state,person_id,household,day,"frontier_farm_work")
    {return Ok(None);}
    // A camp is not permission to cultivate someone else's occupied town.
    if array(&graph["sites"]).iter().any(|site|site["kind"]=="settlement" && site["chunk"]==party["chunk"]){return Ok(None);}
    let Some(t)=terrain(plan,&party["chunk"]) else{return Err(fail("invalid_terrain"));};
    let climate=farming::profile_at(plan,&party["chunk"],&t["elevation"],&t["biomes"]);
    if climate["suitable"]!=true{return Ok(None);}
    let k=key(&party["chunk"]);let parcel=&state["frontier"]["farming"]["parcels"][&k];let rows=crop_rows(state,&k);
    let owned:Vec<_>=rows.iter().filter(|p|p["owner"]==person_id).collect();let mut kind="";let mut plot=None;
    for p in &owned {if p["phase"]=="ripe" && i(&p["biomass"])>SEED {kind="farm_harvest";plot=Some((*p).clone());break;}}
    if plot.is_none(){for p in &owned {if p["phase"]=="growing" && i(&p["tends"])<TENDS && day-i(&p["last_tend_day"])>=TEND_DAYS {kind="farm_tend";plot=Some((*p).clone());break;}}}
    if plot.is_none() && i(&party["food"])<(array(&party["household_members"]).len() as i64)*180 {
        for p in &owned {if p["phase"]=="ready" && i(&kit["seeds"])>=SEED && farming::agrarian::sowable(p,day,&climate) {kind="farm_sow";plot=Some((*p).clone());break;}}
    }
    if plot.is_none(){for p in &owned {if p["phase"]=="preparing" {kind="farm_prepare";plot=Some((*p).clone());break;}}}
    let mut allocation=None;
    if plot.is_none() && owned.len()<2 && rows.len()<8 && i(&kit["seeds"])>=SEED
        && i(&party["food"])<(array(&party["household_members"]).len() as i64)*180 {
        let sequence=array(&parcel["allocations"]).len();let id=format!("frontier-field/{}/{}/{sequence}",i(&party["chunk"][0]),i(&party["chunk"][1]));
        plot=Some(farming::empty_plot(person_id,&id));kind="farm_prepare";allocation=Some(sequence);
    }
    let Some(plot)=plot else{return Ok(None);};
    Ok(Some(json!({"kind":format!("frontier_{kind}"),"crop_kind":kind,"day":day,"household":household,"owner":person_id,
        "parcel":k,"chunk":party["chunk"],"plot":plot,"allocation":allocation,"kit":kit,"climate":climate})))
}

pub fn offers(state:&Value,plan:&Value,graph:&Value,party:&Value,workers:&[String],day:i64)->Result<BTreeMap<String,Offer>,String> {
    let mut out=BTreeMap::new();
    if !enabled(state){return Ok(out);}
    for id in workers {if let Some(p)=propose(state,plan,graph,s(&party["id"]),id,day)? {
        let kind=s(&p["kind"]).to_owned();out.entry(kind).or_insert(Offer{weight:20,crew:vec![id.clone()],context:json!({"frontier_farm":p})});
    }}Ok(out)
}
pub fn execute(world:&mut Value,action:&str,day:i64)->Result<Value,String> {
    let bad=capability_errors(world);if !bad.is_empty(){return Err(bad.join("; "));}
    if !enabled(&world["society"]){return Err(fail("model_not_enabled"));}
    let d=world["society"]["decisions"][action].clone();let p=d["cofounding_context"]["frontier_farm"].clone();
    let owner=s(&p["owner"]);let household=s(&p["household"]);let kind=s(&p["kind"]);
    if d["id"]!=action || d["day"]!=day || d["action"]!=kind || d["chosen"]!=kind || d["accepted"]!=true
        || d["actor_id"]!=owner || d["group_id"]!=household || d["member_ids"]!=json!([owner])
        || d["actor_name"]!=world["society"]["people"][owner]["name"]
    {return Err(fail("missing_named_decision"));}
    let current=propose(&world["society"],&world["regional_plan"],&world["regional_graph"],household,owner,day)?;
    if current.as_ref()!=Some(&p){return Ok(unavailable("inputs_changed"));}
    let yield_food=if p["crop_kind"]=="farm_harvest" {i(&p["plot"]["biomass"])-SEED}else{0};
    if i(&world["society"]["frontier"]["parties"][household]["food"]).checked_add(yield_food).is_none()
        || i(&world["society"]["frontier"]["parties"][household]["ledger"]["frontier_harvested_food"]).checked_add(yield_food).is_none()
    {return Err(fail("food_overflow"));}
    if let Err(e)=crate::actions::claim_action(&mut world["regional_graph"],action,day){return if crate::actions::is_refusal(&e){Ok(unavailable(&e))}else{Err(e)};}
    if !crate::residents::reserve_labor_in_state(&mut world["society"],day,action,kind,household,&[owner.to_owned()]){return Ok(unavailable("workers_unavailable"));}
    let k=s(&p["parcel"]).to_owned();
    if world["society"]["frontier"]["farming"]["parcels"].get(&k).is_none(){world["society"]["frontier"]["farming"]["parcels"][&k]=json!({"chunk":p["chunk"],"plots":[],"allocations":[],"transfers":[],"harvests":[]});}
    if p["allocation"].is_number(){
        let parcel=&mut world["society"]["frontier"]["farming"]["parcels"][&k];
        parcel["allocations"].as_array_mut().ok_or_else(||fail("invalid_allocations"))?.push(json!({"plot":p["plot"]["id"],"owner":owner,"owner_name":d["actor_name"],"household":household,"day":day,"action":action}));
        parcel["plots"].as_array_mut().ok_or_else(||fail("invalid_plots"))?.push(p["plot"].clone());
    }
    let index=crop_rows(&world["society"],&k).iter().position(|r|r["id"]==p["plot"]["id"]).ok_or_else(||fail("missing_plot"))?;
    let mut kit=world["society"]["people"][owner]["farming"].take();
    let seed=i(&world["regional_graph"]["seed"]);
    let result=farming::work_crop(&mut kit,&mut world["society"]["frontier"]["farming"]["parcels"][&k]["plots"][index],s(&p["crop_kind"]),day,seed,&p["climate"],owner,0);
    world["society"]["people"][owner]["farming"]=kit;
    let mut effects=result?;let food=i(&effects["food"]);
    if p["crop_kind"]=="farm_sow" {world["society"]["frontier"]["farming"]["parcels"][&k]["plots"][index]["sowing_action"]=json!(action);}
    let before=i(&world["society"]["frontier"]["parties"][household]["food"]);
    let ledger=i(&world["society"]["frontier"]["parties"][household]["ledger"]["frontier_harvested_food"]);
    if food>0 {
        let mut proof=d.clone();proof.as_object_mut().unwrap().remove("known");
        let receipt=json!({"plot":p["plot"]["id"],"owner":owner,"household":household,"day":day,"action":action,"quantity":food,
            "biomass":p["plot"]["biomass"],"carried_before":before,"carried_after":before+food,"ledger_before":ledger,"ledger_after":ledger+food,
            "decision":proof,"work":world["society"]["labor"]["actions"][action]});
        world["society"]["frontier"]["farming"]["parcels"][&k]["harvests"].as_array_mut().unwrap().push(receipt);
    }
    let party=&mut world["society"]["frontier"]["parties"][household];
    party["food"]=json!(i(&party["food"])+food);party["ledger"]["frontier_harvested_food"]=json!(ledger+food);
    party["ledger"]["labor"]=json!(i(&party["ledger"]["labor"])+1);party["fatigue"]=json!(i(&party["fatigue"])+1);
    effects["outcome"]=json!(kind);effects["labor"]=json!(1);effects["food_destination"]=json!(household);Ok(effects)
}

/// Publish the completed seed/harvest work under the established durable farming
/// kinds. A sowing receipt is the immutable cause of subsequent biological events.
pub fn record_crop_effect(world:&mut Value,subject:&str,action:&str,effects:&Value,day:i64,cause:&str,chunk:&Value)->Result<i64,String> {
    let chosen=s(&effects["outcome"]);
    let kind=match chosen {"frontier_farm_sow"=>"farm_sow","frontier_farm_harvest"=>"farm_harvest",_=>return Err(fail("unsupported_durable_crop_effect"))};
    let receipt=crate::history::record(world,"farming",kind,subject,json!({"action_id":action,"effects":effects,"frontier":true}),day,cause,chunk.clone());
    if receipt<=0{return Err(fail("history_publication_failed"));}
    if kind=="farm_sow" {
        let p=&world["society"]["decisions"][action]["cofounding_context"]["frontier_farm"];
        let k=s(&p["parcel"]).to_owned();let plot=p["plot"]["id"].clone();
        let index=crop_rows(&world["society"],&k).iter().position(|r|r["id"]==plot).ok_or_else(||fail("missing_sown_field"))?;
        let current=&mut world["society"]["frontier"]["farming"]["parcels"][k]["plots"][index];
        if current["phase"]!="growing" || current["cycle"]!=effects["cycle"] || current["sowing_action"]!=action {return Err(fail("sowing_receipt_mismatch"));}
        current["sowing_event"]=json!(receipt);
    }
    Ok(receipt)
}

pub fn grow(world:&mut Value,day:i64)->Result<(),String> {
    if !enabled(&world["society"]){return Ok(());}
    let bad=errors(world);if !bad.is_empty(){return Err(bad.join("; "));}
    if i(&world["regional_graph"]["simulation_day"])!=day-1{return Err(fail("stale_growth_day"));}
    let mut events=vec![];
    let mut factors=std::collections::BTreeMap::new();
    if crate::geography::watershed::active(&world["regional_plan"]) {
        for (id,parcel) in world["society"]["frontier"]["farming"]["parcels"].as_object().unwrap() {
            if crate::util::array(&parcel["plots"]).iter().any(|p|p["phase"]=="growing"&&i(&p["mature_day"])==day) {
                factors.insert(id.clone(),crate::geography::watershed::crop_factor(&world["regional_plan"],&parcel["chunk"],day));
            }
        }
    }
    for (id,parcel) in world["society"]["frontier"]["farming"]["parcels"].as_object_mut().unwrap(){
        let chunk=parcel["chunk"].clone();
        for p in parcel["plots"].as_array_mut().ok_or_else(||fail("invalid_plots"))? {
            farming::apply_season(p,day,factors.get(id).copied());
            if let Some((kind,data))=farming::grow_crop(p,day){events.push((kind.to_owned(),s(&p["owner"]).to_owned(),chunk.clone(),data));}
        }
    }
    for (kind,owner,chunk,mut data) in events {
        data["owner_name"]=world["society"]["people"][&owner]["name"].clone();
        let cause=data["sowing_event"].as_i64().filter(|id|*id>0).map(|id|format!("history/{id}"))
            .or_else(||data["action_id"].as_str().map(|a|format!("decision/{a}"))).unwrap_or_else(||"resident_sown_crop_growth".into());
        crate::history::record(world,"farming",&kind,&owner,data,day,&cause,chunk);
    }Ok(())
}

/// Founding incorporates physically present private fields without relocating
/// soil, changing owners, replaying harvests or copying anybody's crop stock.
pub fn adopt(world:&mut Value,action:&str,day:i64)->Result<(),String> {
    if !enabled(&world["society"]){return Ok(());}
    let d=world["society"]["decisions"][action].clone();let h=s(&d["group_id"]);
    let party=&world["society"]["frontier"]["parties"][h];if party["status"]!="established"{return Ok(());}
    let sid=s(&party["settlement_id"]).to_owned();let Some(site)=crate::util::find(&world["regional_graph"]["sites"],&sid) else{return Err(fail("missing_founded_site"));};
    let chunk=site["chunk"].clone();let k=key(&chunk);let mut transfers=vec![];
    let room=8usize.saturating_sub(farming::plots(&world["society"],&sid).len());
    for p in crop_rows(&world["society"],&k) {
        let person=&world["society"]["people"][s(&p["owner"])];let household=s(&person["household_id"]);
        if transfers.len()<room && person["alive"]==true && person["location"]==sid
            && (site.get("owner_household").map(s).unwrap_or(h)==household || crate::residents::admitted(&world["society"],&sid,household)) {transfers.push(p.clone());}
    }
    if transfers.is_empty(){return Ok(());}
    if !world["society"]["sites"][&sid]["farming"].is_object(){world["society"]["sites"][&sid]["farming"]=json!({"version":1,"plots":[]});}
    for p in &transfers {
        world["society"]["sites"][&sid]["farming"]["plots"].as_array_mut().unwrap().push(p.clone());
        world["society"]["frontier"]["farming"]["parcels"][&k]["transfers"].as_array_mut().unwrap().push(json!({"plot":p["id"],"owner":p["owner"],"site":sid,"action":action,"day":day}));
    }
    world["society"]["frontier"]["farming"]["parcels"][&k]["plots"].as_array_mut().unwrap().retain(|p|!transfers.iter().any(|q|q["id"]==p["id"]));
    crate::history::record(world,"farming","frontier_fields_adopted",&sid,json!({"action_id":action,"fields":transfers}),day,&format!("decision/{action}"),chunk);Ok(())
}

pub fn errors(world:&Value)->Vec<String> {
    let bad=capability_errors(world);if !bad.is_empty() || !enabled(&world["society"]){return bad;}
    let state=&world["society"];let day=i(&world["regional_graph"]["simulation_day"]);let mut all=BTreeSet::new();
    let mut receipts:BTreeMap<&str,Vec<&Value>>=BTreeMap::new();
    for (k,parcel) in state["frontier"]["farming"]["parcels"].as_object().unwrap() {
        if key(&parcel["chunk"])!=*k || terrain(&world["regional_plan"],&parcel["chunk"]).is_none()
            || parcel.as_object().map_or(0,|o|o.len())!=5 || !parcel["plots"].is_array() || array(&parcel["plots"]).len()>8
            || !parcel["allocations"].is_array() || !parcel["transfers"].is_array() || !parcel["harvests"].is_array(){return vec![fail("invalid_parcel")];}
        let mut locations=BTreeMap::new();
        for (n,a) in array(&parcel["allocations"]).iter().enumerate() {
            let expected=format!("frontier-field/{}/{}/{n}",i(&parcel["chunk"][0]),i(&parcel["chunk"][1]));
            if a["plot"]!=expected || !all.insert(expected.clone()) || !whole(&a["day"],0,day)
                || s(&a["owner_name"]).is_empty() || s(&a["action"]).is_empty() || !state["people"][s(&a["owner"])]["farming"].is_object()
                {return vec![fail("invalid_field_allocation")];}
            locations.insert(expected,(s(&a["owner"]),false));
        }
        for p in array(&parcel["plots"]) {
            match locations.get_mut(s(&p["id"])) {Some((owner,seen)) if !*seen && *owner==s(&p["owner"])=>*seen=true,_=>return vec![fail("unowned_or_duplicate_field")]}
        }
        for t in array(&parcel["transfers"]) {
            if !whole(&t["day"],0,day) || s(&t["action"]).is_empty(){return vec![fail("invalid_field_transfer")];}
            let Some(site)=crate::util::find(&world["regional_graph"]["sites"],s(&t["site"])) else{return vec![fail("missing_field_destination")];};
            if site["chunk"]!=parcel["chunk"] || !farming::plots(state,s(&t["site"])).iter().any(|p|p["id"]==t["plot"] && p["owner"]==t["owner"]) {return vec![fail("field_teleported_or_lost")];}
            match locations.get_mut(s(&t["plot"])) {Some((owner,seen)) if !*seen && *owner==s(&t["owner"])=>*seen=true,_=>return vec![fail("unowned_or_duplicate_transfer")]}
        }
        if locations.values().any(|(_,seen)|!*seen){return vec![fail("allocated_field_missing")];}
        for r in array(&parcel["harvests"]) {
            let d=&r["decision"];let p=&d["cofounding_context"]["frontier_farm"];let owner=s(&r["owner"]);let h=s(&r["household"]);
            if !locations.get(s(&r["plot"])).is_some_and(|(who,_)|*who==owner)
                || !whole(&r["day"],0,day) || !whole(&r["quantity"],1,936) || i(&r["quantity"])!=i(&r["biomass"])-SEED
                || !whole(&r["carried_before"],0,i64::MAX-i(&r["quantity"])) || r["carried_after"]!=i(&r["carried_before"])+i(&r["quantity"])
                || !whole(&r["ledger_before"],0,i64::MAX-i(&r["quantity"])) || r["ledger_after"]!=i(&r["ledger_before"])+i(&r["quantity"])
                || s(&r["action"]).is_empty() || d["id"]!=r["action"] || d["day"]!=r["day"] || d["accepted"]!=true
                || d["actor_id"]!=owner || s(&d["actor_name"]).is_empty() || d["group_id"]!=h
                || d["chosen"]!="frontier_farm_harvest" || d["action"]!=d["chosen"] || d["member_ids"]!=json!([owner])
                || r["work"]["kind"]!=d["chosen"] || r["work"]["location"]!=h || r["work"]["workers"]!=d["member_ids"]
                || p["owner"]!=owner || p["household"]!=h || p["day"]!=r["day"] || p["plot"]["id"]!=r["plot"]
                || p["plot"]["owner"]!=owner || p["plot"]["phase"]!="ripe" || p["plot"]["biomass"]!=r["biomass"] || p["chunk"]!=parcel["chunk"]
            {return vec![fail("invalid_harvest_receipt")];}
            receipts.entry(h).or_default().push(r);
        }
    }
    for (h,party) in state["frontier"]["parties"].as_object().unwrap() {
        let mut total=0i64;let mut last_day=0;
        if let Some(rows)=receipts.get_mut(h.as_str()) {
            rows.sort_by_key(|r|i(&r["ledger_before"]));
            for r in rows {
                if i(&r["ledger_before"])!=total || i(&r["day"])<last_day{return vec![fail("harvest_prefix_not_conserved")];}
                total=i(&r["ledger_after"]);last_day=i(&r["day"]);
            }
        }
        let prefix=&party["ledger"]["frontier_harvested_food"];
        if (!prefix.is_null() && !whole(prefix,0,i64::MAX)) || i(prefix)!=total {return vec![fail("harvest_output_not_conserved")];}
    }
    if receipts.keys().any(|h|state["frontier"]["parties"].get(*h).is_none()){return vec![fail("unknown_harvest_household")];}
    vec![]
}
