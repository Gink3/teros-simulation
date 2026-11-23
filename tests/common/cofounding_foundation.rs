use serde_json::{json, Value};
use teros_simulation::{geography, residents::{cofounding::{camp, registry}, frontier, frontier_day}, economy::food_support};
use super::shared::*;
use super::work_helpers::*;
pub fn ready(terms:&str,complete:bool)->(Value,teros_simulation::residents::cofounding::Proposal) {ready_with_birth(terms,complete,None)}
pub fn camp_ready(terms:&str,child_birth:Option<i64>)->(Value,teros_simulation::residents::cofounding::Proposal) {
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
    (w,p)
}
pub fn ready_with_birth(terms:&str,complete:bool,child_birth:Option<i64>)->(Value,teros_simulation::residents::cofounding::Proposal) {
    let (mut w,p)=camp_ready(terms,child_birth);
    for h in ["a","b"] {
        let a=action(&mut w,&p,h,"cofounding_supply",4);w["society"]["decisions"][&a]["cofounding_context"]["quantity"]=json!(4);
        camp::supply(&mut w,&p.id,&a,4,4).unwrap();
    }
    finish_first(&mut w,&p);
    if complete {for day in [7,8] {build(&mut w,&p,"a",day,1,&["a/0","a/1"]);build(&mut w,&p,"b",day,1,&["b/0","b/1"]);}}
    let plan=w["regional_plan"].clone();let graph=w["regional_graph"].clone();frontier_day::patch(&mut w["society"],&plan,&json!(p.chunk),9,&graph);
    (w,p)
}
