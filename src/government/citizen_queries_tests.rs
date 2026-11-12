use super::*;
use std::io::Read;

fn fixture(bytes: &[u8]) -> Value {
    let mut raw = String::new();
    flate2::read::GzDecoder::new(bytes)
        .read_to_string(&mut raw)
        .unwrap();
    let mut value: Value = serde_json::from_str(&raw).unwrap();
    crate::util::canonicalize_in_place(&mut value);
    value
}

const FIXTURES: [&[u8]; 4] = [
    include_bytes!("../../tests/fixtures/government-charter-enact.json.gz"),
    include_bytes!("../../tests/fixtures/government-contribution.json.gz"),
    include_bytes!("../../tests/fixtures/government-reform-accept.json.gz"),
    include_bytes!("../../tests/fixtures/government-reform-refuse.json.gz"),
];

fn query(world: &Value, proposal: &Value, index: Option<&CitizenIndex>) -> Value {
    propose_with_index(
        &world["society"],
        &world["regional_graph"],
        crate::util::s(&proposal["kind"]),
        crate::util::s(&proposal["person_id"]),
        crate::util::s(&proposal["target"]),
        crate::util::i(&proposal["day"]),
        index,
    )
}

#[test]
fn scoped_civic_queries_preserve_source_proposals_commits_and_stale_refusals() {
    for bytes in FIXTURES {
        let f = fixture(bytes);
        let before = &f["before"];
        let p = &f["proposal"];
        let index = CitizenIndex::new();
        let indexed = query(before, p, Some(&index));
        assert!(crate::util::same(&indexed, p));
        assert_eq!(indexed, query(before, p, None));
        let mut actual = before.clone();
        let mut expected = before.clone();
        let result = commit_with_index(&mut actual, &indexed, Some(&index)).unwrap();
        assert_eq!(result, commit(&mut expected, p).unwrap());
        assert!(crate::util::same(&result, &f["result"]));
        assert_eq!(actual, expected);
        assert_eq!(
            commit_with_index(&mut actual, p, Some(&index)).unwrap(),
            commit(&mut expected, p).unwrap()
        );
        assert_eq!(actual, expected);

        // An already built candidate index must not freeze life, age, labor or
        // resource/authority facts used to reject a stale proposal.
        for field in ["alive", "born_day", "merchant_purse", "labor"] {
            let mut actual = before.clone();
            let index = CitizenIndex::new();
            let place = crate::util::s(&p["place"]);
            let day = crate::util::i(&p["day"]);
            citizens_for_query(
                &actual["society"],
                &actual["regional_graph"],
                place,
                day,
                Some(&index),
            );
            let actor = crate::util::s(&p["person_id"]);
            match field {
                "alive" => actual["society"]["people"][actor]["alive"] = json!(false),
                "born_day" => actual["society"]["people"][actor]["born_day"] = json!(day),
                "merchant_purse" => {
                    actual["society"]["people"][actor]["merchant_purse"]["coins"] = json!(0)
                }
                _ => actual["society"]["labor"] = json!({"day":day+1,"claims":{}}),
            }
            let mut expected = actual.clone();
            assert_eq!(
                query(&actual, p, Some(&index)),
                query(&expected, p, None),
                "{field}"
            );
            assert_eq!(
                commit_with_index(&mut actual, p, Some(&index)).unwrap(),
                commit(&mut expected, p).unwrap(),
                "{field}"
            );
            assert_eq!(actual, expected, "{field}");
        }
    }
}

#[test]
fn complete_municipal_pass_and_reload_match_unindexed_execution() {
    let mut exercised = 0;
    for bytes in FIXTURES {
        let f = fixture(bytes);
        let mut actual = f["before"].clone();
        actual["society"]["institutions"]["autonomous"] = json!(true);
        let day = crate::util::i(&f["proposal"]["day"]);
        let mut expected = actual.clone();
        let index = CitizenIndex::new();
        advance_with_index(&mut actual, day, Some(&index)).unwrap();
        advance_with_index(&mut expected, day, None).unwrap();
        assert_eq!(actual, expected);
        exercised += usize::from(index.get().is_some());
        // Rebuild from the reloaded world for the next municipal pass. The
        // JSON round trip carries no hidden index or warmed query result.
        actual = serde_json::from_slice(&serde_json::to_vec(&actual).unwrap()).unwrap();
        crate::util::canonicalize_in_place(&mut actual);
        expected = actual.clone();
        actual["regional_graph"]["simulation_day"] = json!(day);
        expected["regional_graph"]["simulation_day"] = json!(day);
        advance(&mut actual, day + 1).unwrap();
        advance_with_index(&mut expected, day + 1, None).unwrap();
        assert_eq!(actual, expected);
    }
    assert!(
        exercised > 0,
        "fixtures did not reach a scoped citizenship query"
    );
}

#[test]
fn inactive_or_already_completed_municipal_pass_does_not_build_home_index() {
    let f = fixture(FIXTURES[0]);
    let mut world = f["before"].clone();
    let day = crate::util::i(&f["proposal"]["day"]);
    let index = CitizenIndex::new();
    advance_with_index(&mut world, day, Some(&index)).unwrap();
    assert!(index.get().is_none());
    world["society"]["institutions"]["autonomous"] = json!(true);
    advance_with_index(&mut world, day, Some(&index)).unwrap();
    assert!(index.get().is_none());
}
