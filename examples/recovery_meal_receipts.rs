//! Read-only durable completion audit. This is not a whole-checkpoint validator.
use serde_json::{json, Value};
use sha2::Digest;
use std::{collections::{BTreeMap, BTreeSet}, fs::File};
use teros_simulation::{native_document::NativeDocument,
    residents::{recovery_intention::{journal::{self, Envelope}, Change, Status}, recovery_review},
    util::{array, i, s}};

#[derive(Default)]
struct Meals {
    events: BTreeSet<i64>,
    work_receipts: BTreeSet<i64>,
    actions: BTreeMap<String, usize>,
    origin_work: BTreeMap<String, usize>,
    actors: BTreeMap<String, String>,
    examples: BTreeMap<String, Vec<Value>>,
    opening_food: i64,
    acquired_food: i64,
    consumed: i64,
    closing_food: i64,
    allocations: usize,
}
fn add(total: &mut i64, value: i64) -> Result<(), String> {
    *total = total.checked_add(value).ok_or("Meal audit total overflow")?;
    Ok(())
}
impl Meals {
    fn observe(&mut self, row: &Value, state: &Value) -> Result<(), String> {
        if row["kind"] != "recovery_intention_completed" { return Ok(()); }
        let id = i(&row["id"]);
        if !journal::event_valid(row) || !self.events.insert(id) {
            return Err(format!("Invalid or duplicate durable completion {id}"));
        }
        let envelope: Envelope = serde_json::from_value(row["data"]["recovery_event"].clone())
            .map_err(|e| e.to_string())?;
        if row["data"]["recovery_planning"] != recovery_review::MODEL
            || envelope.world != s(&state["world"]) || envelope.plan.status != Status::Completed {
            return Err(format!("Foreign completion {id}"));
        }
        let transition = envelope.transition.as_ref().ok_or("Missing completion transition")?;
        if transition.change != Change::Completed
            || transition.review.check_in_world(state, &transition.decision).is_err() {
            return Err(format!("Invalid named completion review {id}"));
        }
        let meal = transition.result.as_ref().ok_or("Missing actual meal result")?;
        let receipt = transition.receipt.as_ref().ok_or("Missing actual work receipt")?;
        if !self.work_receipts.insert(meal.action_receipt)
            || meal.opening_food.checked_add(meal.acquired_food) != meal.consumed.checked_add(meal.closing_food)
            || meal.needed != meal.consumed || usize::try_from(meal.consumed).ok() != Some(meal.allocations.len()) {
            return Err(format!("Duplicate work or unbalanced actual meal {id}"));
        }
        let action = s(&transition.decision["chosen"]).to_owned();
        *self.actions.entry(action.clone()).or_default() += 1;
        *self.origin_work.entry(s(&envelope.plan.origin.work["kind"]).to_owned()).or_default() += 1;
        self.actors.insert(transition.actor_id.clone(), transition.actor_name.clone());
        add(&mut self.opening_food, meal.opening_food)?;
        add(&mut self.acquired_food, meal.acquired_food)?;
        add(&mut self.consumed, meal.consumed)?;
        add(&mut self.closing_food, meal.closing_food)?;
        self.allocations = self.allocations.checked_add(meal.allocations.len()).ok_or("Allocation total overflow")?;
        let examples = self.examples.entry(action).or_default();
        if examples.len() < 3 {
            examples.push(json!({"journal_event":id,"day":transition.day,"cause":row["cause"],
                "intention":envelope.plan.id,"household":envelope.plan.origin.household,
                "author_id":envelope.plan.origin.author_id,"author_name":envelope.plan.origin.author_name,
                "actor_id":transition.actor_id,"actor_name":transition.actor_name,
                "actual_decision_id":transition.decision["id"],"actual_member_ids":transition.decision["member_ids"],
                "meal":meal,"receipt":receipt}));
        }
        Ok(())
    }
    fn finish(self) -> Value {
        json!({"completed_intentions":self.events.len(),"distinct_actual_work_receipts":self.work_receipts.len(),
            "completion_actions":self.actions,"origin_work_kinds":self.origin_work,"named_actors":self.actors,
            "meal_totals":{"opening_food":self.opening_food,"acquired_food":self.acquired_food,
                "consumed":self.consumed,"closing_food":self.closing_food,"individual_full_allocations":self.allocations},
            "first_stored_examples_per_action":self.examples})
    }
}
fn report(path: &str) -> Result<Value, String> {
    let (mut owner, stats) = NativeDocument::read_hashed(File::open(path).map_err(|e| e.to_string())?)?;
    let result = owner.with_world(|world| -> Result<Value, String> {
        let history = &world["setting_history"];
        let archive = &history["chronicle"];
        if archive["version"] != 1 || archive["through_sequence"] != history["sequence"]
            || !archive["blocks"].is_array() || !archive["tail"].is_array() || !archive["index"].is_object() {
            return Err("Expected complete durable chronicle envelope".into());
        }
        let mut meals = Meals::default();
        for block in array(&archive["blocks"]) {
            for row in teros_simulation::codec::decode(block, 64)? { meals.observe(&row, &world["society"])?; }
        }
        for row in array(&archive["tail"]) { meals.observe(row, &world["society"])?; }
        for row in array(&history["events"]) {
            if row["kind"] == "recovery_intention_completed"
                && archive["index"].get(i(&row["id"]).to_string()).is_none() {
                return Err("Completed intention missing from durable index".into());
            }
        }
        Ok(json!({"day":world["regional_graph"]["simulation_day"],"meals":meals.finish(),
            "coverage":"Every durable completed-intention receipt, one decoded block at a time. Codec integrity, typed event/review bindings, distinct work receipts and each full meal balance checked. No world mutation or simulation. Does not validate all archive indices, whole checkpoint invariants or chronological journal replay; use the pinned CLI validator separately. Examples are at most three per action, counts cover all durable completions. Totals describe these receipts, not all world food production/consumption."}))
    })??;
    Ok(json!({"kind":"teros_recovery_meal_receipts","format_version":1,"input":path,
        "input_sha256":stats.sha256,"input_bytes":stats.bytes,
        "audit_source_sha256":format!("{:x}",sha2::Sha256::digest(include_bytes!("recovery_meal_receipts.rs"))),
        "analysis_build":teros_simulation::capabilities::report()["build"],"report":result}))
}
fn main() {
    let run = || -> Result<(), String> {
        let args: Vec<_> = std::env::args().skip(1).collect();
        if args.len() != 1 { return Err("Usage: recovery_meal_receipts WHOLE_WORLD.json".into()); }
        let result = report(&args[0])?;
        serde_json::to_writer_pretty(std::io::stdout().lock(), &result).map_err(|e| e.to_string())
    };
    if let Err(error) = run() { eprintln!("RECOVERY_MEAL_AUDIT_ERROR {error}"); std::process::exit(1); }
}

#[cfg(test)]
#[path="../tests/common/recovery_intention.rs"]
mod fixture;
#[cfg(test)]
mod tests {
    use super::*;
    fn completed() -> Value {
        let (mut world, action) = fixture::investment();
        let mut journal = journal::Journal::new("w/seed/42");
        journal.publish_open(&mut world, &action, 101).unwrap();
        let (review, decision) = fixture::next_choice(&mut world, 102, "forage");
        journal.publish_review(&mut world, "h", &review, &decision, 0).unwrap();
        fixture::actual_meal(&mut world, &review, &decision);
        journal.publish_completion(&mut world, "h", &decision, 1).unwrap();
        world
    }
    fn path(name: &str) -> std::path::PathBuf {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("build/recovery-meal-tests");
        std::fs::create_dir_all(&root).unwrap(); root.join(format!("{}-{name}.json", std::process::id()))
    }
    #[test]
    fn actual_completed_meal_is_counted_once_across_durable_and_recent_storage_without_mutation() {
        let world = completed(); let path = path("complete"); let bytes = serde_json::to_vec(&world).unwrap();
        std::fs::write(&path, &bytes).unwrap(); let result = report(path.to_str().unwrap()).unwrap();
        let meals = &result["report"]["meals"];
        assert_eq!(meals["completed_intentions"], 1); assert_eq!(meals["distinct_actual_work_receipts"], 1);
        assert_eq!(meals["completion_actions"]["forage"], 1); assert_eq!(meals["meal_totals"]["acquired_food"], 12);
        assert_eq!(meals["meal_totals"]["consumed"], 3); assert_eq!(meals["meal_totals"]["closing_food"], 9);
        assert_eq!(meals["meal_totals"]["individual_full_allocations"], 3);
        assert_eq!(meals["named_actors"]["c"], "Named c"); assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
    #[test]
    fn a_broken_actual_food_receipt_is_not_reported_as_a_successful_forecast() {
        let mut world = completed();
        for row in world["setting_history"]["chronicle"]["tail"].as_array_mut().unwrap() {
            if row["kind"] == "recovery_intention_completed" {
                row["data"]["recovery_event"]["transition"]["result"]["acquired_food"] = json!(999);
            }
        }
        let path = path("corrupt"); std::fs::write(&path, serde_json::to_vec(&world).unwrap()).unwrap();
        assert!(report(path.to_str().unwrap()).unwrap_err().contains("Invalid or duplicate durable completion"));
    }
}
