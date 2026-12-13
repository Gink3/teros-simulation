//! Portable compressed JSON blocks used by the existing Python history readers.
use crate::{
    util::{canonical, i, s, whole},
    Result,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use flate2::{bufread::GzDecoder, write::GzEncoder, Compression};
use serde::{Serialize, Serializer};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
pub const MAX_BLOCK_BYTES: usize = 16 * 1024 * 1024;
pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
/// Canonical wire representation over borrowed values. The portable format
/// normalizes only safe whole floats, so there is no need to clone strings,
/// maps or arrays to count or write a row.
struct Wire<'a>(&'a Value);
struct Rows<'a>(&'a [Value]);

impl Serialize for Wire<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self.0 {
            Value::Object(map) => serializer.collect_map(map.iter().map(|(k, v)| (k, Wire(v)))),
            Value::Array(a) => Rows(a).serialize(serializer),
            Value::Number(n) if n.is_f64() => canonical(self.0).serialize(serializer),
            v => v.serialize(serializer),
        }
    }
}

impl Serialize for Rows<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.iter().map(Wire))
    }
}

pub fn text(value: &Value) -> String {
    serde_json::to_string(&Wire(value)).expect("JSON values serialize")
}

struct Count(usize);
impl Write for Count {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 += bytes.len();
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
pub(crate) fn text_len(value: &Value) -> usize {
    let mut count = Count(0);
    serde_json::to_writer(&mut count, &Wire(value)).expect("JSON values serialize");
    count.0
}

pub fn pack(rows: &[Value]) -> Result<Value> {
    let bytes = serde_json::to_vec(&Rows(rows)).expect("JSON rows serialize");
    if bytes.len() > MAX_BLOCK_BYTES {
        return Err("History block exceeds format limit".into());
    }
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&bytes).map_err(|e| e.to_string())?;
    let payload = STANDARD.encode(encoder.finish().map_err(|e| e.to_string())?);
    Ok(
        json!({"count":rows.len(),"bytes":bytes.len(),"sha256":digest(&bytes),"payload_sha256":digest(payload.as_bytes()),"payload":payload}),
    )
}
pub fn decode(block: &Value, max_rows: i64) -> Result<Vec<Value>> {
    let _validation_scope = crate::validation_profile::scope("codec.decode");
    crate::validation_profile::counts(|| [("archive.decode_attempts", 1)]);
    if !whole(&block["bytes"], 2, MAX_BLOCK_BYTES as i64)
        || !whole(&block["count"], 1, max_rows)
        || !block["payload"].is_string()
        || s(&block["payload"]).len() > MAX_BLOCK_BYTES * 2
        || digest(s(&block["payload"]).as_bytes()) != s(&block["payload_sha256"])
    {
        return Err("Invalid archive block metadata/checksum".into());
    }
    let compressed = STANDARD
        .decode(s(&block["payload"]))
        .map_err(|e| format!("Invalid archive encoding: {e}"))?;
    let mut decoder = GzDecoder::new(compressed.as_slice());
    let mut raw = Vec::new();
    decoder
        .by_ref()
        .take(i(&block["bytes"]) as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())?;
    if !decoder.get_ref().is_empty() {
        return Err("Archive block has trailing compressed data".into());
    }
    if raw.len() != i(&block["bytes"]) as usize || digest(&raw) != s(&block["sha256"]) {
        return Err("Invalid archive block payload/checksum".into());
    }
    let rows: Vec<Value> = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    if rows.len() != i(&block["count"]) as usize {
        return Err("Archive block count mismatch".into());
    }
    crate::validation_profile::counts(|| {
        [
            ("archive.decoded_blocks", 1),
            ("archive.decoded_rows", rows.len() as u64),
            ("archive.decoded_compressed_bytes", compressed.len() as u64),
            ("archive.decoded_json_bytes", raw.len() as u64),
        ]
    });
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::same;

    #[test]
    fn borrowed_wire_matches_owned_canonical_bytes_and_equality() {
        let rows = json!([
            null, true, false, {}, [], -0.0, 0, -1, -1.0, 1, 1.0, 1.25,
            9007199254740991_i64, 9007199254740991.0,
            9007199254740992_i64, 9007199254740992.0, u64::MAX, i64::MIN,
            {"roads":[1,{"town":"北\n\t\""}]}, {"roads":[1.0,{"town":"北\n\t\""}]},
            {"roads":[1,{"town":"南"}]}
        ]);
        let values = rows.as_array().unwrap();
        for left in values {
            let expected = serde_json::to_string(&canonical(left)).unwrap();
            assert_eq!(text(left), expected);
            assert_eq!(text_len(left), expected.len());
            for right in values {
                assert_eq!(same(left, right), canonical(left) == canonical(right));
            }
        }
        let block = pack(values).unwrap();
        let bytes = serde_json::to_vec(&canonical(&rows)).unwrap();
        assert_eq!(block["sha256"], digest(&bytes));
        assert_eq!(block["bytes"], bytes.len());
        assert_eq!(Value::Array(decode(&block, 32).unwrap()), canonical(&rows));
    }
}
