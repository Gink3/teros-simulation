use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rules {
    pub review_days: i64,
    pub radius_chunks: i64,
    pub confrontation_heat: i64,
    pub coexist_cooling: i64,
    pub violence_threshold: i64,
    pub casualty_bps: i64,
    pub ration_capacity: i64,
}
impl Default for Rules {
    fn default() -> Self {
        Self {
            review_days: 30,
            radius_chunks: 2,
            confrontation_heat: 20,
            coexist_cooling: 10,
            violence_threshold: 60,
            casualty_bps: 500,
            ration_capacity: 16,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Proof {
    pub receipt: i64,
    pub decision: Value,
    pub context: Value,
    pub counter: i64,
    pub roll: i64,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Review {
    pub proof: Proof,
    pub heat_before: i64,
    pub heat_after: i64,
    pub rules: Rules,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pair {
    pub a: String,
    pub b: String,
    pub heat: i64,
    pub last_day: i64,
    pub latest: Review,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Offer {
    pub household: String,
    pub home: String,
    pub target: String,
    pub day: i64,
    pub expires: i64,
    pub proof: Proof,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Event {
    pub receipt: i64,
    pub action_id: String,
    pub day: i64,
    pub kind: String,
    pub state: Value,
    pub detail: Value,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Expedition {
    pub id: String,
    pub person: String,
    pub person_name: String,
    pub household: String,
    pub home: String,
    pub target: String,
    pub pair: String,
    pub departed_day: i64,
    pub last_day: i64,
    pub stage: String,
    pub route: Vec<String>,
    pub legs: Vec<Value>,
    pub index: usize,
    pub remaining: i64,
    pub loaded: i64,
    pub stolen: i64,
    pub loot_remaining: i64,
    pub returned_loot: i64,
    pub consumed: i64,
    pub spoiled: i64,
    pub returned: i64,
    pub closing: i64,
    pub hunger: i64,
    pub cargo: Value,
    pub rules: Rules,
    pub opening: Proof,
    pub departure: Option<Event>,
    pub latest: Option<Event>,
    pub battle: Option<Value>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct State {
    pub version: i64,
    pub enabled_day: i64,
    pub prepared_day: i64,
    pub travel_day: i64,
    pub sequence: i64,
    pub rules: Rules,
    pub travel_model: Value,
    pub pairs: BTreeMap<String, Pair>,
    pub offers: BTreeMap<String, Offer>,
    pub expeditions: BTreeMap<String, Expedition>,
}
