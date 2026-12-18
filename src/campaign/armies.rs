//! One local column per independent home. Muster is a resident decision;
//! every further day reserves the same volunteers and charges field supplies.
//! The column's chunk tracks deployment. Home membership stays authoritative.
use super::*;
use crate::{geography, residents, util::find_mut};

pub(super) fn busy(w: &Value, home: &str, target: &str) -> bool {
    w["regional_armies"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .any(|a| {
            a["home"] == home || a["target"] == target || a["home"] == target || a["target"] == home
        })
}

// The frontier selector admits targets within two sectors. Try both elbows
// on a diagonal, respecting seas, dry cells and planetary longitude.
fn route(plan: &Value, origin: &Value, dest: &Value) -> Vec<Value> {
    let width = i(&plan["chunk_grid"][0]);
    let x = i(&origin[0]);
    let y = i(&origin[1]);
    let mut dx = i(&dest[0]) - x;
    let dy = i(&dest[1]) - y;
    if width > 0 && geography::wraps(plan) && dx.abs() > width / 2 {
        dx -= dx.signum() * width;
    }
    if width <= 0 || !(1..=2).contains(&(dx.abs() + dy.abs())) {
        return vec![];
    }
    if dx.abs() + dy.abs() == 1 {
        return vec![dest.clone()];
    }
    for (a, b) in [(dx.signum(), 0), (0, dy.signum())] {
        if a == 0 && b == 0 {
            continue;
        }
        let nx = (x + a).rem_euclid(width);
        let ny = y + b;
        if !geography::watershed::blocked(&plan["chunks"][(ny * width + nx) as usize]) {
            return vec![json!([nx, ny]), dest.clone()];
        }
    }
    vec![]
}
fn supplies(w: &mut Value, home: &str, n: i64) -> bool {
    let Some(t) = find_mut(&mut w["regional_graph"]["sites"], home) else {
        return false;
    };
    let food = i(&t["food_reserve"]);
    if food < n + i(&t["population"]) {
        return false;
    }
    t["food_reserve"] = json!(food - n);
    t["ledger_consumed"] = json!(i(&t["ledger_consumed"]) + n);
    true
}
fn record(w: &mut Value, a: &Value, day: i64, kind: &str) -> i64 {
    crate::history::record(
        w,
        "settlement",
        kind,
        s(&a["target"]),
        json!({"action_id":a["id"],"home":a["home"],"workers":a["workers"],"stage":a["stage"],
               "defense":a["defense"],"power":a["power"],"mission":a["mission"],"rations":a["rations"],"wounded":a["wounded"],"defenders":a["defenders"],"casualties":a["casualties"]}),
        day,
        "regional_expedition",
        a["chunk"].clone(),
    )
}

pub(super) fn muster(
    w: &mut Value,
    home: &str,
    target: &str,
    day: i64,
    raze: bool,
) -> Result<bool> {
    if !w["society"]["people"].is_object() {
        return Ok(false);
    }
    let origin = site(w, home).ok_or("Missing muster town")?["chunk"].clone();
    let dest = site(w, target).ok_or("Missing target town")?["chunk"].clone();
    let path = route(&w["regional_plan"], &origin, &dest);
    if path.is_empty() {
        return Ok(false);
    }
    let id = format!("column/{home}/{day}");
    let proposal = json!({"action_id":id,"kind":"regional_expedition","workers":3,"day":day,"site":home,"target":target});
    match crate::actions::claim(w, &proposal) {
        Ok(()) => {}
        Err(e) if crate::actions::is_refusal(&e) => return Ok(false),
        Err(e) => return Err(e),
    }
    let workers = w["society"]["decisions"][&id]["labor"]["workers"].clone();
    if array(&workers).len() != 3 || !supplies(w, home, 3) {
        return Err("Invalid military muster".into());
    }
    let axes = i(&w["society"]["sites"][home]["tools"]["axe"]).clamp(0, 3);
    let a = json!({"id":id,"home":home,"target":target,"origin":origin,"destination":dest,"chunk":origin,
        "stage":"muster","day":day,"start":day,"path":path,"step":0,"workers":workers,"axes":axes,"rations":3,
        "raze":raze,"defense":0,"power":6+axes,"siege":0});
    let receipt = record(w, &a, day, "expedition_mustered");
    crate::actions::complete(w, &id, receipt)?;
    w["regional_armies"][home] = a;
    Ok(true)
}

fn withdraw(w: &mut Value, a: &Value, day: i64, reason: &str) -> Result<bool> {
    if a["stage"] == "garrison" || a["raze"] == true {
        if let Some(t) = find_mut(&mut w["regional_graph"]["sites"], s(&a["target"])) {
            if t["overlord"] == a["home"] {
                t.as_object_mut().unwrap().remove("overlord");
                t.as_object_mut().unwrap().remove("occupied_day");
            }
        }
    }
    record(w, a, day, reason);
    let target = s(&a["target"]);
    if let Some(t) = site(w, target) {
        let notice =
            json!({"target":t["name"].as_str().unwrap_or(target),"day":day,"result":reason});
        w["military_reports"][target] = notice;
    }
    Ok(false)
}

fn step(w: &mut Value, a: &mut Value, day: i64) -> Result<bool> {
    if i(&a["day"]) >= day {
        return Ok(true);
    }
    let home = s(&a["home"]).to_owned();
    let target = s(&a["target"]).to_owned();
    let Some(h) = site(w, &home) else {
        return withdraw(w, a, day, "expedition_recalled");
    };
    let Some(t) = site(w, &target) else {
        return withdraw(w, a, day, "expedition_recalled");
    };
    let guard = a["stage"] == "garrison";
    let raze = a["raze"] == true;
    if h.get("overlord").is_some()
        || i(&h["population"]) < 4
        || t["status"] == "ruined"
        || !s(&t["controller"]).is_empty()
        || !s(&t["frontier_claim"]).is_empty()
        || !s(&t["occupant_group"]).is_empty()
        || (if guard || raze {
            t["overlord"] != home
        } else {
            t.get("overlord").is_some() || i(&t["population"]) == 0
        })
        || raze && i(&t["population"]) > 0
    {
        return withdraw(w, a, day, "expedition_recalled");
    }
    let abandoned = t["status"] == "abandoned" && t["population"] == 0;
    let mut workers: Vec<String> = array(&a["workers"])
        .iter()
        .map(|v| s(v).to_owned())
        .filter(|id| {
            residents::worker_available_in_state(
                &w["society"],
                id,
                &home,
                day,
                "regional_expedition",
            )
        })
        .collect();
    if guard {
        workers.truncate(1)
    }
    let cost = workers.len() as i64;
    let duty = format!("{}/duty/{day}", s(&a["id"]));
    if cost < (if guard { 1 } else { 2 })
        || !residents::reserve_labor_in_state(
            &mut w["society"],
            day,
            &duty,
            "regional_expedition",
            &home,
            &workers,
        )
        || !supplies(w, &home, cost)
    {
        return withdraw(w, a, day, "expedition_undersupplied");
    }
    a["axes"] = json!(i(&a["axes"]).min(cost));
    a["workers"] = json!(workers);
    a["day"] = json!(day);
    a["rations"] = json!(i(&a["rations"]) + cost);
    if guard {
        if abandoned && day - i(&a["captured"]) >= 7 {
            find_mut(&mut w["regional_graph"]["sites"], &target).unwrap()["razed_day"] = json!(day);
            record(w, a, day, "settlement_razed");
            return Ok(false);
        }
        return Ok(true);
    }

    if let Some(order) = a.as_object_mut().unwrap().remove("order") {
        let mut history = interventions(a);
        history.push(s(&order).to_owned());
        a["interventions"] = json!(history);
        a["mission"] = order;
        record(w, a, day, "expedition_intervened");
        match s(&a["mission"]) {
            "parley" => return withdraw(w, a, day, "expedition_truce"),
            "intercept" => {
                wound(w, a, &workers[0], day);
                return withdraw(w, a, day, "expedition_intercepted");
            }
            "sortie" | "retreat" => {
                // A local defeat puts a named volunteer out of action. Even a
                // failed sortie can damage the attacking force.
                let beaten = a
                    .as_object_mut()
                    .unwrap()
                    .remove("beaten")
                    .unwrap_or(json!([]));
                for id in array(&beaten) {
                    wound(w, a, s(id), day);
                }
                a["casualties"] = beaten.clone();
                workers.retain(|id| !array(&beaten).contains(&json!(id)));
                a["workers"] = json!(workers);
                a["axes"] = json!(i(&a["axes"]).min(workers.len() as i64));
                if workers.len() < 2 {
                    return withdraw(w, a, day, "siege_broken");
                }
                record(w, a, day, "sortie_retreat");
            }
            "evacuate" => {
                // Departing households already voted and reserved their own
                // packing labor at day open. Leave them to the normal commit.
                if w["society"]["frontier"]["pending_departures"]
                    .as_object()
                    .is_some_and(|m| {
                        m.values().any(|d| {
                            d["home"] == target && d["decision"]["reason"] == "siege evacuation"
                        })
                    })
                {
                    record(w, a, day, "evacuation_corridor");
                    return Ok(true);
                }
                // Never use a generic cohort to override a family's vote.
                let households = w["society"]["frontier"]["parties"]
                    .as_object()
                    .is_some_and(|m| {
                        m.values()
                            .any(|p| p["status"] == "established" && p["settlement_id"] == target)
                    });
                let fled = !households
                    && crate::economy::food_support::dispatch_displaced_group(
                        w,
                        &target,
                        day,
                        "siege_evacuation",
                    )?;
                if fled {
                    return withdraw(w, a, day, "siege_evacuation");
                }
                // A failed evacuation buys one watch, not an automatic truce.
                record(w, a, day, "evacuation_blocked");
                a["evacuation_blocked"] = json!(true);
                return Ok(true);
            }
            _ => {}
        }
    }
    let cost = workers.len() as i64;
    let next = i(&a["step"]) as usize;
    if let Some(tile) = array(&a["path"]).get(next).cloned() {
        a["chunk"] = tile;
        a["step"] = json!(next + 1);
        a["stage"] = json!("march");
        record(w, a, day, "expedition_marched");
        return Ok(true);
    }
    if raze {
        if abandoned {
            find_mut(&mut w["regional_graph"]["sites"], &target).unwrap()["razed_day"] = json!(day);
            record(w, a, day, "settlement_razed");
        }
        return Ok(false);
    }
    let mut defenders =
        residents::available_workers_for_kind(w, &target, day, "regional_expedition");
    defenders.truncate(8);
    if !defenders.is_empty()
        && !residents::reserve_labor_in_state(
            &mut w["society"],
            day,
            &format!("{}/defend/{day}", s(&a["id"])),
            "regional_expedition",
            &target,
            &defenders,
        )
    {
        return Err("Invalid defender roster".into());
    }
    a["defenders"] = json!(defenders);
    let state = &w["society"];
    let town = site(w, &target).unwrap();
    let defense = defenders.len().min(8) as i64
        + i(&state["sites"][&target]["tools"]["axe"]).clamp(0, defenders.len() as i64)
        + i(&town["condition"]) / 35
        + if residents::works::has(state, &target, "hall") {
            3
        } else {
            0
        }
        + if interventions(a).iter().any(|v| v == "relieve") {
            8
        } else {
            0
        };
    let power = cost * 2
        + i(&a["axes"]).min(cost)
        + if interventions(a).iter().any(|v| v == "scout") {
            2
        } else {
            0
        };
    a["power"] = json!(power);
    a["defense"] = json!(defense);
    let siege = i(&a["siege"]) + 1;
    a["stage"] = json!("siege");
    a["siege"] = json!(siege);
    if siege == 1 {
        record(w, a, day, "siege_begun");
        return Ok(true);
    }
    if defense >= power {
        wound(w, a, &workers[0], day);
        return withdraw(w, a, day, "siege_repelled");
    }
    let surrender = power >= defense * 2 || i(&town["food_reserve"]) < i(&town["population"]);
    if !surrender && siege < 4 {
        return Ok(true);
    }
    if !surrender {
        if let Some(victim) = defenders.first() {
            wound(w, a, victim, day)
        }
    } else {
        record(w, a, day, "settlement_surrendered");
    }
    let t = find_mut(&mut w["regional_graph"]["sites"], &target).unwrap();
    t["overlord"] = json!(home);
    t["occupied_day"] = json!(day);
    a["stage"] = json!("garrison");
    a["captured"] = json!(day);
    record(w, a, day, "settlement_occupied");
    Ok(true)
}
fn wound(w: &mut Value, a: &mut Value, id: &str, day: i64) {
    w["society"]["people"][id]["campaign_recovery_until"] = json!(day + 3);
    a["wounded"] = json!(id);
}

pub(super) fn advance(w: &mut Value, day: i64) -> Result<()> {
    let Some(mut all) = w.as_object_mut().and_then(|o| o.remove("regional_armies")) else {
        return Ok(());
    };
    let rows = all.as_object_mut().ok_or("Invalid expedition register")?;
    for id in rows.keys().cloned().collect::<Vec<_>>() {
        if !step(w, rows.get_mut(&id).unwrap(), day)? {
            rows.remove(&id);
        }
    }
    if !rows.is_empty() {
        w["regional_armies"] = all;
    }
    Ok(())
}

pub(crate) fn project(w: &Value, atlas: &mut Value) {
    if let Some(reports) = w["military_reports"].as_object() {
        let day = i(&w["regional_graph"]["simulation_day"]);
        let mut recent: Vec<_> = reports
            .values()
            .filter(|r| day - i(&r["day"]) < 30)
            .collect();
        recent.sort_by_key(|r| std::cmp::Reverse(i(&r["day"])));
        if !recent.is_empty() {
            atlas["war_reports"] = json!(recent);
        }
    }
    let Some(all) = w.get("regional_armies") else {
        return;
    };
    let mut view = all.clone();
    for a in view
        .as_object_mut()
        .into_iter()
        .flat_map(|m| m.values_mut())
    {
        a["names"] = json!(array(&a["workers"])
            .iter()
            .map(|id| w["society"]["people"][s(id)]["name"]
                .as_str()
                .unwrap_or(s(id)))
            .collect::<Vec<_>>());
        for key in ["home", "target"] {
            let name = site(w, s(&a[key])).map(|t| s(&t["name"])).unwrap_or("");
            a[format!("{key}_name")] = json!(name);
        }
    }
    atlas["armies"] = view;
}

// Older checkpoints retain just the most recent mission.
fn interventions(a: &Value) -> Vec<String> {
    if let Some(history) = a["interventions"].as_array() {
        history.iter().map(|v| s(v).to_owned()).collect()
    } else {
        a["mission"]
            .as_str()
            .into_iter()
            .map(str::to_owned)
            .collect()
    }
}

// An immutable receipt for each watch. Keep accepting the original ID on
// the first watch; later orders are keyed by column and simulation day.
pub(crate) fn settle(w: &mut Value, old: &Value, ow: &Value) -> Result<()> {
    if ow.get("army_battle").is_some() {
        return Err("Finish the sortie or retreat in Frontier first".into());
    }
    let field = "army_orders";
    if crate::util::same(&ow[field], &old[field]) {
        return Ok(());
    }
    let orders = ow[field].as_object().ok_or("Missing expedition orders")?;
    if orders.len() > 16384
        || old[field]
            .as_object()
            .into_iter()
            .flatten()
            .any(|(k, v)| orders.get(k).is_none_or(|next| !crate::util::same(next, v)))
    {
        return Err("Changed expedition orders".into());
    }
    let mut updates = std::collections::BTreeMap::new();
    for (id, order) in orders {
        if old[field].get(id).is_some() {
            continue;
        }
        let home = s(&order["home"]);
        let a = &w["regional_armies"][home];
        let choice = s(&order["action"]);
        let history = interventions(a);
        let key = if history.is_empty() {
            s(&a["id"]).to_owned()
        } else {
            format!("{}@{}", s(&a["id"]), i(&a["day"]))
        };
        let battle = matches!(choice, "sortie" | "retreat");
        if battle {
            let defeated = order["beaten"].as_array().ok_or("Missing sortie roster")?;
            let soldiers = array(&a["workers"]);
            if defeated.len() > soldiers.len()
                || (choice == "sortie") != (defeated.len() == soldiers.len())
                || defeated
                    .iter()
                    .enumerate()
                    .any(|(idx, v)| !soldiers.contains(v) || defeated[..idx].contains(v))
                || history
                    .iter()
                    .any(|v| matches!(v.as_str(), "sortie" | "retreat"))
            {
                return Err("Invalid sortie roster".into());
            }
        }
        let valid = match s(&a["stage"]) {
            "muster" | "march" => matches!(choice, "scout" | "intercept"),
            "siege" => battle || matches!(choice, "parley" | "evacuate" | "relieve"),
            _ => false,
        };
        if !valid
            || key != *id
            || !crate::util::same(&a["day"], &order["day"])
            || !crate::util::same(&order["chunk"], &a["chunk"])
            || history.iter().any(|v| v == choice)
            || a.get("order").is_some()
            || order.as_object().map(|r| r.len()) != Some(if battle { 5 } else { 4 })
        {
            return Err("Stale expedition orders".into());
        }
        if updates.insert(home, order).is_some() {
            return Err("Duplicate expedition orders".into());
        }
    }
    for (home, order) in updates {
        w["regional_armies"][home]["order"] = order["action"].clone();
        if let Some(ids) = order.get("beaten") {
            w["regional_armies"][home]["beaten"] = ids.clone();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Value {
        let mut w = json!({"regional_plan":{"climate":{"landscape":"living_v3"},"chunk_grid":[8,8]},"regional_graph":{"world":"w","simulation_day":29,"sites":[
        {"id":"a","kind":"settlement","name":"Ash","population":32,"housing_capacity":32,"food_reserve":400,"status":"stable","chunk":[0,0],"settlement_type":"village"},
        {"id":"b","kind":"settlement","name":"Bay","population":5,"status":"stressed","chunk":[2,0],"settlement_type":"hamlet"}]},
        "society":{"world":"w","seed":1,"sites":{"a":{"tools":{"axe":2}}},"people":{}}});
        for id in ["p", "q", "r"] {
            w["society"]["people"][id] = json!({"alive":true,"name":id,"location":"a","born_day":-8000,"weights":{"work":100,"wait":0}});
        }
        w
    }
    fn order(day: i64, chunk: Value, action: &str) -> Value {
        json!({"army_orders":{"column/a/30":{"action":action,"day":day,"chunk":chunk,"home":"a"}}})
    }
    fn campaign(w: &mut Value, day: i64) {
        w["regional_graph"]["simulation_day"] = json!(day - 1);
        frontier::expeditions(w, day).unwrap();
    }
    #[test]
    fn intercept_in_transit_commits_labor_and_wounds_a_volunteer() {
        let mut w = sample();
        campaign(&mut w, 30);
        assert_eq!(w["regional_armies"]["a"]["axes"], 2);
        campaign(&mut w, 31);
        let mut atlas = json!({});
        project(&w, &mut atlas);
        assert_eq!(atlas["armies"]["a"]["chunk"], json!([1, 0]));
        assert!(residents::available_workers(&w, "a", 31).is_empty());
        let order = order(31, json!([1, 0]), "intercept");
        settle(&mut w, &json!({}), &order).unwrap();
        assert!(settle(&mut w, &json!({}), &order).is_err());
        assert!(settle(&mut w, &order, &json!({})).is_err());
        let mut w: Value = serde_json::from_str(&w.to_string()).unwrap();
        campaign(&mut w, 32);
        assert!(w.get("regional_armies").is_none());
        let mut news = json!({});
        project(&w, &mut news);
        assert_eq!(news["war_reports"][0]["result"], "expedition_intercepted");
        assert_eq!(residents::available_workers(&w, "a", 33).len(), 2);
        assert_eq!(residents::available_workers(&w, "a", 36).len(), 3);
        assert_eq!(site(&w, "a").unwrap()["food_reserve"], 391);
        settle(&mut w, &order, &order).unwrap();
    }
    #[test]
    fn sieges_can_be_relieved_or_settled_by_truce() {
        for action in ["parley", "relieve"] {
            let mut w = sample();
            for day in 30..=33 {
                campaign(&mut w, day)
            }
            assert_eq!(w["regional_armies"]["a"]["stage"], "siege");
            for invalid in [
                order(33, json!([1, 0]), action),
                order(30, json!([2, 0]), action),
                order(33, json!([2, 0]), "scout"),
            ] {
                assert!(settle(&mut w, &json!({}), &invalid).is_err());
            }
            settle(&mut w, &json!({}), &order(33, json!([2, 0]), action)).unwrap();
            campaign(&mut w, 34);
            assert!(site(&w, "b").unwrap().get("overlord").is_none());
            assert!(w.get("regional_armies").is_none());
        }
    }
    #[test]
    fn siege_evacuation_moves_people_and_provisions_once() {
        let mut w = sample();
        w["regional_graph"]["groups"] = json!([]);
        w["regional_graph"]["sites"][1]["food_reserve"] = json!(30);
        w["regional_graph"]["sites"][1]["population"] = json!(1);
        w["regional_graph"]["sites"].as_array_mut().unwrap().push(json!({"id":"haven","kind":"settlement","status":"ruined","condition":70,"chunk":[3,0]}));
        w["regional_graph"]["roads"] = json!([{"id":"r","from":"b","to":"haven","condition":100}]);
        w["society"]["people"]["m"] = json!({"id":"m","name":"Moss","alive":true,"born_day":-8000,"location":"b","weights":{"migration":100,"wait":0,"work":100}});
        w["society"]["sites"]["b"] = json!({"name":"Bay"});
        for day in 30..=33 {
            campaign(&mut w, day)
        }
        assert_eq!(w["regional_armies"]["a"]["defenders"], json!(["m"]));
        settle(&mut w, &json!({}), &order(33, json!([2, 0]), "evacuate")).unwrap();
        campaign(&mut w, 34);
        assert_eq!(site(&w, "b").unwrap()["population"], 0);
        assert_eq!(site(&w, "b").unwrap()["food_reserve"], 16);
        assert_eq!(w["society"]["people"]["m"]["location"], "cohort/b/34");
        assert_eq!(array(&w["regional_graph"]["groups"]).len(), 1);
    }
    #[test]
    fn successive_watches_preserve_scouting_and_validate_sorties() {
        let mut w = sample();
        campaign(&mut w, 30);
        let first = order(30, json!([0, 0]), "scout");
        settle(&mut w, &json!({}), &first).unwrap();
        for day in 31..=33 {
            campaign(&mut w, day);
        }
        assert_eq!(w["regional_armies"]["a"]["power"], 10);
        let mut next = first.clone();
        let key = "column/a/30@33";
        next["army_orders"][key] =
            json!({"home":"a","chunk":[2,0],"day":33,"action":"sortie","beaten":["p","p","q"]});
        assert!(settle(&mut w, &first, &next).is_err());
        next["army_orders"][key]["beaten"] = json!(["p", "r", "q"]);
        next["army_battle"] = json!({});
        assert!(settle(&mut w, &first, &next).is_err());
        next.as_object_mut().unwrap().remove("army_battle");
        settle(&mut w, &first, &next).unwrap();
        campaign(&mut w, 34);
        assert_eq!(w["military_reports"]["b"]["result"], "siege_broken");
        for id in ["p", "q", "r"] {
            assert_eq!(w["society"]["people"][id]["campaign_recovery_until"], 37);
        }
    }
    #[test]
    fn blocked_evacuation_allows_follow_up_without_a_free_truce() {
        let mut w = sample();
        for day in 30..=33 {
            campaign(&mut w, day);
        }
        let first = order(33, json!([2, 0]), "evacuate");
        settle(&mut w, &json!({}), &first).unwrap();
        campaign(&mut w, 34);
        assert_eq!(w["regional_armies"]["a"]["evacuation_blocked"], true);
        let mut next = first.clone();
        let key = "column/a/30@34";
        next["army_orders"][key] = json!({"home":"a","chunk":[2,0],"day":34,"action":"evacuate"});
        assert!(settle(&mut w, &first, &next).is_err());
        next["army_orders"][key]["action"] = json!("retreat");
        next["army_orders"][key]["beaten"] = json!(["r"]);
        settle(&mut w, &first, &next).unwrap();
        campaign(&mut w, 35);
        assert_eq!(w["regional_armies"]["a"]["power"], 6);
        assert_eq!(w["society"]["people"]["r"]["campaign_recovery_until"], 38);
    }
    #[test]
    fn siege_corridor_requests_an_early_household_vote() {
        let mut w = sample();
        for day in 30..=33 {
            campaign(&mut w, day);
        }
        settle(&mut w, &json!({}), &order(33, json!([2, 0]), "evacuate")).unwrap();
        w["society"]["frontier"]["parties"]["house"] = json!({"id":"house","status":"established","household_members":["m"],"settlement_id":"b","review_day":33,"chunk":[2,0],"known":{"3,0":{"score":5}}});
        w["society"]["people"]["m"] = json!({"id":"m","name":"Moss","alive":true,"born_day":-8000,"location":"b","weights":{"migration":100,"wait":0,"work":100}});
        w["regional_graph"]["sites"][1]["food_reserve"] = json!(80);
        w["regional_graph"]["sites"][1]["population"] = json!(1);
        w["society"]["sites"]["b"] = json!({"name":"Bay"});
        w["regional_graph"]["sites"][1]["food_action_window"] =
            json!([{"day":34,"population":1,"food_consumed":1}]);
        w["regional_graph"]["simulation_day"] = json!(33);
        w["regional_plan"]["climate"]["width_km"] = json!(80);
        residents::migration::prepare(&mut w, 34).unwrap();
        assert_eq!(
            w["society"]["frontier"]["pending_departures"]["house"]["decision"]["reason"],
            "siege evacuation"
        );
        campaign(&mut w, 34);
        assert_eq!(w["regional_armies"]["a"]["stage"], "siege");
        residents::migration::execute(&mut w, 34).unwrap();
        assert_ne!(w["society"]["people"]["m"]["location"], "b");
    }
    #[test]
    fn broken_supply_ends_garrison_and_blocked_route_prevents_muster() {
        let mut w = sample();
        w["regional_plan"]["chunks"] = json!([{},{"dry_cells":0},{}]);
        campaign(&mut w, 30);
        assert!(w.get("regional_armies").is_none());
        w["regional_plan"]["chunks"][1]["dry_cells"] = json!(10);
        for day in 60..=64 {
            campaign(&mut w, day)
        }
        assert_eq!(site(&w, "b").unwrap()["overlord"], "a");
        campaign(&mut w, 65);
        assert_eq!(array(&w["regional_armies"]["a"]["workers"]).len(), 1);
        find_mut(&mut w["regional_graph"]["sites"], "a").unwrap()["food_reserve"] = json!(0);
        campaign(&mut w, 66);
        assert!(site(&w, "b").unwrap().get("overlord").is_none());
    }
}
