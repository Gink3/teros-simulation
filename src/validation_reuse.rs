//! Execution-local proofs for immutable sealed history. Never serialized or used
//! outside synchronous validation/book reads; ordinary validators perform full checks.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{cell::RefCell, collections::BTreeMap, io::Write, sync::Arc};

const LIMIT: usize = 4096;
const SAFE: i64 = 9_007_199_254_740_991;
type Key = [u8; 32];
#[derive(Clone, Copy)]
pub(crate) struct EventHeader {
    pub id: i64,
    pub at: i64,
}
#[derive(Clone, Copy)]
pub(crate) struct ReplayHeader {
    pub day: i64,
    pub at: i64,
    pub cursor: i64,
    pub base: i64,
    pub keyframe: bool,
}
#[derive(Default)]
struct Cache {
    events: BTreeMap<Key, EventProof>,
    replay: BTreeMap<Key, Arc<[ReplayHeader]>>,
    peak_header_bytes: usize,
    header_bytes: usize,
}
struct EventProof {
    headers: Arc<[EventHeader]>,
    // Computed by chronicle validation after checking every actual decoded row.
    // Never supplied by JSON, a model caller or an archive index.
    aid_free: bool,
}
impl Cache {
    fn header_bytes(&self) -> usize {
        self.header_bytes
    }
    fn observe_size(&mut self, added: usize) {
        self.header_bytes += added;
        self.peak_header_bytes = self.peak_header_bytes.max(self.header_bytes);
    }
}
thread_local! { static ACTIVE: RefCell<Option<Cache>> = const { RefCell::new(None) }; }
struct Activation;
impl Activation {
    fn start(cache: &mut Cache) -> crate::Result<Self> {
        ACTIVE.with(|cell| {
            let mut active = cell.borrow_mut();
            if active.is_some() {
                return Err("History validation reuse is already active".into());
            }
            *active = Some(std::mem::take(cache));
            Ok(Self)
        })
    }
    fn finish(self) -> Cache {
        ACTIVE.with(|cell| cell.borrow_mut().take().unwrap_or_default())
    }
}
impl Drop for Activation {
    fn drop(&mut self) {
        ACTIVE.with(|cell| *cell.borrow_mut() = None);
    }
}

/// Private native-owner context for entered aid-book reads. Only sealed static
/// meaning is retained. Fresh time/index/envelope, current book/account/counter
/// and actual action authority checks still execute on every read.
#[derive(Default)]
pub(crate) struct ModelProofs {
    cache: Cache,
    binding: Option<(Key, Key)>,
}
pub(crate) fn active() -> bool { ACTIVE.with(|c| c.borrow().is_some()) }
impl ModelProofs {
    pub(crate) fn run<T, E>(&mut self, world: &Value, read: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        if active() { return read(); }
        let binding = (
            Sha256::digest(crate::util::s(&world["regional_graph"]["world"]).as_bytes()).into(),
            Sha256::digest(crate::util::s(&world["setting_history"]["world"]).as_bytes()).into(),
        );
        if self.binding.as_ref() != Some(&binding) {
            self.cache = Cache::default();
            self.binding = Some(binding);
        }
        let Ok(activation) = Activation::start(&mut self.cache) else { return read(); };
        let result = read();
        let cache = activation.finish();
        if result.is_ok() { self.cache = cache; }
        else { self.cache = Cache::default(); self.binding = None; }
        result
    }
    pub(crate) fn report(&self) -> Value {
        json!({"event_blocks":self.cache.events.len(),"replay_blocks":self.cache.replay.len(),
            "aid_free_blocks":self.cache.events.values().filter(|p|p.aid_free).count(),
            "header_bytes":self.cache.header_bytes(),"peak_header_bytes":self.cache.peak_header_bytes,
            "block_limit_per_kind":LIMIT,"memory_scope":"header payload only; excludes map/Arc/proof metadata/allocator overhead"})
    }
}

/// One advance owns this context. `initial` MUST be used after loading/replacing
/// a world; it discards all earlier proofs. A different object or world ID also
/// resets proofs. Model execution takes place with the cache inactive.
#[derive(Default)]
pub struct Validator {
    cache: Cache,
    binding: Option<(usize, Key, Key)>,
}
impl Validator {
    pub fn initial(&mut self, world: &mut Value) -> crate::Result<Vec<String>> {
        self.cache = Cache::default();
        self.binding = None;
        self.check(world)
    }
    pub fn checkpoint(&mut self, world: &mut Value) -> crate::Result<Vec<String>> {
        self.check(world)
    }
    fn bind(&mut self, world: &Value) {
        let binding = (
            world as *const Value as usize,
            Sha256::digest(crate::util::s(&world["regional_graph"]["world"]).as_bytes()).into(),
            Sha256::digest(crate::util::s(&world["setting_history"]["world"]).as_bytes()).into(),
        );
        if self.binding.as_ref() != Some(&binding) {
            self.cache = Cache::default();
            self.binding = Some(binding);
        }
    }
    fn check(&mut self, world: &mut Value) -> crate::Result<Vec<String>> {
        self.bind(world);
        let activation = Activation::start(&mut self.cache)?;
        let errors = crate::scheduler::validate_checkpoint(world);
        self.complete(activation, &errors);
        Ok(errors)
    }
    pub fn validate(&mut self, world: &Value) -> crate::Result<Vec<String>> {
        self.bind(world);
        let activation = Activation::start(&mut self.cache)?;
        let errors = crate::scheduler::validate(world);
        self.complete(activation, &errors);
        Ok(errors)
    }
    fn complete(&mut self, activation: Activation, errors: &[String]) {
        let cache = activation.finish();
        // A failure anywhere in the world invalidates all proofs, including
        // blocks examined successfully before/after the failing component.
        self.cache = if errors.is_empty() {
            cache
        } else {
            Cache::default()
        };
    }
    pub fn report(&self) -> Value {
        json!({"event_blocks":self.cache.events.len(),"replay_blocks":self.cache.replay.len(),
            "header_bytes":self.cache.header_bytes(),"peak_header_bytes":self.cache.peak_header_bytes,
            "block_limit_per_kind":LIMIT,"memory_scope":"header payload only; excludes map/Arc allocator overhead"})
    }
}

struct HashWriter(Sha256);
impl Write for HashWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
/// Hash actual metadata AND encoded payload, not an input-declared checksum.
/// Unusual extensions/types fall back to the existing validator unchanged. This
/// bounds hashing depth and avoids allocating a second encoded/decoded block.
pub(crate) fn candidate(block: &Value, world: Option<&str>) -> Option<Key> {
    if !ACTIVE.with(|c| c.borrow().is_some()) {
        return None;
    }
    let fields = block.as_object()?;
    let n = if world.is_some() { 6 } else { 5 };
    if fields.len() != n
        || !block["count"].is_number()
        || !block["bytes"].is_number()
        || block["payload"].as_str()?.len() > crate::codec::MAX_BLOCK_BYTES * 2
        || block["sha256"].as_str()?.len() > 64
        || block["payload_sha256"].as_str()?.len() > 64
    {
        return None;
    }
    if world.is_some() {
        let days = block["days"].as_array()?;
        if days.len() > 32 || days.iter().any(|v| !v.is_number()) {
            return None;
        }
    }
    let mut writer = HashWriter(Sha256::new());
    writer.0.update(b"teros-sealed-proof-v1");
    writer.0.update([u8::from(world.is_some())]);
    if let Some(world) = world {
        writer.0.update((world.len() as u64).to_le_bytes());
        writer.0.update(world.as_bytes());
    }
    serde_json::to_writer(&mut writer, block).expect("JSON values serialize");
    Some(writer.0.finalize().into())
}
/// A sealed event block is proved under the exact optional aid declaration
/// context, including the request-policy declaration when present.
/// Removing or changing that declaration must never reuse the old proof. Legacy
/// histories retain their original key and block eligibility rules.
pub(crate) fn event_candidate(block: &Value, recovery: Option<&str>, aid: Option<&Value>) -> Option<Key> {
    // Event blocks always use the ordinary five-field codec shape. Recovery is
    // semantic context, not a replay stream world (which also requires `days`).
    let key = candidate(block, None)?;
    let key = if let Some(model) = recovery {
        let mut writer = HashWriter(Sha256::new());
        writer.0.update(b"teros-recovery-event-proof-v1");
        writer.0.update(key);
        serde_json::to_writer(&mut writer, model).expect("JSON strings serialize");
        writer.0.finalize().into()
    } else { key };
    match aid {
        None => Some(key),
        Some(declaration) => {
            let mut writer = HashWriter(Sha256::new());
            writer.0.update(b"teros-food-aid-event-proof-v1");
            writer.0.update(key);
            serde_json::to_writer(&mut writer, declaration).expect("JSON values serialize");
            Some(writer.0.finalize().into())
        }
    }
}
pub(crate) fn integer(v: &Value) -> Option<i64> {
    v.as_i64().filter(|n| (-SAFE..=SAFE).contains(n))
}
pub(crate) fn events(key: &Key) -> Option<Arc<[EventHeader]>> {
    ACTIVE.with(|c| Some(c.borrow().as_ref()?.events.get(key)?.headers.clone()))
}
/// Only a full validated-block proof can establish absence of aid markers.
pub(crate) fn aid_free_events(key: &Key) -> Option<Arc<[EventHeader]>> {
    ACTIVE.with(|c| {
        let cache = c.borrow(); let proof = cache.as_ref()?.events.get(key)?;
        proof.aid_free.then(|| proof.headers.clone())
    })
}
pub(crate) fn replay(key: &Key) -> Option<Arc<[ReplayHeader]>> {
    ACTIVE.with(|c| c.borrow().as_ref()?.replay.get(key).cloned())
}
pub(crate) fn admit_events(key: Key, rows: Vec<EventHeader>) {
    admit_event_proof(key, rows, false);
}
pub(crate) fn admit_aid_free_events(key: Key, rows: Vec<EventHeader>) {
    admit_event_proof(key, rows, true);
}
fn admit_event_proof(key: Key, mut rows: Vec<EventHeader>, aid_free: bool) {
    // Validation does not require physical row order inside a sealed block.
    // Replay does: match the reference visitor's ID ordering before skipping.
    rows.sort_unstable_by_key(|row| row.id);
    ACTIVE.with(|c| {
        if let Some(cache) = c.borrow_mut().as_mut() {
            if cache.events.len() < LIMIT {
                if !cache.events.contains_key(&key) {
                    cache.observe_size(rows.len() * std::mem::size_of::<EventHeader>());
                    cache.events.insert(key, EventProof { headers: rows.into(), aid_free });
                }
            }
        }
    });
}
pub(crate) fn admit_replay(key: Key, rows: Vec<ReplayHeader>) {
    ACTIVE.with(|c| {
        if let Some(cache) = c.borrow_mut().as_mut() {
            if cache.replay.len() < LIMIT {
                if !cache.replay.contains_key(&key) {
                    cache.observe_size(rows.len() * std::mem::size_of::<ReplayHeader>());
                    cache.replay.insert(key, rows.into());
                }
            }
        }
    });
}
pub(crate) fn reused_row() {
    crate::validation_profile::counts(|| [("archive.reused_header_rows", 1)]);
}
pub(crate) fn reused_block() {
    crate::validation_profile::counts(|| [("archive.reused_blocks", 1)]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{chronicle, codec, replay, util::i};
    use std::io::Read;
    fn fixture() -> Value {
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(
            include_bytes!("../tests/fixtures/border-retirement-closed-world.json.gz").as_slice(),
        )
        .read_to_end(&mut raw)
        .unwrap();
        serde_json::from_slice::<Value>(&raw).unwrap()["world"].clone()
    }
    fn errors(history: &Value, now: i64) -> Vec<String> {
        let mut e = chronicle::validate(history, now);
        e.extend(replay::validate(history, now));
        e
    }
    fn cached(cache: &mut Cache, history: &Value, now: i64) -> Vec<String> {
        let activation = Activation::start(cache).unwrap();
        let e = errors(history, now);
        *cache = activation.finish();
        if !e.is_empty() {
            *cache = Cache::default();
        }
        e
    }
    fn stream(history: &mut Value) -> &mut Value {
        history["replay"]["streams"]
            .as_object_mut()
            .unwrap()
            .values_mut()
            .next()
            .unwrap()
    }
    fn repack(block: &mut Value, mutate: impl FnOnce(&mut Vec<Value>)) {
        let mut rows = codec::decode(block, 64).unwrap();
        mutate(&mut rows);
        let days = block.get("days").cloned();
        *block = codec::pack(&rows).unwrap();
        if days.is_some() {
            block["days"] = json!(rows.iter().map(|r| r["day"].clone()).collect::<Vec<_>>());
        }
    }
    #[test]
    fn declared_recovery_keeps_ordinary_event_blocks_eligible_and_bound() {
        let world=fixture();let mut history=world["setting_history"].clone();
        history["recovery_model"]=json!(crate::residents::recovery_review::MODEL);
        let now=i(&world["regional_graph"]["simulation_day"])*crate::DAY;
        assert!(errors(&history,now).is_empty());
        let mut cache=Cache::default();assert!(cached(&mut cache,&history,now).is_empty());
        assert!(!cache.events.is_empty(),"Recovery declaration must not disable five-field event proofs");
        let count=cache.events.len();assert!(cached(&mut cache,&history,now).is_empty());assert_eq!(cache.events.len(),count);
        let activation=Activation::start(&mut cache).unwrap();let block=&history["chronicle"]["blocks"][0];
        let declared=event_candidate(block,Some(crate::residents::recovery_review::MODEL),None).unwrap();
        let legacy=event_candidate(block,None,None).unwrap();assert_ne!(declared,legacy);
        assert!(events(&declared).is_some());assert!(events(&legacy).is_none());
        let mut extended=block.clone();extended["days"]=json!([1]);assert!(event_candidate(&extended,Some(crate::residents::recovery_review::MODEL),None).is_none());
        drop(activation);
    }
    #[test]
    fn sealed_proofs_preserve_corruption_errors_and_current_frontiers() {
        let world = fixture();
        let history = &world["setting_history"];
        let now = i(&world["regional_graph"]["simulation_day"]) * crate::DAY;
        let mut baseline = Cache::default();
        assert!(cached(&mut baseline, history, now).is_empty());
        assert!(!baseline.events.is_empty() && !baseline.replay.is_empty());
        let count = baseline.events.len() + baseline.replay.len();
        assert!(cached(&mut baseline, history, now).is_empty());
        assert_eq!(count, baseline.events.len() + baseline.replay.len());
        // Rewarm for every corruption: an earlier failure cannot hide whether
        // the next test exercises a verified hit or a changed-block miss.
        let cases: Vec<(&str, Box<dyn Fn(&mut Value)>)> = vec![
            (
                "event payload",
                Box::new(|h| h["chronicle"]["blocks"][0]["payload"] = json!("tampered")),
            ),
            (
                "event checksum",
                Box::new(|h| h["chronicle"]["blocks"][0]["sha256"] = json!("0".repeat(64))),
            ),
            (
                "event encoded checksum",
                Box::new(|h| h["chronicle"]["blocks"][0]["payload_sha256"] = json!("0".repeat(64))),
            ),
            (
                "event count",
                Box::new(|h| h["chronicle"]["blocks"][0]["count"] = json!(63)),
            ),
            (
                "event bytes",
                Box::new(|h| h["chronicle"]["blocks"][0]["bytes"] = json!(2)),
            ),
            (
                "event index",
                Box::new(|h| {
                    let key = h["chronicle"]["index"]
                        .as_object()
                        .unwrap()
                        .keys()
                        .next()
                        .unwrap()
                        .clone();
                    h["chronicle"]["index"][key] = json!(999);
                }),
            ),
            (
                "event duplicate",
                Box::new(|h| {
                    let block = h["chronicle"]["blocks"][0].clone();
                    h["chronicle"]["blocks"].as_array_mut().unwrap().push(block);
                }),
            ),
            (
                "event reorder",
                Box::new(|h| h["chronicle"]["blocks"].as_array_mut().unwrap().swap(0, 1)),
            ),
            (
                "event evidence",
                Box::new(|h| {
                    repack(&mut h["chronicle"]["blocks"][0], |r| {
                        r[0]["data"]["archive_evidence"] = Value::Null
                    })
                }),
            ),
            (
                "event decision",
                Box::new(|h| {
                    repack(&mut h["chronicle"]["blocks"][0], |r| {
                        r[0]["data"]["archive_evidence"]["decisions"] = json!({"bad":{"id":"bad"}})
                    })
                }),
            ),
            (
                "event unresolved",
                Box::new(|h| {
                    repack(&mut h["chronicle"]["blocks"][0], |r| {
                        r[0]["data"]["archive_evidence"]["unresolved"] = json!([false])
                    })
                }),
            ),
            (
                "event tail bytes",
                Box::new(|h| h["chronicle"]["tail_bytes"] = json!(0)),
            ),
            ("sequence", Box::new(|h| h["sequence"] = json!(1))),
            (
                "replay payload",
                Box::new(|h| stream(h)["blocks"][0]["payload"] = json!("tampered")),
            ),
            (
                "replay checksum",
                Box::new(|h| stream(h)["blocks"][0]["sha256"] = json!("0".repeat(64))),
            ),
            (
                "replay encoded checksum",
                Box::new(|h| stream(h)["blocks"][0]["payload_sha256"] = json!("0".repeat(64))),
            ),
            (
                "replay count",
                Box::new(|h| stream(h)["blocks"][0]["count"] = json!(31)),
            ),
            (
                "replay bytes",
                Box::new(|h| stream(h)["blocks"][0]["bytes"] = json!(2)),
            ),
            (
                "replay days",
                Box::new(|h| stream(h)["blocks"][0]["days"][0] = json!(999)),
            ),
            (
                "replay index",
                Box::new(|h| {
                    let s = stream(h);
                    let key = s["index"]
                        .as_object()
                        .unwrap()
                        .keys()
                        .next()
                        .unwrap()
                        .clone();
                    s["index"][key] = json!(999);
                }),
            ),
            (
                "replay reorder",
                Box::new(|h| stream(h)["blocks"].as_array_mut().unwrap().swap(0, 1)),
            ),
            (
                "replay duplicate",
                Box::new(|h| {
                    let s = stream(h);
                    let b = s["blocks"][0].clone();
                    s["blocks"].as_array_mut().unwrap().push(b);
                }),
            ),
            (
                "replay base",
                Box::new(|h| repack(&mut stream(h)["blocks"][0], |r| r[0]["base_day"] = json!(0))),
            ),
            (
                "replay census",
                Box::new(|h| {
                    repack(&mut stream(h)["blocks"][0], |r| {
                        r[0]["keyframe"]["snapshot"]["population"] = json!(-1)
                    })
                }),
            ),
            (
                "replay empty tail",
                Box::new(|h| stream(h)["tail"] = json!([])),
            ),
            (
                "replay tail",
                Box::new(|h| stream(h)["tail"][0]["at"] = json!(-1)),
            ),
            (
                "replay tail bytes",
                Box::new(|h| stream(h)["tail_bytes"] = json!(0)),
            ),
            (
                "replay final frame",
                Box::new(|h| stream(h)["last_frame"] = Value::Null),
            ),
            (
                "replay world rename",
                Box::new(|h| {
                    let streams = h["replay"]["streams"].as_object_mut().unwrap();
                    let key = streams.keys().next().unwrap().clone();
                    let v = streams.remove(&key).unwrap();
                    streams.insert("other".into(), v);
                }),
            ),
        ];
        for (name, mutate) in cases {
            let mut cache = Cache::default();
            assert!(cached(&mut cache, history, now).is_empty());
            let mut changed = history.clone();
            mutate(&mut changed);
            let expected = errors(&changed, now);
            assert!(
                !expected.is_empty(),
                "{name}: invalid fixture mutation did not fail"
            );
            assert_eq!(cached(&mut cache, &changed, now), expected, "{name}");
            assert!(
                cache.events.is_empty() && cache.replay.is_empty(),
                "{name}: error retained proofs"
            );
        }
        let mut cache = Cache::default();
        assert!(cached(&mut cache, history, now).is_empty());
        assert_eq!(cached(&mut cache, history, 0), errors(history, 0));
    }
    #[test]
    fn archived_aid_proofs_recheck_removed_and_changed_declarations() {
        let (mut world, terms, action) = crate::residents::food_aid::offers::tests::fixture();
        crate::residents::food_aid::offers::publish_open(&mut world, &terms, &action).unwrap();
        let rows = chronicle::rows(&world["setting_history"]).unwrap();
        let history = &mut world["setting_history"];
        history["chronicle"]["blocks"] = json!([codec::pack(&rows).unwrap()]);
        history["chronicle"]["tail"] = json!([]);
        history["chronicle"]["tail_bytes"] = json!(0);
        for row in rows { history["chronicle"]["index"][i(&row["id"]).to_string()] = json!(0); }
        history["events"] = json!([]);
        let now = 10 * crate::DAY;
        for altered in [None, Some(json!({"version":1,"world":"world","started_day":10})),
            Some(json!({"version":1,"world":"foreign","started_day":9}))] {
            let mut cache = Cache::default();
            assert!(cached(&mut cache, history, now).is_empty());
            assert_eq!(cache.events.len(), 1);
            assert!(cached(&mut cache, history, now).is_empty());
            let mut changed = history.clone();
            if let Some(header) = altered { changed["food_aid_model"] = header; }
            else { changed.as_object_mut().unwrap().remove("food_aid_model"); }
            let expected = errors(&changed, now);
            assert!(!expected.is_empty());
            assert_eq!(cached(&mut cache, &changed, now), expected);
            assert!(cache.events.is_empty());
        }
    }
    #[test]
    fn activation_bounds_inactive_state_nested_sessions_and_unwinding() {
        let mut cache = Cache::default();
        let block = codec::pack(&[json!({"x":1})]).unwrap();
        assert!(candidate(&block, None).is_none());
        let a = Activation::start(&mut cache).unwrap();
        assert!(Activation::start(&mut Cache::default()).is_err());
        let key = candidate(&block, None).unwrap();
        let mut changed = block.clone();
        changed["payload"] = json!("forged but declared checksums unchanged");
        assert_ne!(candidate(&changed, None).unwrap(), key);
        let mut extended = block.clone();
        extended["ignored_extension"] = json!({"nested":true});
        assert!(candidate(&extended, None).is_none());
        for n in 0..LIMIT + 1 {
            let mut k = [0; 32];
            k[..8].copy_from_slice(&(n as u64).to_le_bytes());
            admit_events(k, vec![EventHeader { id: 1, at: 0 }; 64]);
            admit_replay(
                k,
                vec![
                    ReplayHeader {
                        day: 0,
                        at: 0,
                        cursor: 0,
                        base: -1,
                        keyframe: true
                    };
                    32
                ],
            );
        }
        cache = a.finish();
        assert_eq!(cache.events.len(), LIMIT);
        assert_eq!(cache.replay.len(), LIMIT);
        assert_eq!(
            cache.header_bytes(),
            LIMIT
                * (64 * std::mem::size_of::<EventHeader>()
                    + 32 * std::mem::size_of::<ReplayHeader>())
        );
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _a = Activation::start(&mut cache).unwrap();
            panic!("test unwind");
        }));
        assert!(result.is_err());
        assert!(candidate(&block, None).is_none());
        assert!(cache.events.is_empty() && cache.replay.is_empty());
        assert_eq!(integer(&json!(1.0)), None);
        assert_eq!(integer(&json!(SAFE + 1)), None);
        assert_eq!(integer(&json!(SAFE)), Some(SAFE));
    }
    #[test]
    fn validator_resets_on_errors_reload_and_world_changes_and_rechecks_plan() {
        let mut world = fixture();
        let mut v = Validator::default();
        assert!(v.initial(&mut world).unwrap().is_empty());
        assert!(v.report()["event_blocks"].as_u64().unwrap() > 0);
        let mut profiling = crate::validation_profile::Report::new(true);
        assert!(profiling
            .measure(crate::validation_profile::Phase::Final, || v
                .validate(&world))
            .unwrap()
            .unwrap()
            .is_empty());
        let report = profiling.finish();
        assert!(
            report["phases"]["final"]["counters"]["archive.reused_blocks"]
                .as_u64()
                .unwrap()
                > 0
        );
        let original = world["regional_plan"].clone();
        world["regional_plan"]["seed"] = json!(-123);
        let expected = crate::scheduler::validate(&world);
        assert!(!expected.is_empty());
        assert_eq!(v.validate(&world).unwrap(), expected);
        assert_eq!(v.report()["event_blocks"], 0);
        assert_eq!(v.report()["replay_blocks"], 0);
        world["regional_plan"] = original;
        assert!(v.initial(&mut world).unwrap().is_empty());
        let old_binding = v.binding.clone();
        let other = world.clone();
        assert!(v.validate(&other).unwrap().is_empty());
        assert_ne!(v.binding, old_binding);
        // Explicit reload always performs full decoding, even at the same address.
        let mut p = crate::validation_profile::Report::new(true);
        assert!(p
            .measure(crate::validation_profile::Phase::Initial, || v
                .initial(&mut world))
            .unwrap()
            .unwrap()
            .is_empty());
        let p = p.finish();
        assert!(p["phases"]["initial"]["counters"]
            .get("archive.reused_blocks")
            .is_none());
        assert!(
            p["phases"]["initial"]["counters"]["archive.decoded_blocks"]
                .as_u64()
                .unwrap()
                > 0
        );
    }

    #[test]
    fn full_cache_and_noncanonical_headers_fall_back_to_full_validation() {
        use base64::Engine;
        let world = fixture();
        let history = &world["setting_history"];
        let now = i(&world["regional_graph"]["simulation_day"]) * crate::DAY;
        let mut cache = Cache::default();
        let a = Activation::start(&mut cache).unwrap();
        for n in 0..LIMIT {
            let mut k = [0; 32];
            k[..8].copy_from_slice(&(n as u64).to_le_bytes());
            admit_events(k, vec![EventHeader { id: 1, at: 0 }]);
            admit_replay(
                k,
                vec![ReplayHeader {
                    day: 0,
                    at: 0,
                    cursor: 0,
                    base: -1,
                    keyframe: true,
                }],
            );
        }
        cache = a.finish();
        let mut p = crate::validation_profile::Report::new(true);
        assert!(p
            .measure(crate::validation_profile::Phase::Final, || cached(
                &mut cache, history, now
            ))
            .unwrap()
            .is_empty());
        let p = p.finish();
        let counters = &p["phases"]["final"]["counters"];
        assert!(counters["archive.decoded_blocks"].as_u64().unwrap() > 0);
        assert!(counters.get("archive.reused_blocks").is_none());
        assert_eq!(cache.events.len(), LIMIT);
        assert_eq!(cache.replay.len(), LIMIT);
        let mut changed = history.clone();
        let block = &mut changed["chronicle"]["blocks"][0];
        let mut rows = codec::decode(block, 64).unwrap();
        rows[0]["id"] = json!(i(&rows[0]["id"]) as f64);
        // Deliberately preserve a valid legacy float instead of codec::pack's
        // canonical integer conversion. Such a block must never get a proof.
        let raw = serde_json::to_vec(&rows).unwrap();
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(&raw).unwrap();
        let payload = base64::engine::general_purpose::STANDARD.encode(encoder.finish().unwrap());
        *block = json!({"count":rows.len(),"bytes":raw.len(),"sha256":codec::digest(&raw),"payload_sha256":codec::digest(payload.as_bytes()),"payload":payload});
        assert!(errors(&changed, now).is_empty());
        let mut fresh = Cache::default();
        assert!(cached(&mut fresh, &changed, now).is_empty());
        let a = Activation::start(&mut fresh).unwrap();
        let key = candidate(&changed["chronicle"]["blocks"][0], None).unwrap();
        assert!(events(&key).is_none());
        fresh = a.finish();
        assert!(cached(&mut fresh, &changed, now).is_empty());
    }
}
