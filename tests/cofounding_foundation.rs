use serde_json::{json,Value};
use teros_simulation::{geography,residents::{self,cofounding::{camp,foundation,registry::{self,Status},FOUND_TERMS,BUILD_TERMS},frontier,frontier_day},economy::food_support};
#[path="common/cofounding.rs"]mod shared;
use shared::*;
#[path="common/cofounding_work.rs"]mod work_helpers;
use work_helpers::*;

fn ready(terms:&str,complete:bool)->(Value,teros_simulation::residents::cofounding::Proposal) {ready_with_birth(terms,complete,None)}
fn ready_with_birth(terms:&str,complete:bool,child_birth:Option<i64>)->(Value,teros_simulation::residents::cofounding::Proposal) {
    let generated=geography::generate(&json!({"seed":42,"scope":"region","width":8,"height":8,"biome":"forest",
        "initialization":"settlers","settler-parties":2})).unwrap();
    let (mut w,ids)=fixture();w["regional_plan"]=generated["regional_plan"].clone();
    w["society"]["sites"]=json!({});w["society"]["frontier"]["patches"]=json!({});
    let cols=teros_simulation::util::i(&w["regional_plan"]["chunk_grid"][0]);
    // Choose a declared viable fixture habitat with enough observed renewal for
    // this six-person transaction. This is not a natural actor-selection test.
    let (x,y)=(0..w["regional_plan"]["chunks"].as_array().unwrap().len()).map(|n|(n as i64%cols,n as i64/cols))
        .find(|(x,y)|frontier::facts(&w["regional_plan"],*x as usize,*y as usize)["viable"]==true
            && teros_simulation::util::i(&food_support::ecology(&w["regional_plan"],*x,*y)["renewal_rate"])>=8).unwrap();
    for h in ["a","b","c"] {
        let mut known=frontier::facts(&w["regional_plan"],x as usize,y as usize);known["observed_day"]=json!(0);
        let party=&mut w["society"]["frontier"]["parties"][h];party["chunk"]=json!([x,y]);party["known"]=json!({format!("{x},{y}"):known});
        if h!="c" {party["timber"]=json!(4);party["ledger"]["initial_timber"]=json!(4);}
        for n in 0..3 {
            w["society"]["people"][format!("{h}/{n}")]["weights"]["work"]=json!(100);
            w["society"]["people"][format!("{h}/{n}")]["skills"]["building"]=json!(1);
        }
    }
    if let Some(day)=child_birth {w["society"]["people"]["a/2"]["born_day"]=json!(day);}
    let plan=w["regional_plan"].clone();let mut graph=w["regional_graph"].take();
    food_support::activate(&mut w["society"],&mut graph,&plan,0);w["regional_graph"]=graph;
    registry::initialize_drafts(&mut w).unwrap();
    let mut p=proposal(&w,"pact/1","a",&ids,1);p.terms=terms.into();register(&mut w,&p,1);respond(&mut w,&p,"a",2);respond(&mut w,&p,"b",2);
    let a=action(&mut w,&p,"a","cofounding_camp",3);camp::start(&mut w,&p.id,&a,3).unwrap();
    for h in ["a","b"] {
        let a=action(&mut w,&p,h,"cofounding_supply",4);w["society"]["decisions"][&a]["cofounding_context"]["quantity"]=json!(4);
        camp::supply(&mut w,&p.id,&a,4,4).unwrap();
    }
    finish_first(&mut w,&p);
    if complete {for day in [7,8] {build(&mut w,&p,"a",day,1,&["a/0","a/1"]);build(&mut w,&p,"b",day,1,&["b/0","b/1"]);}}
    let graph=w["regional_graph"].clone();frontier_day::patch(&mut w["society"],&plan,&json!(p.chunk),9,&graph);
    (w,p)
}
fn founding_action(w:&mut Value,p:&teros_simulation::residents::cofounding::Proposal)->String {action(w,p,"b","cofounding_found",9)}
fn found()->(Value,String) {
    let (mut w,p)=ready(FOUND_TERMS,true);let a=founding_action(&mut w,&p);
    let result=foundation::found(&mut w,&p.id,&a,9).unwrap();assert!(result.get("history_id").is_some(),"{result}");
    (w,format!("settlement/{}/{}",p.chunk[0],p.chunk[1]))
}

#[test]
fn finished_camp_becomes_one_real_town_with_same_people_and_separate_owned_capital() {
    let (w,sid)=found();let b=book(&w,9);let f=b.records["pact/1"].foundation.as_ref().unwrap();
    assert_eq!(b.records["pact/1"].status(),Status::Founded);assert!(b.commitments.is_empty());assert!(f.valid(&b.records["pact/1"],9));
    assert_eq!(w["regional_graph"]["sites"].as_array().unwrap().len(),1);let site=&w["regional_graph"]["sites"][0];
    assert_eq!(site["id"],sid);assert_eq!(site["population"],6);assert_eq!(site["housing_capacity"],8);assert_eq!(site["owner_household"],"");
    assert_eq!(site["food_reserve"],84);assert_eq!(w["society"]["sites"][&sid]["tools"]["axe"],2);
    assert_eq!(w["society"]["sites"][&sid]["tool_uses"],72);assert_eq!(w["society"]["people"].as_object().unwrap().len(),9);
    for h in ["a","b"] {
        let party=&w["society"]["frontier"]["parties"][h];assert_eq!(party["status"],"established");assert_eq!(party["settlement_id"],sid);
        assert_eq!(party["food"],0);assert_eq!(party["tool_uses"],0);assert_eq!(party["ledger"]["transferred_food"],42);
        assert_eq!(w["society"]["sites"][&sid]["household_assets"][h]["tool_uses"],36);
        for n in 0..3 {let person=&w["society"]["people"][format!("{h}/{n}")];assert_eq!(person["location"],sid);assert_eq!(person["household_id"],h);}
    }
    assert_eq!(w["society"]["frontier"]["parties"]["c"]["food"],42);assert!(w["society"]["admissions"]["records"].as_object().unwrap().is_empty());
}

#[test]
fn existing_shelter_ids_and_actual_habitat_stocks_transfer_without_new_resources() {
    let (w,_)=found();let b=book(&w,9);let f=b.records["pact/1"].foundation.as_ref().unwrap();let site=&w["regional_graph"]["sites"][0];
    assert_eq!(site["structures"][0]["id"],"pact/1/shelter/0");assert_eq!(site["structures"][1]["id"],"pact/1/shelter/1");
    assert_eq!(site["forage_stock"],f.patch_before["food"]);assert_eq!(w["society"]["sites"][site["id"].as_str().unwrap()]["standing_timber"],f.patch_before["timber"]);
    assert_eq!(f.patch_after["food"],0);assert_eq!(f.patch_after["timber"],0);
    assert_eq!(food_support::evidence(&w["society"],site,9,0,0),f.support);
    assert_eq!(f.support["imports_90"],0,"founding capital is not recurring trade production");
}

#[test]
fn all_present_cofounders_gain_rights_without_fabricated_admissions_or_a_single_ruler() {
    let (mut w,sid)=found();
    for h in ["a","b"] {assert!(foundation::resident_rights(&w["society"],&sid,h));assert!(residents::admitted(&w["society"],&sid,h));}
    assert!(!residents::admitted(&w["society"],&sid,"c"));
    let hosts=teros_simulation::households::admissions::hosts(&w["society"],&sid,9);assert_eq!(hosts.as_object().unwrap().len(),2);
    assert!(!residents::assets::spend(&mut w["society"],&sid,"a",0,37),"founder cannot spend another founder's tool balance");
    assert!(residents::assets::spend(&mut w["society"],&sid,"b",0,1));assert!(registry::load(&w["society"],&w["regional_graph"],9).is_ok());
    w["society"]["frontier"]["parties"]["a"]["status"]=json!("searching");
    assert!(!residents::admitted(&w["society"],&sid,"a"));
}

#[test]
fn old_shelter_terms_missing_housing_or_insufficient_food_refuse_without_side_effects() {
    for variant in 0..4 {
        let (mut w,p)=ready(if variant==0 {BUILD_TERMS}else{FOUND_TERMS},variant!=1);
        let key=format!("{},{}",p.chunk[0],p.chunk[1]);
        if variant==2 {for h in ["a","b"] {w["society"]["frontier"]["parties"][h]["food"]=json!(1);}}
        if variant==3 {w["society"]["frontier"]["patches"][&key]["rate"]=json!(0);}
        let a=founding_action(&mut w,&p);let before=w.clone();let result=foundation::found(&mut w,&p.id,&a,9).unwrap();
        assert_eq!(result["outcome"],"cofounding_unavailable","{variant}:{result}");assert_eq!(w,before);
    }
}

#[test]
fn competing_claims_changed_rosters_or_stale_habitat_block_founding() {
    for variant in 0..3 {
        let (mut w,p)=ready(FOUND_TERMS,true);let key=format!("{},{}",p.chunk[0],p.chunk[1]);
        match variant {
            0=>{w["society"]["frontier"]["parties"]["c"]["status"]=json!("camped");},
            1=>w["society"]["people"]["a/0"]["alive"]=json!(false),
            _=>w["society"]["frontier"]["patches"][&key]["last_day"]=json!(8),
        }
        let a=founding_action(&mut w,&p);let before=w.clone();assert_eq!(foundation::found(&mut w,&p.id,&a,9).unwrap()["outcome"],"cofounding_unavailable");assert_eq!(w,before);
    }
}

#[test]
fn repeating_founding_never_duplicates_people_assets_or_a_second_site() {
    let (mut w,p)=ready(FOUND_TERMS,true);let a=founding_action(&mut w,&p);foundation::found(&mut w,&p.id,&a,9).unwrap();let before=w.clone();
    assert_eq!(foundation::found(&mut w,&p.id,&a,9).unwrap()["reason"],"already_founded");assert_eq!(w,before);
}

#[test]
fn unsupported_capital_is_reported_before_it_can_be_silently_discarded() {
    let (mut w,p)=ready(FOUND_TERMS,true);w["society"]["frontier"]["parties"]["a"]["tools"]["unknown_tool"]=json!(1);
    let a=founding_action(&mut w,&p);let before=w.clone();assert!(foundation::found(&mut w,&p.id,&a,9).unwrap_err().contains("unsupported_household_tool_schema"));assert_eq!(w,before);
}

#[test]
fn current_charter_stock_overdraw_and_duplicate_carried_capital_are_rejected() {
    let (w,sid)=found();
    for variant in 0..5 {
        let mut bad=w.clone();match variant {
            0=>bad["society"]["sites"][&sid]["cofounding_charter"]["action_id"]=json!("forged"),
            1=>bad["society"]["sites"][&sid]["tools"]["axe"]=json!(1),
            2=>bad["society"]["frontier"]["parties"]["a"]["food"]=json!(42),
            3=>bad["society"]["frontier"]["parties"]["a"]["ledger"]["transferred_food"]=json!(0),
            _=>{
                let chunk=&w["regional_graph"]["sites"][0]["chunk"];
                let key=format!("{},{}",chunk[0],chunk[1]);bad["society"]["frontier"]["patches"][&key]["food"]=json!(1);
            },
        }
        assert!(registry::load(&bad["society"],&bad["regional_graph"],9).is_err());
    }
}

#[test]
fn complete_native_owner_roundtrip_founds_the_same_town_and_preserves_older_rows() {
    use teros_simulation::native_document::NativeDocument;
    let (mut w,p)=ready(FOUND_TERMS,true);w["setting_history"]["snapshots"]=json!([{"day":0,"opaque":"old"},{"day":1,"opaque":"latest"}]);
    // Both executions begin at the same portable file-input boundary.
    // Normalization belongs before execution, never to the resulting outputs.
    teros_simulation::util::canonicalize_in_place(&mut w);
    let owner=NativeDocument::from_value(w.clone());let mut reloaded=NativeDocument::read(serde_json::to_vec(&owner).unwrap().as_slice()).unwrap();
    let commit=|world:&mut Value|{let a=founding_action(world,&p);foundation::found(world,&p.id,&a,9).unwrap();};
    commit(&mut w);reloaded.with_world(commit).unwrap();let complete=serde_json::to_value(reloaded).unwrap();
    fn difference(a:&Value,b:&Value,path:&str)->Option<String>{
        if a==b{return None;}
        match (a,b) {
            (Value::Object(a),Value::Object(b))=>{for key in a.keys().chain(b.keys()) {let next=format!("{path}/{key}");if let Some(d)=difference(&a.get(key).cloned().unwrap_or(Value::Null),&b.get(key).cloned().unwrap_or(Value::Null),&next){return Some(d);}}},
            (Value::Array(a),Value::Array(b))=>{if a.len()!=b.len(){return Some(format!("{path}: lengths {} != {}",a.len(),b.len()));}for (n,(a,b)) in a.iter().zip(b).enumerate(){if let Some(d)=difference(a,b,&format!("{path}/{n}")){return Some(d);}}},
            _=>return Some(format!("{path}: {a} != {b}")),
        } None
    }
    assert!(complete==w,"{}",difference(&complete,&w,"").unwrap_or_else(||"unknown mismatch".into()));
}

#[test]
fn a_new_adult_must_consent_before_the_household_can_found_a_town() {
    let (mut w,p)=ready_with_birth(FOUND_TERMS,true,Some(-18*365+5));
    assert!(!p.households["a"].adults.contains(&"a/2".into()));
    let a=founding_action(&mut w,&p);let before=w.clone();
    assert_eq!(foundation::found(&mut w,&p.id,&a,9).unwrap()["reason"],"adult_consent_changed");assert_eq!(w,before);
}

#[test]
fn household_treasuries_move_without_pooling_or_minting_coins() {
    let (mut w,p)=ready(FOUND_TERMS,true);
    w["society"]["commerce"]=json!({"version":1,"wallets":{
        "a":{"owner":"a","location":"a","coins":7},"b":{"owner":"b","location":"b","coins":11}},"orders":{}});
    let a=founding_action(&mut w,&p);foundation::found(&mut w,&p.id,&a,9).unwrap();
    let sid=format!("settlement/{}/{}",p.chunk[0],p.chunk[1]);
    for (h,coins) in [("a",7),("b",11)] {
        let wallet=&w["society"]["commerce"]["wallets"][h];assert_eq!(wallet["owner"],h);assert_eq!(wallet["coins"],coins);assert_eq!(wallet["location"],sid);
    }
}
