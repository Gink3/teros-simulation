//! Local, non-owning views of parties currently moving in the simulation.
//! Advance and arrival stay with their respective regional systems.
use super::*;

pub(super) fn project(w: &Value, center: (i64, i64), width: i64, zones: &mut Value) {
    let society = &w["society"];
    let graph = &w["regional_graph"];
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    seen.insert(s(&society["adventuring"]));
    seen.extend(array(&society["adventuring"]).iter().map(s));
    let sites: BTreeMap<_, _> = array(&graph["sites"])
        .iter()
        .map(|v| (s(&v["id"]), v))
        .collect();
    for army in w["regional_armies"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        let nearby = matches!(s(&army["stage"]), "muster" | "march")
            && distance(center, &army["chunk"], width) <= 2;
        let mut people = vec![];
        for worker in array(&army["workers"]) {
            let id = s(worker);
            if !seen.insert(id) || !nearby {
                continue;
            }
            let p = &society["people"][id];
            if p["alive"] == true {
                people.push(json!({"id":id,"name":s(&p["name"]),"sex":s(&p["sex"])}));
            }
        }
        if !people.is_empty() {
            let name = sites.get(s(&army["target"])).map_or("", |v| s(&v["name"]));
            rows.push(json!({"id":army["id"],"kind":"army","chunk":army["chunk"],"target":army["destination"],"destination":name,"people":people,"provisions":i(&army["rations"]).max(0)}));
        }
    }
    for party in society["frontier"]["parties"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        if party["status"] != "searching" || distance(center, &party["chunk"], width) > 2 {
            continue;
        }
        let mut people = Vec::new();
        let roster = crate::campaign::settlers::members(w, party);
        for &id in &roster {
            let p = &society["people"][id];
            if seen.insert(id) {
                let mut row = json!({"id":id,"name":s(&p["name"]),"sex":s(&p["sex"])});
                crate::campaign::settlers::describe(w, party, &roster, id, &mut row);
                people.push(row);
            }
        }
        if !people.is_empty() {
            let charter = &society["commerce"]["charters"][s(&party["id"])];
            let target = party["travel"]["target"]
                .as_array()
                .map_or(&party["chunk"], |_| &party["travel"]["target"]);
            let mut row = json!({"id":party["id"],"kind":"settlers","chunk":party["chunk"],"target":target,"destination":"","people":people,"provisions":i(&party["food"]).max(0)});
            if charter["status"] == "open" {
                row["charter"] = charter["id"].clone();
            }
            rows.push(row);
        }
    }
    for g in array(&graph["groups"]) {
        if g["kind"] != "caravan" || g["status"] != "traveling" {
            continue;
        }
        let (Some(at), Some(to)) = (
            sites.get(s(&g["location"])),
            sites.get(s(&g["destination"])),
        ) else {
            continue;
        };
        if distance(center, &at["chunk"], width) > 2 {
            continue;
        }
        let id = s(&society["groups"][s(&g["id"])]["commerce"]["person_id"]);
        let p = &society["people"][id];
        if p["alive"] == true && p["location"] == g["id"] && seen.insert(id) {
            rows.push(json!({"id":g["id"],"kind":"merchant","chunk":at["chunk"],"target":to["chunk"],"destination":s(&to["name"]),"people":[{"id":id,"name":s(&p["name"]),"sex":s(&p["sex"])}],"provisions":i(&g["provisions"]).max(0)}));
        }
    }
    zones["travelers"] = Value::Array(rows);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_travelers_retain_ownership_and_expire_on_arrival() {
        let mut w = json!({"society":{"adventuring":"hired","people":{"farmer":{"name":"Ada","location":"h","alive":true,"born_day":-7300},"soldier":{"name":"Cy","alive":true},"hired":{"name":"Ed","alive":true},"driver":{"name":"Ben","alive":true,"location":"cart"}},"frontier":{"parties":{"h":{"id":"h","status":"searching","chunk":[9,1],"household_members":["farmer","dead"],"name":"Pine","food":0,"ledger":{}}}},"groups":{"cart":{"commerce":{"person_id":"driver"}}}},
        "regional_armies":{"a":{"id":"a","workers":["soldier","hired"],"chunk":[0,1],"stage":"march","destination":[1,1]}},
        "regional_graph":{"simulation_day":1,"sites":[{"id":"s","chunk":[1,1]},{"id":"t","chunk":[1,2],"name":"Ford"}],"groups":[{"id":"cart","status":"traveling","kind":"caravan","location":"s","destination":"t"}]}});
        let mut z = json!({});
        project(&w, (0, 1), 10, &mut z);
        assert_eq!(array(&z["travelers"]).len(), 3);
        assert_eq!(array(&z["travelers"][0]["people"]).len(), 1);
        assert_eq!(z["travelers"][1]["people"][0]["family"]["age"], 20);
        assert_eq!(z["travelers"][2]["destination"], "Ford");
        let mut aid = json!({"settler_help":{"1:food:h":{"kind":"food","household":"h","person":"farmer","sector":"0,1","day":1}}});
        assert!(crate::campaign::settlers::settle(&mut w, &json!({}), &aid).is_err());
        aid["settler_help"]["1:food:h"]["sector"] = json!("9,1");
        crate::campaign::settlers::settle(&mut w, &json!({}), &aid).unwrap();
        assert_eq!(w["society"]["frontier"]["parties"]["h"]["food"], 1);
        w["society"]["frontier"]["parties"]["h"]["status"] = json!("camped");
        w["regional_armies"]["a"]["stage"] = json!("siege");
        w["regional_graph"]["groups"][0]["location"] = json!("t");
        project(&w, (0, 1), 10, &mut z);
        assert_eq!(z["travelers"][0]["chunk"], json!([1, 2]));
        project(&w, (5, 1), 10, &mut z);
        assert_eq!(z["travelers"], json!([]));
    }
}
