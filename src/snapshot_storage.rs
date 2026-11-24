//! Lossless, process-local storage for immutable JSON snapshots.
//!
//! This is not a portable archive format and grants no validation trust. Every
//! read verifies both representations and reconstructs the original typed Value.
//! In particular, integral floats and negative zero are not canonicalized. The
//! caller retains the original row when it exceeds the storage budget; these
//! budgets must never become restrictions on accepted world data.
use flate2::{bufread::GzDecoder, write::GzEncoder, Compression};
use serde_json::{Map, Number, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{self, BufReader, BufWriter, Read, Write},
    sync::Arc,
};

const MAGIC: &[u8; 8] = b"TRSCOLD1";
const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_DEPTH: usize = 256;

/// Opaque in-memory data only: no input-deserializable references or validity
/// flags, and no saved-world schema. Clones share immutable compressed bytes.
#[derive(Clone)]
pub struct PackedSnapshot {
    compressed: Arc<[u8]>,
    compressed_sha: [u8; 32],
    raw_sha: [u8; 32],
    raw_bytes: usize,
}

/// Private evidence from a successful full read, never deserialized or exported.
/// Both encoded content and all raw integrity metadata must still match on reuse.
#[derive(Clone)]
pub(crate) struct VerifiedSnapshot {
    compressed_sha: [u8; 32],
    raw_sha: [u8; 32],
    raw_bytes: usize,
}

impl PackedSnapshot {
    #[cfg(test)]
    pub(crate) fn corrupt_for_test(&mut self) {
        self.raw_sha[0] ^= 1;
    }
    /// None means leave the original snapshot plain, not reject the snapshot.
    /// Encoding streams directly into gzip instead of allocating raw JSON or a
    /// second uncompressed binary buffer. No model field is interpreted.
    pub fn try_pack(value: &Value) -> Option<Self> {
        // Batch the many tag/length writes before hashing. The outer buffer is
        // bounded; Encoder still enforces the same raw-row budget on flush.
        let mut writer = BufWriter::with_capacity(
            64 * 1024,
            Encoder {
                gzip: BufWriter::with_capacity(
                    64 * 1024,
                    GzEncoder::new(Vec::new(), Compression::fast()),
                ),
                hash: Sha256::new(),
                bytes: 0,
            },
        );
        writer.write_all(MAGIC).ok()?;
        encode(&mut writer, value, 0).ok()?;
        let writer = writer.into_inner().ok()?;
        let raw_bytes = writer.bytes;
        let raw_sha = writer.hash.finalize().into();
        let compressed = writer.gzip.into_inner().ok()?.finish().ok()?;
        let compressed_sha = Sha256::digest(&compressed).into();
        Some(Self {
            compressed: compressed.into(),
            compressed_sha,
            raw_sha,
            raw_bytes,
        })
    }

    pub fn compressed_bytes(&self) -> usize {
        self.compressed.len()
    }
    pub fn encoded_bytes(&self) -> usize {
        self.raw_bytes
    }

    /// Full integrity check on every read; not a substitute for model validation.
    pub fn unpack(&self) -> crate::Result<Value> {
        self.decode()
            .map_err(|e| format!("Invalid native cold snapshot: {e}"))
    }

    pub(crate) fn unpack_verified(&self) -> crate::Result<(Value, VerifiedSnapshot)> {
        // Issue evidence only after the complete typed decode, raw digest and
        // gzip trailer checks in the ordinary read path have succeeded.
        let value = self.unpack()?;
        Ok((value, VerifiedSnapshot {
            compressed_sha: self.compressed_sha,
            raw_sha: self.raw_sha,
            raw_bytes: self.raw_bytes,
        }))
    }

    pub(crate) fn matches_verified(&self, verified: &VerifiedSnapshot) -> bool {
        self.raw_bytes == verified.raw_bytes
            && self.raw_sha == verified.raw_sha
            && self.compressed_sha == verified.compressed_sha
            // Hash actual immutable bytes, not a supplied digest or address.
            && <[u8; 32]>::from(Sha256::digest(&self.compressed)) == verified.compressed_sha
    }

    fn decode(&self) -> io::Result<Value> {
        if self.raw_bytes > MAX_BYTES
            || self.raw_bytes < MAGIC.len() + 1
            || <[u8; 32]>::from(Sha256::digest(&self.compressed)) != self.compressed_sha
        {
            return Err(invalid("compressed checksum or size"));
        }
        let mut input = Decoder {
            gzip: BufReader::with_capacity(64 * 1024, GzDecoder::new(self.compressed.as_ref())),
            hash: Sha256::new(),
            remaining: self.raw_bytes,
        };
        let mut magic = [0; 8];
        input.read(&mut magic)?;
        if &magic != MAGIC {
            return Err(invalid("format"));
        }
        let value = decode(&mut input, 0)?;
        if input.remaining != 0 {
            return Err(invalid("trailing raw data"));
        }
        // Reading past the final payload also checks the gzip CRC/trailer.
        let mut extra = [0; 1];
        if input.gzip.read(&mut extra)? != 0 || !input.gzip.get_ref().get_ref().is_empty() {
            return Err(invalid("trailing compressed data or declared size"));
        }
        if <[u8; 32]>::from(input.hash.finalize()) != self.raw_sha {
            return Err(invalid("raw checksum"));
        }
        Ok(value)
    }
}

fn invalid(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

struct Encoder {
    gzip: BufWriter<GzEncoder<Vec<u8>>>,
    hash: Sha256,
    bytes: usize,
}
impl Write for Encoder {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > MAX_BYTES.saturating_sub(self.bytes) {
            return Err(invalid("plain fallback: encoded size"));
        }
        self.gzip.write_all(bytes)?;
        self.hash.update(bytes);
        self.bytes += bytes.len();
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.gzip.flush()
    }
}
fn length(out: &mut impl Write, n: usize) -> io::Result<()> {
    out.write_all(&(n as u64).to_le_bytes())
}
fn string(out: &mut impl Write, text: &str) -> io::Result<()> {
    length(out, text.len())?;
    out.write_all(text.as_bytes())
}
fn encode(out: &mut impl Write, value: &Value, depth: usize) -> io::Result<()> {
    if depth > MAX_DEPTH {
        return Err(invalid("plain fallback: nesting"));
    }
    match value {
        Value::Null => out.write_all(&[0]),
        Value::Bool(false) => out.write_all(&[1]),
        Value::Bool(true) => out.write_all(&[2]),
        Value::Number(n) => {
            if let Some(n) = n.as_i64() {
                out.write_all(&[3])?;
                out.write_all(&n.to_le_bytes())
            } else if let Some(n) = n.as_u64() {
                out.write_all(&[4])?;
                out.write_all(&n.to_le_bytes())
            } else {
                out.write_all(&[5])?;
                out.write_all(
                    &n.as_f64()
                        .ok_or_else(|| invalid("number"))?
                        .to_bits()
                        .to_le_bytes(),
                )
            }
        }
        Value::String(text) => {
            out.write_all(&[6])?;
            string(out, text)
        }
        Value::Array(rows) => {
            out.write_all(&[7])?;
            length(out, rows.len())?;
            for row in rows {
                encode(out, row, depth + 1)?;
            }
            Ok(())
        }
        Value::Object(fields) => {
            out.write_all(&[8])?;
            length(out, fields.len())?;
            for (key, row) in fields {
                string(out, key)?;
                encode(out, row, depth + 1)?;
            }
            Ok(())
        }
    }
}

struct Decoder<'a> {
    gzip: BufReader<GzDecoder<&'a [u8]>>,
    hash: Sha256,
    remaining: usize,
}
impl Decoder<'_> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<()> {
        if bytes.len() > self.remaining {
            return Err(invalid("declared size"));
        }
        self.gzip.read_exact(bytes)?;
        self.hash.update(&*bytes);
        self.remaining -= bytes.len();
        Ok(())
    }
    fn u64(&mut self) -> io::Result<u64> {
        let mut bytes = [0; 8];
        self.read(&mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }
    fn length(&mut self, minimum_bytes: usize) -> io::Result<usize> {
        let n = usize::try_from(self.u64()?).map_err(|_| invalid("length overflow"))?;
        if n > self.remaining / minimum_bytes {
            return Err(invalid("length exceeds payload"));
        }
        Ok(n)
    }
    fn string(&mut self) -> io::Result<String> {
        let len = self.length(1)?;
        let mut bytes = vec![0; len];
        self.read(&mut bytes)?;
        String::from_utf8(bytes).map_err(|_| invalid("UTF-8"))
    }
}
fn decode(input: &mut Decoder<'_>, depth: usize) -> io::Result<Value> {
    if depth > MAX_DEPTH {
        return Err(invalid("nesting"));
    }
    let mut tag = [0];
    input.read(&mut tag)?;
    Ok(match tag[0] {
        0 => Value::Null,
        1 => Value::Bool(false),
        2 => Value::Bool(true),
        3 => Value::from(input.u64()? as i64),
        4 => Value::from(input.u64()?),
        5 => Value::Number(
            Number::from_f64(f64::from_bits(input.u64()?))
                .ok_or_else(|| invalid("nonfinite number"))?,
        ),
        6 => Value::String(input.string()?),
        7 => {
            let n = input.length(1)?;
            let mut rows = Vec::new();
            for _ in 0..n {
                rows.push(decode(input, depth + 1)?);
            }
            Value::Array(rows)
        }
        8 => {
            let n = input.length(9)?;
            let mut fields = Map::new();
            for _ in 0..n {
                let key = input.string()?;
                if fields.keys().next_back().is_some_and(|last| last >= &key) {
                    return Err(invalid("unordered or duplicate key"));
                }
                fields.insert(key, decode(input, depth + 1)?);
            }
            Value::Object(fields)
        }
        _ => return Err(invalid("tag")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn exact(value: &Value) {
        let packed = PackedSnapshot::try_pack(value).unwrap();
        let decoded = packed.unpack().unwrap();
        assert_eq!(
            serde_json::to_vec(value).unwrap(),
            serde_json::to_vec(&decoded).unwrap()
        );
        assert_eq!(value, &decoded);
    }
    #[test]
    fn typed_numbers_and_unknown_fields_roundtrip_without_canonicalization() {
        let mut values = vec![
            json!(i64::MIN),
            json!(i64::MAX),
            json!(u64::MAX),
            json!(0),
            json!(0.0),
            json!(-0.0),
            json!(2.0),
            json!(f64::MIN_POSITIVE),
            json!(f64::MAX),
            json!(f64::from_bits(1)),
        ];
        let mut bits = 0xabcdef0123456789_u64;
        for _ in 0..4096 {
            bits = bits.wrapping_mul(6364136223846793005).wrapping_add(1);
            if let Some(n) = Number::from_f64(f64::from_bits(bits)) {
                values.push(Value::Number(n));
            }
        }
        exact(
            &json!({"unknown extension":{"☃\u{0}":[null,false,true,"水\n\"\\",[],{}]},"numbers":values}),
        );
        for v in [Value::Null, json!([]), json!({}), json!(""), json!(true)] {
            exact(&v);
        }
    }
    #[test]
    fn source_fixture_census_roundtrips_every_field_and_clone_shares_storage() {
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(
            include_bytes!("../tests/fixtures/world-forest-16-30.json.gz").as_slice(),
        )
        .read_to_end(&mut raw)
        .unwrap();
        let fixture: Value = serde_json::from_slice(&raw).unwrap();
        let rows = fixture["after"]["setting_history"]["snapshots"]
            .as_array()
            .unwrap();
        assert!(!rows.is_empty());
        for row in rows {
            exact(row);
            let packed = PackedSnapshot::try_pack(row).unwrap();
            let copy = packed.clone();
            assert!(Arc::ptr_eq(&packed.compressed, &copy.compressed));
            drop(packed);
            assert_eq!(copy.unpack().unwrap(), *row);
        }
    }
    fn block(raw: &[u8]) -> PackedSnapshot {
        let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
        gzip.write_all(raw).unwrap();
        let compressed = gzip.finish().unwrap();
        PackedSnapshot {
            compressed_sha: Sha256::digest(&compressed).into(),
            compressed: compressed.into(),
            raw_sha: Sha256::digest(raw).into(),
            raw_bytes: raw.len(),
        }
    }
    #[test]
    fn corrupted_bytes_sizes_checksums_and_concatenated_streams_are_rejected() {
        let good = PackedSnapshot::try_pack(&json!({"day":2.0,"new":[1,2,3]})).unwrap();
        for mode in 0..7 {
            let mut bad = good.clone();
            match mode {
                0 => bad.raw_sha[0] ^= 1,
                1 => bad.compressed_sha[0] ^= 1,
                2 => bad.raw_bytes += 1,
                3 => bad.raw_bytes -= 1,
                4 => bad.raw_bytes = usize::MAX,
                5 => {
                    let mut bytes = bad.compressed.to_vec();
                    bytes.pop();
                    bad.compressed_sha = Sha256::digest(&bytes).into();
                    bad.compressed = bytes.into();
                }
                _ => {
                    let bytes = [bad.compressed.as_ref(), bad.compressed.as_ref()].concat();
                    bad.compressed_sha = Sha256::digest(&bytes).into();
                    bad.compressed = bytes.into();
                }
            }
            assert!(bad.unpack().is_err(), "mode{mode}");
        }
        assert_eq!(good.unpack().unwrap()["day"], json!(2.0));
    }
    #[test]
    fn malformed_binary_never_uses_declared_lengths_as_allocation_authority() {
        let cases = [
            vec![99],
            vec![6, 255, 255, 255, 255, 255, 255, 255, 255],
            vec![7, 255, 255, 255, 255, 255, 255, 255, 255],
            vec![8, 255, 255, 255, 255, 255, 255, 255, 255],
            [vec![5], f64::INFINITY.to_bits().to_le_bytes().to_vec()].concat(),
            vec![6, 1, 0, 0, 0, 0, 0, 0, 0, 255],
            vec![0, 0],
        ];
        for bytes in cases {
            assert!(block(&[MAGIC.as_slice(), &bytes].concat())
                .unpack()
                .is_err());
        }
        // An object with two equal keys is rejected even with fresh checksums.
        let mut raw = MAGIC.to_vec();
        raw.push(8);
        raw.extend(2_u64.to_le_bytes());
        for _ in 0..2 {
            raw.extend(1_u64.to_le_bytes());
            raw.push(b'a');
            raw.push(0);
        }
        assert!(block(&raw).unpack().is_err());
    }
    #[test]
    fn oversized_and_deep_rows_fall_back_without_modifying_the_original() {
        let mut deep = json!("unchanged");
        for _ in 0..MAX_DEPTH + 2 {
            deep = json!([deep]);
        }
        assert!(PackedSnapshot::try_pack(&deep).is_none());
        let large = Value::String("x".repeat(MAX_BYTES));
        assert!(PackedSnapshot::try_pack(&large).is_none());
        assert_eq!(large.as_str().unwrap().len(), MAX_BYTES);
        exact(&json!({"after_fallback":-0.0}));
    }
    #[test]
    fn census_fact_receipts_check_actual_bytes_and_all_raw_metadata() {
        let original = PackedSnapshot::try_pack(&json!({"day":1,"value":-0.0})).unwrap();
        let (decoded, receipt) = original.unpack_verified().unwrap();
        assert_eq!(decoded, json!({"day":1,"value":-0.0}));
        assert!(original.matches_verified(&receipt));
        let mut changed = original.clone();
        changed.raw_sha[0] ^= 1;
        assert!(!changed.matches_verified(&receipt));
        assert!(changed.unpack().is_err());
        let mut changed = original.clone();
        changed.raw_bytes += 1;
        assert!(!changed.matches_verified(&receipt));
        assert!(changed.unpack().is_err());
        let mut changed = original.clone();
        changed.compressed_sha[0] ^= 1;
        assert!(!changed.matches_verified(&receipt));
        assert!(changed.unpack().is_err());
        let mut changed = original.clone();
        let last = changed.compressed.len() - 1;
        changed.compressed = changed.compressed.to_vec().into();
        assert!(changed.matches_verified(&receipt));
        Arc::get_mut(&mut changed.compressed).unwrap()[last] ^= 1;
        // A stale supplied checksum cannot hide changed immutable bytes.
        assert!(!changed.matches_verified(&receipt));
        assert!(changed.unpack().is_err());
        changed.compressed_sha = Sha256::digest(&changed.compressed).into();
        assert!(!changed.matches_verified(&receipt));
        assert!(changed.unpack().is_err());
        let other = PackedSnapshot::try_pack(&json!({"day":2,"value":-0.0})).unwrap();
        assert!(!other.matches_verified(&receipt));
    }

}
