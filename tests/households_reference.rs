use serde_json::{json, Value};
use std::io::Read;
use teros_simulation::{
    households::{admissions, toolwork},
    util,
};
fn fixture() -> Value {
    let mut raw = String::new();
    flate2::read::GzDecoder::new(&include_bytes!("fixtures/households-reference.json.gz")[..])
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
fn household_request_response_entry_match_source() {
    for case in fixture()["admissions"].as_array().unwrap() {
        let mut w = case["before"].clone();
        let day = util::i(&case["day"]);
        let h = util::s(&case["household"]);
        let workers: Vec<_> = case["workers"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| util::s(v).to_owned())
            .collect();
        let action = util::s(&case["action"]);
        let actual = match util::s(&case["function"]) {
            "request" => {
                eq(
                    &admissions::quote(
                        &w["society"],
                        &w["regional_graph"],
                        &w["society"]["frontier"]["parties"][h],
                        day,
                    ),
                    &case["quote"],
                );
                let graph = w["regional_graph"].clone();
                admissions::request(&mut w["society"], &graph, h, &workers, day, action)
            }
            "response" => {
                let p = admissions::propose_response(
                    &w["society"],
                    &w["regional_graph"],
                    util::s(&case["id"]),
                    h,
                    day,
                );
                eq(&p, &case["proposal"]);
                admissions::commit_response(&mut w, &p).unwrap()
            }
            "entry" => {
                let mut graph = w["regional_graph"].take();
                let result =
                    admissions::enter(&mut w["society"], &mut graph, h, &workers, day, action);
                w["regional_graph"] = graph;
                result
            }
            _ => panic!(),
        };
        eq(&actual, &case["outcome"]);
        eq(&w, &case["after"]);
    }
}
#[test]
fn tool_repair_conserves_owned_axe_timber_and_person_days() {
    let f = fixture();
    let case = &f["toolwork"][0];
    let mut w = case["before"].clone();
    let h = util::s(&case["owner"]);
    let day = util::i(&case["day"]);
    let p = toolwork::propose(&w["society"], &w["regional_graph"], h, day);
    assert_eq!(p["kind"], "tool_timber");
    let place = util::s(&p["site"]).to_owned();
    let old = teros_simulation::residents::assets::account(&w["society"], &place, h);
    let result = toolwork::commit(&mut w, &p).unwrap();
    assert_eq!(result["committed"], true);
    let owned = teros_simulation::residents::assets::account(&w["society"], &place, h);
    assert_eq!(owned["axe"], old["axe"]);
    assert_eq!(util::i(&owned["tool_uses"]), util::i(&old["tool_uses"]) - 1);
    assert_eq!(util::i(&owned["timber"]), util::i(&old["timber"]) + 1);
    assert_eq!(
        w["society"]["labor"]["claims"].as_object().unwrap().len(),
        1
    );
    assert_eq!(toolwork::commit(&mut w, &p).unwrap()["committed"], false);
    // Next day: both adults have eaten, two workers restore the same axe.
    w["regional_graph"]["simulation_day"] = json!(day);
    for person in w["society"]["people"].as_object_mut().unwrap().values_mut() {
        person["reproductive"]["food"]["day"] = json!(day);
        person["reproductive"]["food"]["score"] = json!(100);
    }
    let p = toolwork::propose(&w["society"], &w["regional_graph"], h, day + 1);
    assert_eq!(p["kind"], "tool_repair");
    assert_eq!(toolwork::commit(&mut w, &p).unwrap()["committed"], true);
    let owned = teros_simulation::residents::assets::account(&w["society"], &place, h);
    assert_eq!(owned, json!({"axe":1,"tool_uses":40,"timber":0}));
    assert_eq!(
        w["society"]["labor"]["claims"].as_object().unwrap().len(),
        2
    );
}
#[test]
fn household_validation_rejects_forged_entry_goods_and_pending_index(){
    let f=fixture();let case=&f["admissions"][2];let mut w=case["after"].clone();w["regional_graph"]["simulation_day"]=case["day"].clone();
    assert!(teros_simulation::households::validate(&w).is_empty(),"{:?}",teros_simulation::households::validate(&w));
    let id=w["society"]["admissions"]["records"].as_object().unwrap().keys().next().unwrap().clone();
    let mut forged=w.clone();forged["society"]["admissions"]["records"][&id]["entry"]["after"]["owned"]["axe"]=json!(50);assert!(!teros_simulation::households::validate(&forged).is_empty());
    let h=w["society"]["admissions"]["records"][&id]["household"].as_str().unwrap().to_owned();w["society"]["admissions"]["pending"][&h]=json!(id);assert!(!teros_simulation::households::validate(&w).is_empty());
}
