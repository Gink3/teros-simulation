//! Exact equality with a freshly serialized typed string slice, without building
//! a temporary JSON array. Expected IDs and all surrounding authority checks
//! remain owned by the caller; no data or validation result is retained.
use serde_json::Value;

pub(super) fn strings_equal(actual: &Value, expected: &[String]) -> bool {
    crate::profiling::counts(|| [("cofounding.string_arrays.strings", 1)]);
    actual.as_array().map_or(false, |values| {
        values.len() == expected.len()
            && values.iter().zip(expected).all(|(value, id)| value.as_str() == Some(id.as_str()))
    })
}

pub(super) fn strs_equal(actual: &Value, expected: &[&str]) -> bool {
    crate::profiling::counts(|| [("cofounding.string_arrays.refs", 1)]);
    actual.as_array().map_or(false, |values| {
        values.len() == expected.len()
            && values.iter().zip(expected).all(|(value, id)| value.as_str() == Some(*id))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn typed_slices_match_fresh_json_for_order_types_duplicates_and_unicode() {
        for ids in [vec![], vec![""], vec!["a", "a", ""], vec!["a", "b"],
                    vec!["雪", "é", "e\u{301}", "\0", "🦌"]] {
            let owned: Vec<String> = ids.iter().map(|id| (*id).into()).collect();
            let fresh = json!(owned);
            let mut cases = vec![fresh.clone(), Value::Null, json!(false), json!(0),
                                 json!(0.0), json!(""), json!({}), json!({"0": "a"})];
            let mut reversed = fresh.clone();
            reversed.as_array_mut().unwrap().reverse();
            cases.push(reversed);
            let mut extra = fresh.clone();
            extra.as_array_mut().unwrap().push(json!("extra"));
            cases.push(extra);
            for index in 0..ids.len() {
                let mut missing = fresh.clone();
                missing.as_array_mut().unwrap().remove(index);
                cases.push(missing);
                for replacement in [json!(null), json!(false), json!(0), json!(0.0),
                                    json!([]), json!({}), json!("different")] {
                    let mut changed = fresh.clone();
                    changed[index] = replacement;
                    cases.push(changed);
                }
            }
            for actual in cases {
                assert_eq!(strings_equal(&actual, &owned), actual == json!(owned), "{actual}");
                assert_eq!(strs_equal(&actual, &ids), actual == json!(ids), "{actual}");
            }
        }
    }
}
