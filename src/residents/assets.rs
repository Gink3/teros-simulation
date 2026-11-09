//! Household-owned shares of settlement depots remain separate from communal stock.
use super::{integer, strv};
use serde_json::{json, Value};

pub fn account(state: &Value, site: &str, household: &str) -> Value {
    let value = state["sites"][site]["household_assets"][household].clone();
    if value.is_object() {
        value
    } else {
        json!({"axe":0,"tool_uses":0,"timber":0})
    }
}
fn transfer(state: &mut Value, site: &str, household: &str, kind: &str, timber: i64, uses: i64) {
    if !state["sites"][site]["development"]["projects"][household].is_object() {
        return;
    }
    let project = &mut state["sites"][site]["development"]["projects"][household];
    if !project.is_object() || project.as_object().is_some_and(|m| m.is_empty()) {
        return;
    }
    let tk = format!("{kind}_timber");
    let uk = format!("{kind}_uses");
    project[&tk] = json!(integer(&project[&tk], 0) + timber);
    project[&uk] = json!(integer(&project[&uk], 0) + uses);
}
pub fn deposit(state: &mut Value, site: &str, party: &Value) {
    if !state["sites"][site]["household_assets"].is_object() {
        state["sites"][site]["household_assets"] = json!({});
    }
    let id = strv(&party["id"]).to_owned();
    let mut owned = account(state, site, &id);
    for (field, value) in [
        ("axe", integer(&party["tools"]["axe"], 0)),
        ("tool_uses", integer(&party["tool_uses"], 0)),
        ("timber", integer(&party["timber"], 0)),
    ] {
        owned[field] = json!(integer(&owned[field], 0) + value);
    }
    state["sites"][site]["household_assets"][&id] = owned;
    transfer(
        state,
        site,
        &id,
        "received",
        integer(&party["timber"], 0),
        integer(&party["tool_uses"], 0),
    );
    crate::economy::commerce::wallet_move(state, &id, &id, site);
}
pub fn spend(state: &mut Value, site: &str, household: &str, timber: i64, uses: i64) -> bool {
    if state["sites"].get(site).is_none() || timber < 0 || uses < 0 {
        return false;
    }
    let mut owned = account(state, site, household);
    if integer(&owned["timber"], 0) < timber
        || integer(&owned["tool_uses"], 0) < uses
        || integer(&state["sites"][site]["timber"], 0) < timber
        || integer(&state["sites"][site]["tool_uses"], 0) < uses
    {
        return false;
    }
    owned["timber"] = json!(integer(&owned["timber"], 0) - timber);
    owned["tool_uses"] = json!(integer(&owned["tool_uses"], 0) - uses);
    state["sites"][site]["timber"] = json!(integer(&state["sites"][site]["timber"], 0) - timber);
    state["sites"][site]["tool_uses"] =
        json!(integer(&state["sites"][site]["tool_uses"], 0) - uses);
    state["sites"][site]["household_assets"][household] = owned;
    true
}
pub fn spend_external(
    state: &mut Value,
    site: &str,
    household: &str,
    timber: i64,
    uses: i64,
) -> bool {
    if !spend(state, site, household, timber, uses) {
        return false;
    }
    transfer(state, site, household, "withdrawn", timber, uses);
    true
}
pub fn receive_external(state: &mut Value, site: &str, household: &str, timber: i64) {
    state["sites"][site]["timber"] = json!(integer(&state["sites"][site]["timber"], 0) + timber);
    state["sites"][site]["household_assets"][household]["timber"] = json!(
        integer(
            &state["sites"][site]["household_assets"][household]["timber"],
            0
        ) + timber
    );
    transfer(state, site, household, "received", timber, 0);
}
pub fn restore_uses(state: &mut Value, site: &str, household: &str, uses: i64) {
    state["sites"][site]["household_assets"][household]["tool_uses"] = json!(
        integer(
            &state["sites"][site]["household_assets"][household]["tool_uses"],
            0
        ) + uses
    );
    state["sites"][site]["tool_uses"] =
        json!(integer(&state["sites"][site]["tool_uses"], 0) + uses);
    transfer(state, site, household, "received", 0, uses);
}
pub fn withdraw(state: &mut Value, site: &str, household: &str) -> Value {
    let owned = account(state, site, household);
    state["sites"][site]["tools"]["axe"] =
        json!(integer(&state["sites"][site]["tools"]["axe"], 0) - integer(&owned["axe"], 0));
    for field in ["tool_uses", "timber"] {
        state["sites"][site][field] =
            json!(integer(&state["sites"][site][field], 0) - integer(&owned[field], 0));
    }
    state["sites"][site]["household_assets"][household] = json!({"axe":0,"tool_uses":0,"timber":0});
    transfer(
        state,
        site,
        household,
        "withdrawn",
        integer(&owned["timber"], 0),
        integer(&owned["tool_uses"], 0),
    );
    crate::economy::commerce::wallet_move(state, household, site, household);
    owned
}
