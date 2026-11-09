use serde_json::json;
use teros_simulation::history;
fn main(){
 let mut world=json!({"kind":"teros_setting_export","seed":42,"regional_plan":{"version":1,"generator_version":2,"profile_id":"portable-test","seed":42,"chunk_grid":[2,2],"dimensions":[256,256]},"regional_graph":{"world":"portable-test/42","simulation_day":0,"sites":[],"roads":[],"factions":[],"groups":[]},"society":{"people":{},"sites":{},"groups":{},"decisions":{}}});
 for day in 0..75{for n in 0..2{history::record(&mut world,"population","fixture_process","fixture",json!({"fixture":true,"quantity":n}),day,"declared codec test",json!([]));}world["regional_graph"]["simulation_day"]=json!(day);history::sample(&mut world,day);}
 println!("{}",serde_json::to_string(&world).unwrap());
}
