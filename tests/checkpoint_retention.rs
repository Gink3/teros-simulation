use std::{fs,process::Command};
#[test]
fn bounded_checkpoints_preserve_final_and_protect_previous_output() {
    let dir = format!("build/retention-{}",std::process::id());
    fs::create_dir_all(&dir).unwrap();
    let run = |args: &[&str]| {
        let result = Command::new(env!("CARGO_BIN_EXE_teros-simulation")).current_dir(&dir)
            .args(args).output().unwrap();
        (result.status.success(),String::from_utf8(result.stderr).unwrap())
    };
    assert!(run(&["generate","--scope=region","--biome=forest","--seed=42","--output=start.json"]).0);
    let advance = |options: &[&str]| {
        let mut args=vec!["advance","--input=start.json","--days=4","--output=end.json"];
        args.extend(options);
        run(&args)
    };
    assert!(advance(&[]).0);
    let original=fs::read(format!("{dir}/end.json")).unwrap();
    let count = |path:&str| fs::read_dir(format!("{dir}/{path}")).unwrap().count();
    let options=["--checkpoint-directory=count","--checkpoint-interval=1","--checkpoint-keep=2","--reuse-final-checkpoint"];
    assert!(advance(&options).0);
    assert_eq!(count("count"),2);
    assert!(fs::metadata(format!("{dir}/count/day-0000000003.json")).is_ok());
    let budget=format!("--checkpoint-max-bytes={}",original.len());
    assert!(advance(&["--checkpoint-directory=bytes","--checkpoint-interval=1",&budget]).0);
    assert_eq!(count("bytes"),1);
    assert!(!advance(&["--checkpoint-keep=0"]).0);
    assert!(advance(&["--checkpoint-directory=tiny","--checkpoint-max-bytes=4"]).1.contains("exceeds"));
    assert_eq!(count("tiny"),0);
    assert_eq!(fs::read(format!("{dir}/end.json")).unwrap(),original);
}
