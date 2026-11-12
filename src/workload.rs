//! Read-only observations of persisted work, not estimates of unmet demand.
use crate::{actions, scheduler, util::whole, Result};
use serde_json::{json, Map, Value};

fn object<'a>(value: &'a Value, path: &str) -> Result<&'a Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| format!("Workload: {path} must be an object"))
}
fn unavailable() -> Value {
    json!({"available":false,"reason":"not persisted in this export"})
}
fn pressure(stored: usize, limit: usize) -> Value {
    json!({"stored_records":stored,"limit":limit,"headroom":limit.saturating_sub(stored),"over_limit":stored>limit})
}
fn statuses<'a>(
    rows: impl Iterator<Item = &'a Value>,
    path: &str,
    matching: &[&str],
) -> Result<Value> {
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    let mut total = 0;
    let mut selected = 0;
    for row in rows {
        object(row, path)?;
        let status = row["status"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("Workload: {path} record needs a nonempty status"))?;
        *counts.entry(status).or_default() += 1;
        selected += usize::from(matching.contains(&status));
        total += 1;
    }
    Ok(
        json!({"available":true,"unit":"records","stored_records":total,"status_counts":counts,
        "matching_statuses":matching,"matching_records":selected,
        "coverage":"Exact stored statuses; matching records are not validated executable jobs. Other statuses remain visible and are not classified as finished."}),
    )
}
fn registry(
    state: &Value,
    root: &str,
    table: &str,
    matching: &[&str],
    limit: usize,
) -> Result<Value> {
    let Some(book) = state.get(root) else {
        return Ok(unavailable());
    };
    object(book, root)?;
    if book["version"] != 1 {
        return Ok(
            json!({"available":false,"reason":"unsupported model version","observed_version":book["version"]}),
        );
    }
    let rows = object(&book[table], &format!("society.{root}.{table}"))?;
    let mut report = statuses(rows.values(), &format!("society.{root}.{table}"), matching)?;
    report["path"] = json!(format!("society.{root}.{table}"));
    report["pressure"] = pressure(rows.len(), limit);
    Ok(report)
}

/// Structural observation only. Does not initialize, validate full history, or mutate state.
pub fn report(world: &Value) -> Result<Value> {
    if world["kind"] != "teros_setting_export" {
        return Err("Workload requires a teros_setting_export".into());
    }
    let graph = &world["regional_graph"];
    object(graph, "regional_graph")?;
    if !whole(&graph["simulation_day"], 0, 1_000_000) {
        return Err("Workload: invalid completed simulation day".into());
    }
    let day = graph["simulation_day"]
        .as_i64()
        .or_else(|| graph["simulation_day"].as_f64().map(|v| v as i64))
        .unwrap();
    let errors = scheduler::cursor_errors(world);
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let cursor = match graph.get("day_work") {
        None => json!({"active":false,"observed_day":day,"total_remaining_jobs":null}),
        Some(w) => {
            let stage = crate::util::i(&w["stage"]) as usize;
            let index = crate::util::i(&w["index"]) as usize;
            let count = w["settlements"].as_array().unwrap().len();
            let repeated = [7, 15].contains(&stage) || (stage == 25 && (day + 1) % 30 == 0);
            json!({"active":true,"version":w["version"],"observed_day":w["day"],"stage":scheduler::STAGES[stage],
                "index":index,"captured_settlements":count,
                "remaining_settlement_jobs_in_current_stage":if repeated {Some(count.saturating_sub(index))}else{None},
                "total_remaining_jobs":null,
                "coverage":"Current frozen repeated-stage settlement jobs only; nested and future dynamic jobs are not estimated."})
        }
    };
    let errors = actions::budget_errors(graph);
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let leases = match graph.get("committed_actions") {
        None => unavailable(),
        Some(v) => {
            let rows = object(v, "regional_graph.committed_actions")?;
            if !whole(&graph["action_day"], 0, 1_000_000) {
                return Err("Workload: action receipts need a valid action_day".into());
            }
            let mut p = pressure(rows.len(), actions::receipt_limit(graph));
            p["available"] = json!(true);
            p["unit"] = json!("action leases");
            p["action_day"] = graph["action_day"].clone();
            p["coverage"] = json!("Occupancy of the stored action day, including unfinished receipts; resets on a new claim day. Not backlog or remaining resident needs.");
            p
        }
    };
    let mut queues = Map::new();
    if let Some(state) = world.get("society") {
        object(state, "society")?;
        if state["version"] == 1 {
            let pending = object(&state["pending"], "society.pending")?;
            for p in pending.values() {
                object(p, "society.pending record")?;
            }
            queues.insert("resident_proposals".into(), json!({"available":true,"path":"society.pending","unit":"proposals","stored_records":pending.len(),"coverage":"Stored proposals only; no feasibility, expiry or duplicate-work inference."}));
            queues.insert(
                "admissions".into(),
                registry(
                    state,
                    "admissions",
                    "records",
                    &["requested", "approved"],
                    crate::households::admissions::RECORD_LIMIT,
                )?,
            );
            queues.insert(
                "association_invitations".into(),
                registry(
                    state,
                    "organizations",
                    "invitations",
                    &["open"],
                    crate::residents::organizations::RECORD_LIMIT,
                )?,
            );
            queues.insert(
                "municipal_proposals".into(),
                registry(
                    state,
                    "institutions",
                    "proposals",
                    &["open"],
                    crate::government::LIMIT,
                )?,
            );
            let mut books = Map::new();
            if let Some(sites) = state.get("sites") {
                for (id, site) in object(sites, "society.sites")? {
                    object(site, "society.sites record")?;
                    let Some(book) = site.get("connections") else {
                        continue;
                    };
                    if book.is_null() {
                        books.insert(id.clone(), unavailable());
                        continue;
                    }
                    object(book, "connections")?;
                    let report = if book["version"] == 1 {
                        let rows = book["projects"]
                            .as_array()
                            .ok_or("Workload: connection projects must be an array")?;
                        let mut r = statuses(rows.iter(), "connections.projects", &["active"])?;
                        r["pressure"] =
                            pressure(rows.len(), crate::economy::connections::PROJECT_LIMIT);
                        r
                    } else {
                        json!({"available":false,"reason":"unsupported model version","observed_version":book["version"]})
                    };
                    books.insert(id.clone(), report);
                }
                queues.insert("connection_projects".into(),json!({"available":true,"unit":"per-settlement project registries","registries":books,"coverage":"Only persisted connection books; settlements without a book are unobserved, not zero projects."}));
            } else {
                queues.insert("connection_projects".into(), unavailable());
            }
        } else {
            queues.insert("society".into(),json!({"available":false,"reason":"unsupported model version","observed_version":state["version"]}));
        }
    } else {
        queues.insert("society".into(), unavailable());
    }
    Ok(
        json!({"kind":"teros_workload_report","format_version":1,"completed_day":day,
        "validation_scope":"Export kind, day, scheduler cursor, action budget and covered registry shapes only; use validate for full world/history integrity.",
        "scheduler":cursor,"action_leases":leases,"registries":queues,
        "coverage":"Persisted resident proposals, admissions, association invitations, municipal proposals, connection projects and action leases. Counts can overlap; no aggregate backlog or total unmet demand is inferred. Shelter, trade, travel, conflict and other domain queues are outside this report."}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world() -> Value {
        json!({"kind":"teros_setting_export","regional_graph":{"simulation_day":0,"action_day":0,"committed_actions":{"a":0,"b":42}},"society":{"version":1,"pending":{"a":{}},"sites":{"town":{"connections":{"version":1,"projects":[{"status":"active"},{"status":"complete"},{"status":"future_status"}]}}},"admissions":{"version":1,"records":{"a":{"status":"requested"},"b":{"status":"approved"},"c":{"status":"expired"}}},"organizations":{"version":1,"invitations":{}},"institutions":{"version":1,"proposals":{"a":{"status":"open"}}}}})
    }
    #[test]
    fn observations_preserve_state_and_distinguish_occupancy_from_matching_work() {
        let w = world();
        let saved = w.clone();
        let r = report(&w).unwrap();
        assert_eq!(w, saved);
        assert_eq!(r, report(&w).unwrap());
        assert_eq!(r["action_leases"]["stored_records"], 2);
        assert_eq!(r["action_leases"]["headroom"], 2046);
        assert_eq!(r["registries"]["admissions"]["stored_records"], 3);
        assert_eq!(r["registries"]["admissions"]["matching_records"], 2);
        let p = &r["registries"]["connection_projects"]["registries"]["town"];
        assert_eq!(p["matching_records"], 1);
        assert_eq!(p["status_counts"]["future_status"], 1);
        assert_eq!(p["pressure"]["headroom"], 5);
        assert!(r["scheduler"]["total_remaining_jobs"].is_null());
    }
    #[test]
    fn full_retained_registry_can_have_no_pending_work() {
        let mut w = world();
        let records: Map<String, Value> = (0..crate::households::admissions::RECORD_LIMIT)
            .map(|n| (format!("old/{n}"), json!({"status":"expired"})))
            .collect();
        w["society"]["admissions"]["records"] = json!(records);
        w["society"]["sites"]["no_book"] = json!({"connections":null});
        let r = report(&w).unwrap();
        assert_eq!(r["registries"]["admissions"]["matching_records"], 0);
        assert_eq!(r["registries"]["admissions"]["pressure"]["headroom"], 0);
        assert_eq!(
            r["registries"]["connection_projects"]["registries"]["no_book"]["available"],
            false
        );
        assert_eq!(
            r["registries"]["municipal_proposals"]["pressure"]["limit"],
            crate::government::LIMIT
        );
    }
    #[test]
    fn missing_unsupported_and_malformed_are_not_plausible_zeroes() {
        let mut w = world();
        w.as_object_mut().unwrap().remove("society");
        assert_eq!(
            report(&w).unwrap()["registries"]["society"]["available"],
            false
        );
        w["society"] = world()["society"].clone();
        w["society"]["organizations"]["version"] = json!(99);
        assert_eq!(
            report(&w).unwrap()["registries"]["association_invitations"]["available"],
            false
        );
        w["society"]["pending"] = json!([]);
        assert!(report(&w).is_err());
        w = world();
        w["society"]["admissions"]["records"]["a"]["status"] = Value::Null;
        assert!(report(&w).is_err());
        w = world();
        w["regional_graph"]["day_work"] = json!({});
        assert!(report(&w).is_err());
        w = world();
        w["regional_graph"]["action_budget"] = json!({"limit":999});
        assert!(report(&w).is_err());
    }
}

#[cfg(test)]
mod scheduler_tests {
    use super::*;
    #[test]
    fn real_partial_jobs_are_read_only_and_only_expose_captured_stage_work() {
        let mut world = crate::geography::generate(&json!({"seed":42,"scope":"region","width":8,"height":8,"biome":"forest","initialization":"established"})).unwrap();
        scheduler::initialize(&mut world).unwrap();
        let mut saw_repeated = false;
        let mut saw_nested = false;
        let mut saw_remaining = false;
        for _ in 0..4000 {
            let finished = scheduler::process_job(&mut world).unwrap().is_some();
            let before = world.clone();
            let report = report(&world).unwrap();
            assert_eq!(world, before);
            let cursor = &report["scheduler"];
            assert!(cursor["total_remaining_jobs"].is_null());
            if cursor["active"] == true {
                let phase = crate::util::i(&world["regional_graph"]["day_work"]["stage"]);
                let day = crate::util::i(&world["regional_graph"]["day_work"]["day"]);
                assert_eq!(report["completed_day"], day - 1);
                assert_eq!(cursor["observed_day"], day);
                if [7, 15].contains(&phase) || (phase == 25 && day % 30 == 0) {
                    saw_repeated = true;
                    saw_remaining |= cursor["remaining_settlement_jobs_in_current_stage"]
                        .as_u64()
                        .unwrap()
                        > 0;
                    assert_eq!(
                        cursor["remaining_settlement_jobs_in_current_stage"]
                            .as_u64()
                            .unwrap(),
                        cursor["captured_settlements"].as_u64().unwrap()
                            - cursor["index"].as_u64().unwrap()
                    );
                } else {
                    saw_nested = true;
                    assert!(cursor["remaining_settlement_jobs_in_current_stage"].is_null());
                }
            }
            if finished && crate::util::i(&world["regional_graph"]["simulation_day"]) >= 3 {
                break;
            }
        }
        assert!(saw_repeated && saw_nested && saw_remaining);
        assert_eq!(world["regional_graph"]["simulation_day"], 3);
        assert!(scheduler::validate(&world).is_empty());
    }
}
