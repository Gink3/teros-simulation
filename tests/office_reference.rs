mod common;
use serde_json::Value;
use std::io::Read;
use teros_simulation::{
    households::{handover, seizure},
    util,
};
fn fixture() -> Value {
    let mut raw = String::new();
    flate2::read::GzDecoder::new(&include_bytes!("fixtures/office-reference.json.gz")[..])
        .read_to_string(&mut raw)
        .unwrap();
    let mut v: Value = serde_json::from_str(&raw).unwrap();
    util::canonicalize_in_place(&mut v);
    v
}
fn diff(a: &Value, b: &Value, path: &str) -> Option<String> {
    if util::same(a, b) {
        return None;
    }
    if let (Some(a), Some(b)) = (a.as_object(), b.as_object()) {
        for k in a.keys().chain(b.keys()) {
            match (a.get(k), b.get(k)) {
                (Some(x), Some(y)) => {
                    if let Some(d) = diff(x, y, &format!("{path}.{k}")) {
                        return Some(d);
                    }
                }
                _ => return Some(format!("{path}.{k}:missing")),
            }
        }
    }
    if let (Some(a), Some(b)) = (a.as_array(), b.as_array()) {
        if a.len() != b.len() {
            return Some(format!("{path}:length {} vs {}", a.len(), b.len()));
        }
        for (n, (x, y)) in a.iter().zip(b).enumerate() {
            if let Some(d) = diff(x, y, &format!("{path}[{n}]")) {
                return Some(d);
            }
        }
    }
    Some(format!("{path}:actual {a}, expected {b}"))
}
fn eq(a: &Value, b: &Value) {
    if let Some(d) = diff(a, b, "") {
        panic!("{d}")
    }
}
#[test]
fn handover_and_coercive_succession_match_source_actions() {
    let f = fixture();
    for domain in ["handover", "seizure"] {
        for (n, case) in f[domain].as_array().unwrap().iter().enumerate() {
            let mut w = case["before"].clone();
            let p = &case["proposal"];
            let actual = if case["function"] == "resolve" {
                serde_json::json!(seizure::resolve(
                    &mut w,
                    util::s(&case["id"]),
                    util::i(&case["day"])
                )
                .unwrap())
            } else {
                let fresh = if domain == "handover" {
                    handover::propose(
                        &w["society"],
                        &w["regional_graph"],
                        util::s(&p["kind"]),
                        util::s(&p["person_id"]),
                        util::s(&p["target"]),
                        util::i(&p["day"]),
                    )
                } else {
                    seizure::propose(
                        &w["society"],
                        &w["regional_graph"],
                        util::s(&p["kind"]),
                        util::s(&p["person_id"]),
                        util::s(&p["target"]),
                        util::i(&p["day"]),
                    )
                };
                eq(&fresh, p);
                if domain == "handover" {
                    handover::commit(&mut w, p).unwrap()
                } else {
                    seizure::commit(&mut w, p).unwrap()
                }
            };
            eq(&actual, &case["outcome"]);
            if let Some(d) = diff(
                &common::semantic_blocks(&w),
                &common::semantic_blocks(&case["after"]),
                "",
            ) {
                std::fs::write("build/office-failed-actual.json", w.to_string()).unwrap();
                std::fs::write(
                    "build/office-failed-expected.json",
                    case["after"].to_string(),
                )
                .unwrap();
                panic!("{domain} case {n}: {d}");
            }
        }
    }
}
