use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Cursor, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};
use teros_simulation::{geography, inspection_session as session, scheduler};
static SEQUENCE: AtomicU64 = AtomicU64::new(0);
fn directory() -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "teros-session-{}-{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&p).unwrap();
    p
}
fn world(seed: i64) -> Value {
    let mut w=geography::generate(&json!({"seed":seed,"scope":"region","width":8,"height":8,"biome":"forest","initialization":"established"})).unwrap();
    scheduler::initialize(&mut w).unwrap();
    scheduler::process_day(&mut w).unwrap();
    w
}
fn run(path: &PathBuf, input: Vec<u8>) -> Vec<Value> {
    let mut out = Vec::new();
    session::serve(path.to_str().unwrap(), &mut Cursor::new(input), &mut out).unwrap();
    out.split(|b| *b == b'\n')
        .filter(|v| !v.is_empty())
        .map(|line| serde_json::from_slice(line).unwrap())
        .collect()
}
#[test]
fn session_reports_match_existing_readers_and_preserve_exact_source_identity() {
    let dir = directory();
    let path = dir.join("world.json");
    let w = world(42);
    let bytes = serde_json::to_vec(&w).unwrap();
    fs::write(&path, &bytes).unwrap();
    let decision = w["society"]["decisions"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap();
    let event = w["setting_history"]["sequence"].as_i64().unwrap();
    let requests = [
        json!({"op":"summary","id":{"pane":"map","n":1},"if_revision":1}),
        json!({"op":"workload","id":2}),
        json!({"op":"decision","id":3,"decision_id":decision}),
        json!({"op":"event","id":4,"event_id":event}),
        json!({"op":"close","id":5}),
    ];
    let input = requests
        .iter()
        .map(|v| format!("{v}\n"))
        .collect::<String>()
        .into_bytes();
    let out = run(&path, input);
    assert_eq!(out.len(), 6);
    assert_eq!(out[0]["kind"], "teros_inspection_ready");
    assert_eq!(out[0]["capabilities"]["protocols"]["inspection_session"], 1);
    assert_eq!(
        out[0]["snapshot"]["source_sha256"],
        teros_simulation::codec::digest(&bytes)
    );
    assert_eq!(out[0]["snapshot"]["source_bytes"], bytes.len());
    let expected = [
        session::summary(&w),
        teros_simulation::workload::report(&w).unwrap(),
        teros_simulation::decision_inspection::report(&w, decision).unwrap(),
        teros_simulation::event_inspection::report(&w, event).unwrap(),
        json!({"closing":true}),
    ];
    for (n, row) in out.iter().skip(1).enumerate() {
        assert_eq!(row["request_number"], n + 1);
        assert_eq!(row["id"], requests[n]["id"]);
        assert_eq!(row["ok"], true);
        assert_eq!(row["snapshot"]["revision"], 1);
        assert_eq!(row["data"], expected[n]);
    }
    assert_eq!(fs::read(&path).unwrap(), bytes);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn malformed_frames_and_oversized_lines_recover_without_losing_the_next_request() {
    let dir = directory();
    let path = dir.join("world.json");
    fs::write(&path, serde_json::to_vec(&world(42)).unwrap()).unwrap();
    let mut input = Vec::new();
    for invalid in [
        "not json",
        r#"{"op":"summary","unknown":true}"#,
        r#"{"op":"summary","event_id":1}"#,
        r#"{"op":"summary","op":"close"}"#,
        r#"{"op":"summary","id":1,"id":2}"#,
        r#"{"op":"unimplemented"}"#,
        r#"{"op":"event","event_id":1.5}"#,
    ] {
        input.extend_from_slice(invalid.as_bytes());
        input.push(b'\n');
    }
    input.extend_from_slice(&[0xff, b'\n']);
    input.extend(std::iter::repeat(b'x').take(session::MAX_REQUEST_BYTES + 50));
    input.push(b'\n');
    input.extend_from_slice(b"{\"op\":\"event\",\"event_id\":0,\"id\":\"bad-event\"}\n");
    let mut boundary = br#"{"op":"summary","id":"boundary"}"#.to_vec();
    boundary.resize(session::MAX_REQUEST_BYTES - 1, b' ');
    boundary.push(b'\n');
    input.extend(boundary);
    input.extend_from_slice(b"{\"op\":\"summary\",\"id\":\"recovered\"}\n{\"op\":\"close\"}\n{\"op\":\"summary\",\"id\":\"must-not-run\"}\n");
    let out = run(&path, input);
    assert_eq!(out.len(), 14);
    for row in &out[1..9] {
        assert_eq!(row["error"]["kind"], "invalid_request");
    }
    assert_eq!(out[9]["error"]["kind"], "request_too_large");
    assert_eq!(out[10]["error"]["kind"], "query_failed");
    assert_eq!(out[10]["id"], "bad-event");
    assert_eq!(out[11]["id"], "boundary");
    assert_eq!(out[11]["ok"], true);
    assert_eq!(out[12]["id"], "recovered");
    assert_eq!(out[12]["ok"], true);
    assert_eq!(out[13]["data"]["closing"], true);
    for (n, row) in out.iter().skip(1).enumerate() {
        assert_eq!(row["request_number"], n + 1);
        assert_eq!(row["snapshot"]["revision"], 1);
    }
    fs::remove_dir_all(dir).unwrap();
}
struct Guard(Child);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
#[test]
fn interactive_reload_is_atomic_versioned_and_never_follows_disk_changes_implicitly() {
    let dir = directory();
    let path = dir.join("current.json");
    let alternate = dir.join("other.json");
    let first = world(42);
    let second = world(43);
    let bytes = serde_json::to_vec(&first).unwrap();
    let next = serde_json::to_vec(&second).unwrap();
    fs::write(&path, &bytes).unwrap();
    fs::write(&alternate, &next).unwrap();
    let mut guard = Guard(
        Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args(["inspect-session", "--input", path.to_str().unwrap()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut stdin = guard.0.stdin.take().unwrap();
    let stdout = guard.0.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    let thread = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let value: Value = serde_json::from_str(&line.unwrap()).unwrap();
            if tx.send(value).is_err() {
                break;
            }
        }
    });
    let receive = || {
        rx.recv_timeout(Duration::from_secs(10))
            .expect("Session did not flush a live response")
    };
    let ready = receive();
    assert_eq!(ready["snapshot"]["revision"], 1);
    let mut request = |value: Value| {
        writeln!(stdin, "{value}").unwrap();
        stdin.flush().unwrap();
        receive()
    };
    fs::write(&path, &next).unwrap();
    let response = request(json!({"op":"summary"}));
    assert_eq!(response["data"], session::summary(&first));
    assert_eq!(
        response["snapshot"]["source_sha256"],
        teros_simulation::codec::digest(&bytes)
    );
    let reload = request(json!({"op":"reload","if_revision":1}));
    assert_eq!(reload["ok"], true);
    assert_eq!(reload["snapshot"]["revision"], 2);
    assert_eq!(
        reload["snapshot"]["source_sha256"],
        teros_simulation::codec::digest(&next)
    );
    let stale = request(json!({"op":"summary","id":"old-map-click","if_revision":1}));
    assert_eq!(stale["error"]["kind"], "stale_snapshot");
    assert_eq!(stale["id"], "old-map-click");
    fs::write(&path, b"broken json").unwrap();
    let failed = request(json!({"op":"reload"}));
    assert_eq!(failed["error"]["kind"], "reload_failed");
    assert_eq!(failed["snapshot"], reload["snapshot"]);
    fs::write(&path, b"{\"kind\":\"wrong\"}").unwrap();
    let failed = request(json!({"op":"reload"}));
    assert_eq!(failed["error"]["kind"], "reload_failed");
    assert_eq!(failed["snapshot"], reload["snapshot"]);
    let stale = request(json!({"op":"reload","if_revision":1,"input":"missing-input.json"}));
    assert_eq!(stale["error"]["kind"], "stale_snapshot");
    assert_eq!(
        request(json!({"op":"summary","if_revision":2}))["data"],
        session::summary(&second)
    );
    let new = request(json!({"op":"reload","input":alternate.to_str().unwrap(),"if_revision":2}));
    assert_eq!(new["snapshot"]["revision"], 3);
    assert_eq!(new["snapshot"]["input"], alternate.to_str().unwrap());
    assert_eq!(request(json!({"op":"close"}))["data"]["closing"], true);
    drop(request);
    drop(stdin);
    assert!(guard.0.wait().unwrap().success());
    thread.join().unwrap();
    assert!(rx.try_recv().is_err());
    assert_eq!(fs::read(&path).unwrap(), b"{\"kind\":\"wrong\"}");
    assert_eq!(fs::read(&alternate).unwrap(), next);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn eof_partial_clocks_and_failed_initial_load_have_explicit_behavior() {
    let dir = directory();
    let path = dir.join("partial.json");
    let mut w = world(42);
    scheduler::process_job(&mut w).unwrap();
    fs::write(&path, serde_json::to_vec(&w).unwrap()).unwrap();
    let out = run(&path, br#"{"op":"summary","id":7}"#.to_vec());
    assert_eq!(out.len(), 2);
    assert_eq!(out[0]["snapshot"]["completed_day"], 1);
    assert_eq!(out[0]["snapshot"]["observed_day"], 2);
    assert_eq!(out[1]["ok"], true);
    fs::write(&path, b"invalid").unwrap();
    let mut output = Vec::new();
    assert!(session::serve(
        path.to_str().unwrap(),
        &mut Cursor::new(Vec::<u8>::new()),
        &mut output
    )
    .is_err());
    assert!(output.is_empty());
    fs::remove_dir_all(dir).unwrap();
}
