//! Construction previews use only recorded inputs. Survey geometry is shared
//! with the founded town, so reloading a camp never rolls another house site.
use super::*;

fn stage(labor: i64, timber: i64, required: i64) -> &'static str {
    match (labor, timber, required.max(1)) {
        (0, 0, _) => "tent",
        (n, _, d) if n >= d => "roof",
        (n, _, d) if 4 * n >= 3 * d => "walls",
        (n, _, d) if 2 * n >= d => "frame",
        _ => "foundation",
    }
}

pub(crate) fn project(w: &Value, atlas: &mut Value) {
    let frontier = &w["society"]["frontier"];
    let mut requirements = std::collections::BTreeMap::new();
    for p in frontier["parties"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        if p["status"] != "camped" {
            continue;
        }
        let key = format!("{},{}", p["chunk"][0], p["chunk"][1]);
        let Some(camp) = atlas["camps"].get_mut(&key) else {
            continue;
        };
        requirements.insert(key, i(&p["project"]["required_labor"]).max(1));
        if let Some(id) = p["cofounding_camp"].as_str() {
            let work = &frontier["cofounding_drafts"]["records"][id]["camp"];
            let days = array(&work["construction"])
                .last()
                .map(|r| i(&r["unit"]) * 8 + i(&r["progress_after"]))
                .unwrap_or(0);
            let delivered = array(&work["deposits"])
                .iter()
                .map(|r| i(&r["quantity"]))
                .sum::<i64>();
            camp["labor"] = json!(days);
            camp["timber"] = json!(delivered);
        }
    }
    for (key, camp) in atlas["camps"].as_object_mut().into_iter().flatten() {
        let Some((x, y)) = key.split_once(',') else {
            continue;
        };
        let (Ok(x), Ok(y)) = (x.parse::<usize>(), y.parse::<usize>()) else {
            continue;
        };
        let Ok(mut plan) = crate::projection::survey(w, x, y, array(&camp["people"]).len()) else {
            continue;
        };
        let required = requirements
            .get(key)
            .copied()
            .filter(|n| *n > 1)
            .unwrap_or(8);
        for parcel in plan["parcels"].as_array_mut().unwrap() {
            let Some(n) = s(&parcel["kind"])
                .strip_prefix("shelter_")
                .and_then(|v| v.parse::<i64>().ok())
            else {
                continue;
            };
            let labor = (i(&camp["labor"]) - n * required).clamp(0, required);
            let timber = (i(&camp["timber"]) - n * 4).clamp(0, 4);
            parcel["stage"] = json!(stage(labor, timber, required));
        }
        camp["survey"] = plan;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shelter_uses_deposits_and_actual_progress() {
        for (days, timber, want) in [
            (0, 0, "tent"),
            (0, 4, "foundation"),
            (3, 4, "foundation"),
            (4, 4, "frame"),
            (6, 4, "walls"),
            (8, 4, "roof"),
        ] {
            assert_eq!(stage(days, timber, 8), want);
        }
    }
}
