//! Optional latent potential. This layer cannot awaken a caster or supply energy.
use crate::{
    util::{array, i, s, whole},
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
const SCHOOLS: [&str; 8] = [
    "ember", "tide", "gale", "stone", "verdance", "vital", "veil", "aether",
];
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Band {
    id: String,
    weight_bps: i64,
    minimum: i64,
    maximum: i64,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    version: i64,
    id: String,
    founder_bands: Vec<Band>,
    inherited_gift_bps: [i64; 3],
    parent_blend_bps: i64,
    variation: i64,
    mutation_bps: i64,
    affinity_min_bps: i64,
    affinity_max_bps: i64,
    schools: Vec<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    version: i64,
    declared_day: i64,
    rules: Rules,
    rules_sha256: String,
    opening_people: Vec<String>,
    origin: String,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Parent {
    id: Option<String>,
    name: Option<String>,
    potential: Option<i64>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    kind: String,
    day: i64,
    rules_sha256: String,
    parents: [Parent; 2],
    gift_chance_bps: i64,
    selection_roll: i64,
    band: Option<String>,
    fresh_potential: Option<i64>,
    variation: Option<i64>,
    mutation_roll: Option<i64>,
    mutation_potential: Option<i64>,
    before_mutation: Option<i64>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    version: i64,
    latent: bool,
    potential: i64,
    affinities: BTreeMap<String, i64>,
    source: Source,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    birth_receipt: Option<i64>,
}
fn decode<T: serde::de::DeserializeOwned>(v: &Value, label: &str) -> Result<T> {
    serde_json::from_value(v.clone()).map_err(|e| format!("Invalid {label}: {e}"))
}
pub fn builtin() -> Value {
    serde_json::from_str(include_str!("../../data/magic/low_magic_v1.json"))
        .expect("checked embedded magic rules")
}
pub fn enabled(state: &Value) -> bool {
    state.get("magic").is_some()
}
fn rules(raw: &Value) -> Result<Rules> {
    let r: Rules = decode(raw, "magic rules")?;
    let mut ids = BTreeSet::new();
    if r.version != 1
        || r.id.is_empty()
        || r.id.len() > 128
        || !r
            .id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        || r.schools != SCHOOLS
        || r.founder_bands.is_empty()
        || r.founder_bands.len() > 16
        || r.inherited_gift_bps
            .iter()
            .any(|n| !(0..=10000).contains(n))
        || !(0..=10000).contains(&r.parent_blend_bps)
        || !(0..=100).contains(&r.variation)
        || !(0..=10000).contains(&r.mutation_bps)
        || !(1..=20000).contains(&r.affinity_min_bps)
        || !(r.affinity_min_bps..=20000).contains(&r.affinity_max_bps)
    {
        return Err("Unsupported magic rules or ranges".into());
    }
    for b in &r.founder_bands {
        if b.id.is_empty()
            || b.id.len() > 128
            || !ids.insert(&b.id)
            || !(0..=10000).contains(&b.weight_bps)
            || !(0..=100).contains(&b.minimum)
            || !(b.minimum..=100).contains(&b.maximum)
            || (b.minimum == 0 && b.maximum != 0)
        {
            return Err("Invalid magic potential band".into());
        }
    }
    let gifted = r
        .founder_bands
        .iter()
        .filter(|b| b.minimum > 0)
        .map(|b| b.weight_bps)
        .sum::<i64>();
    if r.founder_bands.iter().map(|b| b.weight_bps).sum::<i64>() != 10000
        || gifted <= 0
        || r.inherited_gift_bps[0] != gifted
    {
        return Err("Magic bands must total10000 and match the baseline gift probability".into());
    }
    Ok(r)
}
pub fn rule_errors(raw: &Value) -> Vec<String> {
    rules(raw).err().into_iter().collect()
}
fn hash(r: &Rules) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(r).unwrap()))
}
fn roll(seed: i64, id: &str, salt: &str, n: i64) -> i64 {
    crate::geography::roll(seed, id, &format!("magic/potential/v1/{salt}"), n as usize) as i64
}
fn band(r: &Rules, seed: i64, id: &str, salt: &str, gifted_only: bool) -> (String, i64, i64) {
    let total = r
        .founder_bands
        .iter()
        .filter(|b| !gifted_only || b.minimum > 0)
        .map(|b| b.weight_bps)
        .sum();
    let draw = roll(seed, id, &format!("{salt}/band"), total);
    let mut offset = draw;
    for b in r
        .founder_bands
        .iter()
        .filter(|b| !gifted_only || b.minimum > 0)
    {
        if offset < b.weight_bps {
            return (
                b.id.clone(),
                b.minimum
                    + roll(
                        seed,
                        id,
                        &format!("{salt}/magnitude"),
                        b.maximum - b.minimum + 1,
                    ),
                draw,
            );
        }
        offset -= b.weight_bps;
    }
    unreachable!("validated magic bands")
}
fn unknown() -> Parent {
    Parent {
        id: None,
        name: None,
        potential: None,
    }
}
fn make(r: &Rules, seed: i64, id: &str, kind: &str, day: i64, parents: [Parent; 2]) -> Record {
    let mut source = Source {
        kind: kind.into(),
        day,
        rules_sha256: hash(r),
        parents,
        gift_chance_bps: r.inherited_gift_bps[0],
        selection_roll: 0,
        band: None,
        fresh_potential: None,
        variation: None,
        mutation_roll: None,
        mutation_potential: None,
        before_mutation: None,
    };
    let potential = if kind == "declared_founder" {
        let (label, potential, draw) = band(r, seed, id, "founder", false);
        source.band = Some(label);
        source.selection_roll = draw;
        potential
    } else {
        let gifted: Vec<_> = source
            .parents
            .iter()
            .filter_map(|p| p.potential)
            .filter(|p| *p > 0)
            .collect();
        source.gift_chance_bps = r.inherited_gift_bps[gifted.len()];
        source.selection_roll = roll(seed, id, "inheritance/gift", 10000);
        if source.selection_roll >= source.gift_chance_bps {
            0
        } else {
            let (_, fresh, _) = band(r, seed, id, "inheritance/fresh", true);
            source.fresh_potential = Some(fresh);
            let base = if gifted.is_empty() {
                fresh
            } else {
                let n = gifted.len() as i64;
                (gifted.iter().sum::<i64>() * r.parent_blend_bps
                    + fresh * (10000 - r.parent_blend_bps) * n)
                    / (10000 * n)
            };
            let variation =
                roll(seed, id, "inheritance/variation", 2 * r.variation + 1) - r.variation;
            source.variation = Some(variation);
            let varied = (base + variation).clamp(1, 100);
            source.before_mutation = Some(varied);
            let mutation = roll(seed, id, "inheritance/mutation", 10000);
            source.mutation_roll = Some(mutation);
            if mutation < r.mutation_bps {
                let (_, fresh, _) = band(r, seed, id, "inheritance/mutated", true);
                source.mutation_potential = Some(fresh);
                fresh
            } else {
                varied
            }
        }
    };
    let affinities = SCHOOLS
        .iter()
        .map(|school| {
            (
                school.to_string(),
                r.affinity_min_bps
                    + roll(
                        seed,
                        id,
                        &format!("affinity/{school}"),
                        r.affinity_max_bps - r.affinity_min_bps + 1,
                    ),
            )
        })
        .collect();
    Record {
        version: 1,
        latent: potential > 0,
        potential,
        affinities,
        source,
        birth_receipt: None,
    }
}
fn parent_ids(person: &Value) -> Result<[Option<String>; 2]> {
    let Some(raw) = person.get("parent_ids") else {
        return Ok([None, None]);
    };
    let Some(ids) = raw.as_array() else {
        return Err("Magic parentage must be a two-parent array".into());
    };
    if ids.len() != 2 || ids[0] == ids[1] || ids.iter().any(|v| s(v).is_empty()) {
        return Err("Invalid magic parent identities".into());
    }
    Ok([Some(s(&ids[0]).into()), Some(s(&ids[1]).into())])
}
fn parents(state: &Value, id: &str, records: &BTreeMap<String, Record>) -> Result<[Parent; 2]> {
    let mut result = [unknown(), unknown()];
    for (index, key) in parent_ids(&state["people"][id])?.iter().enumerate() {
        let Some(key) = key else {
            continue;
        };
        let person = state["people"].get(key).ok_or("Magic parent is missing")?;
        if i(&state["people"][id]["born_day"]).saturating_sub(i(&person["born_day"])) < 18 * 365 {
            return Err("Magic parentage is younger than the reproductive age".into());
        }
        let record = records
            .get(key)
            .ok_or("Magic parent potential is missing")?;
        result[index] = Parent {
            id: Some(key.clone()),
            name: Some(s(&person["name"]).into()),
            potential: Some(record.potential),
        };
    }
    Ok(result)
}
pub fn initialize(world: &mut Value, raw: &Value) -> Result<()> {
    let r = rules(raw)?;
    if world["regional_graph"]["simulation_day"] != 0
        || world["regional_graph"].get("day_work").is_some()
        || i(&world["setting_history"]["sequence"]) != 0
    {
        return Err("Declare magic only in a new completed day-zero world without history".into());
    }
    let state = &world["society"];
    if state["reproduction"]["version"] != 1 {
        return Err("Magic potential requires parent-backed reproduction version1".into());
    }
    let bad = errors(state, 0);
    if !bad.is_empty() {
        return Err(bad.join("; "));
    }
    if enabled(state) {
        if state["magic"]["rules_sha256"] != hash(&r) {
            return Err("Existing magic rules cannot be silently replaced".into());
        }
        return Ok(());
    }
    let people = state["people"].as_object().ok_or("Missing residents")?;
    let mut ids: Vec<_> = people.keys().cloned().collect();
    ids.sort_by_key(|id| (i(&people[id]["born_day"]), id.clone()));
    let mut records = BTreeMap::new();
    for id in ids {
        let person = &people[&id];
        let born = i(&person["born_day"]);
        if !whole(&person["born_day"], -10000000, 0) {
            return Err("Invalid opening magic birth day".into());
        }
        let adult = 0_i64.saturating_sub(born) >= 18 * 365;
        let inputs = if adult {
            [unknown(), unknown()]
        } else {
            parents(state, &id, &records)?
        };
        records.insert(
            id.clone(),
            make(
                &r,
                i(&state["seed"]),
                &id,
                if adult {
                    "declared_founder"
                } else {
                    "declared_opening_child"
                },
                0,
                inputs,
            ),
        );
    }
    world["society"]["magic"] = serde_json::to_value(Policy {
        version: 1,
        declared_day: 0,
        rules_sha256: hash(&r),
        rules: r,
        opening_people: records.keys().cloned().collect(),
        origin: "declared latent potential; no prior awakening or spell knowledge inferred".into(),
    })
    .unwrap();
    for (id, record) in records {
        world["society"]["people"][id]["magic"] = serde_json::to_value(record).unwrap();
    }
    Ok(())
}
/// Called only within the atomic delivery of an actual recorded pregnancy.
pub(crate) fn newborn(state: &mut Value, id: &str, day: i64) -> Result<()> {
    if !enabled(state) {
        return Ok(());
    }
    if state["people"][id]["born_day"] != day || day < 1 {
        return Err("Magical inheritance requires the actual birth day".into());
    }
    let r = rules(&state["magic"]["rules"])?;
    let ids = parent_ids(&state["people"][id])?;
    if ids.iter().any(Option::is_none) {
        return Err("Actual magical inheritance requires two named parents".into());
    }
    let mut records = BTreeMap::new();
    for parent in ids.into_iter().flatten() {
        records.insert(
            parent.clone(),
            decode(
                &state["people"][parent]["magic"],
                "parent magical potential",
            )?,
        );
    }
    let record = make(
        &r,
        i(&state["seed"]),
        id,
        "birth",
        day,
        parents(state, id, &records)?,
    );
    if state["people"][id].get("magic").is_some() {
        return Err("Magical birth potential cannot be rerolled".into());
    }
    state["people"][id]["magic"] = serde_json::to_value(record).unwrap();
    Ok(())
}
pub(crate) fn bind_birth(state: &mut Value, ids: &[String], receipt: i64) -> Result<()> {
    if !enabled(state) {
        return Ok(());
    }
    if receipt <= 0 {
        return Err("Magical inheritance has no birth receipt".into());
    }
    for id in ids {
        state["people"][id]["magic"]["birth_receipt"] = json!(receipt);
    }
    Ok(())
}
/// Developer truth only. No resident discovery, awakening or energy is inferred.
pub fn capacity(state: &Value, id: &str) -> Value {
    if state["people"][id].get("magic").is_none() {
        return Value::Null;
    }
    let p = &state["people"][id]["practice"];
    if i(&p["lessons"]) >= 3 {
        return json!({"latent":true,"can_cast":true,"reserve":p["reserve"],"throughput":p["throughput"],"known_spells":p["known_spells"]});
    }
    json!({"latent":state["people"][id]["magic"]["latent"],"can_cast":false,"reserve":0,"throughput":0,"known_spells":[]})
}
pub fn errors(state: &Value, day: i64) -> Vec<String> {
    let result = (|| -> Result<()> {
        let people = state["people"].as_object().ok_or("Missing residents")?;
        if !enabled(state) {
            if people
                .values()
                .any(|p| p.get("magic").is_some() || p.get("practice").is_some())
            {
                return Err("Magical residents have no shared rules".into());
            }
            return Ok(());
        }
        let p: Policy = decode(&state["magic"], "magic policy")?;
        let r = rules(&state["magic"]["rules"])?;
        let opening: BTreeSet<_> = p.opening_people.iter().cloned().collect();
        if p.version != 1
            || p.declared_day != 0
            || day < 0
            || p.rules_sha256 != hash(&r)
            || p.origin.is_empty()
            || p.origin.len() > 256
            || opening.len() != p.opening_people.len()
            || opening.len() > 100000
            || opening.iter().any(|id| !people.contains_key(id))
            || state["reproduction"]["version"] != 1
        {
            return Err("Invalid magic policy or opening roster".into());
        }
        let records: BTreeMap<String, Record> = people
            .iter()
            .map(|(id, p)| Ok((id.clone(), decode(&p["magic"], "resident magic")?)))
            .collect::<Result<_>>()?;
        if records.values().any(|r| !(0..=100).contains(&r.potential)) {
            return Err("Magical potential is outside0..100".into());
        }
        for (id, record) in &records {
            let person = &people[id];
            if !crate::industry::practice::valid_person(person, day) {
                return Err("Invalid spell training".into());
            }
            let born = i(&person["born_day"]);
            let kind = if opening.contains(id) {
                if 0_i64.saturating_sub(born) >= 18 * 365 {
                    "declared_founder"
                } else {
                    "declared_opening_child"
                }
            } else {
                "birth"
            };
            if (opening.contains(id) && born > 0)
                || (!opening.contains(id) && !whole(&person["born_day"], 1, day))
            {
                return Err("Invalid magic declaration/birth day".into());
            }
            let inputs = if kind == "declared_founder" {
                [unknown(), unknown()]
            } else {
                parents(state, id, &records)?
            };
            let mut expected = make(
                &r,
                i(&state["seed"]),
                id,
                kind,
                if kind == "birth" { born } else { 0 },
                inputs,
            );
            if kind == "birth" {
                if record.birth_receipt.map_or(true, |r| r <= 0) {
                    return Err("Magical offspring has no durable birth receipt".into());
                }
                expected.birth_receipt = record.birth_receipt;
            }
            if *record != expected {
                return Err(format!(
                    "Magical potential differs from its deterministic source for {id}"
                ));
            }
        }
        Ok(())
    })();
    result.err().into_iter().collect()
}
/// Newborn biology is bound to the named parent-consented birth, not a later
/// assumed detection event. Each needed archive block is decoded once.
pub fn world_errors(world: &Value) -> Vec<String> {
    if !enabled(&world["society"]) {
        return vec![];
    }
    let result = (|| -> Result<()> {
        let history = &world["setting_history"];
        let blocks = array(&history["chronicle"]["blocks"]);
        let mut requests = BTreeMap::<usize, Vec<(&str, Record)>>::new();
        for (id, p) in world["society"]["people"]
            .as_object()
            .ok_or("Missing residents")?
        {
            let record: Record = decode(&p["magic"], "magical birth record")?;
            let Some(receipt) = record.birth_receipt else {
                continue;
            };
            let block = history["chronicle"]["index"][receipt.to_string()]
                .as_u64()
                .and_then(|v| usize::try_from(v).ok())
                .ok_or("Magic birth has no durable archive receipt")?;
            if receipt <= 0 || receipt > i(&history["sequence"]) || block > blocks.len() {
                return Err("Invalid magical birth archive index".into());
            }
            requests.entry(block).or_default().push((id, record));
        }
        for (block, requests) in requests {
            let decoded;
            let rows = if block < blocks.len() {
                decoded = crate::codec::decode(&blocks[block], 64)?;
                decoded.as_slice()
            } else {
                array(&history["chronicle"]["tail"])
            };
            for (id, record) in requests {
                let row = rows
                    .iter()
                    .find(|r| r["id"] == record.birth_receipt.unwrap())
                    .ok_or("Missing magical birth event")?;
                let data = &row["data"];
                let offspring = array(&data["offspring"]);
                let baby = offspring
                    .iter()
                    .find(|p| p["id"] == id)
                    .ok_or("Magical child is absent from its birth receipt")?;
                let consent = array(&data["parent_decisions"]);
                if consent.len() != 2
                    || consent
                        .iter()
                        .zip(&record.source.parents)
                        .any(|(decision, parent)| {
                            decision["actor_id"]
                                != parent.id.clone().map_or(Value::Null, Value::String)
                                || decision["actor_name"]
                                    != parent.name.clone().map_or(Value::Null, Value::String)
                                || decision["chosen"] != "family_plan"
                                || !whole(&decision["day"], 0, record.source.day)
                        })
                {
                    return Err("Magical birth has no matching named parental consent".into());
                }
                let mut expected = record.clone();
                expected.birth_receipt = None;
                if !whole(&json!(record.source.day), 1, 1_000_000)
                    || row["domain"] != "population"
                    || row["kind"] != "birth"
                    || row["at"] != record.source.day * crate::DAY
                    || !crate::util::same(&baby["magic"], &serde_json::to_value(expected).unwrap())
                    || data["mother_id"]
                        != record.source.parents[0]
                            .id
                            .clone()
                            .map_or(Value::Null, Value::String)
                    || data["father_id"]
                        != record.source.parents[1]
                            .id
                            .clone()
                            .map_or(Value::Null, Value::String)
                    || array(&data["parent_decisions"]).len() != 2
                    || array(&data["parent_decisions"])
                        .iter()
                        .any(|d| d["accepted"] != true || d["action"] != "family_plan")
                {
                    return Err(
                        "Magical inheritance differs from the parent-backed birth receipt".into(),
                    );
                }
            }
        }
        Ok(())
    })();
    result.err().into_iter().collect()
}
