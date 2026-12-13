use crate::util::{array, i, s};
use serde_json::{json, Value};
use std::borrow::Cow;

pub fn empty(world: &str) -> Value {
    json!({"version":1,"world":world,"sequence":0,"last_sample_day":-1,"events":[],"snapshots":[],"chronicle":{"version":1,"first_sequence":1,"started_at":0,"through_sequence":0,"count":0,"index":{},"blocks":[],"tail":[],"tail_bytes":0}})
}

fn name(state: &Value, id: &str) -> String {
    for (root, rows) in [("campaigns", "records"), ("organizations", "movements")] {
        if let Some(row) = state[root][rows].get(id) {
            return s(&row["name"]).to_owned();
        }
    }
    for collection in ["people", "sites", "factions", "groups"] {
        if let Some(row) = state[collection].get(id) {
            return s(&row["name"]).to_owned();
        }
    }
    id.to_owned()
}
fn decorate(state: &Value, subject: &str, mut data: Value) -> Value {
    if state.as_object().map_or(true, |m| m.is_empty()) {
        return data;
    }
    data["subject_name"] = json!(name(state, subject));
    let mut refs = serde_json::Map::new();
    for key in [
        "target",
        "source",
        "from",
        "to",
        "site",
        "controller",
        "group",
        "owner",
    ] {
        if data[key].is_string() && !s(&data[key]).is_empty() {
            refs.insert(key.into(), json!(name(state, s(&data[key]))));
        }
    }
    data["named_references"] = Value::Object(refs);
    // Current state remains immutable for this call. Parent-derived evidence
    // lives in the mutable payload and therefore needs its own bounded copy.
    let mut decision = Cow::Borrowed(&state["decisions"][s(&data["action_id"])]);
    if !decision.is_object() {
        let retained = &state["frontier"]["pending_departures"][subject]["decision"];
        if retained["id"] == data["action_id"]
            && retained["action"] == "household_departure"
            && retained["accepted"] == true
            && state["people"].get(s(&retained["actor_id"])).is_some()
        {
            decision = Cow::Borrowed(retained);
            data["departure_decision"] = retained.clone();
        }
    }
    if !decision.is_object() && array(&data["parent_decisions"]).len() == 2 {
        let retained = &data["parent_decisions"][0];
        if retained["accepted"] == true
            && retained["action"] == "family_plan"
            && state["people"].get(s(&retained["actor_id"])).is_some()
        {
            decision = Cow::Owned(retained.clone());
            data["parent_decision_ids"] = json!(array(&data["parent_decisions"])
                .iter()
                .map(|v| v["id"].clone())
                .collect::<Vec<_>>());
        }
    }
    data["chronicle"] = json!(
        decision.is_object()
            && !s(&decision["actor_id"]).is_empty()
            && (decision["accepted"] == true || data.get("decision").is_some())
    );
    if decision.is_object() {
        if decision.get("recovery_review").is_some() {
            data["recovery_choice"] = json!(crate::residents::recovery_review::MODEL);
        }
        if decision.get("food_planning").is_some() {
            data["household_planning"] = json!(crate::residents::household_planning::MODEL);
        }
        data["decision_id"] = decision["id"].clone();
        data["attribution"] = json!({"actor_id":decision["actor_id"],"actor_name":decision["actor_name"],"group_id":decision["group_id"],"group_name":decision["group_name"]});
        for (key, target) in [
            ("labor", "worker_allocation"),
            ("derived_from", "parent_decision_id"),
            ("information", "information"),
        ] {
            if let Some(v) = decision.get(key) {
                data[target] = v.clone();
            }
        }
    } else {
        data["attribution"] = json!({"group_id":subject,"group_name":name(state,subject),"role":"affected community or process; no character decision recorded"});
    }
    data
}
/// Append a receipt at a simulation **day**, converting to clock seconds once.
/// The reference Godot history API accepts seconds; callers must not carry that
/// conversion across this Rust boundary.
pub fn record(
    world: &mut Value,
    domain: &str,
    kind: &str,
    subject: &str,
    data: Value,
    day: i64,
    cause: &str,
    chunk: Value,
) -> i64 {
    let _profile_scope = crate::profiling::scope("history.record");
    if domain == "public_food" { crate::government::food_stores::sequence::invalidate(); }
    if domain.is_empty() || kind.is_empty() {
        return 0;
    }
    if !world["setting_history"].is_object() {
        if let Err(error) = crate::native_document::reset(world) {
            world["rust_execution"]["error"] = json!(error);
            return 0;
        }
        world["setting_history"] = empty(s(&world["regional_graph"]["world"]));
    }
    let mut history = world["setting_history"].take();
    let at = day * crate::DAY;
    let id = i(&history["sequence"]) + 1;
    let result = (|| -> crate::Result<()> {
        crate::chronicle::upgrade(&mut history, at, &world["society"])?;
        let mut data = decorate(&world["society"],subject,data);
        crate::util::canonicalize_in_place(&mut data);
        let mut row = json!({"id":id,"at":at,"domain":domain,"kind":kind,"subject":subject,"cause":cause,"location":if chunk.is_array(){chunk}else{json!([])}});
        row["data"] = data;
        history["sequence"] = json!(id);
        // Only archived events need to see themselves during causal lookup.
        let events = history["events"].as_array_mut().ok_or("History events must be an array")?;
        if crate::chronicle::major(&row) {
            events.push(row.clone());
            crate::chronicle::append(&mut history, &row, &world["society"])?;
        } else {
            events.push(row);
            history["chronicle"]["through_sequence"] = json!(id);
        }
        let events = history["events"].as_array_mut().unwrap();
        if events.len() > 2048 {
            events.remove(0);
        }
        Ok(())
    })();
    world["setting_history"] = history;
    match result {
        Ok(()) => id,
        Err(error) => {
            world["rust_execution"]["error"] = json!(error);
            0
        }
    }
}

pub fn sample(world: &mut Value, day: i64) -> Value {
    let _profile_scope = crate::profiling::scope("history.sample");
    let mut regional_sites = serde_json::Map::new();
    let mut settlements = serde_json::Map::new();
    let mut regional_groups = serde_json::Map::new();
    let mut factions = serde_json::Map::new();
    // All site observations below share an immutable world. Group physical
    // addresses once, lazily, without retaining any index across samples.
    let mut food_people: Option<std::collections::BTreeMap<&str, Vec<&Value>>> = None;
    for site in array(&world["regional_graph"]["sites"]) {
        if s(&site["kind"]) != "settlement" {
            continue;
        }
        let id = s(&site["id"]);
        settlements.insert(id.into(), site["population"].clone());
        let mut row = serde_json::Map::new();
        for key in [
            "population",
            "condition",
            "status",
            "controller",
            "food_reserve",
            "occupant_group",
            "forage_stock",
            "housing_capacity",
            "structures",
            "frontier_claim",
            "owner_household",
        ] {
            if let Some(v) = site.get(key) {
                row.insert(key.into(), v.clone());
            }
        }
        if crate::economy::food_support::enabled(&world["society"]) {
            let people_by_location = food_people.get_or_insert_with(|| {
                let _profile_scope = crate::profiling::scope("history.index_food_people");
                let mut locations: std::collections::BTreeMap<&str, Vec<&Value>> =
                    std::collections::BTreeMap::new();
                for person in world["society"]["people"]
                    .as_object()
                    .into_iter()
                    .flat_map(|people| people.values())
                {
                    locations
                        .entry(s(&person["location"]))
                        .or_default()
                        .push(person);
                }
                locations
            });
            row.insert(
                "food_support".into(),
                crate::economy::food_support::snapshot_for_people(
                    &world["society"],
                    site,
                    day,
                    people_by_location.get(id).into_iter().flatten().copied(),
                ),
            );
        }
        if world["society"].get("admissions").is_some() {
            row.insert(
                "households".into(),
                json!(crate::residents::resident_households(&world["society"], id).len()),
            );
        }
        let fields = crate::economy::farming::snapshot(&world["society"], id);
        if !fields.is_empty() {
            row.insert("fields".into(), Value::Array(fields));
        }
        let connections = crate::economy::connections::snapshot(&world["society"], id);
        if !connections.is_empty() {
            row.insert("connections".into(), Value::Array(connections));
        }
        let projects = &world["society"]["sites"][id]["development"]["projects"];
        if let Some(projects) = projects.as_object() {
            if !projects.is_empty() {
                let construction:serde_json::Map<_,_>=projects.iter().map(|(owner,p)|(owner.clone(),json!({"labor":i(&p["labor"]),"reserved_timber":i(&p["reserved_timber"]),"completed":i(&p["completed"])}))).collect();
                row.insert("construction".into(), Value::Object(construction));
            }
        }
        regional_sites.insert(id.into(), Value::Object(row));
        let controller = s(&site["controller"]);
        if !controller.is_empty() {
            let n = factions.get(controller).map(i).unwrap_or(0) + i(&site["population"]);
            factions.insert(controller.into(), json!(n));
        }
    }
    for group in array(&world["regional_graph"]["groups"]) {
        let mut row = serde_json::Map::new();
        for key in [
            "kind",
            "population",
            "provisions",
            "location",
            "destination",
            "status",
            "growth_days",
            "raid_target",
        ] {
            if let Some(v) = group.get(key) {
                row.insert(key.into(), v.clone());
            }
        }
        regional_groups.insert(s(&group["id"]).into(), Value::Object(row));
    }
    if let Some(parties) = world["society"]["frontier"]["parties"].as_object() {
        for (id, party) in parties {
            let count = array(&party["household_members"])
                .iter()
                .filter(|person| {
                    let p = &world["society"]["people"][s(person)];
                    p["alive"] == true && s(&p["location"]) == id
                })
                .count();
            let mut project = party["project"].clone();
            if project.is_object() {
                project["household_journey"] = json!(i(&party["journey"]));
                project["previous_home"] = json!(s(&party["settlement_id"]));
            }
            let status = if ["established", "dissolved"].contains(&s(&party["status"])) {
                "dissolved"
            } else {
                "traveling"
            };
            regional_groups.insert(id.clone(),json!({"kind":"founders","population":count,"provisions":i(&party["food"]),"location":format!("{},{}",i(&party["chunk"][0]),i(&party["chunk"][1])),"destination":"","status":status,"growth_days":0,"raid_target":"","chunk":party["chunk"],"phase":party["status"],"project":project}));
        }
    }
    let locations: std::collections::BTreeMap<String, Value> =
        array(&world["regional_graph"]["sites"])
            .iter()
            .map(|site| (s(&site["id"]).into(), site["chunk"].clone()))
            .collect();
    let mut regions = serde_json::Map::new();
    let mut census = 0;
    for (id, site) in &regional_sites {
        let n = i(&site["population"]);
        census += n;
        let chunk = locations.get(id).unwrap_or(&Value::Null);
        let key = if array(chunk).len() == 2 {
            format!("{},{}", i(&chunk[0]), i(&chunk[1]))
        } else {
            "unassigned".into()
        };
        let total = regions.get(&key).map(i).unwrap_or(0) + n;
        regions.insert(key, json!(total));
    }
    for (id, group) in &regional_groups {
        if group["status"] == "dissolved" {
            continue;
        }
        let n = i(&group["population"]);
        census += n;
        settlements.insert(id.clone(), json!(n));
        let chunk = group
            .get("chunk")
            .or_else(|| locations.get(s(&group["location"])))
            .unwrap_or(&Value::Null);
        let key = if array(chunk).len() == 2 {
            format!("{},{}", i(&chunk[0]), i(&chunk[1]))
        } else {
            "unassigned".into()
        };
        let total = regions.get(&key).map(i).unwrap_or(0) + n;
        regions.insert(key, json!(total));
    }
    let mut resources = serde_json::Map::new();
    for site in array(&world["regional_graph"]["sites"]) {
        if site["kind"] == "resource" {
            resources.insert(s(&site["id"]).into(),json!({"resource":site["resource"],"remaining":site["remaining"],"capacity":site.get("capacity").unwrap_or(&site["remaining"]),"renewable":site.get("renewable").cloned().unwrap_or(json!(false)),"controller":site.get("controller").cloned().unwrap_or(json!(""))}));
        }
    }
    let mut roads = serde_json::Map::new();
    for road in array(&world["regional_graph"]["roads"]) {
        roads.insert(s(&road["id"]).into(),json!({"condition":i(&road["condition"]),"traffic":i(&road["traffic"]),"group_traffic":i(&road["group_traffic"]),"capacity":i(&road["capacity"]),"surface":s(&road["surface"]),"status":if i(&road["condition"])>0{"open"}else{"closed"}}));
    }
    let mut row = json!({"at":day*crate::DAY,"day":day,"population":census,"markets":{},"region_world":world["regional_graph"]["world"]});
    // These maps already own their values. Move them into the snapshot
    // instead of reserializing every settlement and site through json!.
    for (key, map) in [
        ("settlements", settlements),
        ("regions", regions),
        ("factions", factions),
        ("regional_sites", regional_sites),
        ("regional_groups", regional_groups),
        ("regional_roads", roads),
        ("regional_resources", resources),
    ] {
        row[key] = Value::Object(map);
    }
    if let Some(records) = world["society"]["clashes"]["records"].as_object() {
        let mut exchanges = 0;
        let mut casualties = 0;
        for clash in records.values() {
            if clash["status"] != "resolved" {
                continue;
            }
            if !array(&clash["result"]["attacking"]).is_empty()
                && !array(&clash["result"]["defending"]).is_empty()
            {
                exchanges += 1;
            }
            casualties += array(&clash["result"]["casualties"]).len();
        }
        row["clashes"] =
            json!({"orders":records.len(),"exchanges":exchanges,"casualties":casualties});
    }
    if crate::economy::food_support::enabled(&world["society"]) {
        row["food_support_version"] = json!(1);
    }
    if world["society"].get("institutions").is_some() {
        row["institutions"] =
            crate::government::snapshot(&world["society"], &world["regional_graph"]);
    }
    // snapshot_fields below owns association projection for all object states.
    if world["society"].get("organizations").is_some_and(|v| !v.is_object()) {
        row["associations"] = json!({});
    }
    if world["society"].get("commerce").is_some() {
        let state = &world["society"];
        let mut treasuries = serde_json::Map::new();
        let mut merchants = serde_json::Map::new();
        let mut escrow = 0;
        let mut open_orders = 0;
        if let Some(wallets) = state["commerce"]["wallets"].as_object() {
            for (id, w) in wallets {
                treasuries.insert(id.clone(), json!(i(&w["coins"])));
            }
        }
        if let Some(people) = state["people"].as_object() {
            for (id, p) in people {
                if p.get("merchant_purse").is_some() {
                    merchants.insert(id.clone(), json!(i(&p["merchant_purse"]["coins"])));
                }
            }
        }
        if let Some(orders) = state["commerce"]["orders"].as_object() {
            for order in orders.values() {
                escrow += i(&order["escrow"]);
                if order["status"] == "open" {
                    open_orders += 1;
                }
            }
        }
        let caravans = array(&world["regional_graph"]["groups"])
            .iter()
            .filter(|g| g["kind"] == "caravan" && g["status"] != "dissolved")
            .count();
        row["commerce"] = json!({"escrow":escrow,"open_orders":open_orders,"caravans":caravans});
        row["commerce"]["treasuries"] = Value::Object(treasuries);
        row["commerce"]["merchants"] = Value::Object(merchants);
    }
    if let Some(map) = row.as_object_mut() {
        map.extend(crate::residents::snapshot_fields(world));
    }
    if !world["setting_history"].is_object() {
        if let Err(error) = crate::native_document::reset(world) {
            world["rust_execution"]["error"] = json!(error);
            return row;
        }
        world["setting_history"] = empty(s(&world["regional_graph"]["world"]));
    }
    let mut history = world["setting_history"].take();
    if let Err(error) = crate::replay::capture(&mut history, &row, world) {
        world["rust_execution"]["error"] = json!(error);
    }
    if let Some(result) = crate::native_document::append(&mut history, &row, day) {
        if let Err(error) = result {
            world["rust_execution"]["error"] = json!(error);
        }
        world["setting_history"] = history;
        return row;
    }
    if !history["snapshots"].is_array() {
        history["snapshots"] = json!([]);
    }
    if i(&history["last_sample_day"]) <= day || array(&history["snapshots"]).is_empty() {
        let frames = history["snapshots"].as_array_mut().unwrap();
        if frames.last().map(|r| i(&r["day"])) == Some(day) {
            *frames.last_mut().unwrap() = row.clone();
        } else {
            frames.push(row.clone());
        }
        while frames.len() > 512 {
            let mut remove = 1;
            let mut span = i64::MAX;
            for index in 1..frames.len().saturating_sub(32) {
                let candidate = i(&frames[index + 1]["day"]) - i(&frames[index - 1]["day"]);
                if candidate < span {
                    span = candidate;
                    remove = index;
                }
            }
            frames.remove(remove);
        }
        history["last_sample_day"] = json!(day);
    }
    world["setting_history"] = history;
    row
}

pub fn valid_event(row: &Value, now: i64, sequence: i64) -> bool {
    use crate::util::whole;
    let location = &row["location"];
    let location_ok = location.is_array()
        && (array(location).is_empty()
            || (array(location).len() == 2 && array(location).iter().all(|v| whole(v, 0, 511))));
    row.is_object()
        && row.as_object().unwrap().len() == 8
        && whole(&row["id"], 1, sequence)
        && whole(&row["at"], 0, now)
        && row["domain"].is_string()
        && !s(&row["domain"]).is_empty()
        && s(&row["domain"]).len() <= 40
        && row["kind"].is_string()
        && !s(&row["kind"]).is_empty()
        && s(&row["kind"]).len() <= 64
        && row["subject"].is_string()
        && s(&row["subject"]).len() <= 128
        && row["cause"].is_string()
        && if let Some(id) = s(&row["cause"]).strip_prefix("decision/") {
            !id.is_empty() && id.len() <= 256
        } else {
            s(&row["cause"]).len() <= 128
        }
        && location_ok
        && row["data"].is_object()
        && crate::residents::household_planning::trace::event_valid(row)
        && crate::residents::recovery_intention::journal::event_valid(row)
        && crate::residents::food_aid::offers::event_valid(row)
        && crate::residents::food_aid::requests::book::event_valid(row)
        && crate::government::food_grants::event_valid(row)
        && crate::government::food_notices::event_valid(row)
        && crate::government::food_stores::event_valid(row)
        && crate::residents::food_aid::stores::event_valid(row)
        && crate::residents::recovery_planning::trace::event_valid(row)
}
/// Standalone charts support the configured founder roster, rather than the
/// reference engine's historical fixed 528-group census ceiling.
pub fn valid_snapshot(row: &Value, now: i64) -> bool {
    use crate::util::whole;
    row.is_object()
        && whole(&row["day"], 0, now / crate::DAY)
        && whole(&row["at"], 0, now)
        && i(&row["at"]) / crate::DAY == i(&row["day"])
        && whole(&row["population"], 0, 4_096_000)
        && ["settlements", "regions", "factions"].iter().all(|key| {
            row[key].as_object().is_some_and(|m| {
                m.len() <= 4096
                    && m.iter()
                        .all(|(id, n)| !id.is_empty() && id.len() <= 128 && whole(n, 0, 4_096_000))
            })
        })
        && row
            .get("regional_groups")
            .map_or(true, |g| g.as_object().is_some_and(|m| m.len() <= 4096))
}
pub fn validate(history: &Value, now: i64) -> Vec<String> {
    use crate::util::whole;
    let census_len = match crate::native_document::census_len(history) {
        Ok(n) => n,
        Err(e) => return vec![e],
    };
    if !history.is_object()
        || history["version"] != 1
        || !history["world"].is_string()
        || !whole(&history["sequence"], 0, 9_000_000_000_000_000)
        || !whole(&history["last_sample_day"], -1, now / crate::DAY)
        || !history["events"].is_array()
        || array(&history["events"]).len() > 2048
        || !history["snapshots"].is_array()
        || census_len > 512
        || !crate::residents::food_aid::offers::declaration_valid(history,now)
        || !crate::residents::food_aid::requests::policy::declaration_valid(history,now)
        || !crate::government::food_grants::declaration_valid(history,now)
        || !crate::government::food_notices::declaration_valid(history,now)
    {
        return vec!["Invalid setting history envelope".into()];
    }
    let mut previous = 0;
    for row in array(&history["events"]) {
        if !valid_event(row, now, i(&history["sequence"])) || i(&row["id"]) <= previous
            || !crate::residents::food_aid::offers::event_declared(row,history)
            || !crate::residents::food_aid::requests::policy::event_declared(row,history)
            || !crate::government::food_grants::event_declared(row,history)
            || !crate::government::food_notices::event_declared(row,history)
            || !crate::government::food_stores::event_declared(row,history)
            || !crate::residents::food_aid::stores::event_declared(row,history) {
            return vec!["Invalid setting diagnostic receipts".into()];
        }
        previous = i(&row["id"]);
    }
    match crate::native_document::valid_census(history, now) {
        Ok(true) => (),
        Ok(false) => return vec!["Invalid setting census history".into()],
        Err(e) => return vec![e],
    }
    let mut errors = crate::chronicle::validate(history, now);
    errors.extend(crate::replay::validate(history, now));
    errors
}
