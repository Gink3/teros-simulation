use serde_json::{json, Value};
/// Validate each compressed block before comparing its historical meaning.
/// Different gzip encoders may produce different bytes for the same JSON rows.
pub fn semantic_blocks(v: &Value) -> Value {
    match v {
        Value::Array(a) => Value::Array(a.iter().map(semantic_blocks).collect()),
        Value::Object(m) => {
            if ["payload", "payload_sha256", "sha256", "bytes", "count"]
                .iter()
                .all(|k| m.contains_key(*k))
            {
                let rows = teros_simulation::codec::decode(v, 1_000_000)
                    .expect("Reference/actual block must independently pass integrity checks");
                let mut result = m.clone();
                for k in ["payload", "payload_sha256", "sha256", "bytes"] {
                    result.remove(k);
                }
                result.insert("decoded_rows".into(), semantic_blocks(&json!(rows)));
                Value::Object(result)
            } else {
                Value::Object(
                    m.iter()
                        .map(|(k, v)| (k.clone(), semantic_blocks(v)))
                        .collect(),
                )
            }
        }
        _ => v.clone(),
    }
}
