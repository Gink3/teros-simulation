//! A commissioned garment stays with its named wearer. Its receipt is both
//! the immutable item instance and the accounting entry for exported coins.
use crate::util::{find, i, s, whole};
use crate::Result;
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::OnceLock};
fn spec() -> &'static Value {
    static SPEC: OnceLock<Value> = OnceLock::new();
    SPEC.get_or_init(|| {
        serde_json::from_str(include_str!("../data/textiles.json")).expect("textile catalog")
    })
}
pub(crate) fn host(state: &Value, site: &str, day: i64) -> Option<String> {
    let owner = s(&state["works"]["sites"][site]["buildings"]["inn"]["proprietor"]);
    crate::residents::members_in_state(state, site)
        .into_iter()
        .filter(|pid| day - i(&state["people"][pid]["born_day"]) >= 16 * 365)
        .max_by_key(|pid| (pid == owner, i(&state["people"][pid]["skills"]["cooking"])))
}
fn contract(site: &str, person: &str, day: i64) -> Value {
    let mut offer = spec()["commission"].clone();
    offer["version"] = spec()["version"].clone();
    offer["id"] = json!(format!("dyer/{site}/{person}"));
    offer["site"] = json!(site);
    offer["person"] = json!(person);
    offer["day"] = json!(day);
    offer["delivered"] = json!(false);
    offer
}
fn payer<'a>(state: &'a Value, person: &str) -> &'a str {
    s(&state["people"][person]["household_id"])
}
pub(crate) fn offer(state: &Value, site: &str, person: &str, day: i64) -> Option<Value> {
    let contract = contract(site, person, day);
    let c = &state["commerce"];
    if let Some(old) = c["textile_receipts"].get(s(&contract["id"])) {
        return Some(old.clone());
    }
    let wallet = &c["wallets"][payer(state, person)];
    (wallet["location"] == site && i(&wallet["coins"]) >= i(&contract["reward"]))
        .then_some(contract)
}
// Mirror Godot String.hash() used by civic.gd for the local actor.
fn local_id(site: &str, person: &str) -> String {
    let hash = format!("{site}/{person}")
        .chars()
        .fold(5381u32, |h, ch| h.wrapping_mul(33).wrapping_add(ch as u32));
    format!("civic:host_{hash}")
}

fn valid(receipt: &Value, day: i64) -> bool {
    let site = s(&receipt["site"]);
    let person = s(&receipt["person"]);
    let state = &receipt["state"];
    let template = &spec()["commission"];
    let appearance = &state["appearance"];
    if !whole(&receipt["day"], 0, day)
        || site.is_empty()
        || person.is_empty()
        || receipt["delivered"] != true
        || state["fiber"] != template["fiber"]
        || state["owner"] != local_id(site, person)
        || appearance["version"] != 1
        || appearance["primary"] != template["primary"]
        || appearance["trim"] != template["trim"]
        || appearance.as_object().is_none_or(|m| m.len() != 3)
        || state
            .get("quality")
            .is_some_and(|v| !v.is_null() && !whole(v, 0, 100))
        || state.as_object().is_none_or(|m| {
            m.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "appearance"
                        | "fiber"
                        | "quality"
                        | "owner"
                        | "material"
                        | "infusion"
                        | "enchantment"
                        | "runes"
                )
            })
        })
        || state.to_string().len() > 16384
    {
        return false;
    }
    let mut expected = contract(site, person, i(&receipt["day"]));
    expected["delivered"] = json!(true);
    expected["state"] = state.clone();
    &expected == receipt
}
pub(crate) fn exported(state: &Value, graph: &Value) -> Option<i64> {
    let Some(entries) = state["commerce"].get("textile_receipts") else {
        return Some(0);
    };
    let mut sum = 0i64;
    for (id, r) in entries.as_object()? {
        if r["id"] != *id
            || !valid(r, i(&graph["simulation_day"]))
            || !state["people"][s(&r["person"])].is_object()
        {
            return None;
        }
        sum = sum.checked_add(i(&r["reward"]))?;
    }
    Some(sum)
}
#[derive(Default)]
pub(crate) struct Pending {
    receipts: BTreeMap<String, Value>,
    spend: BTreeMap<String, i64>,
}
impl Pending {
    pub(crate) fn collect(
        &mut self,
        world: &Value,
        window: &Value,
        residents: &Value,
        r: &Value,
    ) -> Result<()> {
        let graph = &world["regional_graph"];
        let day = i(&graph["simulation_day"]);
        let state = &world["society"];
        let site = s(&r["site"]);
        let person = s(&r["person"]);
        let id = s(&r["id"]);
        // Unfilled offers travel with the map too, including suspended
        // scenes. They cannot reserve money or obstruct other transactions.
        if r["delivered"] == false
            && window["window"]["site"] == site
            && whole(&r["day"], 0, day)
            && *r == contract(site, person, i(&r["day"]))
        {
            return Ok(());
        }
        if !valid(r, day) || window["window"]["site"] != site {
            return Err("Invalid textile receipt".into());
        }
        if let Some(old) = state["commerce"]["textile_receipts"]
            .get(id)
            .or_else(|| self.receipts.get(id))
        {
            return if old == r {
                Ok(())
            } else {
                Err("Conflicting textile receipt".into())
            };
        }
        let wearer = find(residents, s(&r["state"]["owner"]))
            .ok_or("Missing commissioned garment wearer")?;
        if wearer["equipment"]["chest"] != r["item"] || wearer["slot_states"]["chest"] != r["state"]
        {
            return Err("Commission does not match the garment worn".into());
        }
        let place = find(&graph["sites"], site).ok_or("Unknown commission site")?;
        if i(&r["day"]) != day
            || i(&place["population"]) <= 0
            || matches!(s(&place["status"]), "abandoned" | "ruined")
            || !crate::residents::works::has(state, site, "inn")
            || host(state, site, day).as_deref() != Some(person)
            || offer(state, site, person, day).is_none()
        {
            return Err(
                "Stale textile commission. Use the matching checkpoint and proprietor.".into(),
            );
        }
        let buyer = payer(state, person);
        let total = self.spend.entry(buyer.to_owned()).or_default();
        *total += i(&r["reward"]);
        if *total > i(&state["commerce"]["wallets"][buyer]["coins"]) {
            return Err("Insufficient commission funds".into());
        }
        self.receipts.insert(id.to_string(), r.clone());
        Ok(())
    }
    pub(crate) fn commit(self, world: &mut Value) {
        if self.receipts.is_empty() {
            return;
        }
        let commerce = &mut world["society"]["commerce"];
        for (buyer, amount) in self.spend {
            let wallet = &mut commerce["wallets"][&buyer];
            wallet["coins"] = json!(i(&wallet["coins"]) - amount);
            wallet["spent"] = json!(i(&wallet["spent"]) + amount);
        }
        for (id, r) in self.receipts {
            commerce["textile_receipts"][&id] = r;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infestations::player::apply;
    fn fixture() -> (Value, Value) {
        let world = json!({"regional_graph":{"world":"w","simulation_day":10,"sites":[{"id":"s","population":2,"status":"stable"}]},
 "regional_plan":{"seed":7},"society":{
 "works":{"sites":{"s":{"buildings":{"inn":{"status":"complete","proprietor":"p"}}}}},
 "people":{"p":{"location":"s","alive":true,"born_day":-7200,"household_id":"h"}},
 "commerce":{"wallets":{"h":{"location":"s","coins":11,"spent":0}}}}});
        let mut r = offer(&world["society"], "s", "p", 10).unwrap();
        r["delivered"] = json!(true);
        r["state"] = json!({"owner":"civic:host_193503895","fiber":"guild:linen","appearance":{"version":1,"primary":"woad","trim":"weld"},"quality":70});
        let save = json!({"kind":"teros_save","format_version":1,
 "residents":[{"id":r["state"]["owner"],"equipment":{"chest":"guild:tunic"},"slot_states":{"chest":r["state"]}}],
 "fixture":{"floor":{"rendering":{"construction_window":{"world_id":"w","world_seed":7,"window":{"site":"s"}},"textile_commission":r}}}});
        (world, save)
    }
    #[test]
    fn open_offer_does_not_debit_or_reserve() {
        let (mut w, mut slot) = fixture();
        slot["fixture"]["floor"]["rendering"]["textile_commission"] = contract("s", "p", 8);
        let before = w.clone();
        apply(&mut w, &slot).unwrap();
        assert_eq!(before, w);
    }

    #[test]
    fn receipt_roundtrip_and_replay() {
        let (mut w, mut slot) = fixture();
        apply(&mut w, &slot).unwrap();
        let state = &w["society"];
        assert_eq!(state["commerce"]["wallets"]["h"]["coins"], 3);
        assert_eq!(state["commerce"]["wallets"]["h"]["spent"], 8);
        assert_eq!(exported(state, &w["regional_graph"]), Some(8));
        let receipt = &slot["fixture"]["floor"]["rendering"]["textile_commission"];
        assert_eq!(offer(state, "s", "p", 11).as_ref(), Some(receipt));
        w["regional_graph"]["simulation_day"] = json!(11);
        let paid = w.clone();
        apply(&mut w, &slot).unwrap();
        assert_eq!(w, paid);
        slot["fixture"]["floor"]["rendering"]["textile_commission"]["state"]["quality"] = json!(71);
        assert!(apply(&mut w, &slot).is_err());
        assert_eq!(w, paid);
    }
    #[test]
    fn reject_stale_missing_unfunded_or_incorrect_without_partial_payment() {
        let (mut w, mut slot) = fixture();
        for path in [
            "/day",
            "/reward",
            "/site",
            "/person",
            "/state/owner",
            "/state/appearance/trim",
            "/state/appearance/primary",
            "/state/fiber",
        ] {
            let mut bad = slot.clone();
            *bad["fixture"]["floor"]["rendering"]["textile_commission"]
                .pointer_mut(path)
                .unwrap() = json!("bad");
            assert!(apply(&mut w, &bad).is_err());
        }
        let before = w.clone();
        let mut bad = slot.clone();
        bad["residents"] = json!([]);
        assert!(apply(&mut w, &bad).is_err());
        let mut suspended = slot["fixture"].clone();
        suspended["floor"]["residents"] = slot["residents"].clone();
        slot["interior_state"]["instances"]["a"]["scenario"] = suspended;
        slot["interior_state"]["instances"]["a"]["scenario"]["floor"]["rendering"]
            ["pack_history"] = json!({"bogus":{"slain":1}});
        assert!(apply(&mut w, &slot).is_err());
        assert_eq!(before, w);
        slot["interior_state"]["instances"]["a"]["scenario"]["floor"]["rendering"]
            .as_object_mut()
            .unwrap()
            .remove("pack_history");
        slot["fixture"] = json!({});
        w["regional_graph"]["simulation_day"] = json!(11);
        assert!(apply(&mut w, &slot).is_err());
        w["regional_graph"]["simulation_day"] = json!(10);
        w["society"]["commerce"]["wallets"]["h"]["coins"] = json!(5);
        assert!(apply(&mut w, &slot).is_err());
        w["society"]["commerce"]["wallets"]["h"]["coins"] = json!(8);
        apply(&mut w, &slot).unwrap();
        assert_eq!(w["society"]["commerce"]["wallets"]["h"]["coins"], 0);
    }
}
