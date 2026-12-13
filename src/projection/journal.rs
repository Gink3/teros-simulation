//! Decode each block once. Keep private weights and proofs in the checkpoint.
use crate::util::{array, i, s};
use crate::Result;
use serde_json::{json, Value};
use std::collections::BTreeMap;
#[derive(Default)]
pub(super) struct Journal {
    entries: BTreeMap<String, BTreeMap<i64, Value>>,
    places: BTreeMap<(i64, i64), String>,
    meals: BTreeMap<(String, i64), Value>,
}
fn point(v: &Value) -> (i64, i64) {
    (i(&v[0]), i(&v[1]))
}
impl Journal {
    pub fn read(world: &Value) -> Result<Self> {
        let mut out = Self::default();
        for site in array(&world["regional_graph"]["sites"])
            .iter()
            .filter(|v| v["kind"] == "settlement")
        {
            let id = s(&site["id"]);
            out.entries.insert(id.into(), BTreeMap::new());
            out.places.insert(point(&site["chunk"]), id.into());
            for row in array(&site["food_action_window"]) {
                out.meal(id, row);
            }
        }
        let h = &world["setting_history"];
        for block in array(&h["chronicle"]["blocks"]) {
            for row in crate::codec::decode(block, 64)? {
                out.record(&row);
            }
        }
        for row in array(&h["chronicle"]["tail"])
            .iter()
            .chain(array(&h["events"]))
        {
            out.record(row);
        }
        for entries in out.entries.values_mut() {
            for entry in entries
                .values_mut()
                .filter(|e| e["kind"] == "public_food_delivery" && i(&e["food_transferred"]) > 0)
            {
                if let Some(site) = s(&entry["receiver"]).strip_prefix("settlement/") {
                    if let Some(meal) = out.meals.get(&(site.into(), i(&entry["day"]))) {
                        entry["same_day_settlement_meal"] = meal.clone();
                    }
                }
            }
        }
        Ok(out)
    }
    fn meal(&mut self, id: &str, row: &Value) {
        if row["food_consumed"].is_number() {
            self.meals.insert((id.to_owned(),i(&row["day"])),json!({"action":row["action_id"],"consumed":row["food_consumed"],"population":row["population"]}));
        }
    }
    fn record(&mut self, row: &Value) {
        let data = &row["data"];
        let subject = s(&row["subject"]);
        let domain = s(&row["domain"]);
        let kind = s(&row["kind"]);
        if kind == "food_balance" {
            for r in array(&data["action_receipts"]) {
                self.meal(subject, r);
            }
            return;
        }
        if !matches!(
            domain,
            "government"
                | "control"
                | "public_food"
                | "migration"
                | "politics"
                | "commerce"
                | "farming"
                | "animal_husbandry"
                | "development"
                | "ruin"
                | "settlement"
                | "frontier"
                | "connection"
        ) {
            return;
        }
        if domain == "frontier"
            && !matches!(
                kind,
                "settlement_founded"
                    | "ruin_refounded"
                    | "household_admitted"
                    | "admission_withdrawn"
                    | "admission_requested"
            )
        {
            return;
        }
        let fx = &data["effects"];
        let attr = &data["attribution"];
        let id = [
            subject,
            s(&data["site"]),
            s(&fx["site_id"]),
            s(&attr["group_id"]),
        ]
        .into_iter()
        .find(|id| self.entries.contains_key(*id))
        .or_else(|| {
            if array(&row["location"]).len() == 2 {
                self.places
                    .get(&point(&row["location"]))
                    .map(String::as_str)
            } else {
                None
            }
        });
        let Some(id) = id else {
            return;
        };
        let mut entry = json!({"sequence":row["id"],"day":i(&row["at"])/crate::DAY,"domain":domain,"kind":kind,
            "cause":row["cause"],"actor_id":attr["actor_id"],"actor_name":attr["actor_name"]});
        if domain == "animal_husbandry" {
            entry["actor_id"] = data["actor_id"].clone();
        }
        for k in [
            "from",
            "to",
            "food_reserve",
            "reason",
            "approvals",
            "required",
            "proposal_id",
            "species",
            "facility",
            "material",
            "generation",
            "product",
            "quantity",
            "crop",
            "fertility",
        ] {
            if data[k].is_string() || data[k].is_number() {
                entry[k] = data[k].clone();
            }
        }
        for k in [
            "vote",
            "outcome",
            "food_transferred",
            "grant",
            "heard",
            "listener",
            "allowance_used",
            "receiver",
        ] {
            if fx.get(k).is_some() {
                entry[k] = fx[k].clone();
            }
        }
        let ballot = &data["food_grant_event"]["change"]["proposal"];
        if ballot.is_string() {
            entry["grant"] = ballot.clone();
        } else if ballot.is_object() {
            entry["grant"] = ballot["id"].clone();
            entry["expires_day"] = ballot["expires_day"].clone();
        }
        if let Some(g) = data["food_notice_event"]["intent"].get("grant") {
            entry["grant"] = g.clone();
        }
        for k in ["approval", "knowledge"] {
            if let Some(v) = data["public_food_event"]["change"]["intent"].get(k) {
                entry[k] = v.clone();
            }
        }
        self.entries
            .get_mut(id)
            .unwrap()
            .insert(i(&row["id"]), entry);
    }
    pub fn events(&self, site: &str) -> impl DoubleEndedIterator<Item = &Value> {
        self.entries.get(site).into_iter().flat_map(|m| m.values())
    }
}
