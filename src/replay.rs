//! Indexed map observations. Replaying never executes a simulation rule.
use crate::{
    codec,
    util::{array, canonical, i, s, same},
    Result,
};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
const SITE: &[&str] = &[
    "id",
    "kind",
    "name",
    "chunk",
    "position",
    "settlement_type",
    "resource",
    "biomes",
    "services",
    "owner_household",
    "founder_ids",
    "founded_day",
];
const ROAD: &[&str] = &[
    "id",
    "from",
    "to",
    "path",
    "purpose",
    "surface",
    "created_day",
    "last_maintained_day",
];
const GROUP: &[&str] = &[
    "id",
    "kind",
    "source",
    "origin_controller",
    "route",
    "route_index",
    "created_day",
    "last_step_day",
];
fn fields(value: &Value, names: &[&str]) -> Value {
    Value::Object(
        names
            .iter()
            .filter_map(|k| value.get(*k).map(|v| ((*k).into(), canonical(v))))
            .collect(),
    )
}
pub fn identity(plan: &Value) -> Value {
    fields(
        plan,
        &[
            "version",
            "generator_version",
            "profile_id",
            "seed",
            "chunk_grid",
            "chunk_size",
            "cell_size",
            "dimensions",
            "climate",
        ],
    )
}
fn hash_value(hash: &mut Sha256, v: &Value) {
    match v {
        Value::Object(m) => {
            hash.update(b"{");
            for (k, v) in m {
                hash_value(hash, &json!(k));
                hash_value(hash, v);
            }
            hash.update(b"}");
        }
        Value::Array(a) => {
            hash.update(b"[");
            for v in a {
                hash_value(hash, v);
            }
            hash.update(b"]");
        }
        Value::String(s) => {
            hash.update(format!("s{}:", s.len()).as_bytes());
            hash.update(s.as_bytes());
        }
        Value::Bool(b) => hash.update(if *b { b"t" } else { b"f" }),
        Value::Null => hash.update(b"n"),
        Value::Number(n) => {
            if let Some(k) = n.as_i64() {
                hash.update(format!("i{k};").as_bytes());
            } else {
                let f = n.as_f64().unwrap_or(0.0);
                if f.fract() == 0.0 {
                    hash.update(format!("i{};", f as i64).as_bytes());
                } else {
                    hash.update(format!("d{f:.12};").as_bytes());
                }
            }
        }
    }
}
pub fn plan_digest(plan: &Value) -> String {
    let mut hash = Sha256::new();
    hash_value(&mut hash, plan);
    format!("{:x}", hash.finalize())
}
pub fn catalog(world: &Value, snapshot: &Value) -> Value {
    let graph = &world["regional_graph"];
    let mut result = json!({"sites":{},"roads":{},"factions":{},"groups":{}});
    for site in array(&graph["sites"]) {
        result["sites"][s(&site["id"])] = fields(site, SITE);
    }
    for road in array(&graph["roads"]) {
        result["roads"][s(&road["id"])] = fields(road, ROAD);
    }
    for faction in array(&graph["factions"]) {
        let id = s(&faction["id"]);
        let mut row = canonical(faction);
        if let Some(extra) = world["society"]["factions"][id].as_object() {
            if let Some(m) = row.as_object_mut() {
                m.extend(extra.iter().map(|(k, v)| (k.clone(), canonical(v))));
            }
        }
        result["factions"][id] = row;
    }
    for group in array(&graph["groups"]) {
        result["groups"][s(&group["id"])] = fields(group, GROUP);
    }
    if let Some(groups) = snapshot["regional_groups"].as_object() {
        for (id, row) in groups {
            if result["groups"].get(id).is_none() {
                result["groups"][id] =
                    json!({"id":id,"kind":row.get("kind").cloned().unwrap_or(json!("unrecorded"))});
            }
            result["groups"][id]["name"] = world["society"]["groups"][id]
                .get("name")
                .cloned()
                .unwrap_or(json!(id));
        }
    }
    result
}
pub fn delta(before: &Value, after: &Value) -> Vec<Value> {
    let mut result = vec![];
    delta_at(before, after, &mut Vec::new(), &mut result);
    result
}

// The path is transient until a changed leaf emits a patch. Borrow all the
// unchanged parent keys instead of allocating each prefix at every node.
fn delta_at<'a>(
    before: &'a Value,
    after: &'a Value,
    path: &mut Vec<&'a str>,
    out: &mut Vec<Value>,
) {
    if let (Some(a), Some(b)) = (before.as_object(), after.as_object()) {
        for key in a.keys() {
            if !b.contains_key(key) {
                path.push(key);
                out.push(json!({"path":path,"remove":true}));
                path.pop();
            }
        }
        for (key, value) in b {
            path.push(key);
            match a.get(key) {
                Some(old) if old.is_object() && value.is_object() => {
                    delta_at(old, value, path, out)
                }
                Some(old) if same(old, value) => (),
                _ => out.push(json!({"path":path,"value":value})),
            }
            path.pop();
        }
    }
}
pub fn apply_delta(frame: &mut Value, ops: &Value) -> Result<()> {
    let operations = ops.as_array().ok_or("Replay operations must be an array")?;
    for op in operations {
        let path = op["path"]
            .as_array()
            .ok_or("Replay operation needs a path")?;
        if !op.is_object()
            || op.as_object().unwrap().len() != 2
            || path.is_empty()
            || path.len() > 32
            || op.get("value").is_some() == op.get("remove").is_some()
        {
            return Err("Invalid replay operation".into());
        }
        let mut node = &mut *frame;
        for (index, key) in path.iter().enumerate() {
            let key = key.as_str().ok_or("Replay paths must contain strings")?;
            let map = node
                .as_object_mut()
                .ok_or("Replay path traverses a non-object")?;
            if index == path.len() - 1 {
                if let Some(remove) = op.get("remove") {
                    if remove != true || map.remove(key).is_none() {
                        return Err("Replay removal does not exist".into());
                    }
                } else {
                    map.insert(key.into(), op["value"].clone());
                }
                break;
            }
            node = map.get_mut(key).ok_or("Replay parent does not exist")?;
        }
    }
    Ok(())
}
pub fn capture(history: &mut Value, record: &Value, world: &Value) -> Result<()> {
    let plan = &world["regional_plan"];
    let id = s(&world["regional_graph"]["world"]);
    if !plan.is_object() || id.is_empty() {
        return Ok(());
    }
    if !history["replay"].is_object() {
        history["replay"] = json!({"version":1,"streams":{}});
    }
    let day = i(&record["day"]);
    let census_scope = "regional";
    if history["replay"]["streams"].get(id).is_none() {
        let mut ident = identity(plan);
        ident["plan_sha256"] = json!(plan_digest(plan));
        history["replay"]["streams"][id] = json!({"identity":ident,"census_scope":census_scope,"first_day":day,"last_day":day,"count":0,"index":{},"blocks":[],"tail":[],"tail_bytes":0,"last_frame":{}});
    }
    let cursor = i(&history["sequence"]);
    let stream = &mut history["replay"]["streams"][id];
    let mut metadata = stream["identity"].clone();
    metadata
        .as_object_mut()
        .ok_or("Invalid replay identity")?
        .remove("plan_sha256");
    if !same(&metadata, &identity(plan)) || stream["census_scope"] != census_scope {
        return Err("Replay generation identity changed without a new world ID".into());
    }
    let count = i(&stream["count"]);
    let last = i(&stream["last_day"]);
    if count > 0 && day < last {
        return Ok(());
    }
    let mut frame = json!({});
    frame["snapshot"] = canonical(record);
    frame["atlas"] = catalog(world, record);
    let mut row = json!({"day":day,"at":record["at"],"cursor":cursor,"base_day":-1});
    let replacing = count > 0 && day == last;
    if replacing {
        let old = stream["tail"]
            .as_array_mut()
            .ok_or("Replay tail must be an array")?
            .pop()
            .ok_or("Replay replacement lacks a tail")?;
        stream["tail_bytes"] = json!(i(&stream["tail_bytes"]) - codec::text_len(&old) as i64);
    } else {
        if array(&stream["tail"]).len() >= 32 || i(&stream["tail_bytes"]) >= 262144 {
            let mut block = codec::pack(array(&stream["tail"]))?;
            block["days"] = json!(array(&stream["tail"])
                .iter()
                .map(|r| r["day"].clone())
                .collect::<Vec<_>>());
            stream["blocks"]
                .as_array_mut()
                .ok_or("Replay blocks must be an array")?
                .push(block);
            stream["tail"] = json!([]);
            stream["tail_bytes"] = json!(0);
        }
        stream["index"][day.to_string()] = json!(array(&stream["blocks"]).len());
        stream["count"] = json!(count + 1);
    }
    if array(&stream["tail"]).is_empty() || replacing || day != last + 1 {
        row["keyframe"] = frame.clone();
    } else {
        row["base_day"] = json!(last);
        row["patch"] = Value::Array(delta(&stream["last_frame"], &frame));
    }
    stream["tail_bytes"] = json!(i(&stream["tail_bytes"]) + codec::text_len(&row) as i64);
    stream["tail"]
        .as_array_mut()
        .ok_or("Replay tail must be an array")?
        .push(row);
    stream["last_frame"] = frame;
    stream["last_day"] = json!(day);
    Ok(())
}
pub fn at_day(history: &Value, world_id: &str, day: i64) -> Result<Option<Value>> {
    let stream = &history["replay"]["streams"][world_id];
    let Some(index) = stream["index"].get(day.to_string()) else {
        return Ok(None);
    };
    let block = i(index) as usize;
    let blocks = array(&stream["blocks"]);
    let rows = if block == blocks.len() {
        array(&stream["tail"]).to_vec()
    } else {
        codec::decode(blocks.get(block).ok_or("Replay index exceeds blocks")?, 32)?
    };
    let mut frame = Value::Object(Map::new());
    let mut previous = -1;
    for row in rows {
        if let Some(keyframe) = row.get("keyframe") {
            if !keyframe.is_object() || i(&row["base_day"]) != -1 {
                return Err("Invalid replay keyframe".into());
            }
            frame = keyframe.clone();
        } else {
            if previous < 0 || i(&row["base_day"]) != previous || i(&row["day"]) != previous + 1 {
                return Err("Replay patch does not follow its recorded base".into());
            }
            apply_delta(&mut frame, &row["patch"])?;
        }
        previous = i(&row["day"]);
        if previous == day {
            return Ok(Some(frame));
        }
    }
    Err("Replay index points to a missing day".into())
}
pub fn binding_errors(history: &Value, world_id: &str, plan: &Value) -> Vec<String> {
    let stream = &history["replay"]["streams"][world_id];
    if !stream.is_object() {
        return vec![];
    }
    let mut saved = stream["identity"].clone();
    let Some(map) = saved.as_object_mut() else {
        return vec!["Invalid replay identity".into()];
    };
    let digest = map.remove("plan_sha256").unwrap_or(Value::Null);
    if !same(&saved, &identity(plan)) || s(&digest) != plan_digest(plan) {
        return vec!["Historical replay belongs to a different frozen regional plan".into()];
    }
    vec![]
}

/// Check saved observations without executing resident or world rules.
pub fn validate(history: &Value, now: i64) -> Vec<String> {
    match validate_streams(history, now) {
        Ok(()) => Vec::new(),
        Err(error) => vec![error],
    }
}
fn validate_streams(history: &Value, now: i64) -> Result<()> {
    use crate::util::whole;
    let Some(replay) = history.get("replay") else {
        return Ok(());
    };
    if replay["version"] != 1
        || replay.as_object().map_or(0, |m| m.len()) != 2
        || replay["streams"]
            .as_object()
            .map_or(true, |m| m.len() > 4096)
    {
        return Err("Invalid replay streams".into());
    }
    for (world, stream) in replay["streams"].as_object().unwrap() {
        if world.is_empty()
            || world.len() > 256
            || stream.as_object().map_or(0, |m| m.len()) != 10
            || !stream["identity"].is_object()
            || !["local", "regional"].contains(&s(&stream["census_scope"]))
            || !whole(&stream["first_day"], 0, now / crate::DAY)
            || !whole(
                &stream["last_day"],
                i(&stream["first_day"]),
                now / crate::DAY,
            )
            || !whole(&stream["count"], 1, 1_000_001)
            || stream["index"]
                .as_object()
                .map_or(true, |m| m.len() as i64 != i(&stream["count"]))
            || !stream["blocks"].is_array()
            || !stream["tail"].is_array()
            || array(&stream["tail"]).is_empty()
            || array(&stream["tail"]).len() > 32
        {
            return Err("Invalid replay stream metadata".into());
        }
        let identity = &stream["identity"];
        if array(&identity["chunk_grid"]).len() != 2
            || !array(&identity["chunk_grid"])
                .iter()
                .all(|n| whole(n, 2, 512))
            || array(&identity["dimensions"]).len() != 2
            || !array(&identity["dimensions"])
                .iter()
                .all(|n| whole(n, 1, 65536))
            || !identity["plan_sha256"]
                .as_str()
                .is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err("Invalid replay frozen plan identity".into());
        }
        let mut previous = -1;
        let mut previous_at = -1;
        let mut cursor = 0;
        let mut count = 0;
        let mut first = -1;
        let mut last = Value::Null;
        let blocks = array(&stream["blocks"]);
        for block_number in 0..=blocks.len() {
            let candidate = if block_number < blocks.len() {
                crate::validation_reuse::candidate(&blocks[block_number], Some(world))
            } else {
                None
            };
            if let Some(headers) = candidate.as_ref().and_then(crate::validation_reuse::replay) {
                crate::validation_reuse::reused_block();
                for (position, row) in headers.iter().enumerate() {
                    crate::validation_reuse::reused_row();
                    let day = row.day;
                    if !whole(&json!(day), previous + 1, now / crate::DAY)
                        || !whole(&json!(row.at), 0.max(previous_at), now)
                        || row.at / crate::DAY != day
                        || !whole(&json!(row.cursor), cursor, i(&history["sequence"]))
                        || !whole(&json!(row.base), -1, day - 1)
                        || !whole(
                            &stream["index"][day.to_string()],
                            block_number as i64,
                            block_number as i64,
                        )
                        || (position == 0 && !row.keyframe)
                        || i(&blocks[block_number]["days"][position]) != day
                    {
                        return Err("Invalid replay row frontier/index".into());
                    }
                    if row.keyframe {
                        if row.base != -1 {
                            return Err("Invalid replay keyframe base".into());
                        }
                    } else if row.base != previous || day != previous + 1 {
                        return Err("Broken replay delta chain".into());
                    }
                    if first < 0 {
                        first = day;
                    }
                    previous = day;
                    previous_at = row.at;
                    cursor = row.cursor;
                    count += 1;
                }
                // Every block, including the mandatory nonempty tail, begins
                // with a keyframe. No subsequent block uses this block's frame.
                // The tail is always reconstructed and compared to last_frame.
                continue;
            }
            let mut headers = candidate.map(|_| Vec::new());
            let decoded;
            let rows = if block_number == blocks.len() {
                array(&stream["tail"])
            } else {
                let block = &blocks[block_number];
                if block.as_object().map_or(0, |m| m.len()) != 6
                    || !block["days"].is_array()
                    || array(&block["days"]).len() as i64 != i(&block["count"])
                {
                    return Err("Invalid replay block metadata".into());
                }
                decoded = codec::decode(block, 32)?;
                &decoded
            };
            let mut frame = Value::Object(Map::new());
            let mut tail_bytes = 0;
            for (position, row) in rows.iter().enumerate() {
                let day = i(&row["day"]);
                if row.as_object().map_or(0, |m| m.len()) != 5
                    || row.get("keyframe").is_some() == row.get("patch").is_some()
                    || !whole(&row["day"], previous + 1, now / crate::DAY)
                    || !whole(&row["at"], 0.max(previous_at), now)
                    || i(&row["at"]) / crate::DAY != day
                    || !whole(&row["cursor"], cursor, i(&history["sequence"]))
                    || !whole(&row["base_day"], -1, day - 1)
                    || !whole(
                        &stream["index"][day.to_string()],
                        block_number as i64,
                        block_number as i64,
                    )
                    || (position == 0 && row.get("keyframe").is_none())
                    || (block_number < blocks.len()
                        && i(&blocks[block_number]["days"][position]) != day)
                {
                    return Err("Invalid replay row frontier/index".into());
                }
                if let Some(keyframe) = row.get("keyframe") {
                    if row["base_day"] != -1 {
                        return Err("Invalid replay keyframe base".into());
                    }
                    frame = keyframe.clone();
                } else {
                    if i(&row["base_day"]) != previous || day != previous + 1 {
                        return Err("Broken replay delta chain".into());
                    }
                    apply_delta(&mut frame, &row["patch"])?;
                }
                if frame.as_object().map_or(0, |m| m.len()) != 2
                    || frame["snapshot"]["day"] != row["day"]
                    || frame["snapshot"]["at"] != row["at"]
                    || frame["snapshot"]["region_world"] != *world
                    || !crate::history::valid_snapshot(&frame["snapshot"], now)
                    || !frame["atlas"].is_object()
                    || frame["atlas"].as_object().unwrap().len() != 4
                    || ["sites", "roads", "factions", "groups"].iter().any(|k| {
                        frame["atlas"][k]
                            .as_object()
                            .map_or(true, |m| m.len() > 4096)
                    })
                {
                    return Err("Invalid replay census or atlas".into());
                }
                if let Some(rows) = headers.as_mut() {
                    match (
                        crate::validation_reuse::integer(&row["day"]),
                        crate::validation_reuse::integer(&row["at"]),
                        crate::validation_reuse::integer(&row["cursor"]),
                        crate::validation_reuse::integer(&row["base_day"]),
                    ) {
                        (Some(day), Some(at), Some(cursor), Some(base)) => {
                            rows.push(crate::validation_reuse::ReplayHeader {
                                day,
                                at,
                                cursor,
                                base,
                                keyframe: row.get("keyframe").is_some(),
                            })
                        }
                        _ => headers = None,
                    }
                }
                if first < 0 {
                    first = day;
                }
                previous = day;
                previous_at = i(&row["at"]);
                cursor = i(&row["cursor"]);
                count += 1;
                // Archived bytes/count/checksums were verified by decode above.
                // Only the active tail has a saved canonical-size field to check.
                if block_number == blocks.len() {
                    tail_bytes += codec::text_len(row) as i64;
                }
            }
            if block_number == blocks.len() && !whole(&stream["tail_bytes"], tail_bytes, tail_bytes)
            {
                return Err("Replay active tail size mismatch".into());
            }
            last = frame;
            if let (Some(key), Some(rows)) = (candidate, headers) {
                crate::validation_reuse::admit_replay(key, rows);
            }
        }
        if count != i(&stream["count"])
            || first != i(&stream["first_day"])
            || previous != i(&stream["last_day"])
            || !same(&last, &stream["last_frame"])
        {
            return Err("Replay stream frontier/base mismatch".into());
        }
    }
    Ok(())
}

#[test]
fn delta_paths_are_independent_and_keep_canonical_equivalence() {
    let mut old = json!({"gone":1,"a":{"b":[1,2],"c":0},"z":{"a":0}});
    let new = json!({"a":{"b":[1,2.0],"d":[2,3]},"z":{"a":1}});
    let changes = Value::Array(delta(&old, &new));
    assert_eq!(
        changes,
        json!([
            {"path":["gone"],"remove":true},
            {"path":["a","c"],"remove":true},
            {"path":["a","d"],"value":[2,3]},
            {"path":["z","a"],"value":1}
        ])
    );
    apply_delta(&mut old, &changes).unwrap();
    assert!(same(&old, &new));
}
