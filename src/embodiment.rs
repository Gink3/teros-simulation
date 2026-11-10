//! Portable identity/body ownership at the standalone boundary. Godot scene
//! attachment, local inventory capture and local health damage remain frontend operations.
use crate::util::{array, i, s, whole};
use serde_json::{json, Value};
const BODY_FIELDS: &[&str] = &[
    "id",
    "name",
    "role",
    "race_id",
    "class_id",
    "position",
    "home",
    "work",
    "equipment",
    "inventory",
    "inventory_states",
    "inventory_positions",
    "inventory_groups",
    "slot_states",
    "skill_levels",
    "factions",
    "wander_radius",
    "disposition",
    "behavior_tick",
    "destination",
    "greeting",
    "dialogue",
    "trade_items",
    "teaches",
    "restock",
    "restock_state",
    "life",
    "tool_jobs",
    "tool_job_receipt",
    "routine",
    "journey",
    "occupation",
    "world_person",
];
const LIFE_FIELDS: &[&str] = &[
    "id",
    "display_name",
    "glyph",
    "tint",
    "faction",
    "position",
    "home",
    "attributes",
    "base_stats",
    "modifiers",
    "resources",
    "resistances",
    "immunities",
    "cooldowns",
    "status_effects",
    "state",
    "sight",
    "xp_reward",
];
const IDENTITY: &[&str] = &["id", "display_name", "position", "home", "faction"];
fn text(v: &Value, max: usize) -> bool {
    v.is_string() && !s(v).is_empty() && s(v).chars().count() <= max
}
fn point(v: &Value, width: i64, height: i64) -> bool {
    array(v).len() == 2 && whole(&v[0], 0, width - 1) && whole(&v[1], 0, height - 1)
}
pub fn valid_reference(v: &Value) -> bool {
    v.as_object().map_or(0, |m| m.len()) == 2 && text(&v["world"], 256) && text(&v["person"], 256)
}
pub fn portable_errors(state: &Value) -> Vec<String> {
    if state["embodiments"]["records"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .any(|r| r["mode"] == "local")
    {
        vec!["Standalone advancement needs released resident bodies; a local body still belongs to its physical floor".into()]
    } else {
        vec![]
    }
}
fn portable_body(body: &Value, dimensions: &Value) -> bool {
    if body.as_object().map_or(true, |m| {
        m.keys().any(|k| !BODY_FIELDS.contains(&k.as_str()))
    }) || !text(&body["name"], 80)
        || !["resident", "trader", "smith", "innkeeper"].contains(&s(&body["role"]))
        || !body["life"]["state"].is_string()
    {
        return false;
    }
    if body["life"]["resources"]
        .as_object()
        .map_or(true, |m| m.values().any(|v| !whole(v, 0, 1_000_000_000)))
        || body["life"].as_object().map_or(true, |m| {
            m.keys()
                .any(|k| !LIFE_FIELDS.contains(&k.as_str()) || IDENTITY.contains(&k.as_str()))
        })
    {
        return false;
    }
    for key in ["position", "home", "work"] {
        if !point(&body[key], i(&dimensions[0]), i(&dimensions[1])) {
            return false;
        }
    }
    if !body["equipment"].is_object()
        || !body["slot_states"].is_object()
        || !body["inventory"].is_array()
        || array(&body["inventory"]).len() > 2048
        || !body["inventory_states"].is_array()
        || !body["inventory_positions"].is_array()
        || !body["inventory_groups"].is_array()
        || array(&body["inventory"]).len() != array(&body["inventory_states"]).len()
        || array(&body["inventory"]).len() != array(&body["inventory_positions"]).len()
        || !body["factions"].is_array()
        || array(&body["factions"]).is_empty()
        || array(&body["factions"]).len() > 8
    {
        return false;
    }
    if array(&body["inventory"]).iter().any(|v| !text(v, 128)) {
        return false;
    }
    let mut factions = std::collections::BTreeSet::new();
    for f in array(&body["factions"]) {
        if !text(f, 128) || !factions.insert(s(f)) {
            return false;
        }
    }
    for (n, _) in array(&body["inventory"]).iter().enumerate() {
        if !body["inventory_states"][n].is_object()
            || !point(&body["inventory_positions"][n], 128, 128)
        {
            return false;
        }
    }
    LIFE_FIELDS
        .iter()
        .filter(|k| !IDENTITY.contains(k))
        .all(|key| body["life"].get(*key).is_some())
}
pub fn errors(world: &Value) -> Vec<String> {
    let state = &world["society"];
    let Some(model) = state.get("embodiments") else {
        return Vec::new();
    };
    let day = i(&world["regional_graph"]["simulation_day"]);
    let version = i(&model["version"]);
    if !whole(&model["version"], 1, 2)
        || model.as_object().map_or(0, |m| m.len()) != 5 + usize::from(version == 2)
        || !whole(&model["started_day"], 0, day)
        || !model["records"].is_object()
        || !whole(
            &model["sequence"],
            model["records"].as_object().map_or(0, |m| m.len()) as i64,
            model["records"].as_object().map_or(0, |m| m.len()) as i64,
        )
        || !model["origin"].is_string()
    {
        return vec!["Invalid resident embodiment registry".into()];
    }
    if version == 2 {
        let legacy = &model["legacy_activity"];
        let mut seen = std::collections::BTreeSet::new();
        if !legacy.is_array()
            || array(legacy).len() > 64
            || array(legacy).iter().any(|v| {
                !text(v, 256) || model["records"].get(s(v)).is_none() || !seen.insert(s(v))
            })
        {
            return vec!["Invalid legacy activity migration roster".into()];
        }
    }
    let mut actors = std::collections::BTreeSet::new();
    for (id, r) in model["records"].as_object().unwrap() {
        let activity = r.get("activity_policy").is_some();
        let dims = &r["dimensions"];
        if state["people"].get(id).is_none()
            || r.as_object().map_or(0, |m| m.len()) != 7 + 2 * usize::from(activity)
            || !text(&r["actor_id"], 128)
            || !s(&r["actor_id"]).contains(':')
            || !actors.insert(s(&r["actor_id"]))
            || !text(&r["instance"], 256)
            || !array(&world["regional_graph"]["sites"])
                .iter()
                .any(|v| v["kind"] == "settlement" && v["id"] == r["anchor_site"])
            || array(dims).len() != 2
            || array(dims).iter().any(|n| !whole(n, 1, 640))
            || !whole(&r["epoch"], 1, 2_147_483_647)
            || !["local", "distant"].contains(&s(&r["mode"]))
            || !r["body"].is_object()
        {
            return vec!["Invalid resident body authority".into()];
        }
        if version == 2 && activity == array(&model["legacy_activity"]).contains(&json!(id)) {
            return vec!["Resident lost original activity authority".into()];
        }
        if activity
            && (r["activity_policy"] != "regional_projection_v1"
                || !whole(
                    &r["activity_started_at"],
                    i(&model["started_day"]) * crate::DAY,
                    (day + 1) * crate::DAY - 1,
                )
                || (!r["body"].as_object().unwrap().is_empty()
                    && (!r["body"].get("tool_jobs").unwrap_or(&json!([])).is_array()
                        || !array(&r["body"]["tool_jobs"]).is_empty())))
        {
            return vec!["Invalid resident activity authority".into()];
        }
        let body = &r["body"];
        if r["mode"] == "local" {
            if !body.as_object().unwrap().is_empty() {
                return vec!["A local resident has a second inventory owner".into()];
            }
            continue;
        }
        if [
            "id",
            "name",
            "role",
            "position",
            "home",
            "work",
            "factions",
            "equipment",
            "inventory",
            "inventory_states",
            "slot_states",
            "inventory_positions",
            "inventory_groups",
            "life",
            "world_person",
        ]
        .iter()
        .any(|k| body.get(*k).is_none())
            || body["id"] != r["actor_id"]
            || body["name"] != state["people"][id]["name"]
            || !valid_reference(&body["world_person"])
            || body["world_person"]["world"] != state["world"]
            || s(&body["world_person"]["person"]) != id
            || !body["life"].is_object()
            || !body["life"]["resources"].is_object()
            || !whole(&body["life"]["resources"]["health"], 0, 100_000)
            || (state["people"][id]["alive"] == true)
                != (i(&body["life"]["resources"]["health"]) > 0)
            || !portable_body(body, dims)
        {
            return vec!["Invalid sole distant body snapshot".into()];
        }
    }
    Vec::new()
}
pub fn synchronize_deaths(world: &mut Value) {
    let ids: Vec<_> = world["society"]["embodiments"]["records"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .filter(|id| {
            world["society"]["embodiments"]["records"][id]["mode"] == "distant"
                && world["society"]["people"][id]["alive"] != true
        })
        .collect();
    for id in ids {
        let body = &mut world["society"]["embodiments"]["records"][&id]["body"];
        body["life"]["resources"]["health"] = json!(0);
        body["life"]["state"] = json!("dead");
    }
}
#[cfg(test)]
mod tests{
use super::*;
fn world()->Value{
    serde_json::from_str(r#"{"regional_graph":{"simulation_day":0,"sites":[{"id":"s","kind":"settlement"}]},"society":{"world":"w","people":{"p":{"name":"Pax","alive":true}},"embodiments":{"version":1,"started_day":0,"sequence":1,"origin":"declared released body","records":{"p":{"actor_id":"npc:p","instance":"exterior:1","anchor_site":"s","dimensions":[128,128],"epoch":1,"mode":"distant","body":{"id":"npc:p","name":"Pax","role":"resident","position":[1,1],"home":[1,1],"work":[2,2],"equipment":{},"inventory":["item:axe"],"inventory_states":[{}],"inventory_positions":[[0,0]],"inventory_groups":[],"slot_states":{},"factions":["town:a"],"world_person":{"world":"w","person":"p"},"life":{"glyph":"@","tint":"white","attributes":{},"base_stats":{},"modifiers":{},"resources":{"health":10},"resistances":{},"immunities":[],"cooldowns":{},"status_effects":[],"state":"alive","sight":8,"xp_reward":0}}}}}}}"#).unwrap()
}
#[test]
fn distant_death_preserves_the_sole_inventory_and_identity(){let mut w=world();assert!(errors(&w).is_empty(),"{:?}",errors(&w));let inventory=w["society"]["embodiments"]["records"]["p"]["body"]["inventory"].clone();w["society"]["people"]["p"]["alive"]=json!(false);assert!(!errors(&w).is_empty());synchronize_deaths(&mut w);assert!(errors(&w).is_empty(),"{:?}",errors(&w));assert_eq!(w["society"]["embodiments"]["records"]["p"]["body"]["inventory"],inventory);assert_eq!(w["society"]["embodiments"]["records"]["p"]["body"]["life"]["state"],"dead");let saved=w.clone();synchronize_deaths(&mut w);assert_eq!(w,saved);}
#[test]
fn standalone_execution_cannot_claim_a_local_body(){let mut w=world();w["society"]["embodiments"]["records"]["p"]["mode"]=json!("local");w["society"]["embodiments"]["records"]["p"]["body"]=json!({});assert!(errors(&w).is_empty());assert!(!portable_errors(&w["society"]).is_empty());w["society"]["embodiments"]["records"]["p"]["body"]=json!({"inventory":["item:axe"]});assert!(!errors(&w).is_empty());}
}
