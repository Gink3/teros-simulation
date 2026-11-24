//! Final publication must retain every native-owned census row and all real jobs.
use serde_json::Value;
use sha2::{Digest,Sha256};
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
fn directory()->PathBuf {
    let root=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("build").join(format!("terminal-publication-cli-{}-{}",
        std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&root).unwrap();root
}
fn run(args:Vec<String>)->Output {
    let out=Command::new(env!("CARGO_BIN_EXE_teros-simulation")).args(args).output().unwrap();
    assert!(out.status.success(),"{}",String::from_utf8_lossy(&out.stderr));out
}
fn read(path:&Path)->Value {serde_json::from_slice(&fs::read(path).unwrap()).unwrap()}
fn advance(input:&Path,output:&Path,checkpoints:Option<&Path>,profile:&Path,extra:Vec<String>)->Output {
    let mut args=vec!["advance".into(),format!("--input={}",input.display()),format!("--output={}",output.display()),
        "--days=3".into(),format!("--profile-output={}",profile.display()),"--profile-stages".into(),
        "--profile-functions".into(),"--profile-callers".into(),"--profile-validation".into(),"--live".into()];
    if let Some(cp)=checkpoints {args.extend([format!("--checkpoint-directory={}",cp.display()),"--checkpoint-interval=2".into()]);}
    args.extend(extra);run(args)
}
#[test]
fn native_partial_job_terminal_publication_preserves_full_world_and_reload() {
    let dir=directory();let opening=dir.join("opening.json");let mature=dir.join("mature.json");let partial=dir.join("partial.json");
    run(vec!["generate".into(),"--seed=42".into(),"--scope=region".into(),"--width=8".into(),"--height=8".into(),
        "--biome=forest".into(),"--settler-parties=4".into(),format!("--output={}",opening.display())]);
    run(vec!["advance".into(),format!("--input={}",opening.display()),format!("--output={}",mature.display()),"--days=4".into()]);
    run(vec!["step".into(),format!("--input={}",mature.display()),format!("--output={}",partial.display()),"--jobs=3".into()]);
    let source=fs::read(&partial).unwrap();assert!(read(&partial)["regional_graph"].get("day_work").is_some());
    let baseline=dir.join("baseline.json");let baseline_profile=dir.join("baseline-profile.json");
    let baseline_cps=dir.join("baseline-checkpoints");
    let normal=advance(&partial,&baseline,Some(&baseline_cps),&baseline_profile,vec![]);
    let final_path=dir.join("reused.json");let profile=dir.join("reused-profile.json");let checkpoints=dir.join("reused-checkpoints");
    let reused=advance(&partial,&final_path,Some(&checkpoints),&profile,vec!["--reuse-final-checkpoint".into()]);
    let terminal=checkpoints.join("day-0000000007.json");
    assert_eq!(fs::read(&final_path).unwrap(),fs::read(&baseline).unwrap());
    assert_eq!(fs::read(&terminal).unwrap(),fs::read(&final_path).unwrap());assert_eq!(fs::read(&partial).unwrap(),source);
    let unprofiled=dir.join("unprofiled.json");let unprofiled_cp=dir.join("unprofiled-checkpoints");
    run(vec!["advance".into(),format!("--input={}",partial.display()),format!("--output={}",unprofiled.display()),
        "--days=3".into(),format!("--checkpoint-directory={}",unprofiled_cp.display()),"--reuse-final-checkpoint=true".into()]);
    assert_eq!(fs::read(&unprofiled).unwrap(),fs::read(&baseline).unwrap());
    assert_eq!(fs::read(unprofiled_cp.join("day-0000000007.json")).unwrap(),fs::read(&unprofiled).unwrap());
    let b=read(&baseline_profile);let p=read(&profile);
    assert_eq!(p["checkpoints"],2);assert_eq!(p["publication"]["mode"],"validated_terminal_checkpoint_v1");
    assert_eq!(p["publication"]["day"],7);assert_eq!(p["publication"]["bytes"],fs::metadata(&terminal).unwrap().len());
    assert_eq!(p["publication"]["sha256"],format!("{:x}",Sha256::digest(fs::read(&terminal).unwrap())));
    assert_eq!(p["seconds"]["validate_final"],0.0);assert!(p["validation"]["phases"].get("final").is_none());
    assert_eq!(b["validation"]["phases"]["final"]["calls"],1);
    assert_eq!(p["validation"]["phases"]["checkpoint"]["calls"],2);
    assert_eq!(p["models"],b["models"]);assert_eq!(p["functions"]["counters"],b["functions"]["counters"]);
    let jobs=|v:&Value|v["stages"].as_object().unwrap().iter().map(|(k,v)|(k.clone(),v["jobs"].clone())).collect::<std::collections::BTreeMap<_,_>>();
    assert_eq!(jobs(&p),jobs(&b));
    for (out,cp) in [(&normal,&baseline_cps),(&reused,&checkpoints)] {
        let text=String::from_utf8_lossy(&out.stdout);
        assert_eq!(text.lines().filter(|l|l.starts_with("SETTING_ADVANCE_SAMPLE ")).count(),4);
        let messages:Vec<Value>=text.lines().filter_map(|l|l.strip_prefix("SETTING_ADVANCE_CHECKPOINT ")).map(|l|serde_json::from_str(l).unwrap()).collect();
        assert_eq!(messages.iter().map(|v|v["day"].as_i64().unwrap()).collect::<Vec<_>>(),vec![6,7]);
        for name in ["day-0000000006.json","day-0000000007.json"] {run(vec!["validate".into(),format!("--input={}",cp.join(name).display())]);}
    }
    run(vec!["validate".into(),format!("--input={}",final_path.display())]);
    let world=read(&final_path);assert_eq!(world["setting_history"]["snapshots"].as_array().unwrap().len(),8);
    let a=dir.join("resume-baseline.json");let c=dir.join("resume-copy.json");
    for (input,output)in [(&baseline,&a),(&final_path,&c)] {
        run(vec!["advance".into(),format!("--input={}",input.display()),format!("--output={}",output.display()),"--days=2".into()]);
    }
    assert_eq!(fs::read(&a).unwrap(),fs::read(&c).unwrap());assert_eq!(read(&c)["setting_history"]["snapshots"].as_array().unwrap().len(),10);
    fs::write(&final_path,b"independent final file").unwrap();assert_eq!(read(&terminal),world);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn invalid_reuse_flags_refuse_before_input_read_or_output_changes() {
    let dir=directory();let output=dir.join("output.json");fs::write(&output,b"keep existing output").unwrap();
    for extra in [vec!["--reuse-final-checkpoint".to_string()],vec!["--reuse-final-checkpoint=false".into()],
                  vec!["--reuse-final-checkpoint=unknown".into(),format!("--checkpoint-directory={}",dir.join("checkpoints").display())]] {
        let mut args=vec!["advance".into(),format!("--input={}",dir.join("missing.json").display()),format!("--output={}",output.display()),"--days=3".into()];args.extend(extra);
        let out=Command::new(env!("CARGO_BIN_EXE_teros-simulation")).args(args).output().unwrap();
        assert!(!out.status.success());assert!(!String::from_utf8_lossy(&out.stderr).contains("Read "));assert_eq!(fs::read(&output).unwrap(),b"keep existing output");
    }
    assert!(!dir.join("checkpoints").exists());
    let caps:Value=serde_json::from_slice(&run(vec!["capabilities".into()]).stdout).unwrap();assert_eq!(caps["protocols"]["terminal_checkpoint_publication"],1);
    fs::remove_dir_all(dir).unwrap();
}
