//! Named inhabitants, household choices, labor, reproduction and civic state.
//!
//! The persisted world remains JSON at the domain boundary to retain legacy fields.
use serde_json::{json, Map, Value};
mod workers;
pub(crate) use workers::available_workers_from_roster;
pub(crate) use workers::{members_from_physical_roster, physical_members};
pub mod assets;
pub mod communities;
pub mod cofounding;
pub mod neighborhoods;
pub mod contested;
pub mod development;
pub mod works;
pub mod frontier;
pub mod frontier_day;
pub mod leadership;
pub mod migration;
pub mod organizations;
pub mod politics;
pub mod learned_values;
pub mod social_learning;
pub mod value_salience;
pub mod upbringing;
pub mod cultures;
pub mod magic;
pub mod reproduction;
pub mod ruins;
pub mod survival;
pub mod food_budget;
pub mod food_context;
pub mod food_aid;
pub mod household_planning;
pub mod recovery_appraisal;
pub mod recovery_context;
pub mod recovery_review;
pub mod recovery_intention;
pub mod recovery_planning;

/// Read the named society model from a world export.
fn society(world: &Value) -> Option<&Value> {
    world.get("society")
}
fn society_mut(world: &mut Value) -> Option<&mut Value> {
    world.get_mut("society")
}
fn integer(v: &Value, fallback: i64) -> i64 {
    v.as_i64()
        .or_else(|| v.as_f64().filter(|n| n.fract() == 0.0).map(|n| n as i64))
        .unwrap_or(fallback)
}
fn strv(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

const WORK_KINDS: &[&str] = &[
    "monster_hunt",
    "regional_expedition",
    "artisan_work",
    "settlement_food_day",
    "road_maintenance",
    "road_construction",
    "settlement_migration",
    "displacement_departure",
    "group_travel_step",
    "bandit_food_raid",
    "bandit_plan",
    "bandit_depart",
    "bandit_cancel",
    "group_refounding",
    "stock_to_group",
    "scout_departure",
    "bandit_scout_departure",
    "scout_travel",
    "site_scouting",
    "scout_residence",
    "settlement_timber",
    "settlement_build",
    "resident_migration_departure",
    "migrant_travel",
    "migrant_residence",
    "farm_prepare",
    "farm_sow",
    "farm_tend",
    "farm_harvest",
    "connection_survey",
    "connection_timber",
    "connection_build",
    "connection_cancel",
    "connection_upkeep_timber",
    "connection_maintain",
    "commerce_order",
    "commerce_cancel",
    "commerce_departure",
    "commerce_sale",
    "commerce_travel",
    "commerce_replan",
    "commerce_residence",
    "association_meet",
    "association_meet_consent",
    "association_invite",
    "association_endorse",
    "association_ratify",
    "association_leave",
    "coordinator_nominate",
    "coordinator_ballot",
    "coordinator_accept",
    "authority_challenge",
    "authority_declare",
    "authority_response",
    "authority_withdraw",
    "militia_call",
    "militia_volunteer",
    "militia_cancel",
    "militia_authorize",
    "militia_duty",
    "militia_return",
    "militia_recover",
    "campaign_start",
    "campaign_join",
    "campaign_leave",
    "campaign_close",
    "tool_timber",
    "tool_repair",
    "admission_response",
    "clash_order",
    "clash_attack",
    "clash_defend",
    "office_yield",
    "office_accept",
    "office_seize",
    "seizure_back",
    "seizure_resist",
    "institution_propose",
    "institution_vote",
    "institution_enact",
    "institution_contribute",
    "institution_reform",
    "institution_respond",
];
const INTENTIONAL: &[&str] = &[
    "monster_hunt",
    "regional_expedition",
    "artisan_work",
    "bandit_food_raid",
    "bandit_plan",
    "bandit_depart",
    "bandit_cancel",
    "displacement_departure",
    "group_travel_step",
    "group_arrival",
    "group_refounding",
    "road_maintenance",
    "road_construction",
    "settlement_migration",
    "stock_to_group",
    "scout_departure",
    "bandit_scout_departure",
    "scout_travel",
    "site_scouting",
    "scout_residence",
    "settlement_timber",
    "settlement_build",
    "resident_migration_departure",
    "migrant_travel",
    "migrant_residence",
    "farm_prepare",
    "farm_sow",
    "farm_tend",
    "farm_harvest",
    "connection_survey",
    "connection_timber",
    "connection_build",
    "connection_cancel",
    "connection_upkeep_timber",
    "connection_maintain",
    "commerce_order",
    "commerce_cancel",
    "commerce_departure",
    "commerce_sale",
    "commerce_travel",
    "commerce_replan",
    "commerce_residence",
    "association_meet",
    "association_meet_consent",
    "association_invite",
    "association_endorse",
    "association_ratify",
    "association_leave",
    "coordinator_nominate",
    "coordinator_ballot",
    "coordinator_accept",
    "authority_challenge",
    "authority_declare",
    "authority_response",
    "authority_withdraw",
    "militia_call",
    "militia_volunteer",
    "militia_cancel",
    "militia_authorize",
    "militia_duty",
    "militia_return",
    "militia_recover",
    "campaign_start",
    "campaign_join",
    "campaign_leave",
    "campaign_close",
    "tool_timber",
    "tool_repair",
    "admission_response",
    "clash_order",
    "clash_attack",
    "clash_defend",
    "office_yield",
    "office_accept",
    "office_seize",
    "seizure_back",
    "seizure_resist",
    "institution_propose",
    "institution_vote",
    "institution_enact",
    "institution_contribute",
    "institution_reform",
    "institution_respond",
];

fn category(kind: &str) -> &str {
    if ["group_travel_step", "group_arrival", "bandit_depart"].contains(&kind) {
        "travel"
    } else if [
        "displacement_departure",
        "settlement_migration",
        "resident_migration_departure",
    ]
    .contains(&kind)
    {
        "migration"
    } else if [
        "road_maintenance",
        "road_construction",
        "settlement_build",
        "farm_prepare",
        "connection_build",
        "connection_maintain",
        "tool_repair",
    ]
    .contains(&kind)
    {
        "construction"
    } else if [
        "campaign_start",
        "campaign_join",
        "campaign_leave",
        "campaign_close",
        "office_yield",
        "office_accept",
        "admission_response",
    ]
    .contains(&kind)
    {
        "organize"
    } else if [
        "bandit_food_raid",
        "bandit_plan",
        "clash_order",
        "clash_attack",
        "clash_defend",
        "office_seize",
        "seizure_back",
        "seizure_resist",
    ]
    .contains(&kind)
    {
        "raid"
    } else if [
        "group_refounding",
        "scout_residence",
        "migrant_residence",
        "commerce_residence",
        "bandit_cancel",
    ]
    .contains(&kind)
    {
        "settle"
    } else if ["scout_departure", "bandit_scout_departure", "site_scouting"].contains(&kind) {
        "scout"
    } else if [
        "scout_travel",
        "migrant_travel",
        "connection_survey",
        "commerce_travel",
        "commerce_replan",
    ]
    .contains(&kind)
    {
        "travel"
    } else if kind == "commerce_departure" {
        "trade"
    } else if [
        "association_meet",
        "association_invite",
        "association_ratify",
        "coordinator_nominate",
        "coordinator_accept",
        "authority_challenge",
        "authority_response",
        "authority_withdraw",
        "institution_propose",
        "institution_enact",
        "institution_reform",
        "institution_respond",
    ]
    .contains(&kind)
    {
        "organize"
    } else if [
        "association_meet_consent",
        "association_endorse",
        "coordinator_ballot",
        "authority_declare",
        "institution_vote",
    ]
    .contains(&kind)
    {
        "associate"
    } else if kind == "association_leave" {
        "political_exit"
    } else if kind == "institution_contribute" {
        "contribute"
    } else {
        "work"
    }
}
fn contested_choice(person: &Value, proposal: &Value, base: i64) -> i64 {
    match strv(&proposal["kind"]) {
        "authority_challenge" => {
            let satisfaction = &person["politics"]["satisfaction"];
            (integer(
                &person["weights"]["authority_challenge"],
                if satisfaction.is_null() {
                    base
                } else {
                    base + (100 - integer(satisfaction, 0)) / 5
                },
            ))
            .max(0)
        }
        "authority_withdraw" => {
            let hunger = &person["politics"]["components"]["food"];
            let pressure = &proposal["pressure"];
            let fallback =
                (if !hunger.is_null() && integer(hunger, 100) < 50 {
                    50 - integer(hunger, 100)
                } else {
                    0
                }) + if integer(&pressure["loyalist"], 0) > integer(&pressure["challenger"], 0) {
                    30
                } else {
                    0
                };
            integer(&person["weights"]["authority_withdraw"], fallback).max(0)
        }
        _ => base,
    }
}
fn office_handover_choice(person: &Value, proposal: &Value, base: i64) -> i64 {
    let kind = strv(&proposal["kind"]);
    integer(
        &person["weights"][kind],
        if kind == "office_yield" {
            base / 4
        } else {
            base
        },
    )
    .max(0)
}
fn office_seizure_choice(person: &Value, proposal: &Value, base: i64) -> i64 {
    let kind = strv(&proposal["kind"]);
    integer(
        &person["weights"][kind],
        if kind == "office_seize" {
            base / 10
        } else {
            base
        },
    )
    .max(0)
}
fn initialize_institutions(state: &mut Value, day: i64) {
    if state.get("institutions").is_none() {
        state["institutions"] = json!({"version":1,"started_day":day,"last_day":day,"sequence":0,"autonomous":true,"proposals":{},"polities":{},"treasuries":{},"mandates":{}})
    }
    if state.get("contested_authority").is_none() {
        state["contested_authority"] = json!({"version":1,"started_day":day,"last_day":day,"sequence":0,"cases":{},"origin":"no earlier contests inferred"})
    }
    if state.get("militia").is_none() {
        state["militia"] = json!({"version":1,"started_day":day,"last_day":day,"sequence":0,"calls":{},"records":{},"assignments":{},"ledger":{},"opening_axes":-1,"equipment_day":-1,"origin":"equipment enrollment starts at first actual call; no earlier armed service inferred"})
    }
}

fn entity_name(state: &Value, id: &str) -> String {
    for (root, rows) in [("campaigns", "records"), ("organizations", "movements")] {
        if let Some(name) = state[root][rows][id]["name"].as_str() {
            return name.to_owned();
        }
    }
    for root in ["people", "sites", "factions", "groups"] {
        if let Some(name) = state[root][id]["name"].as_str() {
            return name.to_owned();
        }
    }
    id.to_owned()
}

/// Return living named residents in a location, in stable identity order.
pub fn members(world: &Value, location: &str) -> Vec<String> {
    let Some(state) = society(world) else {
        return vec![];
    };
    members_in_state(state, location)
}

/// Return living named residents from a society state, using an authoritative
/// household roster when available and a location scan for other locations.
pub fn members_in_state(state: &Value, location: &str) -> Vec<String> {
    let _profile_scope = crate::profiling::scope("residents.members");
    let mut ids: Vec<String> = if let Some(roster) =
        state["frontier"]["parties"][location]["household_members"].as_array()
    {
        roster
            .iter()
            .filter_map(|v| {
                let id = strv(v);
                let p = &state["people"][id];
                (p["alive"] == true && strv(&p["location"]) == location).then(|| id.to_owned())
            })
            .collect()
    } else {
        state["people"]
            .as_object()
            .into_iter()
            .flat_map(|people| people.iter())
            .filter_map(|(id, p)| {
                (p["alive"] == true && strv(&p["location"]) == location).then(|| id.clone())
            })
            .collect()
    };
    ids.sort();
    ids
}

/// Historic expedition saves have a scalar. Larger groups use sorted IDs.
pub(crate) fn adventuring(state: &Value, id: &str) -> bool {
    let roster = &state["adventuring"];
    roster == id || roster.as_array().is_some_and(|ids| ids.iter().any(|v| v == id))
}

fn worker_has_workday(
    state: &Value,
    id: &str,
    day: i64,
    kind: &str,
    claims: Option<&Map<String, Value>>,
) -> bool {
    day - integer(&state["people"][id]["born_day"], day) >= 16 * 365
        && claims.map_or(true, |c| !c.contains_key(id))
        && integer(&state["people"][id]["campaign_recovery_until"], -1) < day
        && !adventuring(state, id)
        && crate::conflict::militia::permits(state, id, kind)
}

/// Test one named worker without materializing every resident at their location.
/// Keep household roster authority, current location, age, shared labor and
/// held-service restrictions identical to `available_workers_in_state`.
pub fn worker_available_in_state(
    state: &Value,
    person_id: &str,
    location: &str,
    day: i64,
    kind: &str,
) -> bool {
    let person = &state["people"][person_id];
    if person["alive"] != true
        || strv(&person["location"]) != location
        || state["frontier"]["parties"][location]["household_members"]
            .as_array()
            .is_some_and(|roster| !roster.iter().any(|id| strv(id) == person_id))
        || state
            .get("labor")
            .is_some_and(|l| integer(&l["day"], -1) > day)
    {
        return false;
    }
    let claims = state
        .get("labor")
        .filter(|l| integer(&l["day"], -1) == day)
        .and_then(|l| l.get("claims"))
        .and_then(Value::as_object);
    worker_has_workday(state, person_id, day, kind, claims)
}

/// Living adult residents not already committed to a different job that day.
pub fn available_workers(world: &Value, location: &str, day: i64) -> Vec<String> {
    available_workers_for_kind(world, location, day, "")
}

pub fn available_workers_for_kind(
    world: &Value,
    location: &str,
    day: i64,
    kind: &str,
) -> Vec<String> {
    let Some(state) = society(world) else {
        return vec![];
    };
    available_workers_in_state(state, location, day, kind)
}

pub fn available_workers_in_state(
    state: &Value,
    location: &str,
    day: i64,
    kind: &str,
) -> Vec<String> {
    let claims = state
        .get("labor")
        .filter(|l| integer(&l["day"], -1) == day)
        .and_then(|l| l.get("claims"))
        .and_then(Value::as_object);
    if state
        .get("labor")
        .is_some_and(|l| integer(&l["day"], -1) > day)
    {
        return vec![];
    }
    members_in_state(state, location)
        .into_iter()
        .filter(|id| worker_has_workday(state, id, day, kind, claims))
        .collect()
}

pub fn reserve_labor_in_state(
    state: &mut Value,
    day: i64,
    action_id: &str,
    kind: &str,
    location: &str,
    workers: &[String],
) -> bool {
    let old_day = integer(&state["labor"]["day"], -1);
    if old_day > day || workers.is_empty() {
        return false;
    }
    if old_day < day || !state["labor"].is_object() {
        state["labor"] = json!({"version":1,"day":day,"claims":{},"actions":{}});
    }
    if let Some(old) = state["labor"]["actions"].get(action_id) {
        return strv(&old["kind"]) == kind
            && strv(&old["location"]) == location
            && old["workers"] == json!(workers);
    }
    let mut seen = std::collections::BTreeSet::new();
    for id in workers {
        let p = &state["people"][id];
        if !seen.insert(id)
            || p.is_null()
            || p["alive"] != true
            || strv(&p["location"]) != location
            || day - integer(&p["born_day"], day) < 16 * 365
            || state["labor"]["claims"].get(id).is_some()
            || integer(&p["campaign_recovery_until"], -1) >= day
            || adventuring(state, id)
            || !crate::conflict::militia::permits(state, id, kind)
        {
            return false;
        }
    }
    state["labor"]["actions"][action_id] =
        json!({"kind":kind,"location":location,"workers":workers});
    for id in workers {
        state["labor"]["claims"][id] = json!(action_id);
    }
    true
}

pub fn admitted(state: &Value, site: &str, household: &str) -> bool {
    cofounding::foundation::resident_rights(state,site,household) || state["admissions"]["records"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .any(|r| {
            strv(&r["site"]) == site
                && strv(&r["household"]) == household
                && strv(&r["status"]) == "admitted"
        })
}
pub fn resident_households(state: &Value, site: &str) -> Vec<String> {
    let mut out = vec![];
    for (id, p) in state["frontier"]["parties"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
    {
        if strv(&p["status"]) == "established"
            && strv(&p["settlement_id"]) == site
            && p["household_members"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|v| {
                    state["people"][strv(v)]["alive"] == true
                        && strv(&state["people"][strv(v)]["location"]) == site
                })
        {
            out.push(id.clone())
        }
    }
    out.sort();
    out
}

/// Initialize the resident registry for existing exported settlements and groups.
/// Geography supplies names and places; this preserves census counts as explicit actors.
pub fn initialize(world: &mut Value) -> Result<(), String> {
    if world.get("regional_graph").is_none() {
        return Err("world export is missing regional_graph".into());
    }
    if society(world).is_some_and(|s| s.get("people").and_then(Value::as_object).is_some()) {
        let day = integer(&world["regional_graph"]["simulation_day"], 0);
        reproduction::initialize(world.get_mut("society").unwrap(), day);
        politics::initialize(world.get_mut("society").unwrap(), day);
        organizations::initialize_leadership(world.get_mut("society").unwrap(), day);
        return Ok(());
    }
    let graph = world.get("regional_graph").cloned().unwrap_or(Value::Null);
    let seed = integer(&world["seed"], 0);
    let mut people = Map::new();
    let mut sites = Map::new();
    let mut groups = Map::new();
    let mut factions = Map::new();
    let mut used = Map::new();
    for (field, entries) in [
        ("sites", graph.get("sites").and_then(Value::as_array)),
        ("groups", graph.get("groups").and_then(Value::as_array)),
    ] {
        for row in entries.into_iter().flatten() {
            let id = strv(&row["id"]);
            if id.is_empty() {
                continue;
            }
            if field == "sites" && strv(&row["kind"]) != "settlement" {
                continue;
            }
            let count = integer(&row["population"], 0).clamp(0, 100_000) as usize;
            if field == "sites" {
                sites.insert(id.to_owned(),json!({"name":row.get("name").cloned().unwrap_or(json!(id)),"theme":crate::geography::names::theme(row)}));
            } else {
                let source = strv(&row["source"]);
                let home = sites
                    .get(source)
                    .and_then(|v| v["name"].as_str())
                    .unwrap_or("the Frontier");
                groups.insert(
                    id.to_owned(),
                    json!({"name":format!("{home} travelers {}",groups.len()+1)}),
                );
            }
            for n in 0..count {
                let pid = format!("person/initial/{id}/{n}");
                let base = crate::geography::names::character(seed, &pid);
                let mut name = base.clone();
                let mut suffix = 2;
                while used.contains_key(&name) {
                    name = format!("{base} {suffix}");
                    suffix += 1;
                }
                used.insert(name.clone(), json!(true));
                let mut weights = Map::new();
                for (key, base, spread) in [
                    ("work", 75, 26),
                    ("travel", 65, 36),
                    ("migration", 60, 41),
                    ("construction", 70, 31),
                    ("raid", 50, 51),
                    ("settle", 80, 21),
                    ("wait", 5, 16),
                    ("family", 40, 41),
                    ("organize", 10, 21),
                    ("associate", 60, 31),
                    ("political_exit", 30, 1),
                    ("contribute", 20, 1),
                ] {
                    let roll = crate::geography::roll(seed, &pid, key, spread) as i64;
                    weights.insert(key.to_owned(), json!(base + roll));
                }
                let mut genes = Map::new();
                for trait_name in ["vigor", "stature", "temperament"] {
                    genes.insert(
                        trait_name.to_owned(),
                        json!([
                            30 + crate::geography::roll(seed, &pid, &format!("{trait_name}/a"), 41),
                            30 + crate::geography::roll(seed, &pid, &format!("{trait_name}/b"), 41)
                        ]),
                    );
                }
                weights.insert(
                    "family".into(),
                    json!(40 + crate::geography::roll(seed, &pid, "family", 41)),
                );
                people.insert(pid.clone(),json!({"id":pid,"name":name,"location":id,"origin":id,"alive":true,"born_day":-7300-(n as i64)*137,"decision_counter":0,"weights":weights,"sex":if crate::geography::roll(seed,&pid,"sex",2)==0 {"female"} else {"male"},"sex_source":"opening simulation assignment","genes":genes,"reproductive":{"supported_days":0,"last_birth_day":-10000,"attempt_counter":0,"pregnancy":{}}}));
            }
        }
    }
    let ideologies = [
        "monarchist",
        "republican",
        "socialist",
        "communist",
        "autocratic",
    ];
    if let Some(rows) = world["regional_graph"]["factions"].as_array_mut() {
        for faction in rows {
            let id = strv(&faction["id"]).to_owned();
            if id.is_empty() {
                continue;
            }
            let ideology =
                ideologies[crate::geography::roll(seed, &id, "ideology", ideologies.len())];
            let capital = strv(&faction["capital"]);
            let homeland = sites
                .get(capital)
                .and_then(|v| v["name"].as_str())
                .unwrap_or("the Frontier");
            let name = crate::geography::names::faction(seed, &id, ideology, homeland);
            faction["name"] = json!(name);
            factions.insert(id,json!({"name":name,"ideology":ideology,"origin":"initial condition; government evolution is not yet simulated"}));
        }
    }
    let started = integer(&graph["simulation_day"], 0);
    let state = json!({"version":1,"world":graph.get("world").cloned().unwrap_or(json!("")),"seed":seed,"started_day":started,"people":people,"sites":sites,"factions":factions,"groups":groups,"decisions":{},"decision_order":[],"pending":{},"sequence":0,"used_names":used,"reproduction":{"version":1,"started_day":started,"last_day":started,"rules":{"adult_years":18,"maternal_max_years":45,"paternal_max_years":65,"supported_days":30,"gestation_days":270,"birth_spacing_days":365,"attempt_interval_days":30,"twins_bps":200,"triplets_bps":20,"mutation_bps":100,"related_mutation_bps":500,"close_mutation_bps":1000}}});
    world["society"] = state;
    reproduction::initialize(world.get_mut("society").unwrap(), started);
    politics::initialize(world.get_mut("society").unwrap(), started);
    organizations::initialize(world.get_mut("society").unwrap(), started);
    initialize_institutions(world.get_mut("society").unwrap(), started);
    frontier::initialize(world)?;
    if world["generation_settings"]["founding_communities"] == "cooperative_v1" { communities::enable(world)?; }
    if world["generation_settings"]["social_friction"] == "neighbors_v1" { neighborhoods::enable(world)?; }
    world["generation_settings"]["initial_residents"] = json!(world["society"]["people"]
        .as_object()
        .map_or(0, |p| p.len()));
    Ok(())
}

/// Choose and persist an actor decision for a work proposal.
/// Shared named-choice, context, knowledge, and labor preparation for resident and economy proposals.
pub fn prepare_decision(world: &mut Value, proposal: &Value) -> Result<Value, String> {
    prepare_decision_with_physical_roster(world, proposal, None)
}

fn prepare_decision_with_physical_roster(
    world: &mut Value,
    proposal: &Value,
    physical: Option<&[String]>,
) -> Result<Value, String> {
    let _profile_scope = crate::profiling::scope("residents.prepare_decision");
    let decision_limit = crate::actions::receipt_limit(&world["regional_graph"]);
    let state = society(world).ok_or("society is not initialized")?;
    let id = strv(&proposal["action_id"]);
    let kind = strv(&proposal["kind"]);
    let day = integer(&proposal["day"], 0);
    if id.is_empty() || kind.is_empty() {
        return Err("proposal requires action_id and kind".into());
    }
    if let Some(d) = state.get("decisions").and_then(|v| v.get(id)) {
        crate::profiling::counts(|| [("resident_decision.cache_hits", 1)]);
        return Ok(d.clone());
    }
    let location = if ["displacement_departure", "scout_departure"].contains(&kind) {
        strv(&proposal["source"])
    } else {
        ["group", "labor_owner", "source", "site"]
            .iter()
            .find_map(|field| proposal.get(*field).and_then(Value::as_str))
            .unwrap_or("")
    };
    let roster = physical
        .map(|ids| members_from_physical_roster(state, location, ids))
        .unwrap_or_else(|| members(world, location));
    let adults: Vec<String> = roster
        .iter()
        .filter(|p| {
            day - integer(&state["people"][*p]["born_day"], day) >= 16 * 365
                && !(kind == "settlement_food_day"
                    && integer(&state["frontier"]["labor_claims"]["day"], -1) == day
                    && state["frontier"]["labor_claims"]["people"]
                        .get(*p)
                        .is_some())
        })
        .cloned()
        .collect();
    let adult_count = adults.len();
    let work = WORK_KINDS.contains(&kind);
    let mut eligible = if work {
        // The living, ordered location roster was just read from this same
        // immutable state. Recheck individual eligibility without rescanning
        // the whole population to materialize it a second time.
        roster
            .iter()
            .filter(|id| worker_available_in_state(state, id, location, day, kind))
            .cloned()
            .collect()
    } else {
        adults.clone()
    };
    if work
        && [
            "settlement_timber",
            "settlement_build",
            "resident_migration_departure",
            "farm_prepare",
            "farm_sow",
            "farm_tend",
            "farm_harvest",
            "connection_survey",
            "connection_timber",
            "connection_build",
            "connection_cancel",
            "connection_upkeep_timber",
            "connection_maintain",
            "commerce_order",
            "commerce_cancel",
            "commerce_departure",
            "commerce_sale",
            "association_meet",
            "association_meet_consent",
            "association_invite",
            "association_endorse",
            "association_ratify",
            "association_leave",
            "coordinator_nominate",
            "coordinator_ballot",
            "coordinator_accept",
            "authority_challenge",
            "authority_declare",
            "authority_response",
            "authority_withdraw",
            "militia_call",
            "militia_volunteer",
            "militia_cancel",
            "militia_authorize",
            "militia_duty",
            "militia_return",
            "militia_recover",
            "campaign_start",
            "campaign_join",
            "campaign_leave",
            "campaign_close",
            "tool_timber",
            "tool_repair",
            "admission_response",
            "clash_order",
            "clash_attack",
            "clash_defend",
            "office_yield",
            "office_accept",
            "office_seize",
            "seizure_back",
            "seizure_resist",
            "institution_propose",
            "institution_vote",
            "institution_enact",
            "institution_contribute",
            "institution_reform",
            "institution_respond",
        ]
        .contains(&kind)
    {
        if let Some(allowed) = proposal["eligible_workers"].as_array() {
            eligible.retain(|id| allowed.iter().any(|x| strv(x) == id));
        }
    }
    if work
        && [
            "scout_departure",
            "resident_migration_departure",
            "commerce_departure",
        ]
        .contains(&kind)
    {
        eligible.retain(|id| {
            state["people"][id]["reproductive"]["pregnancy"]
                .as_object()
                .map_or(true, |o| o.is_empty())
        });
    }
    if kind == "artisan_work" {
        // Prefer the proprietor for repeat orders. Rotate other assignments
        // with a stable draw independent of roster insertion order.
        eligible.sort_by_key(|pid| (
            pid != strv(&proposal["proprietor"]),
            crate::geography::geography_seed(day, &format!("{id}/{pid}")),
        ));
    }
    let available_adults = eligible.clone();
    let mut workers = vec![];
    if work {
        let mut required = integer(
            &proposal["workers"],
            integer(&proposal["cost"], eligible.len() as i64),
        )
        .max(1) as usize;
        if [
            "settlement_migration",
            "displacement_departure",
            "group_refounding",
            "scout_departure",
            "bandit_scout_departure",
            "scout_travel",
            "site_scouting",
            "scout_residence",
            "resident_migration_departure",
            "migrant_travel",
            "migrant_residence",
            "farm_prepare",
            "farm_sow",
            "farm_tend",
            "farm_harvest",
        ]
        .contains(&kind)
        {
            required = 1
        } else if ["group_travel_step", "bandit_food_raid", "bandit_depart"].contains(&kind) {
            required = adult_count.max(1)
        } else if kind == "stock_to_group" {
            required = ((integer(&proposal["quantity"], 0) + 2) / 3).max(1) as usize;
        }
        workers = eligible.iter().take(required).cloned().collect();
        if kind != "settlement_food_day" && workers.len() < required {
            workers.clear();
        }
    }
    // The source truncates the actor pool to chosen workers for every work
    // kind except settlement_food_day, whose speaker is chosen from all
    // available adults. Keep the pre-truncation pool only for that exception.
    let speaker_pool = if work && kind != "settlement_food_day" {
        &workers
    } else {
        &available_adults
    };
    let actor = if speaker_pool.is_empty() {
        None
    } else if [
        "coordinator_nominate",
        "coordinator_ballot",
        "coordinator_accept",
    ]
    .contains(&kind)
        && speaker_pool
            .iter()
            .any(|id| id == strv(&proposal["person_id"]))
    {
        Some(strv(&proposal["person_id"]).to_owned())
    } else if kind.starts_with("militia_") {
        Some(strv(&proposal["person_id"]).to_owned())
    } else {
        Some(
            speaker_pool[crate::geography::roll(
                integer(&state["seed"], 0),
                id,
                "speaker",
                speaker_pool.len(),
            )]
            .clone(),
        )
    };
    if work {
        if let Some(a) = actor.as_ref() {
            if !workers.contains(a) && !workers.is_empty() {
                let n = workers.len() - 1;
                workers[n] = a.clone();
            }
        }
    }
    let cat = category(kind);
    let fallback = if ["scout", "trade"].contains(&cat) {
        integer(
            &state["people"][actor.as_deref().unwrap_or("")]["weights"]["work"],
            0,
        )
    } else {
        0
    };
    let mut act = actor
        .as_ref()
        .map(|a| integer(&state["people"][a]["weights"][cat], fallback))
        .unwrap_or(0)
        .max(0);
    let mut welfare = json!({"base":act,"modifier":0,"effective":act});
    if let Some(a) = actor.as_ref() {
        welfare = politics::choice(&state, a, cat, act);
        act = integer(&welfare["effective"], act);
        let person = &state["people"][a];
        if kind.starts_with("association_") {
            act = organizations::choice(person, proposal, act);
        }
        if [
            "authority_challenge",
            "authority_declare",
            "authority_response",
            "authority_withdraw",
        ]
        .contains(&kind)
        {
            act = contested_choice(person, proposal, act);
        }
        if kind.starts_with("militia_") {
            act = crate::conflict::militia::choice(person, proposal, act);
        }
        if ["office_yield", "office_accept"].contains(&kind) {
            act = office_handover_choice(person, proposal, act);
        }
        if ["office_seize", "seizure_back", "seizure_resist"].contains(&kind) {
            act = office_seizure_choice(person, proposal, act);
        }
        if ["clash_order", "clash_attack", "clash_defend"].contains(&kind) {
            act = crate::conflict::clashes::choice(person, proposal, act);
        }
        if [
            "campaign_start",
            "campaign_join",
            "campaign_leave",
            "campaign_close",
        ]
        .contains(&kind)
        {
            act = crate::conflict::campaigns::choice(person, proposal, act);
        }
    }
    for specific in [
        "bandit_scout_departure",
        "commerce_replan",
        "admission_response",
        "bandit_plan",
        "bandit_depart",
        "bandit_cancel",
    ] {
        if kind == specific {
            act = integer(
                &state["people"][actor.as_deref().unwrap_or("")]["weights"][specific],
                act,
            )
            .max(0);
        }
    }
    if kind == "stock_to_group" && !proposal["receipt_data"]["survival_priority"].is_null() {
        act = integer(
            &state["people"][actor.as_deref().unwrap_or("")]["weights"]["early_food_work"],
            act,
        )
        .max(0);
    }
    if ["tool_timber", "tool_repair"].contains(&kind) {
        act = integer(
            &state["people"][actor.as_deref().unwrap_or("")]["weights"][kind],
            act,
        )
        .max(0);
    }
    let wait_weight = actor
        .as_ref()
        .map(|a| integer(&state["people"][a]["weights"]["wait"], 10))
        .unwrap_or(10)
        .max(0);
    let counter = actor
        .as_ref()
        .map(|a| integer(&state["people"][a]["decision_counter"], 0))
        .unwrap_or(0);
    let actor_name = actor
        .as_ref()
        .map(|a| state["people"][a]["name"].clone())
        .unwrap_or(json!(""));
    let group_name = entity_name(state, location);
    let mut accepted = actor.is_some()
        && act > 0
        && (crate::geography::roll(
            integer(&state["seed"], 0),
            actor.as_deref().unwrap_or(""),
            &format!("choice/{id}/{counter}"),
            (act + wait_weight).max(1) as usize,
        ) as i64)
            < act;
    let mut member_ids = if work {
        workers.clone()
    } else if kind == "settlement_migration" {
        actor.iter().cloned().collect()
    } else {
        roster.clone()
    };
    let mut options = json!({});
    if actor.is_some() {
        options = json!({(cat):act,"wait":wait_weight});
    } else {
        member_ids.clear();
    }
    let mut decision = json!({"id":id,"day":day,"action":kind,"accepted":accepted,"actor_id":actor.clone().unwrap_or_default(),"actor_name":actor_name,"group_id":location,"group_name":group_name,"member_ids":member_ids,"options":options,"chosen":if accepted {kind} else {"wait"},"reason":if actor.is_some() {"weighted feasible action versus wait"} else {"no available adult can act"}});
    if actor
        .as_ref()
        .is_some_and(|id| state["people"][id]["politics"].is_object())
    {
        decision["welfare_choice"] = welfare;
    }
    if accepted && kind == "displacement_departure" {
        let mut selected = vec![actor.clone().unwrap_or_default()];
        let population = integer(&proposal["group"]["population"], 0).max(0) as usize;
        for person in &roster {
            if selected.len() >= population {
                break;
            }
            if !selected.contains(person)
                && (day - integer(&state["people"][person]["born_day"], day) < 16 * 365
                    || available_adults.contains(person))
            {
                selected.push(person.clone());
            }
        }
        workers = selected
            .iter()
            .filter(|person| available_adults.contains(person))
            .cloned()
            .collect();
        member_ids = selected.clone();
        decision["member_ids"] = json!(selected);
        if selected.len() != population {
            accepted = false;
            decision["accepted"] = json!(false);
            decision["chosen"] = json!("wait");
            decision["reason"] = json!("departure members unavailable");
        }
    }
    if accepted
        && (kind == "bandit_food_raid"
            || kind == "displacement_departure" && proposal["group"]["kind"] == "bandit")
    {
        let target = if kind == "bandit_food_raid" {
            strv(&proposal["target"])
        } else {
            strv(&proposal["group"]["raid_target"])
        };
        let information = crate::economy::knowledge::for_members(&state, &member_ids, target, day);
        if information.as_object().map_or(true, |m| m.is_empty())
            || information["food_status"] != "surplus"
            || information["occupied"] != true
        {
            accepted = false;
            decision["accepted"] = json!(false);
            decision["chosen"] = json!("wait");
            decision["reason"] = json!("no fresh observed food opportunity");
        } else {
            decision["information"] = information;
        }
    }
    if accepted && kind == "resident_migration_departure" {
        let people = vec![actor.clone().unwrap_or_default()];
        decision["information"] =
            crate::economy::knowledge::for_members(&state, &people, strv(&proposal["target"]), day);
        decision["journey"] = json!({"home":proposal["source"],"target":proposal["target"],"admission_policy":proposal.get("admission_policy").cloned().unwrap_or(json!(""))});
    }
    if accepted
        && kind.starts_with("connection_")
        && proposal
            .get("information")
            .is_some_and(|v| !v.is_null() && !v.as_object().map_or(false, |m| m.is_empty()))
    {
        decision["information"] = proposal["information"].clone();
    }
    if accepted && kind == "commerce_departure" {
        decision["information"] = proposal.get("information").cloned().unwrap_or(json!({}));
        if proposal.get("route_plan").is_some() {
            decision["route_plan"] = proposal["route_plan"].clone();
        }
    }
    if kind == "stock_to_group" {
        if proposal["receipt_data"]["survival_priority"].is_object() {
            decision["survival_priority"] = proposal["receipt_data"]["survival_priority"].clone();
        }
        if proposal["receipt_data"]["camp_recon"].is_object() {
            decision["camp_recon"] = proposal["receipt_data"]["camp_recon"].clone();
        }
    }
    if kind == "bandit_scout_departure" {
        decision["camp_recon"] = json!({"address":proposal["address"],"home_group":proposal["group"],"camp":proposal["camp"],"rations":crate::conflict::bandit_scouting::RATIONS,"wait_until":day+crate::conflict::bandit_scouting::WAIT_DAYS});
    }
    if kind == "commerce_replan" && proposal.get("route_revision").is_some() {
        decision["route_revision"] = proposal["route_revision"].clone();
    }
    decision["accepted"] = json!(accepted);
    decision["chosen"] = json!(if accepted { kind } else { "wait" });
    if actor
        .as_ref()
        .map_or(true, |a| state["people"][a].get("politics").is_none())
    {
        decision.as_object_mut().unwrap().remove("welfare_choice");
    }
    if let Some(inputs) = proposal["expected_person"].get("value_salience") {
        decision["value_salience"] = inputs.clone();
    }
    if proposal.get("public_contract").is_some() {
        decision["public_contract"] = proposal["public_contract"].clone();
    }
    if kind.starts_with("association_") {
        decision["association_context"] = json!({"target":proposal.get("target").cloned().unwrap_or(json!("")),"program_fit":proposal.get("program_fit").cloned().unwrap_or(Value::Null),"program":proposal.get("program").or_else(||proposal.get("expected_invitation").and_then(|v|v.get("program"))).cloned().unwrap_or(json!({})),"fear":state["people"][actor.as_deref().unwrap_or("")]["politics"]["assessments"]["fear"]});
    }
    if decision.get("value_salience").is_some() && kind == "association_leave" {
        decision["association_context"]["program"] = proposal["expected_movement"]["program"].clone();
    }
    for key in [
        "association_context",
        "leadership_context",
        "contest_context",
        "handover_context",
        "seizure_context",
        "admission_context",
        "toolwork_context",
        "civic_context",
    ] {
        if proposal.get(key).is_some() {
            decision[key] = proposal[key].clone();
        }
    }
    if kind.starts_with("institution_") && proposal.get("civic_context").is_none() {
        let expected = proposal.get("expected_bill").unwrap_or(&Value::Null);
        let bill_kind = proposal
            .get("bill_kind")
            .filter(|v| !v.is_null())
            .or_else(|| expected.get("bill_kind"))
            .cloned()
            .unwrap_or(json!(""));
        let platform = proposal
            .get("platform")
            .filter(|v| !v.is_null())
            .or_else(|| expected.get("platform"))
            .cloned()
            .unwrap_or(json!({}));
        decision["civic_context"] = json!({"place":proposal.get("place").cloned().unwrap_or(json!("")),"proposal_id":proposal.get("target").cloned().unwrap_or(json!("")),"bill_kind":bill_kind,"program_fit":proposal.get("program_fit").cloned().unwrap_or(Value::Null),"platform":platform});
        if proposal.get("response_weights").is_some() {
            decision["civic_context"]["response_weights"] = proposal["response_weights"].clone();
        }
        if proposal.get("sponsor").is_some() {
            decision["civic_context"]["sponsor_id"] = proposal["sponsor"]["id"].clone();
        }
    }
    if [
        "campaign_start",
        "campaign_join",
        "campaign_leave",
        "campaign_close",
    ]
    .contains(&kind)
    {
        decision["campaign_context"] = json!({"campaign":proposal.get("campaign").cloned().unwrap_or(json!("")),"contest":proposal.get("contest").cloned().unwrap_or(json!("")),"side":proposal.get("side").cloned().unwrap_or(json!("")),"leader":proposal.get("leader").cloned().unwrap_or(json!("")),"platform":proposal.get("platform").cloned().unwrap_or(json!({}))});
        if proposal.get("source").is_some() {
            decision["campaign_context"]["source"] = proposal["source"].clone();
            if proposal.get("source_call").is_some() {
                decision["campaign_context"]["source_call"] = proposal["source_call"].clone();
            }
        }
    }
    if ["office_seize", "seizure_back", "seizure_resist"].contains(&kind) {
        decision["seizure_context"] = crate::households::seizure::context(proposal);
    }
    if [
        "coordinator_nominate",
        "coordinator_ballot",
        "coordinator_accept",
    ]
    .contains(&kind)
    {
        if let Some(context) = proposal.get("leadership_context") {
            let mut saved = json!({});
            for key in [
                "election",
                "movement",
                "place",
                "nominee",
                "electorate",
                "required",
                "ballot_weights",
            ] {
                if let Some(value) = context.get(key) {
                    saved[key] = value.clone();
                }
            }
            decision["leadership_context"] = saved;
        } else {
            decision["leadership_context"] = json!({"movement":proposal.get("movement").cloned().unwrap_or(json!("")),"place":proposal.get("place").cloned().unwrap_or(json!("")),"nominee":proposal.get("nominee").cloned().unwrap_or_else(||proposal.get("person_id").cloned().unwrap_or(json!(""))),"electorate":proposal.get("electorate").cloned().unwrap_or(json!([])),"required":proposal.get("required").cloned().unwrap_or(json!(0)),"election":proposal.get("election_id").cloned().unwrap_or_else(||proposal.get("target").cloned().unwrap_or(json!("")))});
        }
        if proposal.get("leadership_context").is_none() && proposal.get("ballot_weights").is_some()
        {
            decision["leadership_context"]["ballot_weights"] = proposal["ballot_weights"].clone();
        }
    }
    if [
        "authority_challenge",
        "authority_declare",
        "authority_response",
        "authority_withdraw",
    ]
    .contains(&kind)
    {
        decision["contest_context"] = json!({"case_id":proposal.get("case_id").cloned().unwrap_or_else(||proposal.get("target").cloned().unwrap_or(json!(""))),"basis_id":proposal.get("basis_id").cloned().unwrap_or(json!("")),"polity":proposal.get("polity").cloned().unwrap_or(json!("")),"site":proposal.get("place").cloned().unwrap_or(json!("")),"challenger":proposal.get("challenger").cloned().unwrap_or(json!("")),"incumbent":proposal.get("incumbent").cloned().unwrap_or(json!("")),"movement":proposal.get("movement").cloned().unwrap_or(json!("")),"pressure":proposal.get("pressure").cloned().unwrap_or(json!({}))});
        if proposal.get("weights").is_some() {
            decision["contest_context"]["weights"] = proposal["weights"].clone();
        }
    }
    if ["office_yield", "office_accept"].contains(&kind) {
        decision["handover_context"] = json!({"record":proposal.get("record").cloned().unwrap_or_else(||proposal.get("target").cloned().unwrap_or(json!(""))),"clash":proposal.get("clash").cloned().unwrap_or(json!("")),"polity":proposal.get("polity").cloned().unwrap_or(json!("")),"site":proposal.get("place").cloned().unwrap_or(json!("")),"incumbent":proposal.get("incumbent").cloned().unwrap_or(json!("")),"candidate":proposal.get("candidate").cloned().unwrap_or(json!("")),"term_end":proposal["basis"]["term_end"].clone(),"revision":proposal["basis"]["revision"].clone(),"prior_selection":proposal["basis"]["prior_selection"]["id"].clone()});
    }
    if kind == "admission_response" {
        decision["admission_context"] = json!({"request":proposal["target"],"household":proposal["household"],"terms":proposal["terms"],"weights":proposal["weights"],"observed":proposal["observed"],"welcome_food":proposal["welcome_food"],"request_decision_id":state["admissions"]["records"][strv(&proposal["target"])]["request"]["decision"]["id"]});
    }
    if ["tool_timber", "tool_repair"].contains(&kind) {
        decision["toolwork_context"] =
            json!({"household":proposal["household_id"],"inputs":proposal["expected"]});
    }
    for key in [
        "campaign_context",
        "militia_context",
        "clash_context",
        "camp_recon",
    ] {
        if proposal.get(key).is_some() {
            decision[key] = proposal[key].clone();
        }
    }
    if crate::conflict::militia::KINDS.contains(&kind) {
        decision["militia_context"] = json!({"kind":kind,"target":proposal.get("target").cloned().unwrap_or(json!("")),"site":proposal.get("place").cloned().unwrap_or(json!("")),"household":proposal.get("household").cloned().unwrap_or(json!("")),"call":proposal.get("call").cloned().unwrap_or(json!("")),"contest":proposal.get("contest").cloned().unwrap_or(json!("")),"side":proposal.get("side").cloned().unwrap_or(json!(""))});
        for key in ["campaign", "food", "service_terms"] {
            if proposal.get(key).is_some() {
                decision["militia_context"][key] = proposal[key].clone();
            }
        }
        if proposal.get("loan_weights").is_some() {
            decision["militia_context"]["loan_weights"] = proposal["loan_weights"].clone();
            decision["militia_context"]["loan_inputs"] = json!({"owned":proposal["expected_owned"],"depot":proposal["expected_depot"],"uses":proposal["uses"]});
        }
    }
    if kind == "bandit_scout_departure" {
        decision["camp_recon"] = json!({"address":proposal["address"],"home_group":proposal["group"],"camp":proposal["camp"],"rations":crate::conflict::bandit_scouting::RATIONS,"wait_until":day+crate::conflict::bandit_scouting::WAIT_DAYS});
    }
    if kind.starts_with("bandit_") {
        if proposal.get("bandit_context").is_some() {
            decision["bandit_context"] = proposal["bandit_context"].clone();
        } else if proposal.get("plan").is_some() {
            decision["bandit_context"] = proposal["plan"].clone();
        }
    }
    if kind == "bandit_plan" && proposal["plan"]["information"].is_object() {
        decision["information"] = proposal["plan"]["information"].clone();
    }
    if work && actor.is_some() {
        decision["labor"] = json!({"workers":workers,"person_days":workers.len()});
    }
    let reset_labor =
        work && (state.get("labor").is_none() || integer(&state["labor"]["day"], -1) < day);
    if let Some(a) = actor {
        if let Some(p) = world["society"]["people"].get_mut(&a) {
            p["decision_counter"] = json!(integer(&p["decision_counter"], 0) + 1);
        }
    }
    if reset_labor {
        world["society"]["labor"] = json!({"version":1,"day":day,"claims":{},"actions":{}});
    }
    let state = society_mut(world).ok_or("society disappeared")?;
    if !state["decisions"].is_object() {
        state["decisions"] = json!({});
    }
    if !state["decision_order"].is_array() {
        state["decision_order"] = json!([]);
    }
    state["decisions"][id] = decision.clone();
    state["decision_order"]
        .as_array_mut()
        .unwrap()
        .push(json!(id));
    crate::profiling::counts(|| {
        [
            ("resident_decision.fresh_records", 1),
            (
                "resident_decision.accepted_records",
                u64::from(decision["accepted"] == true),
            ),
            (
                "resident_decision.declined_records",
                u64::from(decision["accepted"] == false),
            ),
            ("resident_decision.location_entries", roster.len() as u64),
            (
                "resident_decision.adult_context_entries",
                adult_count as u64,
            ),
            (
                "resident_decision.eligible_entries",
                available_adults.len() as u64,
            ),
            (
                "resident_decision.selected_worker_entries",
                workers.len() as u64,
            ),
        ]
    });
    if work && accepted && !workers.is_empty() {
        if !state["labor"].is_object() || integer(&state["labor"]["day"], -1) < day {
            state["labor"] = json!({"version":1,"day":day,"claims":{},"actions":{}});
        }
        for worker in &workers {
            if state["labor"]["claims"].get(worker).is_some() {
                return Err("workers unavailable".into());
            }
        }
        state["labor"]["actions"][id] = json!({"kind":kind,"location":location,"workers":workers});
        for worker in workers {
            state["labor"]["claims"][worker] = json!(id);
        }
    }
    while state["decision_order"].as_array().unwrap().len() > decision_limit {
        let dropped = state["decision_order"].as_array_mut().unwrap().remove(0);
        if let Some(k) = dropped.as_str() {
            state["decisions"].as_object_mut().unwrap().remove(k);
        }
    }
    Ok(decision)
}

/// Persist a source-created decision in the bounded named-decision roster.
pub fn remember_decision(state: &mut Value, decision: &Value, graph: &Value) {
    let decision_limit = crate::actions::receipt_limit(graph);
    remember_decision_with_limit(state, decision, decision_limit);
}

pub(crate) fn remember_decision_with_limit(state: &mut Value, decision: &Value, decision_limit: usize) {
    let _profile_scope = crate::profiling::scope("residents.remember_decision");
    let id = strv(&decision["id"]).to_owned();
    if id.is_empty() {
        return;
    }
    if !state["decisions"].is_object() {
        state["decisions"] = json!({});
    }
    if !state["decision_order"].is_array() {
        state["decision_order"] = json!([]);
    }
    state["decisions"][&id] = decision.clone();
    state["decision_order"]
        .as_array_mut()
        .unwrap()
        .push(json!(id));
    while state["decision_order"].as_array().unwrap().len() > decision_limit {
        let dropped = state["decision_order"].as_array_mut().unwrap().remove(0);
        if let Some(key) = dropped.as_str() {
            state["decisions"].as_object_mut().unwrap().remove(key);
        }
    }
}

#[cfg(test)]
mod decision_budget_tests {
    use super::*;

    #[test]
    fn resident_scaled_decision_budget_preserves_more_than_legacy_limit() {
        let graph = json!({"action_budget":{"version":1,"per_resident":8,"limit":4096}});
        let mut state = json!({"decisions":{},"decision_order":[]});
        for index in 0..2500 {
            let id = format!("daily/{index}");
            remember_decision(&mut state, &json!({"id":id}), &graph);
        }
        assert_eq!(state["decision_order"].as_array().unwrap().len(), 2500);
        assert!(state["decisions"].get("daily/0").is_some());
        assert!(state["decisions"].get("daily/2499").is_some());
    }
    #[test]
    fn decision_activity_separates_fresh_records_from_cached_queries() {
        let opening = json!({"regional_graph":{"world":"w"},"society":{"seed":42,"decisions":{},"decision_order":[],"people":{
            "p":{"name":"Ada","alive":true,"location":"town","born_day":-7300,"weights":{"construction":100,"wait":0}},
            "visitor":{"alive":true,"location":"town","born_day":-7300},
            "child":{"alive":true,"location":"town","born_day":0}}}});
        let proposal = json!({"action_id":"build","kind":"settlement_build","day":1,"site":"town","workers":1,"eligible_workers":["p"]});
        let mut plain = opening.clone();
        let expected = prepare_decision(&mut plain, &proposal).unwrap();
        assert_eq!(prepare_decision(&mut plain, &proposal).unwrap(), expected);
        let mut measured = opening;
        let run = crate::profiling::Session::start().unwrap();
        assert_eq!(
            prepare_decision(&mut measured, &proposal).unwrap(),
            expected
        );
        assert_eq!(
            prepare_decision(&mut measured, &proposal).unwrap(),
            expected
        );
        let report = run.finish();
        assert_eq!(measured, plain);
        for (key, value) in [
            ("fresh_records", 1),
            ("cache_hits", 1),
            ("accepted_records", 1),
            ("declined_records", 0),
            ("location_entries", 3),
            ("adult_context_entries", 2),
            ("eligible_entries", 1),
            ("selected_worker_entries", 1),
        ] {
            assert_eq!(
                report["counters"][format!("resident_decision.{key}")],
                value,
                "{key}"
            );
        }
    }

}

/// Ask named residents to fund settlement harvest/gather work, and cap output at their capacity.
pub fn food_work(
    world: &mut Value,
    site_id: &str,
    day: i64,
    harvest: &mut Value,
) -> Result<(), String> {
    food_work_with_roster(world, site_id, day, harvest, None)
}

/// Reuse a complete physical roster within one atomic food job. Ledger and
/// decision writes do not move/create residents; workday facts remain current.
pub(crate) fn food_work_with_roster(
    world: &mut Value,
    site_id: &str,
    day: i64,
    harvest: &mut Value,
    physical: Option<&[String]>,
) -> Result<(), String> {
    let _profile_scope = crate::profiling::scope("residents.food_work");
    if world["society"].is_null() || !world["society"].is_object() {
        return Ok(());
    }
    let site = world["regional_graph"]["sites"]
        .as_array()
        .and_then(|a| a.iter().find(|s| strv(&s["id"]) == site_id))
        .cloned()
        .ok_or("missing settlement")?;
    let reserve_days = integer(
        &harvest["reserve_days"],
        if site["founder_ids"].is_array() || site["resident_forage_buffer"] == true {
            4
        } else {
            1
        },
    )
    .clamp(1, 180);
    let population = integer(&site["population"], 0);
    let quantity = integer(&harvest["quantity"], 0);
    let needed = quantity > 0 || integer(&site["food_reserve"], 0) < population * reserve_days;
    if !needed {
        return Ok(());
    }
    let requested = quantity
        .max(0)
        .max((population * reserve_days - integer(&site["food_reserve"], 0)).max(0));
    let supported = crate::economy::food_support::enabled(&world["society"]);
    let unit = if supported { 4 } else { 3 };
    let workers = ((requested.max(0) + unit - 1) / unit).max(1);
    let action_id = format!(
        "{}/regional/settlement-food/{site_id}/day/{day}",
        strv(&world["regional_graph"]["world"])
    );
    let proposal = json!({"kind":"settlement_food_day","action_id":action_id,"day":day,"site":site_id,"workers":workers});
    let decision = prepare_decision_with_physical_roster(world, &proposal, physical)?;
    harvest["work_allowed"] = json!(decision["accepted"] == true);
    if decision["accepted"] != true {
        harvest["quantity"] = json!(0);
    } else {
        let capacity = decision["member_ids"]
            .as_array()
            .map_or(0, |a| a.len() as i64)
            * if supported { 4 } else { 3 };
        harvest["quantity"] = json!(quantity.min(capacity));
        harvest["gather_capacity"] = json!((capacity - integer(&harvest["quantity"], 0)).max(0));
    }
    crate::history::record(
        world,
        "decision",
        strv(&decision["chosen"]),
        site_id,
        json!({"action_id":action_id,"decision":decision}),
        day,
        "weighted_choice",
        site["chunk"].clone(),
    );
    Ok(())
}

pub fn food_labor_error(world: &Value, proposal: &Value) -> String {
    let state = &world["society"];
    if state.is_null() || !state.is_object() {
        return String::new();
    }
    let output = integer(&proposal["effects"]["harvest"], 0)
        + integer(&proposal["effects"]["forage_gathered"], 0);
    if output == 0 {
        return String::new();
    }
    let id = strv(&proposal["action_id"]);
    let decision = &state["decisions"][id];
    if decision["accepted"] != true
        || integer(&decision["day"], -1) != integer(&proposal["day"], -2)
    {
        return "unfunded_food_work".into();
    }
    let workers = decision["labor"]["workers"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let unit = if crate::economy::food_support::enabled(state) {
        4
    } else {
        3
    };
    if output > workers.len() as i64 * unit
        || integer(&state["labor"]["day"], -1) != integer(&proposal["day"], -2)
    {
        return "unfunded_food_work".into();
    }
    let action = &state["labor"]["actions"][id];
    if action["location"] != proposal["site"] || action["workers"] != Value::Array(workers) {
        return "unfunded_food_work".into();
    }
    for person in action["workers"].as_array().into_iter().flatten() {
        if state["labor"]["claims"][strv(person)] != proposal["action_id"] {
            return "unfunded_food_work".into();
        }
    }
    String::new()
}

/// Execute a resident-owned stage. Stage implementations are filled in by the parity port.
/// Bind an intentional world proposal to named consent and labor before its effect is committed.
pub fn begin(world: &mut Value, proposal: &Value) -> Result<(), String> {
    begin_with_physical_roster(world, proposal, None)
}

/// A complete address roster is valid only while the caller's operation does
/// not move or create people. Eligibility and cached decisions remain current.
pub(crate) fn begin_with_physical_roster(
    world: &mut Value,
    proposal: &Value,
    physical: Option<&[String]>,
) -> Result<(), String> {
    if magic::enabled(&world["society"]) && ["settlement_birth","group_growth_birth"].contains(&strv(&proposal["kind"])) {
        return Err("Latent magic requires parent-backed reproduction; aggregate births are unsupported".into());
    }

    let id = strv(&proposal["action_id"]);
    let kind = strv(&proposal["kind"]);
    let day = integer(&proposal["day"], 0);
    if id.is_empty() || kind.is_empty() {
        return Err("proposal requires action_id and kind".into());
    }
    let Some(state) = society(world) else {
        return Ok(());
    };
    if state["reproduction"].is_object()
        && ["settlement_birth", "group_growth_birth"].contains(&kind)
    {
        return Err("named_birth_requires_parents".into());
    }
    world["society"]["pending"][id] = proposal.clone();
    if ["settlement_birth", "group_growth_birth"].contains(&kind) {
        let location = if kind == "settlement_birth" {
            strv(&proposal["site"])
        } else {
            strv(&proposal["group"])
        };
        let adults = members(world, location)
            .iter()
            .filter(|person| {
                day - integer(&world["society"]["people"][*person]["born_day"], day) >= 16 * 365
            })
            .count();
        if adults < 2 {
            world["society"]["pending"]
                .as_object_mut()
                .map(|m| m.remove(id));
            return Err("insufficient_adults".into());
        }
    }
    if !INTENTIONAL.contains(&kind) {
        return Ok(());
    }
    let decision = prepare_decision_with_physical_roster(world, proposal, physical)?;
    let cause = if decision.get("derived_from").is_some() {
        format!("decision/{}", strv(&decision["derived_from"]))
    } else {
        "weighted_choice".into()
    };
    crate::history::record(
        world,
        "decision",
        strv(&decision["chosen"]),
        strv(&decision["group_id"]),
        json!({"action_id":id,"decision":decision.clone()}),
        day,
        &cause,
        json!([]),
    );
    if decision["accepted"] != true {
        world["society"]["pending"]
            .as_object_mut()
            .map(|m| m.remove(id));
        return Err("decision_declined".into());
    }
    if WORK_KINDS.contains(&kind) {
        let workers = decision["labor"]["workers"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if workers.is_empty() {
            world["society"]["pending"]
                .as_object_mut()
                .map(|m| m.remove(id));
            return Err("workers_unavailable".into());
        }
    }
    for person in decision["member_ids"].as_array().into_iter().flatten() {
        let pid = strv(person);
        if world["society"]["people"].get(pid).map_or(true, |p| {
            p["alive"] != true || strv(&p["location"]) != strv(&decision["group_id"])
        }) {
            world["society"]["pending"]
                .as_object_mut()
                .map(|m| m.remove(id));
            return Err("participants_changed".into());
        }
    }
    Ok(())
}

/// Apply person registry consequences after a source action's durable receipt exists.
pub fn complete(world: &mut Value, action_id: &str, receipt: i64) -> Result<(), String> {
    complete_with_food_roster(world, action_id, receipt, None)
}

/// A complete physical roster may be reused only within the settlement food job
/// that constructed it. Other action kinds ignore the hint.
pub(crate) fn complete_with_food_roster(
    world: &mut Value,
    action_id: &str,
    receipt: i64,
    physical: Option<&[String]>,
) -> Result<(), String> {
    if society(world).is_none() || world["society"]["pending"].get(action_id).is_none() {
        return Ok(());
    }
    let p = world["society"]["pending"][action_id].clone();
    let kind = strv(&p["kind"]).to_owned();
    if magic::enabled(&world["society"]) && ["settlement_birth","group_growth_birth"].contains(&kind.as_str()) {
        return Err("Latent magic requires parent-backed reproduction; aggregate births are unsupported".into());
    }

    let day = integer(&p["day"], 0);
    let location = if kind == "displacement_departure" {
        strv(&p["source"]).to_owned()
    } else if kind == "scout_departure" {
        strv(&p["source"]).to_owned()
    } else {
        ["group", "labor_owner", "source", "site"]
            .iter()
            .map(|k| strv(&p[k]))
            .find(|v| !v.is_empty())
            .unwrap_or("")
            .to_owned()
    };
    if kind == "settlement_food_day" {
        let consumed = integer(&p["effects"]["food_consumed"], 0);
        let population = integer(&p["effects"]["population"], 0);
        let meal_cause = if receipt > 0 {
            format!("history/{receipt}")
        } else {
            format!("regional_action/{action_id}")
        };
        politics::meal_with_roster(
            &mut world["society"],
            &strv(&p["site"]),
            day,
            consumed,
            population,
            &meal_cause,
            physical,
        );
    }
    if kind == "group_provision_consumption" {
        let meal_cause = if receipt > 0 {
            format!("history/{receipt}")
        } else {
            format!("regional_action/{action_id}")
        };
        politics::meal(
            &mut world["society"],
            &strv(&p["group"]),
            day,
            integer(&p["quantity"], 0),
            integer(&p["expected"]["population"], 0),
            &meal_cause,
        );
    }
    let mut moved = vec![];
    match kind.as_str() {
        "displacement_departure" => {
            let gid = strv(&p["group"]["id"]).to_owned();
            let members = world["society"]["decisions"][action_id]["member_ids"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let source_name = strv(&world["society"]["sites"][&location]["name"]).to_owned();
            if world["society"]["groups"].get(&gid).is_none() {
                let ordinal = world["society"]["groups"]
                    .as_object()
                    .map_or(0, |m| m.len())
                    + 1;
                world["society"]["groups"][&gid] =
                    json!({"name":format!("{source_name} travelers {ordinal}")});
            }
            for person in members {
                let id = strv(&person);
                world["society"]["people"][id]["location"] = json!(gid);
                moved.push(id.to_owned())
            }
        }
        "group_refounding" => {
            for id in members(world, &location) {
                world["society"]["people"][&id]["location"] = p["site"].clone();
                moved.push(id)
            }
        }
        "famine_death" | "group_starvation" => {
            let mut roster = members(world, &location);
            // An expedition member is still registered to this household.
            // Prioritize residents physically present during local famine.
            if world["society"].get("adventuring").is_some() {
                roster.sort_by_key(|id| adventuring(&world["society"], id));
            }
            for id in roster
                .into_iter()
                .take(integer(&p["deaths"], 1).max(0) as usize)
            {
                world["society"]["people"][&id]["alive"] = json!(false);
                world["society"]["people"][&id]["died_day"] = json!(day);
                moved.push(id)
            }
        }
        "settlement_birth" | "group_growth_birth" => {
            let serial = integer(&world["society"]["sequence"], 0);
            let id = format!("person/birth/{serial}");
            let seed = integer(&world["society"]["seed"], 0);
            let mut name =
                crate::geography::names::character(seed, &format!("person/birth/{serial}"));
            let mut suffix = 2;
            while world["society"]["used_names"].get(&name).is_some() {
                name = format!(
                    "{} {suffix}",
                    crate::geography::names::character(seed, &format!("person/birth/{serial}"))
                );
                suffix += 1
            }
            world["society"]["used_names"][&name] = json!(true);
            let weights = json!({"work":75+crate::geography::roll(seed,&id,"work",26),"travel":65+crate::geography::roll(seed,&id,"travel",36),"migration":60+crate::geography::roll(seed,&id,"migration",41),"construction":70+crate::geography::roll(seed,&id,"construction",31),"raid":50+crate::geography::roll(seed,&id,"raid",51),"settle":80+crate::geography::roll(seed,&id,"settle",21),"wait":5+crate::geography::roll(seed,&id,"wait",16),"family":40+crate::geography::roll(seed,&id,"family",41)});
            let mut genes = json!({});
            for t in reproduction::TRAITS {
                genes[t] = json!([
                    30 + crate::geography::roll(seed, &id, &format!("{t}/a"), 41),
                    30 + crate::geography::roll(seed, &id, &format!("{t}/b"), 41)
                ])
            }
            world["society"]["people"][&id] = json!({"id":id,"name":name,"location":location,"origin":location,"alive":true,"born_day":day,"decision_counter":0,"weights":weights,"sex":if crate::geography::roll(seed,&id,"sex",2)==0{"female"}else{"male"},"sex_source":"opening simulation assignment","genes":genes,"reproductive":{"supported_days":0,"last_birth_day":-10000,"attempt_counter":0,"pregnancy":{}}});
            reproduction::initialize_person(&mut world["society"], &id);
            politics::new_person(&mut world["society"], &id, day);
            world["society"]["sequence"] = json!(serial + 1);
            let roster = members(world, &location);
            let caregivers: Vec<_> = roster
                .into_iter()
                .filter(|pid| {
                    day - integer(&world["society"]["people"][pid]["born_day"], day) >= 16 * 365
                })
                .take(2)
                .collect();
            world["society"]["people"][&id]["caregiver_ids"] = json!(caregivers);
            moved.push(id);
        }
        _ => {}
    }
    if !moved.is_empty() {
        let names: Vec<_> = moved
            .iter()
            .map(|id| world["society"]["people"][id]["name"].clone())
            .collect();
        let cause = if receipt == 0 {
            format!("regional_action/{action_id}")
        } else {
            format!("history/{receipt}")
        };
        crate::history::record(
            world,
            "population",
            "people_changed",
            &location,
            json!({"action_id":action_id,"people":moved,"names":names,"process":kind}),
            day,
            &cause,
            json!([]),
        );
    }
    if world["society"]["decisions"]
        .get(action_id)
        .is_some_and(|d| d["accepted"] == true)
        && receipt == 0
    {
        crate::history::record(
            world,
            "action",
            "completed",
            &location,
            json!({"action_id":action_id,"action":kind,"effects":p.get("effects").cloned().unwrap_or(json!({}))}),
            day,
            &format!("decision/{action_id}"),
            json!([]),
        );
    }
    world["society"]["pending"]
        .as_object_mut()
        .map(|m| m.remove(action_id));
    Ok(())
}

pub fn run_stage(world: &mut Value, stage: &str, day: i64) -> Result<(), String> {
    const OWNED: &[&str] = &[
        "shelter",
        "frontier",
        "household_departures",
        "welfare",
        "reproduction",
        "reform_leadership",
        "reform_contestation",
    ];
    if stage == "open" {
        let version = integer(&world["regional_graph"]["day_work"]["version"], 0);
        if version >= 2 {
            organizations::initialize_leadership(&mut world["society"], day - 1);
        }
        if version >= 3
            && world["society"]["institutions"].is_object()
            && world["society"]["organizations"].is_object()
        {
            contested::initialize(&mut world["society"], day - 1);
        }
        if version >= 5
            && world["society"]["frontier"].is_object()
            && world["society"].get("toolwork").is_none()
        {
            world["society"]["toolwork"] = json!({"version":1,"started_day":day-1,"last_day":day-1,"sites":{},"origin":"maintenance begins from existing owned tools; no past repairs inferred"});
        }
        if version >= 7
            && world["society"]["frontier"].is_object()
            && world["society"].get("admissions").is_none()
        {
            world["society"]["admissions"] = json!({"version":1,"started_day":day-1,"last_day":day-1,"sequence":0,"records":{},"pending":{},"origin":"resident invitations begin here; no past admissions inferred"});
        }
        if version >= 9 {
            survival::initialize(&mut world["society"], day - 1, true);
        }
        if version >= 10
            && world["society"]["clashes"].is_object()
            && world["society"].get("handovers").is_none()
        {
            world["society"]["handovers"] = json!({"version":1,"started_day":day-1,"last_day":day-1,"sequence":0,"records":{},"origin":"actual post-clash personal agreements; no earlier transfers inferred"});
        }
        if version >= 16
            && world["society"]["handovers"].is_object()
            && world["society"].get("seizures").is_none()
        {
            world["society"]["seizures"] = json!({"version":1,"started_day":day-1,"last_day":day-1,"sequence":0,"active_day":-1,"records":{},"origin":"actual local coercive succession attempts; no earlier coups inferred"});
        }
        migration::prepare(world, day)?;
        neighborhoods::prepare(world, day)?;
        return Ok(());
    }
    if stage == "reproduction" {
        return reproduction::advance(world, day);
    }
    if stage == "welfare" {
        return politics::advance(world, day);
    }
    if stage == "shelter" {
        development::advance(world, day)?;
        return works::advance(world, day);
    }
    if stage == "frontier" {
        return frontier_day::advance(world, day);
    }
    if stage == "household_departures" {
        return migration::execute(world, day);
    }
    if stage == "reform_leadership" {
        return leadership::advance(world, day);
    }
    if stage == "reform_contestation" {
        return contested::advance(world, day);
    }
    if stage == "associations" {
        return organizations::advance(world, day);
    }
    if OWNED.contains(&stage) {
        return Err(format!("resident stage {stage} is not yet ported"));
    }
    Ok(())
}

/// Advance one resident-owned durable scheduler unit.
pub fn process_job(world: &mut Value, step: &str, day: i64) -> Result<bool, String> {
    match step {
        "associations" => organizations::process_job(world, step, day),
        "reform_leadership" => leadership::process_job(world, step, day),
        "reform_contestation" => contested::process_job(world, step, day),
        _ => {
            run_stage(world, step, day)?;
            Ok(true)
        }
    }
}

/// Report structural and census inconsistencies in persisted resident state.
pub fn validate(world: &Value) -> Vec<String> {
    let Some(state) = society(world) else {
        return vec![];
    };
    let Some(people) = state.get("people").and_then(Value::as_object) else {
        return vec!["society.people must be an object".into()];
    };
    let mut errors = cofounding::registry::errors(world);
    let mut counts = std::collections::BTreeMap::<String, i64>::new();
    for (id, p) in people {
        if strv(&p["id"]) != id || !p["alive"].is_boolean() || !p["weights"].is_object() {
            errors.push(format!("invalid resident record {id}"));
            continue;
        }
        if p["alive"] == true {
            *counts.entry(strv(&p["location"]).to_owned()).or_default() += 1;
        }
        let household = strv(&p["household_id"]);
        if !household.is_empty()
            && state["frontier"]["parties"][household].is_object()
            && !state["frontier"]["parties"][household]["household_members"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| strv(v) == id))
        {
            errors.push(format!(
                "resident is missing from its household roster {household}/{id}"
            ));
        }
    }
    crate::validation_profile::counts(|| [("residents.records_examined", people.len() as u64)]);
    if let Some(parties) = state["frontier"]["parties"].as_object() {
        for (id, party) in parties {
            let roster = party["household_members"].as_array();
            if roster.map_or(true, |a| a.is_empty())
                || strv(&party["id"]) != id
                || strv(&state["groups"][id]["name"]) != strv(&party["name"])
            {
                errors.push(format!("invalid founding household {id}"));
                continue;
            }
            for member in roster.unwrap() {
                let pid = strv(member);
                if !people.contains_key(pid) || strv(&people[pid]["household_id"]) != id {
                    errors.push(format!("founder ownership mismatch {id}/{pid}"));
                }
            }
        }
    }
    errors.extend(communities::errors(world));
    errors.extend(cofounding::policy::errors(world));
    errors.extend(neighborhoods::errors(world));
    errors.extend(reproduction::validate(state, &world["regional_graph"]));
    errors.extend(survival::errors(state, &world["regional_graph"]));
    errors.extend(household_planning::errors(world));
    errors.extend(contested::work_errors(world));
    errors.extend(migration::pending_errors(state, &world["regional_graph"]));
    errors.extend(politics::errors(
        state,
        integer(&world["regional_graph"]["simulation_day"], 0),
    ));
    errors.extend(learned_values::world_errors(world));
    errors.extend(upbringing::world_errors(world));
    errors.extend(magic::errors(state,integer(&world["regional_graph"]["simulation_day"],0)));
    errors.extend(magic::world_errors(world));
    if let Some(sites) = world["regional_graph"]["sites"].as_array() {
        for row in sites {
            let id = strv(&row["id"]);
            if !id.is_empty()
                && row["kind"] == "settlement"
                && counts.get(id).copied().unwrap_or(0) != integer(&row["population"], 0)
            {
                errors.push(format!("resident census mismatch at {id}"));
            }
        }
    }
    errors
}

pub fn snapshot_fields(world: &Value) -> Map<String, Value> {
    let mut fields = Map::new();
    if world["society"]["politics"].is_object() {
        fields.insert("politics".into(), politics::snapshot(&world["society"]));
    }
    if world["society"]["organizations"].is_object() {
        fields.insert(
            "associations".into(),
            organizations::snapshot(&world["society"]),
        );
    }
    fields
}

pub(crate) mod association_rosters;
