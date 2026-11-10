//! Explicit importance-weighted political evaluation, independent of persuasion.
use super::{learned_values, politics};
use crate::{
    util::{i, whole},
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    version: i64,
    enabled_day: i64,
    axes: Vec<String>,
    origin: String,
}

pub fn enabled(state: &Value) -> bool {
    state["politics"].get("value_salience").is_some()
}

/// Activate on a separate completed-day world; never infer historical choices.
pub fn enable(world: &mut Value) -> Result<()> {
    if world["regional_graph"].get("day_work").is_some() {
        return Err("Enable value salience only at a completed-day boundary".into());
    }
    if !learned_values::enabled(&world["society"]) {
        return Err("Enable learned values before enabling value salience".into());
    }
    let day = i(&world["regional_graph"]["simulation_day"]);
    let bad = politics::errors(&world["society"], day);
    if !bad.is_empty() {
        return Err(bad.join("; "));
    }
    if !enabled(&world["society"]) {
        world["society"]["politics"]["value_salience"] = serde_json::to_value(Policy {
            version: 1,
            enabled_day: day,
            axes: politics::AXES.iter().map(|a| a.to_string()).collect(),
            origin: "explicit importance-weighted evaluation; earlier decisions retained".into(),
        })
        .unwrap();
    }
    Ok(())
}

/// Six-axis evaluation input only: conviction governs learning, not agreement.
/// Capture even zero-importance axes so edits invalidate pending proposals.
pub fn decision_inputs(state: &Value, id: &str) -> Value {
    let mut axes = json!({});
    for axis in politics::AXES {
        let value = &state["people"][id]["politics"]["learned"]["axes"][axis];
        axes[axis] = if value.is_null() {
            Value::Null
        } else {
            json!({"position":value["position"],"importance":value["importance"]})
        };
    }
    json!({"policy":state["politics"]["value_salience"],"axes":axes})
}

/// 0..100 agreement. Absent subjects are not negative beliefs; a program with no
/// comparable important subject has neutral fit, not enthusiastic agreement.
/// Invalid persisted inputs are rejected at the ordinary validation boundary.
pub fn fit(state: &Value, id: &str, program: &Value) -> i64 {
    fit_axes(&state["people"][id]["politics"]["learned"]["axes"], program)
}
fn fit_axes(axes: &Value, program: &Value) -> i64 {
    let mut distance = 0;
    let mut total = 0;
    for axis in politics::AXES {
        let value = &axes[axis];
        if !whole(&value["position"], 0, 10000)
            || !whole(&value["importance"], 0, 10000)
            || !whole(&program[axis], 0, 100)
        {
            continue;
        }
        let weight = i(&value["importance"]);
        distance += (i(&value["position"]) - i(&program[axis]) * 100).abs() * weight;
        total += weight;
    }
    if total == 0 {
        50
    } else {
        100 - distance / (total * 100)
    }
}

/// Validate captured inputs without substituting today's positions or importance.
pub fn decision_errors(decision: &Value) -> Vec<String> {
    let Some(input) = decision.get("value_salience") else {
        return vec![];
    };
    let result = (|| -> Result<()> {
        let policy: Policy =
            learned_values::decode(&input["policy"], "captured value salience policy")?;
        if input.as_object().map_or(0, |m| m.len()) != 2
            || policy.version != 1
            || !whole(&decision["day"], policy.enabled_day.max(0), 1_000_000)
            || policy.enabled_day < 0
            || policy.axes != politics::AXES
            || policy.origin.is_empty()
            || policy.origin.len() > 256
            || input["axes"].as_object().map_or(0, |m| m.len()) != politics::AXES.len()
        {
            return Err("Invalid captured value salience input".into());
        }
        for axis in politics::AXES {
            let a = &input["axes"][axis];
            if a.is_null() {
                continue;
            }
            if a.as_object().map_or(0, |m| m.len()) != 2
                || !whole(&a["position"], 0, 10000)
                || !whole(&a["importance"], 0, 10000)
            {
                return Err("Invalid captured value position or importance".into());
            }
        }
        for (name, program) in [
            ("association_context", "program"),
            ("civic_context", "platform"),
        ] {
            let context = &decision[name];
            if !context["program_fit"].is_null()
                && context["program_fit"] != fit_axes(&input["axes"], &context[program])
            {
                return Err("Political fit differs from captured value salience".into());
            }
        }
        Ok(())
    })();
    result.err().into_iter().collect()
}

pub fn errors(state: &Value, day: i64) -> Vec<String> {
    if !enabled(state) {
        return vec![];
    }
    let result = (|| -> Result<()> {
        let policy: Policy = learned_values::decode(
            &state["politics"]["value_salience"],
            "value salience policy",
        )?;
        if !learned_values::enabled(state)
            || policy.version != 1
            || !whole(&json!(policy.enabled_day), 0, day)
            || policy.enabled_day < i(&state["politics"]["learning"]["enabled_day"])
            || policy.axes != politics::AXES
            || policy.origin.is_empty()
            || policy.origin.len() > 256
        {
            return Err("Invalid value salience policy".into());
        }
        for decision in state["decisions"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
        {
            let bad = decision_errors(decision);
            if !bad.is_empty() {
                return Err(bad.join("; "));
            }
        }
        Ok(())
    })();
    result.err().into_iter().collect()
}
