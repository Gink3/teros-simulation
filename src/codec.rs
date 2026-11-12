//! Portable compressed JSON blocks used by the existing Python history readers.
use crate::{
    util::{canonical, i, s, whole},
    Result,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use flate2::{bufread::GzDecoder, write::GzEncoder, Compression};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
pub const MAX_BLOCK_BYTES: usize = 16 * 1024 * 1024;
pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn text(value: &Value) -> String {
    serde_json::to_string(&canonical(value)).expect("JSON values serialize")
}
pub fn pack(rows: &[Value]) -> Result<Value> {
    let bytes = text(&Value::Array(rows.to_vec())).into_bytes();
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
