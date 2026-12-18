//! Adventure goods share the ordinary production planner. The game also ships
//! presentation data and tactical balance fields that the simulator omits.
use super::*;

pub(super) fn install(goods: &mut Map<String, Good>) {
    let records: Map<String, Value> =
        serde_json::from_str(include_str!("../../data/field_goods.json")).expect("field goods");
    for (id, mut row) in records {
        let need = if row["slot"] == "main_hand" {
            "weapon"
        } else if row["slot"].is_string() {
            "armor"
        } else if row["furnishing"] == true || row["tag"] == "Trophy" {
            "decor"
        } else if row["tag"] == "Structure" {
            "building"
        } else if row.get("arrow").is_some() {
            "supply"
        } else {
            ""
        };
        for field in [
            "art",
            "sprite",
            "base",
            "modifiers",
            "slot",
            "level",
            "weapon",
            "hands",
            "color",
            "texture",
            "furnishing",
            "arrow",
            "structure",
            "dyeable",
            "note",
        ] {
            row.as_object_mut().unwrap().remove(field);
        }
        let mut g: Good =
            serde_json::from_value(row).unwrap_or_else(|e| panic!("Invalid field good {id}: {e}"));
        if g.price >= 7 && g.properties.get("magic_affinity").is_some_and(|v| *v > 1.) {
            g.effects.insert("max_mana".into(), 1.);
        }
        if g.need.is_empty() {
            g.need = need.to_owned();
        }
        assert!(
            g.price > 0
                && !g.industry.is_empty()
                && (g.origin.is_empty() || (g.inputs.is_empty() && g.biomes.is_empty()))
        );
        assert!(goods.insert(id, g).is_none(), "duplicate field good");
    }
}

/// Only resident hunts feed market stock. A player kill leaves all custody
/// with the expedition. Keeping an intact head sacrifices its teeth or shard.
fn parts(species: &str, intact: bool) -> Vec<&'static str> {
    catalog()
        .iter()
        .filter_map(|(id, g)| {
            if g.origin != species || species.is_empty() {
                return None;
            }
            match g.tag.as_str() {
                "Trophy" if !intact => None,
                "Talon" if intact => None,
                _ => Some(id.as_str()),
            }
        })
        .collect()
}

pub(crate) fn harvest(w: &mut Value, event: &Value) -> Result<Vec<&'static str>> {
    if !crate::geography::developed(&w["regional_plan"]) {
        return Ok(vec![]);
    }
    let site = s(&event["site"]);
    let day = i(&event["day"]);
    let seed = i(&w["regional_plan"]["seed"]);
    let roll = roll(seed, s(&event["action_id"]));
    let mut town = sources::town(w, site)?;
    if town.lore.sites.is_empty() {
        let biomes = &crate::util::find(&w["regional_graph"]["sites"], site)
            .ok_or("Hunt outside settlement")?["biomes"];
        sources::survey(&mut town, w, site, biomes, day);
    }
    let parts = parts(s(&event["species"]), roll % 4 == 0);
    for part in &parts {
        let batch = Batch {
            quantity: 1,
            quality: 40 + (roll % 31) as i64,
            day,
            maker: s(&event["hunter"]).into(),
            origin: site.into(),
            materials: catalog()[*part].properties.clone(),
            effects: catalog()[*part].effects.clone(),
        };
        put(&mut town, part, batch);
        add(&mut town.produced, part, 1);
        let cost = price(&town, part, day);
        town.prices.insert((*part).to_owned(), cost);
    }
    record(
        &mut town,
        json!({"operation":"butcher","pack":event["pack"],"hunter":event["hunter"],"parts":parts,"day":day}),
    );
    w["industry"][site] = serde_json::to_value(town).map_err(|e| e.to_string())?;
    Ok(parts)
}

/// An expedition can hand over each carcass's head and body independently.
/// The irreversible receipt is compared against the old checkpoint, so editing
/// the client-side ledger cannot remove a previous transfer or create another.
pub(crate) fn check_consignments(old: &Value, ow: &Value, events: &[Value]) -> Result<()> {
    let empty = json!({});
    let mut expected = old.get("consignments").unwrap_or(&empty).clone();
    if !expected.is_object() {
        return Err("Invalid consignment ledger".into());
    }
    for event in events.iter().filter(|e| e["action"] == "consign") {
        let specimen = s(&event["specimen"]);
        let part = s(&event["item"])
            .strip_prefix("guild:")
            .ok_or("Missing guild part")?;
        let g = catalog()
            .get(part)
            .filter(|g| !g.origin.is_empty())
            .ok_or("Unknown monster part")?;
        let slot = if matches!(g.tag.as_str(), "Trophy" | "Talon") {
            "head"
        } else {
            "body"
        };
        if expected[specimen].get(slot).is_some()
            || (!expected[specimen].is_null() && !expected[specimen].is_object())
        {
            return Err("Invalid or previously donated specimen".into());
        }
        expected[specimen][slot] = event["item"].clone();
    }
    if &expected != ow.get("consignments").unwrap_or(&empty) {
        return Err("Conflicting monster part receipts".into());
    }
    for (specimen, pieces) in expected.as_object().unwrap() {
        if specimen.len() != 32
            || !specimen
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            || !pieces.as_object().is_some_and(|m| !m.is_empty())
        {
            return Err("Invalid specimen identifier or empty receipt".into());
        }
        let harvest = &ow["harvest_records"][specimen];
        let mask = &ow["harvested"][specimen];
        for (slot, item) in pieces.as_object().ok_or("Malformed trophy receipt")? {
            let id = s(item)
                .strip_prefix("guild:")
                .ok_or("Missing guild prefix")?;
            let g = catalog().get(id).ok_or("Unknown component")?;
            let head = matches!(g.tag.as_str(), "Trophy" | "Talon");
            // Undead variants share bone components, but keep distinct skulls.
            let species = s(&harvest["species"]);
            let shared_bone = matches!(id, "bone_plate" | "bone_shard")
                && matches!(
                    species,
                    "skeleton_acolyte" | "skeleton_warden" | "skeleton_guard" | "lich"
                );
            if g.origin.is_empty()
                || (species != g.origin && !shared_bone)
                || harvest[slot] != *item
                || slot != (if head { "head" } else { "body" })
                || !crate::util::whole(mask, 1, 3)
                || i(mask) & (if head { 1 } else { 2 }) == 0
                || (head
                    && (ow["trophies"].get(specimen).is_some()
                        || ow["collection"].get(specimen).is_some()
                        || ow["homes"]
                            .as_object()
                            .into_iter()
                            .flatten()
                            .any(|(_, h)| h["mounts"].get(specimen).is_some())))
            {
                return Err("Missing or inconsistent harvest record".into());
            }
        }
    }
    Ok(())
}

pub(crate) fn consign(w: &mut Value, event: &Value, day: i64) -> Result<()> {
    let site = s(&event["site"]);
    let part = s(&event["item"])
        .strip_prefix("guild:")
        .ok_or("Missing guild item")?;
    let mut town = sources::town(w, site)?;
    let g = &catalog()[part];
    put(
        &mut town,
        part,
        Batch {
            quantity: 1,
            quality: 50,
            day,
            maker: "player".into(),
            origin: site.into(),
            materials: g.properties.clone(),
            effects: g.effects.clone(),
        },
    );
    add(&mut town.imports, part, 1);
    let cost = price(&town, part, day);
    town.prices.insert(part.to_owned(), cost);
    record(
        &mut town,
        json!({"operation":"consign","specimen":event["specimen"],"item":part,"day":day}),
    );
    w["industry"][site] = serde_json::to_value(town).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_hunts_and_surveyed_sources_cover_all_but_tactical_goods() {
        let species: Map<String, Value> =
            serde_json::from_str(include_str!("../../data/infestations.json")).unwrap();
        let raw: Counts = catalog()
            .iter()
            .filter(|(_, g)| !g.biomes.is_empty() || species.contains_key(&g.origin))
            .map(|(k, _)| (k.clone(), 100))
            .collect();
        let mut exceptions: Vec<_> = [
            "acolyte_skull",
            "bone_plate",
            "bone_shard",
            "bone_skull",
            "goblin_fang",
            "goblin_mask",
            "goblin_sinew",
            "guard_skull",
            "lich_skull",
            "rat_sinew",
            "rat_skull",
            "rat_tooth",
            "warden_skull",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        for group in ["goblin", "rat", "undead"] {
            for display in [
                "bone_totem",
                "hunting_standard",
                "necklace_stand",
                "plaque",
                "reliquary",
            ] {
                exceptions.push(format!("{group}_{display}"));
            }
        }
        exceptions.sort();
        let unavailable: Vec<_> = catalog()
            .keys()
            .filter(|id| !plan(id, &mut raw.clone(), &mut vec![], 0))
            .cloned()
            .collect();
        assert_eq!(unavailable, exceptions);
    }

    #[test]
    fn undead_keep_distinct_skulls_and_shared_bones() {
        let specimen = "b".repeat(32);
        let mut ow = json!({});
        ow["harvested"][&specimen] = json!(3);
        ow["harvest_records"][&specimen] = json!({"species":"lich",
            "body":"guild:bone_plate","head":"guild:lich_skull"});
        ow["consignments"][&specimen] =
            json!({"body":"guild:bone_plate","head":"guild:lich_skull"});
        assert!(check_consignments(&ow, &ow, &[]).is_ok());
        ow["harvest_records"][&specimen]["species"] = json!("skeleton_guard");
        assert!(check_consignments(&ow, &ow, &[]).is_err());
        ow["harvest_records"][&specimen]["species"] = json!("lich");
        ow["homes"]["town"]["mounts"][&specimen] = json!({"cell":1});
        assert!(check_consignments(&ow, &ow, &[]).is_err());
    }

    #[test]
    fn registered_equipment_and_local_sources() {
        assert_eq!(catalog()["broad_sword"].need, "weapon");
        assert_eq!(catalog()["display_case"].need, "decor");
        let mut town = Town::default();
        let w = json!({"regional_plan":{"seed":100}});
        sources::survey(&mut town, &w, "town", &json!(["woodland"]), 4);
        assert!(town.deposits.contains_key("wild_rose"));
        assert!(!town.deposits.contains_key("spider_fang"));
        for (id, g) in catalog() {
            if g.wild_source {
                assert!(!g.biomes.is_empty() && !g.method.is_empty(), "{id}");
            }
            for k in &g.inputs {
                assert!(
                    catalog().contains_key(k)
                        || k.strip_prefix('#')
                            .is_some_and(|tag| catalog().values().any(|v| v.tag == tag)),
                    "{id} lacks {k}"
                );
            }
        }
    }

    #[test]
    fn spider_workshop_consumes_the_exact_fang_and_blends_its_magic() {
        let mut t = Town::default();
        t.shops.insert(
            "woodcarver".into(),
            Shop {
                level: 1,
                ..Default::default()
            },
        );
        t.order = Some(Order {
            product: "spider_plaque".into(),
            buyer: "h".into(),
            day: 3,
            price: 15,
        });
        let piece = Batch {
            quantity: 1,
            quality: 50,
            ..Default::default()
        };
        put(
            &mut t,
            "spider_fang",
            Batch {
                effects: catalog()["spider_fang"].effects.clone(),
                ..piece.clone()
            },
        );
        put(&mut t, "panel_frame", piece.clone());
        let mut w = json!({});
        let receipt = cycle(&mut w, &mut t, "site", 3, "maker", "h", &["h".into()]);
        assert_eq!(receipt["product"], "spider_plaque");
        assert_eq!(n(&t, "spider_fang"), 0);
        assert_eq!(n(&t, "panel_frame"), 0);
        assert!((t.stock["spider_plaque"].effects["poison_resistance"] - 2.1).abs() < 0.0001);
        put(&mut t, "spider_plaque", piece);
        assert!((t.stock["spider_plaque"].effects["poison_resistance"] - 1.05).abs() < 0.0001);
    }

    #[test]
    fn monster_body_and_one_head_choice_supply_the_market() {
        for species in ["giant_spider", "wisp", "troll"] {
            let normal = parts(species, false);
            let trophy = parts(species, true);
            assert_eq!(normal.len(), 2);
            assert_eq!(trophy.len(), 2);
            assert_eq!(normal.iter().filter(|k| trophy.contains(*k)).count(), 1);
            assert!(normal.iter().any(|k| catalog()[*k].tag == "Talon"));
            assert!(trophy.iter().any(|k| catalog()[*k].tag == "Trophy"));
        }
    }
}
