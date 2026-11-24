//! Read-only accounting report. Uses native ownership for world data; no census
//! export, simulation, validity token, activation or inventory repair is created.
use serde_json::{json,Value};
use std::{fs::File,io::BufReader};
use teros_simulation::{native_document::NativeDocument,residents::food_aid::accounts::Baseline};
fn run(path:&str,prior:Option<&str>)->Result<Value,String>{
    let comparison=prior.map(|p|->Result<Baseline,String>{
        let report:Value=serde_json::from_reader(BufReader::new(File::open(p).map_err(|e|e.to_string())?)).map_err(|e|e.to_string())?;
        serde_json::from_value(report["report"]["baseline"].clone()).map_err(|e|e.to_string())
    }).transpose()?;
    let(mut owner,stats)=NativeDocument::read_hashed(File::open(path).map_err(|e|e.to_string())?)?;
    let report=owner.with_world(|world|->Result<Value,String>{
        let baseline=Baseline::capture(world)?;
        let accounts:Vec<_>=baseline.accounts.values().map(|a|json!({"household":a.household,"name":a.name,"food":a.food,
            "expected_lifetime_food":a.expected_lifetime_food().to_string(),"unexplained_food":a.unexplained_food().to_string(),"balanced":a.unexplained_food()==0})).collect();
        let failures=baseline.accounts.values().filter(|a|a.unexplained_food()!=0).count();
        let changes=comparison.as_ref().map(|b|match b.check(world){Ok(())=>json!({"flow_equation":"matched"}),Err(e)=>json!({"flow_equation":"mismatch","reason":e})});
        Ok(json!({"day":baseline.day,"households":baseline.accounts.len(),"balanced":accounts.len()-failures,"unbalanced":failures,
            "accounts":accounts,"baseline":baseline,"comparison":changes,
            "scope":"Recorded household physical stock and cumulative ledger equations only. A match does not prove historical provenance, complete checkpoint validity, ownership/consent or meal access. Baseline is an observation, not activation or a new food endowment. Every recorded household is included; no source world is written."}))
    })??;
    Ok(json!({"kind":"teros_household_food_accounts","format_version":1,"input":path,"input_bytes":stats.bytes,"input_sha256":stats.sha256,
        "analysis_build":teros_simulation::capabilities::report()["build"],"report":report}))
}
fn main(){
    let args:Vec<_>=std::env::args().collect();
    let result=if(2..=3).contains(&args.len()){run(&args[1],args.get(2).map(String::as_str))}else{Err("Usage: household_food_accounts WORLD.json [OPENING_REPORT.json]".into())};
    match result{Ok(v)=>println!("{}",serde_json::to_string_pretty(&v).unwrap()),Err(e)=>{eprintln!("{e}");std::process::exit(1);}}
}
