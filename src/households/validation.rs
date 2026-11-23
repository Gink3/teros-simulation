use crate::util::{i, s, same, whole};
use serde_json::{json, Value};
fn size(v: &Value) -> usize {
    v.as_object().map_or(0, |m| m.len())
}
fn failure(message: &str) -> Vec<String> {
    vec![message.into()]
}
pub fn validate(world: &Value) -> Vec<String> {
    let state = &world["society"];
    let day = i(&world["regional_graph"]["simulation_day"]);
    if let Some(root) = state.get("toolwork") {
        if !whole(&root["version"], 1, 1)
            || !whole(&root["started_day"], 0, day)
            || !whole(&root["last_day"], i(&root["started_day"]), day)
            || !root["sites"].is_object()
            || size(&root["sites"]) > 256
            || !root["origin"].is_string()
        {
            return failure("Invalid household maintenance model");
        }
        for (site, homes) in root["sites"].as_object().into_iter().flat_map(|m| m.iter()) {
            if state["sites"].get(site).is_none() || !homes.is_object() {
                return failure("Invalid maintenance depot");
            }
            for (owner, row) in homes.as_object().into_iter().flat_map(|m| m.iter()) {
                if state["frontier"]["parties"].get(owner).is_none()
                    || size(row) != 8
                    || [
                        "gather_jobs",
                        "repair_jobs",
                        "gathered_timber",
                        "spent_timber",
                        "spent_uses",
                        "restored_uses",
                    ]
                    .iter()
                    .any(|k| !whole(&row[k], 0, 100_000_000))
                    || i(&row["gather_jobs"]) != i(&row["gathered_timber"])
                    || i(&row["gather_jobs"]) != i(&row["spent_uses"])
                    || i(&row["repair_jobs"]) != i(&row["spent_timber"])
                    || i(&row["restored_uses"]) < i(&row["repair_jobs"]) * 32
                    || i(&row["restored_uses"]) > i(&row["repair_jobs"]) * 40
                    || !whole(&row["last_day"], i(&root["started_day"]), day)
                {
                    return failure("Household maintenance does not conserve material and work");
                }
                let last = &row["last"];
                let d = &last["decision"];
                let before = &last["inputs"]["owned"];
                let after = &last["effects"]["after"];
                let gather = d["action"] == "tool_timber";
                let count = if gather { 1 } else { 2 };
                let workers = d["member_ids"].as_array();
                let action = s(&d["id"]);
                if !["tool_timber", "tool_repair"].contains(&s(&d["action"]))
                    || !whole(&last["receipt"], 1, 1_000_000_000)
                    || d["accepted"] != true
                    || d["chosen"] != d["action"]
                    || d["day"] != row["last_day"]
                    || s(&d["group_id"]) != site
                    || action
                        != format!(
                            "{}/toolwork/{}/{}/{}",
                            s(&state["world"]),
                            s(&d["action"]),
                            owner,
                            i(&d["day"])
                        )
                    || workers.map_or(true, |a| a.len() != count)
                    || !same(&d["member_ids"], &d["labor"]["workers"])
                    || i(&d["labor"]["person_days"]) != count as i64
                    || !same(&d["toolwork_context"]["inputs"], &last["inputs"])
                    || !same(&last["effects"]["before"], before)
                    || i(&before["axe"]) < 1
                    || i(&before["tool_uses"]) > 8 * i(&before["axe"])
                    || after["axe"] != before["axe"]
                    || last["effects"]["axes_created"] != 0
                {
                    return failure("Maintenance lost its actual named work proof");
                }
                let mut seen = std::collections::BTreeSet::new();
                for id in workers.unwrap() {
                    let pid = s(id);
                    let observed = &last["inputs"]["workers"][pid];
                    if !seen.insert(pid)
                        || state["people"].get(pid).is_none()
                        || !state["frontier"]["parties"][owner]["household_members"]
                            .as_array()
                            .is_some_and(|a| a.contains(id))
                        || i(&d["day"]) - i(&state["people"][pid]["born_day"]) < 16 * 365
                        || i(&observed["skills"][if gather { "woodcutting" } else { "building" }])
                            < 1
                        || i(&observed["meal"]["day"]) != i(&d["day"]) - 1
                        || observed["meal"]["score"] != 100
                    {
                        return failure("Maintenance workers lack actual skill and meal proof");
                    }
                }
                let q = i(&last["effects"]["quantity"]);
                if gather {
                    if i(&before["tool_uses"]) < 1
                        || before["timber"] != 0
                        || after["timber"] != 1
                        || i(&after["tool_uses"]) != i(&before["tool_uses"]) - 1
                        || q != 1
                        || i(&last["inputs"]["standing_timber"]) < 1
                        || i(&last["effects"]["standing_after"])
                            != i(&last["inputs"]["standing_timber"]) - 1
                    {
                        return failure("Maintenance gathering exceeds finite trees or tool uses");
                    }
                } else if i(&before["timber"]) < 1
                    || i(&after["timber"]) != i(&before["timber"]) - 1
                    || i(&after["tool_uses"]) != i(&before["tool_uses"]) + q
                    || q != 40.min(40 * i(&before["axe"]) - i(&before["tool_uses"]))
                {
                    return failure("Maintenance repair created timber or durability");
                }
            }
        }
    }
    if let Some(root) = state.get("admissions") {
        if size(root) != 7
            || !whole(&root["version"], 1, 1)
            || !whole(&root["started_day"], 0, day)
            || !whole(&root["last_day"], i(&root["started_day"]), day)
            || !whole(&root["sequence"], 0, 100_000_000)
            || !root["records"].is_object()
            || size(&root["records"]) > 256
            || !root["pending"].is_object()
        {
            return failure("Invalid household admission model");
        }
        let mut active = json!({});
        let mut actions = std::collections::BTreeSet::new();
        for (id, r) in root["records"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.iter())
        {
            let h = s(&r["household"]);
            let roster = r["roster"].as_array();
            let adults = r["adults"].as_array();
            let live = ["requested", "approved"].contains(&s(&r["status"]));
            let issued = i(&r["issued_day"]);
            if s(&r["id"]) != id
                || !id
                    .strip_prefix("admission/")
                    .and_then(|v| v.parse::<i64>().ok())
                    .is_some_and(|n| n > 0 && n <= i(&root["sequence"]))
                || state["frontier"]["parties"].get(h).is_none()
                || state["sites"].get(s(&r["site"])).is_none()
                || roster.map_or(true, |a| a.is_empty())
                || adults.map_or(true, |a| a.is_empty())
                || !r["hosts"].is_object()
                || size(&r["hosts"]) == 0
                || !whole(&r["issued_day"], i(&root["started_day"]), day)
                || i(&r["expires"]) != issued + 21
                || !whole(&r["closed_day"], -1, day)
                || live != (i(&r["closed_day"]) == -1)
                || ![
                    "requested",
                    "approved",
                    "dissent",
                    "refused",
                    "expired",
                    "void",
                    "withdrawn",
                    "admitted",
                ]
                .contains(&s(&r["status"]))
            {
                return failure("Invalid actual household admission record");
            }
            let roster = roster.unwrap();
            let count = roster.len() as i64;
            for person in roster {
                if state["people"].get(s(person)).is_none()
                    || !state["frontier"]["parties"][h]["household_members"]
                        .as_array()
                        .is_some_and(|a| a.contains(person))
                {
                    return failure("Admission invented a resident");
                }
            }
            let actual_adults: Vec<String> = roster
                .iter()
                .filter(|id| issued - i(&state["people"][s(id)]["born_day"]) >= 16 * 365)
                .map(|id| s(id).to_owned())
                .collect();
            let mut expected_terms = json!({"expires":issued+21,"beds":count,"food_days":4,"welcome_food_days":14,"owned_assets_only":true});
            if r["terms"].get("housing_work").is_some() {
                if !crate::residents::communities::enabled(state) || r["terms"]["housing_work"] != super::guest_housing::TERMS {
                    return failure("Invalid guest housing authority");
                }
                expected_terms["housing_work"] = json!(super::guest_housing::TERMS);
            }
            if !same(&json!(actual_adults), &r["adults"])
                || !same(
                    &r["terms"],
                    &expected_terms,
                )
            {
                return failure("Admission altered authority or terms");
            }
            let request = &r["request"];
            if !super::guest_housing::valid_record(state, r) {
                return failure("Guest housing lost permission, named labor or finite resources");
            }
            let d = &request["decision"];
            let action = s(&d["id"]);
            if !actions.insert(action)
                || d["accepted"] != true
                || d["action"] != "seek_admission"
                || d["chosen"] != "seek_admission"
                || s(&d["group_id"]) != h
                || i(&d["day"]) != issued
                || !same(&d["member_ids"], &r["adults"])
                || !same(&request["inputs"]["roster"], &r["roster"])
                || !same(&request["inputs"]["hosts"], &r["hosts"])
                || request["inputs"]["site"] != r["site"]
                || request["inputs"]["household"] != r["household"]
                || !same(&request["terms"], &r["terms"])
                || i(&request["inputs"]["site_food"]) + i(&request["inputs"]["guest_food"])
                    < (i(&request["inputs"]["population"]) + count) * 4
            {
                return failure("Admission lost named request or finite food evidence");
            }
            for (pair, day) in [(request, issued), (&r["entry"], i(&r["closed_day"]))] {
                if !pair["votes"].is_array() {
                    if pair == request {
                        return failure("Admission has no adult consent");
                    }
                    continue;
                }
                let votes = pair["votes"].as_array().unwrap();
                if votes.len() != adults.unwrap().len() {
                    return failure("Admission omitted adult consent");
                }
                for (v, id) in votes.iter().zip(adults.unwrap()) {
                    let pid = s(id);
                    let total = (i(&v["weights"]["join"]) + i(&v["weights"]["stay"])).max(1);
                    let draw = crate::geography::roll(
                        i(&state["seed"]),
                        pid,
                        &format!(
                            "{}/consent/{}",
                            s(&pair["decision"]["id"]),
                            i(&v["counter"])
                        ),
                        total as usize,
                    ) as i64;
                    if v["person_id"] != *id
                        || v["person_name"] != state["people"][pid]["name"]
                        || day - i(&state["people"][pid]["born_day"]) < 16 * 365
                        || i(&v["draw"]) != draw
                        || s(&v["chosen"])
                            != if i(&v["weights"]["join"]) > 0 && draw < i(&v["weights"]["join"]) {
                                "join"
                            } else {
                                "stay"
                            }
                    {
                        return failure(
                            "Admission consent differs from actual adult weighted choice",
                        );
                    }
                }
            }
            let mut accepted = 0;
            for (host, v) in r["responses"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.iter())
            {
                let person = s(&r["hosts"][host]);
                let d = &v["decision"];
                if person.is_empty()
                    || s(&v["person_id"]) != person
                    || v["person_name"] != state["people"][person]["name"]
                    || d["accepted"] != true
                    || d["action"] != "admission_response"
                    || !same(&d["member_ids"], &json!([person]))
                    || !same(&d["admission_context"]["terms"], &r["terms"])
                    || d["admission_context"]["request"] != r["id"]
                    || s(&d["admission_context"]["household"]) != host
                    || !same(&d["admission_context"]["observed"], &v["observed"])
                {
                    return failure("Admission host lacks named authority or observations");
                }
                let total = i(&v["weights"]["accept"]) + i(&v["weights"]["refuse"]);
                if total <= 0
                    || i(&v["draw"])
                        != crate::geography::roll(
                            i(&state["seed"]),
                            s(&v["decision_id"]),
                            "admission_response",
                            total as usize,
                        ) as i64
                {
                    return failure("Admission host weighted response changed");
                }
                if v["choice"] == "accept" {
                    accepted += 1;
                }
            }
            if ["approved", "withdrawn", "admitted"].contains(&s(&r["status"]))
                && accepted != size(&r["hosts"])
            {
                return failure("Admission bypassed host agreement");
            }
            let boarding = &r["boarding"];
            if size(boarding) > 0 {
                let q = i(&boarding["quantity"]);
                if q < 0
                    || i(&boarding["source_before"]) - i(&boarding["source_after"]) != q
                    || i(&boarding["destination_after"]) - i(&boarding["destination_before"]) != q
                    || q != (count * 14).min(
                        (i(&boarding["source_before"]) - i(&boarding["population"]) * 4).max(0),
                    )
                {
                    return failure("Admission welcome rations created food");
                }
            }
            if r["status"] == "admitted" {
                let entry = &r["entry"];
                if entry["admitted"] != true
                    || i(&entry["after"]["population"]) != i(&entry["before"]["population"]) + count
                    || i(&entry["after"]["food"])
                        != i(&entry["before"]["food"]) + i(&entry["goods"]["food"])
                    || entry["after"]["housing"] != entry["before"]["housing"]
                    || entry["after"]["controller"] != entry["before"]["controller"]
                    || entry["after"]["owner"] != entry["before"]["owner"]
                    || i(&entry["after"]["housing"]) < i(&entry["after"]["population"])
                {
                    return failure("Admission entry fabricated capacity, food or authority");
                }
                for f in ["axe", "tool_uses", "timber"] {
                    if i(&entry["after"]["owned"][f])
                        != i(&entry["before"]["owned"][f]) + i(&entry["goods"][f])
                    {
                        return failure("Admission entry lost household property");
                    }
                }
            }
            if live {
                if active.get(h).is_some() {
                    return failure("Overlapping household admission requests");
                }
                active[h] = json!(id);
            }
        }
        if !same(&active, &root["pending"]) {
            return failure("Admission pending index disagrees with live invitations");
        }
    }
    // Detailed office selection-chain validation is added alongside office execution.
    vec![]
}
