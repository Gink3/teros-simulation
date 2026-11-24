use serde_json::{json,Value};
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
use teros_simulation::{residents::food_aid::{policy,choices::Rules},util::i};
fn run(args:&[String])->Output{Command::new(env!("CARGO_BIN_EXE_teros-simulation")).args(args).output().unwrap()}
fn success(args:&[String]){let o=run(args);assert!(o.status.success(),"{args:?}: {}",String::from_utf8_lossy(&o.stderr));}
fn root(name:&str)->PathBuf{let p=Path::new(env!("CARGO_MANIFEST_DIR")).join("build").join(format!("food-aid-cli-{}-{name}",std::process::id()));fs::create_dir_all(&p).unwrap();p}
fn read(p:&Path)->Value{serde_json::from_slice(&fs::read(p).unwrap()).unwrap()}
fn parameters()->Vec<String>{vec!["--food-aid-offered-meals=1".into(),"--food-aid-retained-meals=2".into(),"--food-aid-offer-days=1".into()]}
fn generate(p:&Path,active:bool)->Vec<String>{
    let mut a=vec!["generate".into(),"--seed=42".into(),"--scope=region".into(),"--width=8".into(),"--height=8".into(),"--width-km=512".into(),"--biome=forest".into(),
        "--settler-parties=4".into(),"--food-support=catchment".into(),"--founding-communities=cofounding_v4".into(),"--frontier-farming=household_v1".into(),
        "--household-planning=food_work_v1".into(),format!("--output={}",p.display())];
    if active{a.push("--food-aid=household_food_aid_v1".into());a.extend(parameters());}a
}
#[test]fn geography_parser_preserves_legacy_and_requires_explicit_complete_integer_rules(){
    let base=json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,"initialization":"settlers","food-support":"catchment",
        "founding-communities":"cofounding_v4","frontier-farming":"household_v1","household-planning":"food_work_v1"});
    let a=teros_simulation::geography::generate(&base).unwrap();let mut legacy=base.clone();legacy["food-aid"]=json!("legacy");assert_eq!(teros_simulation::geography::generate(&legacy).unwrap(),a);
    let mut opts=base.clone();opts["food-aid"]=json!("household_food_aid_v1");let old=opts.clone();assert!(teros_simulation::geography::generate(&opts).is_err());assert_eq!(opts,old);
    opts["food-aid-offered-meals"]=json!(1);opts["food-aid-retained-meals"]=json!("2");opts["food-aid-offer-days"]=json!(0);
    let w=teros_simulation::geography::generate(&opts).unwrap();assert_eq!(w["generation_settings"]["food_aid"],json!(policy::Request::new(&Rules{offered_meals:1,retained_meals:2,offer_days:0}).unwrap()));
    for value in [Value::Null,json!(false),json!(1.5),json!("1.5"),json!(0)]{let mut bad=opts.clone();bad["food-aid-retained-meals"]=value;assert!(teros_simulation::geography::generate(&bad).is_err());}
}
#[test]fn generated_cli_policy_survives_actual_partial_resume_and_reports_saved_rules(){
    let dir=root("resume");let initial=dir.join("initial.json");let partial=dir.join("partial.json");let output=dir.join("day3.json");let profile=dir.join("profile.json");
    success(&generate(&initial,true));let original=fs::read(&initial).unwrap();
    success(&["step".into(),format!("--input={}",initial.display()),"--jobs=15".into(),format!("--output={}",partial.display())]);
    let bytes=fs::read(&partial).unwrap();let mut expected=read(&partial);teros_simulation::util::canonicalize_in_place(&mut expected);
    let goal=i(&expected["regional_graph"]["simulation_day"])+3;while i(&expected["regional_graph"]["simulation_day"])<goal{teros_simulation::scheduler::process_job(&mut expected).unwrap();}expected["simulated_through_day"]=json!(goal);
    success(&["advance".into(),format!("--input={}",partial.display()),"--days=3".into(),"--profile-functions".into(),format!("--profile-output={}",profile.display()),format!("--output={}",output.display())]);
    success(&["validate".into(),format!("--input={}",output.display())]);assert_eq!(read(&output),expected);
    let request=json!(policy::Request::new(&Rules{offered_meals:1,retained_meals:2,offer_days:1}).unwrap());assert_eq!(read(&profile)["models"]["food_aid"],request);
    let inspected=run(&["inspect".into(),format!("--input={}",output.display())]);assert!(inspected.status.success());
    let summary:Value=serde_json::from_slice(&inspected.stdout).unwrap();assert_eq!(summary["food_aid"]["request"],request);assert!(summary["food_aid"]["active_offers"].is_number());
    assert_eq!(fs::read(initial).unwrap(),original);assert_eq!(fs::read(partial).unwrap(),bytes);
    let caps:Value=serde_json::from_slice(&run(&["capabilities".into()]).stdout).unwrap();assert_eq!(caps["protocols"]["food_aid"],1);assert_eq!(caps["food_aid"]["defaults_selected"],false);
    assert!(caps["optional_features"].as_array().unwrap().contains(&json!("household_food_aid_v1")));
}
#[test]fn activation_on_an_existing_native_world_keeps_every_older_census_and_the_input_file(){
    let dir=root("enable");let initial=dir.join("initial.json");let mature=dir.join("day2.json");let output=dir.join("day3.json");
    success(&generate(&initial,false));success(&["advance".into(),format!("--input={}",initial.display()),"--days=2".into(),format!("--output={}",mature.display())]);
    let bytes=fs::read(&mature).unwrap();let mut expected=read(&mature);teros_simulation::util::canonicalize_in_place(&mut expected);
    policy::enable(&mut expected,&Rules{offered_meals:1,retained_meals:2,offer_days:1}).unwrap();teros_simulation::scheduler::process_day(&mut expected).unwrap();expected["simulated_through_day"]=json!(3);
    let mut args=vec!["advance".into(),format!("--input={}",mature.display()),"--days=1".into(),"--enable-food-aid".into(),format!("--output={}",output.display())];args.extend(parameters());success(&args);
    assert_eq!(read(&output),expected);assert_eq!(expected["setting_history"]["snapshots"].as_array().unwrap().len(),4);assert_eq!(fs::read(&mature).unwrap(),bytes);
    success(&["validate".into(),format!("--input={}",output.display())]);
    let refused=dir.join("drift.json");let mut args=vec!["advance".into(),format!("--input={}",output.display()),"--days=1".into(),"--enable-food-aid".into(),format!("--output={}",refused.display())];
    args.extend(["--food-aid-offered-meals=2".into(),"--food-aid-retained-meals=2".into(),"--food-aid-offer-days=1".into()]);assert!(!run(&args).status.success());assert!(!refused.exists());
}
#[test]fn invalid_cli_selectors_or_rules_never_create_output_or_modify_input(){
    let dir=root("refusals");let input=dir.join("initial.json");success(&generate(&input,false));let bytes=fs::read(&input).unwrap();
    let variants:Vec<Vec<String>>=vec![vec!["--enable-food-aid".into()],vec!["--enable-food-aid=false".into()],parameters(),
        vec!["--enable-food-aid".into(),"--food-aid-offered-meals=0".into(),"--food-aid-retained-meals=2".into(),"--food-aid-offer-days=1".into()],
        vec!["--enable-food-aid".into(),"--food-aid-offered-meals=1".into(),"--food-aid-retained-meals=2".into(),"--food-aid-offer-days=-1".into()]];
    for (n,flags) in variants.into_iter().enumerate(){let output=dir.join(format!("bad-advance-{n}.json"));let mut a=vec!["advance".into(),format!("--input={}",input.display()),"--days=1".into(),format!("--output={}",output.display())];a.extend(flags);assert!(!run(&a).status.success());assert!(!output.exists());assert_eq!(fs::read(&input).unwrap(),bytes);}
    for (n,selector) in ["legacy","future","household_food_aid_v1"].iter().enumerate(){let output=dir.join(format!("bad-generate-{n}.json"));let mut a=generate(&output,false);a.push(format!("--food-aid={selector}"));if *selector!="household_food_aid_v1"{a.extend(parameters());}assert!(!run(&a).status.success());assert!(!output.exists());}
}
