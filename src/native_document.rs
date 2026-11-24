//! Owned native world with immutable cold census rows outside portable JSON.
//! The private inner Value is complete only together with its archive. Execute
//! core operations through with_world and serialize/clone the whole owner.
use crate::{snapshot_storage::{PackedSnapshot, VerifiedSnapshot}, util, Result};
use serde::{
    de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor},
    ser::{SerializeMap, SerializeSeq},
    Serialize, Serializer,
};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    fmt,
    io::{self, BufReader, Read},
    time::Instant,
    sync::Mutex,
};

// Fixed-size facts only: no decoded census or current-world authority.
struct CensusFacts {
    verified: VerifiedSnapshot,
    day: i64,
    day_number: f64,
    at_number: f64,
}
impl CensusFacts {
    fn from_verified(row: &Value, verified: VerifiedSnapshot) -> Option<Self> {
        // Unknown outer extensions keep the full existing path. This list is
        // the census shape emitted by history::sample and its delegated
        // residents::snapshot_fields, not a new validity rule.
        const FIELDS: &[&str] = &[
            "at", "day", "population", "settlements", "regions", "factions",
            "markets", "regional_sites", "regional_groups", "regional_roads",
            "regional_resources", "region_world", "clashes", "food_support_version",
            "institutions", "associations", "commerce", "politics",
        ];
        if !row.as_object()?.keys().all(|key| FIELDS.contains(&key.as_str()))
            || !crate::history::valid_snapshot(row, i64::MAX)
        {
            return None;
        }
        Some(Self { verified, day: util::i(&row["day"]),
            day_number: row["day"].as_f64()?, at_number: row["at"].as_f64()? })
    }
    fn valid_at(&self, now: i64) -> bool {
        // valid_snapshot is pure. Its only varying predicates are these two
        // upper bounds; finiteness, integrality, lower bounds, exact integer
        // day/at relation and all structural predicates were checked at MAX.
        // Keep the original f64 bound comparisons and exact integer day index.
        self.day_number <= (now / crate::DAY) as f64 && self.at_number <= now as f64
    }
}

enum Row {
    Plain(Value),
    Cold { value: PackedSnapshot, day: i64, facts: Mutex<Option<CensusFacts>> },
}
impl Clone for Row {
    fn clone(&self) -> Self {
        match self {
            Self::Plain(value) => Self::Plain(value.clone()),
            Self::Cold { value, day, .. } => Self::Cold {
                value: value.clone(), day: *day, facts: Mutex::new(None),
            },
        }
    }
}
impl Row {
    fn store(value: Value) -> Self {
        let _scope = crate::profiling::scope("history.cold_store");
        let day = util::i(&value["day"]);
        match PackedSnapshot::try_pack(&value) {
            Some(value) => Self::Cold { value, day, facts: Mutex::new(None) },
            None => Self::Plain(value),
        }
    }
    fn read(&self) -> Result<std::borrow::Cow<'_, Value>> {
        match self {
            Self::Plain(v) => Ok(std::borrow::Cow::Borrowed(v)),
            Self::Cold { value, .. } => {
                let _scope = crate::profiling::scope("history.cold_read");
                let _validation = crate::validation_profile::scope("native_history.decode");
                Ok(std::borrow::Cow::Owned(value.unpack()?))
            }
        }
    }
    fn census_validity(&self, now: i64) -> Result<(bool, i64)> {
        let Self::Cold { value, facts, .. } = self else {
            let row = self.read()?;
            return Ok((crate::history::valid_snapshot(&row, now), util::i(&row["day"])));
        };
        {
            // Keep the public owner Send + Sync. Poisoned optional metadata
            // cannot turn a readable row into authority or an execution panic.
            if let Ok(prior) = facts.lock() {
                if let Some(fact) = prior.as_ref() {
                    let _integrity = crate::validation_profile::scope("native_history.census_fact_integrity");
                    if value.matches_verified(&fact.verified) {
                        crate::validation_profile::counts(|| [("native_history.census_fact_reuses", 1)]);
                        return Ok((fact.valid_at(now), fact.day));
                    }
                }
            }
        }
        // A changed/unproved representation must use the original full read,
        // including its exact integrity errors. Never repair or trust it.
        if let Ok(mut prior) = facts.lock() { *prior = None; }
        let (row, verified) = {
            let _scope = crate::profiling::scope("history.cold_read");
            let _validation = crate::validation_profile::scope("native_history.decode");
            value.unpack_verified()?
        };
        let answer = (crate::history::valid_snapshot(&row, now), util::i(&row["day"]));
        if let Ok(mut prior) = facts.lock() { *prior = CensusFacts::from_verified(&row, verified); }
        Ok(answer)
    }
    fn day(&self) -> i64 {
        match self {
            Self::Plain(v) => util::i(&v["day"]),
            Self::Cold { day, .. } => *day,
        }
    }
}
#[derive(Default)]
struct Archive {
    rows: Vec<Row>,
    binding: Option<usize>,
    fault: Option<String>,
    root: Option<usize>,
    aid_proofs: crate::validation_reuse::ModelProofs,
}
impl Clone for Archive {
    fn clone(&self) -> Self {
        Self { rows: self.rows.clone(), binding: self.binding, fault: self.fault.clone(),
            root: self.root, aid_proofs: Default::default() }
    }
}
fn address(history: &Value) -> Option<usize> {
    history["snapshots"].as_array().map(|a| a.as_ptr() as usize)
}
impl Archive {
    fn reset_validation_facts(&mut self) {
        self.aid_proofs = Default::default();
        for row in &mut self.rows {
            if let Row::Cold { facts, .. } = row { *facts.get_mut().unwrap_or_else(|error| error.into_inner()) = None; }
        }
    }
    fn check(&self, history: &Value) -> Result<()> {
        if let Some(e) = &self.fault {
            return Err(e.clone());
        }
        if !self.rows.is_empty()
            && (address(history) != self.binding || util::array(&history["snapshots"]).len() != 1)
        {
            return Err("Native census owner binding changed".into());
        }
        Ok(())
    }
}
thread_local! {static ACTIVE:RefCell<Option<Archive>>=const{RefCell::new(None)};}
struct Activation<'a>(&'a mut Archive);
impl<'a> Activation<'a> {
    fn start(archive: &'a mut Archive) -> Result<Self> {
        ACTIVE.with(|cell| {
            let mut active = cell.borrow_mut();
            if active.is_some() {
                return Err("Native census execution is already active".into());
            }
            *active = Some(std::mem::take(archive));
            Ok(Self(archive))
        })
    }
}
impl Drop for Activation<'_> {
    fn drop(&mut self) {
        *self.0 = ACTIVE.with(|cell| cell.borrow_mut().take().unwrap_or_default());
        if std::thread::panicking() {
            self.0.reset_validation_facts();
            self.0.fault = Some("Native census execution panicked; reload required".into())
        }
    }
}
/// Complete native ownership. No native reference/validity flag is accepted from
/// JSON. Latest census stays plain; every cold read is independently verified.
pub struct NativeDocument {
    world: Box<Value>,
    archive: Archive,
}
impl Clone for NativeDocument {
    fn clone(&self) -> Self {
        let world = self.world.clone();
        let mut archive = self.archive.clone();
        if let Err(error) = self.archive.check(&self.world["setting_history"]) {
            archive.fault = Some(error);
        }
        archive.binding = address(&world["setting_history"]);
        Self { world, archive }
    }
}
impl NativeDocument {
    pub fn read_hashed(input: impl Read) -> Result<(Self, InputStats)> {
        let mut input = HashReader {
            input,
            hash: Sha256::new(),
            bytes: 0,
            read_seconds: 0.,
            digest_seconds: 0.,
        };
        let document = Self::read(&mut input)?;
        Ok((
            document,
            InputStats {
                bytes: input.bytes,
                sha256: format!("{:x}", input.hash.finalize()),
                read_seconds: input.read_seconds,
                digest_seconds: input.digest_seconds,
            },
        ))
    }
    pub fn read(input: impl Read) -> Result<Self> {
        let mut cold = Vec::new();
        let mut d =
            serde_json::Deserializer::from_reader(BufReader::with_capacity(256 * 1024, input));
        let mut world = Seed {
            mode: Mode::Root,
            cold: &mut cold,
        }
        .deserialize(&mut d)
        .map_err(|e| e.to_string())?;
        d.end().map_err(|e| e.to_string())?;
        util::canonicalize_in_place(&mut world);
        let binding = address(&world["setting_history"]);
        Ok(Self {
            world: Box::new(world),
            archive: Archive {
                rows: cold,
                binding,
                fault: None,
                root: None,
                aid_proofs: Default::default(),
            },
        })
    }
    /// Retain runtime number representations; file normalization belongs to read.
    pub fn from_value(mut world: Value) -> Self {
        let mut rows = Vec::new();
        if let Some(frames) = world
            .get_mut("setting_history")
            .and_then(|h| h.get_mut("snapshots"))
            .and_then(Value::as_array_mut)
        {
            let count = frames.len().saturating_sub(1);
            rows.extend(frames.drain(..count).map(Row::store));
        }
        let binding = address(&world["setting_history"]);
        Self {
            world: Box::new(world),
            archive: Archive {
                rows,
                binding,
                fault: None,
                root: None,
                aid_proofs: Default::default(),
            },
        }
    }
    /// Scope synchronous model/validation operations to this complete owner. Do
    /// not export or clone the inner Value; serialize/clone the document instead.
    /// Foreign history use fails closed. Nested execution is rejected.
    pub fn with_world<T>(&mut self, run: impl FnOnce(&mut Value) -> T) -> Result<T> {
        if let Err(error) = self.archive.check(&self.world["setting_history"]) {
            self.archive.reset_validation_facts();
            return Err(error);
        }
        self.archive.root = Some(self.world.as_ref() as *const Value as usize);
        let guard = Activation::start(&mut self.archive)?;
        let result = run(&mut self.world);
        drop(guard);
        if let Err(error) = self.archive.check(&self.world["setting_history"]) {
            self.archive.reset_validation_facts();
            self.archive.fault = Some(error.clone());
            return Err(error);
        }
        Ok(result)
    }
    pub fn storage_report(&self) -> Value {
        let cached = self.archive.rows.iter().filter(|row| {
            matches!(row, Row::Cold { facts, .. } if facts.lock().map_or(false, |slot| slot.is_some()))
        }).count();
        let census_facts = serde_json::json!({
            "cached_rows":cached,
            "fact_slot_bytes":std::mem::size_of::<Mutex<Option<CensusFacts>>>(),
            "row_vector_inline_bytes":self.archive.rows.capacity()*std::mem::size_of::<Row>(),
            "scope":"inline row-vector metadata including fact slots; excludes compressed/allocator overhead; no decoded census retained"});
        serde_json::json!({"retained_prior_rows":self.archive.rows.len(),"cold_rows":self.archive.rows.iter().filter(|r|matches!(r,Row::Cold{..})).count(),"compressed_bytes":self.archive.rows.iter().map(|r|match r{Row::Cold{value,..}=>value.compressed_bytes(),_=>0}).sum::<usize>(),"plain_fallback_rows":self.archive.rows.iter().filter(|r|matches!(r,Row::Plain(_))).count(),"scope":"compressed payload only; excludes metadata/current census/allocator overhead","aid_history_proofs":self.archive.aid_proofs.report(),"census_validation_facts":census_facts})
    }
}

pub struct InputStats {
    pub bytes: u64,
    pub sha256: String,
    pub read_seconds: f64,
    pub digest_seconds: f64,
}
struct HashReader<R> {
    input: R,
    hash: Sha256,
    bytes: u64,
    read_seconds: f64,
    digest_seconds: f64,
}
impl<R: Read> Read for HashReader<R> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let t = Instant::now();
        let result = self.input.read(bytes);
        self.read_seconds += t.elapsed().as_secs_f64();
        let n = result?;
        let t = Instant::now();
        self.hash.update(&bytes[..n]);
        self.digest_seconds += t.elapsed().as_secs_f64();
        self.bytes += n as u64;
        Ok(n)
    }
}

/// Serialize a borrowed root during its owner's execution. Other values (for
/// example a profile report) are ordinary JSON, never attached to this history.
pub struct Portable<'a>(&'a Value);
pub fn portable(value: &Value) -> Portable<'_> {
    Portable(value)
}
impl Serialize for Portable<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        ACTIVE.with(|cell| {
            let mut active = cell.borrow_mut();
            if let Some(a) = active
                .as_mut()
                .filter(|a| a.root == Some(self.0 as *const Value as usize))
            {
                let result = serialize_world(self.0, a, s);
                if let Err(error) = &result {
                    a.fault = Some(error.to_string());
                    a.reset_validation_facts();
                }
                result
            } else {
                self.0.serialize(s)
            }
        })
    }
}

#[derive(Clone, Copy)]
enum Mode {
    Root,
    History,
    Snapshots,
}
struct Seed<'a> {
    mode: Mode,
    cold: &'a mut Vec<Row>,
}
impl<'de> DeserializeSeed<'de> for Seed<'_> {
    type Value = Value;
    fn deserialize<D: de::Deserializer<'de>>(self, d: D) -> std::result::Result<Value, D::Error> {
        d.deserialize_any(self)
    }
}
impl<'de> Visitor<'de> for Seed<'_> {
    type Value = Value;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("JSON value")
    }
    fn visit_unit<E: de::Error>(self) -> std::result::Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_bool<E: de::Error>(self, v: bool) -> std::result::Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_i64<E: de::Error>(self, v: i64) -> std::result::Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_u64<E: de::Error>(self, v: u64) -> std::result::Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_f64<E: de::Error>(self, v: f64) -> std::result::Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_str<E: de::Error>(self, v: &str) -> std::result::Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_string<E: de::Error>(self, v: String) -> std::result::Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> std::result::Result<Value, A::Error> {
        let mut rows = Vec::new();
        while let Some(mut row) = a.next_element::<Value>()? {
            if matches!(self.mode, Mode::Snapshots) {
                util::canonicalize_in_place(&mut row);
                if let Some(previous) = rows.pop() {
                    self.cold.push(Row::store(previous));
                }
            }
            rows.push(row);
        }
        Ok(Value::Array(rows))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> std::result::Result<Value, A::Error> {
        let mut fields = Map::new();
        while let Some(key) = a.next_key::<String>()? {
            let mode = match (self.mode, key.as_str()) {
                (Mode::Root, "setting_history") => Some(Mode::History),
                (Mode::History, "snapshots") => Some(Mode::Snapshots),
                _ => None,
            };
            let value = if let Some(mode) = mode {
                // Value's duplicate-key rule is last-wins, including discarded histories.
                self.cold.clear();
                a.next_value_seed(Seed {
                    mode,
                    cold: self.cold,
                })?
            } else {
                a.next_value::<Value>()?
            };
            fields.insert(key, value);
        }
        Ok(Value::Object(fields))
    }
}
struct History<'a> {
    value: &'a Value,
    cold: &'a [Row],
}
struct Rows<'a> {
    value: &'a Value,
    cold: &'a [Row],
}

/// A synchronous immutable book read may borrow this owner's bounded static
/// history proofs. Pointer comparison is only an ownership/lifetime boundary;
/// each candidate proof still hashes actual payload, metadata and declarations.
/// Ordinary/foreign worlds fall back to their independent full reader. No book,
/// current-state certificate or caller validity flag enters this context.
pub(crate) fn with_aid_history_proofs<T, E>(world: &Value, read: impl FnOnce() -> std::result::Result<T, E>) -> std::result::Result<T, E> {
    if crate::validation_reuse::active() { return read(); }
    let mut proofs = ACTIVE.with(|cell| {
        let mut active = cell.borrow_mut(); let owner = active.as_mut()?;
        if owner.root != Some(world as *const Value as usize) || owner.check(&world["setting_history"]).is_err() { return None; }
        Some(std::mem::take(&mut owner.aid_proofs))
    });
    let Some(proofs) = proofs.as_mut() else { return read(); };
    // Release the native-owner RefCell borrow before validators read census.
    // On unwind the moved-out context is discarded and owner activation faults.
    let result = proofs.run(world, read);
    ACTIVE.with(|cell| {
        if let Some(owner) = cell.borrow_mut().as_mut() {
            if owner.root == Some(world as *const Value as usize) && owner.check(&world["setting_history"]).is_ok() {
                owner.aid_proofs = std::mem::take(proofs);
            }
        }
    });
    result
}

/// Reset mirrors the source's explicit replacement of missing/invalid history.
pub(crate) fn reset(world: &Value) -> Result<()> {
    ACTIVE.with(|cell| {
        if let Some(a) = cell.borrow_mut().as_mut() {
            if a.root != Some(world as *const Value as usize) {
                let error = "Foreign world cannot reset native census ownership".to_owned();
                a.fault = Some(error.clone());
                a.reset_validation_facts();
                return Err(error);
            }
            a.rows.clear();
            a.binding = None;
            a.reset_validation_facts();
        }
        Ok(())
    })
}
fn read_archive<T>(history: &Value, run: impl FnOnce(Option<&Archive>) -> Result<T>) -> Result<T> {
    ACTIVE.with(|cell| {
        let mut active = cell.borrow_mut();
        let result = (|| {
            if let Some(a) = active.as_ref() {
                a.check(history)?;
            }
            run(active.as_ref())
        })();
        if let Err(error) = &result {
            if let Some(a) = active.as_mut() {
                a.fault = Some(error.clone());
                a.reset_validation_facts();
            }
        }
        result
    })
}
pub(crate) fn census_len(history: &Value) -> Result<usize> {
    read_archive(history, |archive| {
        Ok(archive.map_or(0, |a| a.rows.len()) + util::array(&history["snapshots"]).len())
    })
}
pub(crate) fn valid_census(history: &Value, now: i64) -> Result<bool> {
    read_archive(history, |archive| {
        let mut previous = -1;
        if let Some(a) = archive {
            for row in &a.rows {
                let (valid, day) = row.census_validity(now)?;
                if !valid || day <= previous {
                    return Ok(false);
                }
                previous = day;
            }
        }
        // The mutable current census and ordinary Value path stay uncached.
        Ok(util::array(&history["snapshots"]).iter().all(|row| {
            let day = util::i(&row["day"]);
            let valid = crate::history::valid_snapshot(row, now) && day > previous;
            previous = day;
            valid
        }))
    })
}
/// Only the owner path handles this. Ordinary library worlds keep their original
/// implementation, providing a separate sampling/pruning reference.
pub(crate) fn append(history: &mut Value, row: &Value, day: i64) -> Option<Result<()>> {
    ACTIVE.with(|cell| {
        let mut active = cell.borrow_mut();
        let archive = active.as_mut()?;
        let result: Result<()> = (|| {
            archive.check(history)?;
            if !history["snapshots"].is_array() {
                history["snapshots"] = serde_json::json!([]);
            }
            let count = archive.rows.len() + util::array(&history["snapshots"]).len();
            if util::i(&history["last_sample_day"]) <= day || count == 0 {
                let frames = history["snapshots"].as_array_mut().unwrap();
                if frames.last().map(|r| util::i(&r["day"])) == Some(day) {
                    *frames.last_mut().unwrap() = row.clone();
                } else {
                    archive.rows.extend(frames.drain(..).map(Row::store));
                    frames.push(row.clone());
                }
                while archive.rows.len() + frames.len() > 512 {
                    let days: Vec<_> = archive
                        .rows
                        .iter()
                        .map(Row::day)
                        .chain(frames.iter().map(|r| util::i(&r["day"])))
                        .collect();
                    let mut remove = 1;
                    let mut span = i64::MAX;
                    for index in 1..days.len().saturating_sub(32) {
                        let candidate = days[index + 1] - days[index - 1];
                        if candidate < span {
                            span = candidate;
                            remove = index;
                        }
                    }
                    archive.rows.remove(remove);
                }
                history["last_sample_day"] = serde_json::json!(day);
            }
            archive.binding = address(history);
            Ok(())
        })();
        if let Err(error) = &result {
            archive.fault = Some(error.clone());
            archive.reset_validation_facts();
        }
        Some(result)
    })
}
impl Serialize for NativeDocument {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        serialize_world(&self.world, &self.archive, s)
    }
}
fn serialize_world<S: Serializer>(
    world: &Value,
    archive: &Archive,
    s: S,
) -> std::result::Result<S::Ok, S::Error> {
    archive
        .check(&world["setting_history"])
        .map_err(serde::ser::Error::custom)?;
    if archive.rows.is_empty() {
        return world.serialize(s);
    }
    let fields = world
        .as_object()
        .ok_or_else(|| serde::ser::Error::custom("foreign native world"))?;
    let mut out = s.serialize_map(Some(fields.len()))?;
    for (key, value) in fields {
        if key == "setting_history" {
            out.serialize_entry(
                key,
                &History {
                    value,
                    cold: &archive.rows,
                },
            )?
        } else {
            out.serialize_entry(key, value)?
        }
    }
    out.end()
}
impl Serialize for History<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let fields = self
            .value
            .as_object()
            .ok_or_else(|| serde::ser::Error::custom("foreign native history"))?;
        let mut out = s.serialize_map(Some(fields.len()))?;
        if !fields.contains_key("snapshots") {
            return Err(serde::ser::Error::custom("missing native snapshots"));
        }
        for (key, value) in fields {
            if key == "snapshots" {
                out.serialize_entry(
                    key,
                    &Rows {
                        value,
                        cold: self.cold,
                    },
                )?
            } else {
                out.serialize_entry(key, value)?
            }
        }
        out.end()
    }
}
impl Serialize for Rows<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let rows = self
            .value
            .as_array()
            .ok_or_else(|| serde::ser::Error::custom("foreign native snapshots"))?;
        if rows.len() != 1 {
            return Err(serde::ser::Error::custom("missing latest native census"));
        }
        let mut out = s.serialize_seq(Some(rows.len() + self.cold.len()))?;
        for row in self.cold {
            out.serialize_element(row.read().map_err(serde::ser::Error::custom)?.as_ref())?;
        }
        out.serialize_element(&rows[0])?;
        out.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    struct Chunked<'a> {
        raw: &'a [u8],
        n: usize,
    }
    impl Read for Chunked<'_> {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            let n = b.len().min(self.n);
            self.raw.read(&mut b[..n])
        }
    }
    fn parity(raw: &[u8]) {
        let mut plain: Value = serde_json::from_slice(raw).unwrap();
        util::canonicalize_in_place(&mut plain);
        for n in [1, 7, 1024] {
            let doc = NativeDocument::read(Chunked { raw, n }).unwrap();
            assert_eq!(
                serde_json::to_vec(&doc).unwrap(),
                serde_json::to_vec(&plain).unwrap()
            );
            assert_eq!(
                serde_json::to_vec(&doc.clone()).unwrap(),
                serde_json::to_vec(&plain).unwrap()
            );
            if !doc.archive.rows.is_empty() {
                assert_eq!(
                    doc.world["setting_history"]["snapshots"]
                        .as_array()
                        .unwrap()
                        .last(),
                    plain["setting_history"]["snapshots"]
                        .as_array()
                        .unwrap()
                        .last()
                );
            }
        }
    }
    #[test]
    fn input_declared_references_are_ordinary_data_and_extensions_survive() {
        parity(br#"{"setting_history":{"snapshots":[{"day":0,"native_reference":17,"future":[-0.0,2.0,1.25]},{"day":1}]},"seed":4.0}"#);
        for value in [
            Value::Null,
            json!({}),
            json!([]),
            json!("x"),
            json!({"setting_history":{"snapshots":null}}),
            json!({"setting_history":{"snapshots":[null,42,"text",{},[]]}}),
        ] {
            parity(&serde_json::to_vec(&value).unwrap())
        }
    }
    #[test]
    fn duplicate_histories_and_snapshot_fields_follow_original_last_wins() {
        for raw in [
            r#"{"setting_history":{"snapshots":[1,2]},"setting_history":{"snapshots":[3,4,5]}}"#,
            r#"{"setting_history":{"snapshots":[1,2],"snapshots":42}}"#,
            r#"{"setting_history":{"snapshots":[1,2]},"setting_history":null}"#,
            r#"{"setting_history":{"snapshots":[1,2],"snapshots":[3,4]}}"#,
        ] {
            parity(raw.as_bytes())
        }
    }
    #[test]
    fn source_worlds_roundtrip_and_loader_does_not_prune_or_validate() {
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(
            include_bytes!("../tests/fixtures/world-forest-16-30.json.gz").as_slice(),
        )
        .read_to_end(&mut raw)
        .unwrap();
        let fixture: Value = serde_json::from_slice(&raw).unwrap();
        for key in ["before", "after"] {
            parity(&serde_json::to_vec(&fixture[key]).unwrap())
        }
        parity(&serde_json::to_vec(&json!({"setting_history":{"snapshots":(0..514).map(|day|json!({"day":day,"unknown":true})).collect::<Vec<_>>()}})).unwrap());
    }
    #[test]
    fn failed_parse_leaves_no_context_and_replaced_owned_history_cannot_export() {
        assert!(NativeDocument::read(
            br#"{"setting_history":{"snapshots":[1,2]}} trailing"#.as_slice()
        )
        .is_err());
        let mut doc =
            NativeDocument::read(br#"{"setting_history":{"snapshots":[1,2]}}"#.as_slice()).unwrap();
        doc.world["setting_history"] = json!({});
        assert!(serde_json::to_vec(&doc).is_err());
        parity(br#"{"ok":true}"#);
    }

    fn fixture() -> Value {
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(
            include_bytes!("../tests/fixtures/world-forest-16-30.json.gz").as_slice(),
        )
        .read_to_end(&mut raw)
        .unwrap();
        serde_json::from_slice::<Value>(&raw).unwrap()["after"].clone()
    }
    fn bytes(value: &impl Serialize) -> Vec<u8> {
        serde_json::to_vec(value).unwrap()
    }
    #[test]
    fn complete_model_jobs_and_uncached_validation_match_plain_worlds_and_reload() {
        let mut plain = fixture();
        crate::scheduler::initialize(&mut plain).unwrap();
        let mut doc = NativeDocument::from_value(plain.clone());
        assert_eq!(
            doc.with_world(|w| crate::scheduler::validate(w)).unwrap(),
            crate::scheduler::validate(&plain)
        );
        for day in 0..4 {
            let expected = crate::scheduler::process_day(&mut plain).unwrap();
            let actual = doc
                .with_world(crate::scheduler::process_day)
                .unwrap()
                .unwrap();
            assert_eq!(bytes(&actual), bytes(&expected));
            assert_eq!(bytes(&doc), bytes(&plain));
            assert_eq!(
                doc.with_world(|w| crate::scheduler::validate(w)).unwrap(),
                crate::scheduler::validate(&plain)
            );
            assert_eq!(
                doc.world["setting_history"]["snapshots"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
            if day == 1 {
                let saved = bytes(&doc);
                doc = NativeDocument::read(saved.as_slice()).unwrap();
                plain = serde_json::from_slice(&saved).unwrap();
                util::canonicalize_in_place(&mut plain);
            }
        }
    }
    #[test]
    fn foreign_histories_nested_execution_errors_and_panics_cannot_inherit_rows() {
        let raw = bytes(&fixture());
        let mut doc = NativeDocument::read(raw.as_slice()).unwrap();
        let mut other = doc.clone();
        doc.with_world(|w| {
            assert!(other.with_world(|_| ()).is_err());
            assert!(crate::history::validate(&w["setting_history"], 30 * crate::DAY).is_empty());
        })
        .unwrap();
        assert_eq!(bytes(&doc), bytes(&other));
        let foreign = other.world["setting_history"].clone();
        assert!(doc
            .with_world(|_| crate::history::validate(&foreign, 30 * crate::DAY))
            .is_err());
        assert!(serde_json::to_vec(&doc).is_err());
        assert!(other
            .with_world(|w| crate::history::validate(&w["setting_history"], 30 * crate::DAY))
            .unwrap()
            .is_empty());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = other.with_world(|_| panic!("test unwind"));
        }));
        assert!(result.is_err());
        assert!(other.with_world(|_| ()).is_err());
        let mut fresh = NativeDocument::read(raw.as_slice()).unwrap();
        let expected = bytes(&fresh);
        assert!(fresh
            .with_world(|w| crate::history::validate(&w["setting_history"], 30 * crate::DAY))
            .unwrap()
            .is_empty());
        let refused: std::result::Result<(), &str> = fresh
            .with_world(|_| Err("ordinary action refusal"))
            .unwrap();
        assert!(refused.is_err());
        assert!(
            bytes(&fresh) == expected,
            "ordinary refusal changed the document"
        );
    }
    #[test]
    fn exact_source_pruning_same_day_replacement_and_runtime_floats_survive() {
        let mut plain = fixture();
        // Isolated sampling calendar, not a full-world long-run acceptance.
        plain["setting_history"]["snapshots"] = Value::Array(
            (0..512)
                .map(|day| serde_json::json!({"day":day,"unknown":2.0}))
                .collect(),
        );
        plain["setting_history"]["last_sample_day"] = serde_json::json!(511);
        let mut doc = NativeDocument::from_value(plain.clone());
        for day in [512, 512, 513, 520, 519] {
            plain["regional_graph"]["simulation_day"] = serde_json::json!(day);
            doc.with_world(|w| w["regional_graph"]["simulation_day"] = serde_json::json!(day))
                .unwrap();
            let a = crate::history::sample(&mut plain, day);
            let b = doc.with_world(|w| crate::history::sample(w, day)).unwrap();
            assert_eq!(bytes(&a), bytes(&b));
            assert_eq!(bytes(&doc), bytes(&plain));
        }
    }
    #[test]
    fn validation_error_order_and_complete_envelope_length_match_plain() {
        let base = fixture();
        for mode in ["length", "cold row", "future", "event", "header"] {
            let mut plain = base.clone();
            match mode {
                "length" => {
                    plain["setting_history"]["snapshots"] = serde_json::json!((0..513)
                        .map(|day| serde_json::json!({"day":day}))
                        .collect::<Vec<_>>())
                }
                "cold row" => {
                    plain["setting_history"]["snapshots"][0]["population"] = serde_json::json!(-1)
                }
                "future" => {
                    plain["setting_history"]["snapshots"][0]["at"] =
                        serde_json::json!(40 * crate::DAY)
                }
                "event" => {
                    plain["setting_history"]["events"] = serde_json::json!([null]);
                    plain["setting_history"]["snapshots"][0] = Value::Null;
                }
                _ => plain["setting_history"]["version"] = serde_json::json!(99),
            }
            let expected = crate::history::validate(&plain["setting_history"], 30 * crate::DAY);
            assert!(!expected.is_empty(), "{mode}");
            let mut doc = NativeDocument::from_value(plain);
            assert_eq!(
                doc.with_world(|w| crate::history::validate(
                    &w["setting_history"],
                    30 * crate::DAY
                ))
                .unwrap(),
                expected,
                "{mode}"
            );
        }
    }
    #[test]
    fn scoped_exports_hashes_and_partial_job_checkpoints_preserve_the_entire_world() {
        let mut plain = fixture();
        util::canonicalize_in_place(&mut plain);
        crate::scheduler::initialize(&mut plain).unwrap();
        let raw = bytes(&plain);
        let (mut doc, stats) = NativeDocument::read_hashed(raw.as_slice()).unwrap();
        assert_eq!(stats.bytes, raw.len() as u64);
        assert_eq!(stats.sha256, crate::codec::digest(&raw));
        for job in 0..20 {
            let expected = crate::scheduler::process_job(&mut plain).unwrap();
            let actual = doc
                .with_world(crate::scheduler::process_job)
                .unwrap()
                .unwrap();
            assert!(bytes(&actual) == bytes(&expected), "job{job} observation");
            let saved = doc.with_world(|w| bytes(&portable(w))).unwrap();
            assert!(
                saved == bytes(&plain),
                "job{job} portable root omitted history"
            );
            assert!(
                saved == bytes(&doc),
                "job{job} active/inactive serialization differs"
            );
            let expected = crate::scheduler::validate_checkpoint(&mut plain);
            let actual = doc
                .with_world(crate::scheduler::validate_checkpoint)
                .unwrap();
            assert_eq!(actual, expected, "job{job} checkpoint validation");
            if job == 7 {
                doc = NativeDocument::read(saved.as_slice()).unwrap();
                plain = serde_json::from_slice(&saved).unwrap();
                util::canonicalize_in_place(&mut plain);
            }
        }
    }
    #[test]
    fn corrupted_cold_data_fails_closed_and_other_threads_have_independent_owners() {
        let raw = bytes(&fixture());
        let mut doc = NativeDocument::read(raw.as_slice()).unwrap();
        if let Row::Cold { value, .. } = &mut doc.archive.rows[0] {
            value.corrupt_for_test()
        } else {
            panic!("source census must be packed")
        }
        assert!(doc
            .with_world(|w| crate::history::validate(&w["setting_history"], 30 * crate::DAY))
            .is_err());
        assert!(serde_json::to_vec(&doc).is_err());
        let mut fresh = NativeDocument::read(raw.as_slice()).unwrap();
        let mut other = fresh.clone();
        let expected = bytes(&fresh);
        fresh
            .with_world(|_| {
                let actual = std::thread::spawn(move || {
                    assert!(other
                        .with_world(|w| crate::history::validate(
                            &w["setting_history"],
                            30 * crate::DAY
                        ))
                        .unwrap()
                        .is_empty());
                    bytes(&other)
                })
                .join()
                .unwrap();
                assert!(actual == expected);
            })
            .unwrap();
    }
    #[test]
    fn latest_plain_census_remains_authoritative_for_group_retirement() {
        let groups:Vec<_>=(0..512).map(|n|serde_json::json!({"id":format!("g{n}"),"kind":"scout","status":"dissolved","population":0,"provisions":0,"last_step_day":n})).collect();
        let census: Map<String, Value> = (0..512)
            .map(|n| {
                (
                    format!("g{n}"),
                    serde_json::json!({"status":"dissolved","population":0}),
                )
            })
            .collect();
        let mut world = serde_json::json!({"regional_graph":{"groups":groups},"setting_history":{"snapshots":[{"day":0,"regional_groups":{}},{"day":1,"regional_groups":census}]}});
        let mut doc = NativeDocument::from_value(world.clone());
        for changed in [false, true] {
            if changed {
                world["setting_history"]["snapshots"][1]["regional_groups"]["g0"]["population"] =
                    serde_json::json!(1);
                doc.with_world(|w| {
                    w["setting_history"]["snapshots"][0]["regional_groups"]["g0"]["population"] =
                        serde_json::json!(1)
                })
                .unwrap();
            }
            let expected = crate::conflict::bandit_scouting::retirable_group_ids(
                &world["regional_graph"],
                &world["setting_history"],
            );
            assert_eq!(expected.len(), 64);
            let actual = doc
                .with_world(|w| {
                    crate::conflict::bandit_scouting::retirable_group_ids(
                        &w["regional_graph"],
                        &w["setting_history"],
                    )
                })
                .unwrap();
            assert_eq!(actual, expected);
        }
    }
    #[test]
    fn foreign_reset_preserves_owned_rows_and_explicit_owned_reset_matches_source() {
        let mut plain = fixture();
        let mut doc = NativeDocument::from_value(plain.clone());
        let rows = doc.archive.rows.len();
        let mut foreign = serde_json::json!({"regional_graph":{"world":"foreign"},"society":{}});
        assert!(doc
            .with_world(|_| crate::history::record(
                &mut foreign,
                "test",
                "reset",
                "nobody",
                Value::Null,
                30,
                "",
                serde_json::json!([])
            ))
            .is_err());
        assert_eq!(doc.archive.rows.len(), rows);
        let mut doc = NativeDocument::from_value(plain.clone());
        plain["setting_history"] = Value::Null;
        let expected = crate::history::record(
            &mut plain,
            "test",
            "reset",
            "nobody",
            Value::Null,
            30,
            "",
            serde_json::json!([]),
        );
        let actual = doc
            .with_world(|w| {
                w["setting_history"] = Value::Null;
                crate::history::record(
                    w,
                    "test",
                    "reset",
                    "nobody",
                    Value::Null,
                    30,
                    "",
                    serde_json::json!([]),
                )
            })
            .unwrap();
        assert_eq!(actual, expected);
        assert!(bytes(&doc) == bytes(&plain));
    }
    #[test]
    fn cloning_cannot_repair_an_invalid_owner_binding() {
        let mut doc = NativeDocument::from_value(fixture());
        assert!(doc
            .with_world(|world| world["setting_history"] = serde_json::json!({"snapshots":[{}]}))
            .is_err());
        assert!(serde_json::to_vec(&doc.clone()).is_err());
        let mut doc = NativeDocument::from_value(fixture());
        // Also reject an inconsistent owner created inside this private test,
        // without relying on a prior guarded operation to have set its fault.
        doc.world["setting_history"] = serde_json::json!({"snapshots":[{}]});
        assert!(serde_json::to_vec(&doc.clone()).is_err());
    }
    #[test]
    fn oversized_valid_census_uses_plain_fallback_without_losing_data_or_validity() {
        let mut history = crate::history::empty("fallback");
        let mut rows:Vec<_>=(0..=1).map(|day|serde_json::json!({"day":day,"at":day*crate::DAY,"population":0,"settlements":{},"regions":{},"factions":{}})).collect();
        rows[0]["unknown_extension"] = Value::String("x".repeat(64 * 1024 * 1024));
        history["snapshots"] = Value::Array(rows);
        history["last_sample_day"] = Value::from(1);
        let expected_errors = crate::history::validate(&history, crate::DAY);
        assert!(expected_errors.is_empty());
        let world = serde_json::json!({"setting_history":history});
        let expected = crate::codec::digest(&bytes(&world));
        let mut doc = NativeDocument::from_value(world);
        assert_eq!(doc.storage_report()["plain_fallback_rows"], 1);
        assert_eq!(doc.storage_report()["cold_rows"], 0);
        assert_eq!(
            doc.with_world(|w| crate::history::validate(&w["setting_history"], crate::DAY))
                .unwrap(),
            expected_errors
        );
        assert_eq!(crate::codec::digest(&bytes(&doc)), expected);
    }
    fn fact_snapshot(day: Value, at: Value) -> Value {
        json!({"day":day,"at":at,"population":4.0,
            "settlements":{},"regions":{},"factions":{},"regional_groups":{}})
    }
    #[test]
    fn production_census_rows_reuse_verified_facts_with_politics_and_keep_native_jobs_exact() {
        let options = json!({
            "seed":42,"scope":"region","width":8,"height":8,"width-km":512,
            "biome":"forest","initialization":"settlers","settler-parties":16,
            "arrival-layout":"clustered","food-support":"catchment",
            "founding-households":"varied_v1","founding-spacing":"local_claims_v1",
            "founding-communities":"cofounding_v4","frontier-farming":"household_v1",
            "household-planning":"food_work_v1","recovery-planning":"recovery_planning_v1",
            "recovery-danger-scale":16,"food-aid":"household_food_aid_v1",
            "food-aid-offered-meals":1,"food-aid-retained-meals":2,"food-aid-offer-days":1
        });
        let mut plain = crate::geography::generate(&options).unwrap();
        crate::scheduler::initialize(&mut plain).unwrap();
        crate::history::sample(&mut plain, 0);
        for _ in 0..3 { crate::scheduler::process_day(&mut plain).unwrap(); }
        let frames = util::array(&plain["setting_history"]["snapshots"]);
        assert!(frames.len() >= 4);
        assert!(frames.iter().all(|row| row["politics"].is_object()));
        let expected = crate::scheduler::validate_checkpoint(&mut plain);
        assert!(expected.is_empty(), "{expected:?}");
        let mut doc = NativeDocument::from_value(plain.clone());
        let before = bytes(&doc);
        assert_eq!(doc.with_world(crate::scheduler::validate_checkpoint).unwrap(), expected);
        let storage = doc.storage_report();
        let prior = storage["retained_prior_rows"].as_u64().unwrap();
        assert!(prior >= 3);
        assert_eq!(storage["census_validation_facts"]["cached_rows"], prior,
            "actual history::sample/residents::snapshot_fields rows must be eligible");
        let mut validation = crate::validation_profile::Report::new(true);
        let actual = validation.measure(crate::validation_profile::Phase::Initial,
            || doc.with_world(crate::scheduler::validate_checkpoint)).unwrap().unwrap();
        assert_eq!(actual, expected);
        let measured = validation.finish();
        let phase = &measured["phases"]["initial"];
        assert!(phase["counters"]["native_history.census_fact_reuses"].as_u64().unwrap_or(0) >= prior);
        assert_eq!(phase["components"]["native_history.decode"]["calls"].as_u64().unwrap_or(0), 0);
        assert_eq!(bytes(&doc), before);
        let expected_jobs = crate::scheduler::process_day(&mut plain).unwrap();
        let actual_jobs = doc.with_world(crate::scheduler::process_day).unwrap().unwrap();
        assert_eq!(bytes(&actual_jobs), bytes(&expected_jobs));
        assert_eq!(bytes(&doc), bytes(&plain));
        assert_eq!(doc.with_world(crate::scheduler::validate_checkpoint).unwrap(),
            crate::scheduler::validate_checkpoint(&mut plain));
    }
    #[test]
    fn census_facts_preserve_time_bounds_numbers_and_full_read_integrity() {
        fn send_sync<T: Send + Sync>() {}
        send_sync::<NativeDocument>();
        let snapshots = [
            fact_snapshot(json!(-0.0), json!(-0.0)),
            fact_snapshot(json!(1.0), json!(crate::DAY as f64)),
            fact_snapshot(json!(100), json!(100 * crate::DAY)),
            fact_snapshot(json!(i64::MAX / crate::DAY), json!(i64::MAX)),
            fact_snapshot(json!(i64::MAX / crate::DAY), json!((i64::MAX as u64) + 1)),
        ];
        let profile = crate::profiling::Session::start().unwrap();
        let mut stored = Vec::new();
        for snapshot in &snapshots {
            let row = Row::store(snapshot.clone());
            for now in [i64::MAX, -1, 0, crate::DAY - 1, crate::DAY, 100 * crate::DAY, i64::MAX - 1] {
                assert_eq!(row.census_validity(now).unwrap(),
                    (crate::history::valid_snapshot(snapshot, now), util::i(&snapshot["day"])));
            }
            assert!(matches!(&row, Row::Cold { facts, .. } if facts.lock().map_or(false, |slot| slot.is_some())));
            stored.push(row);
        }
        let report = profile.finish();
        assert_eq!(report["components"]["history.cold_read"]["calls"], snapshots.len());
        for (row, original) in stored.iter().zip(&snapshots) {
            assert_eq!(serde_json::to_vec(row.read().unwrap().as_ref()).unwrap(),
                serde_json::to_vec(original).unwrap());
            let cloned = row.clone();
            assert!(matches!(&cloned, Row::Cold { facts, .. } if facts.lock().map_or(false, |slot| slot.is_none())));
            assert_eq!(cloned.census_validity(i64::MAX).unwrap().0,
                crate::history::valid_snapshot(original, i64::MAX));
        }
        // Cache metadata is fixed-size and never retains a decoded Value.
        assert!(std::mem::size_of::<CensusFacts>() <= 128);
    }
    #[test]
    fn census_facts_unknown_extensions_plain_rows_and_changed_payload_keep_fallback() {
        let mut snapshot = fact_snapshot(json!(1), json!(crate::DAY));
        snapshot["future"] = json!({"payload":[-0.0,2.0]});
        let row = Row::store(snapshot.clone());
        let profile = crate::profiling::Session::start().unwrap();
        assert!(row.census_validity(crate::DAY).unwrap().0);
        assert!(row.census_validity(crate::DAY).unwrap().0);
        assert!(matches!(&row, Row::Cold { facts, .. } if facts.lock().map_or(false, |slot| slot.is_none())));
        let plain = Row::Plain(snapshot.clone());
        assert!(plain.census_validity(crate::DAY).unwrap().0);
        assert_eq!(profile.finish()["components"]["history.cold_read"]["calls"],2);
        assert_eq!(row.read().unwrap().as_ref(), &snapshot);
        let poisoned = Row::store(fact_snapshot(json!(1), json!(crate::DAY)));
        assert!(poisoned.census_validity(crate::DAY).unwrap().0);
        if let Row::Cold { facts, .. } = &poisoned {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _held = facts.lock().unwrap();
                panic!("deliberately poison optional facts");
            }));
            assert!(result.is_err());
            assert!(facts.lock().is_err());
        }
        assert!(poisoned.census_validity(crate::DAY).unwrap().0);
        assert!(!poisoned.census_validity(crate::DAY - 1).unwrap().0);
        let mut row = Row::store(fact_snapshot(json!(1), json!(crate::DAY)));
        assert!(row.census_validity(crate::DAY).unwrap().0);
        if let Row::Cold { value, .. } = &mut row { value.corrupt_for_test(); }
        let expected = row.read().unwrap_err();
        assert_eq!(row.census_validity(crate::DAY).unwrap_err(), expected);
        assert!(matches!(&row, Row::Cold { facts, .. } if facts.lock().map_or(false, |slot| slot.is_none())));
    }
    #[test]
    fn warm_native_census_facts_keep_order_current_row_and_owner_checks() {
        let mut history = crate::history::empty("fact-world");
        history["last_sample_day"] = json!(2);
        history["snapshots"] = json!([
            fact_snapshot(json!(0.0),json!(0.0)),
            fact_snapshot(json!(1),json!(crate::DAY)),
            fact_snapshot(json!(2),json!(2*crate::DAY))]);
        let mut plain = json!({"setting_history":history});
        let mut doc = NativeDocument::from_value(plain.clone());
        assert!(doc.with_world(|w| crate::history::validate(&w["setting_history"],2*crate::DAY)).unwrap().is_empty());
        assert!(doc.archive.rows.iter().all(|r| matches!(r,Row::Cold{facts,..}if facts.lock().map_or(false, |slot| slot.is_some()))));
        doc.archive.rows.swap(0,1);
        plain["setting_history"]["snapshots"].as_array_mut().unwrap().swap(0,1);
        let before = serde_json::to_vec(&doc).unwrap();
        assert_eq!(doc.with_world(|w|crate::history::validate(&w["setting_history"],2*crate::DAY)).unwrap(),
            crate::history::validate(&plain["setting_history"],2*crate::DAY));
        assert_eq!(serde_json::to_vec(&doc).unwrap(),before);
        doc.archive.rows.swap(0,1);
        plain["setting_history"]["snapshots"].as_array_mut().unwrap().swap(0,1);
        doc.with_world(|w|w["setting_history"]["snapshots"][0]["population"]=json!(-1)).unwrap();
        plain["setting_history"]["snapshots"][2]["population"] = json!(-1);
        let actual = doc.with_world(|w|crate::history::validate(&w["setting_history"],2*crate::DAY)).unwrap();
        assert!(!actual.is_empty());
        assert_eq!(actual,crate::history::validate(&plain["setting_history"],2*crate::DAY));
        assert_eq!(serde_json::to_vec(&doc).unwrap(),serde_json::to_vec(&plain).unwrap());
        let clone = doc.clone();
        assert!(clone.archive.rows.iter().all(|r|matches!(r,Row::Cold{facts,..}if facts.lock().map_or(false, |slot| slot.is_none()))));
        let reloaded = NativeDocument::read(serde_json::to_vec(&doc).unwrap().as_slice()).unwrap();
        assert!(reloaded.archive.rows.iter().all(|r|matches!(r,Row::Cold{facts,..}if facts.lock().map_or(false, |slot| slot.is_none()))));
        let foreign = plain["setting_history"].clone();
        assert!(doc.with_world(|_|crate::history::validate(&foreign,2*crate::DAY)).is_err());
        assert!(doc.with_world(|_|()).is_err());
        assert!(doc.archive.rows.iter().all(|r|matches!(r,Row::Cold{facts,..}if facts.lock().map_or(false, |slot| slot.is_none()))));
        plain["setting_history"]["snapshots"][2]["population"] = json!(4);
        let mut unwound = NativeDocument::from_value(plain);
        assert!(unwound.with_world(|w|crate::history::validate(&w["setting_history"],2*crate::DAY)).unwrap().is_empty());
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = unwound.with_world(|_| panic!("deliberate owner unwind"));
        }));
        assert!(panic.is_err());
        assert!(unwound.archive.rows.iter().all(|r|matches!(r,Row::Cold{facts,..}if facts.lock().map_or(false, |slot| slot.is_none()))));
        assert!(unwound.with_world(|_|()).is_err());
    }

}
