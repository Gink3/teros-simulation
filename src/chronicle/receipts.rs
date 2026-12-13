//! Immutable view of the durable archive and diagnostic ring, scoped to
//! one read and never stored across mutations or reloads.
use crate::{
    codec,
    util::{array, i},
    Result,
};
use serde_json::Value;
use std::{borrow::Cow, cell::OnceCell, collections::BTreeMap};

type Events<'a> = BTreeMap<i64, Cow<'a, Value>>;
fn merge(history: &Value, blocks: impl Iterator<Item = Result<Vec<Value>>>) -> Result<Events<'_>> {
    let mut all = BTreeMap::new();
    for block in blocks {
        for row in block? {
            all.insert(i(&row["id"]), Cow::Owned(row));
        }
    }
    for row in array(&history["chronicle"]["tail"]) {
        if all.insert(i(&row["id"]), Cow::Borrowed(row)).is_some() {
            return Err("Duplicate durable event".into());
        }
    }
    for row in array(&history["events"]) {
        all.entry(i(&row["id"])).or_insert(Cow::Borrowed(row));
    }
    Ok(all)
}

pub(super) fn owned_rows(history: &Value) -> Result<Vec<Value>> {
    let blocks = array(&history["chronicle"]["blocks"])
        .iter()
        .map(|block| codec::decode(block, 64));
    Ok(merge(history, blocks)?
        .into_values()
        .map(Cow::into_owned)
        .collect())
}

pub(crate) struct ReceiptIndex<'a> {
    events: Events<'a>,
    contiguous: OnceCell<Vec<Value>>,
}

impl<'a> ReceiptIndex<'a> {
    pub(crate) fn validated(history: &'a Value, now: i64) -> Result<Self> {
        let mut decoded = Vec::new();
        if let Some(error) = super::validate_inner(history, now, Some(&mut decoded))
            .into_iter()
            .next()
        {
            return Err(error);
        }
        Self::from_blocks(history, decoded.into_iter().map(Ok))
    }

    #[cfg(test)]
    fn read(history: &'a Value) -> Result<Self> {
        Self::from_blocks(
            history,
            array(&history["chronicle"]["blocks"])
                .iter()
                .map(|block| codec::decode(block, 64)),
        )
    }

    fn from_blocks(
        history: &'a Value,
        blocks: impl Iterator<Item = Result<Vec<Value>>>,
    ) -> Result<Self> {
        let _profile = crate::profiling::scope("chronicle.receipt_index");
        let events = merge(history, blocks)?;
        // Civic readers require integer event IDs, even in the diagnostic ring.
        if events
            .iter()
            .any(|(id, row)| row["id"].as_i64() != Some(*id))
        {
            return Err("Invalid civic event ID".into());
        }
        Ok(Self {
            events,
            contiguous: OnceCell::new(),
        })
    }
    pub(crate) fn iter(&self) -> impl DoubleEndedIterator<Item = &Value> {
        self.events.values().map(Cow::as_ref)
    }
    pub(crate) fn get(&self, id: &i64) -> Option<&Value> {
        self.events.get(id).map(Cow::as_ref)
    }
    /// Ownership and delivery validators require a contiguous slice.
    /// Only build it if a receipt actually needs one.
    pub(crate) fn as_slice(&self) -> &[Value] {
        self.contiguous
            .get_or_init(|| self.iter().cloned().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn merged_receipts_borrow_hot_rows_and_prefer_durable_evidence() {
        let block = codec::pack(&[json!({"id":1,"proof":"sealed"})]).unwrap();
        let mut h = json!({
            "chronicle":{"blocks":[block],"tail":[{"id":3,"proof":"tail"}]},
            "events":[{"id":3},{"id":2},{"id":1}]
        });
        let view = ReceiptIndex::read(&h).unwrap();
        assert_eq!(view.get(&1).unwrap()["proof"], "sealed");
        assert!(std::ptr::eq(view.get(&2).unwrap(), &h["events"][1]));
        assert!(std::ptr::eq(
            view.get(&3).unwrap(),
            &h["chronicle"]["tail"][0]
        ));
        assert!(view.contiguous.get().is_none());
        assert_eq!(
            view.as_slice(),
            &[
                json!({"id":1,"proof":"sealed"}),
                json!({"id":2}),
                json!({"id":3,"proof":"tail"})
            ]
        );
        drop(view);
        h["chronicle"]["blocks"][0]["sha256"] = json!("invalid");
        assert!(ReceiptIndex::read(&h).is_err());
    }

    #[test]
    fn malformed_civic_ids_and_duplicate_tail_sources_are_rejected() {
        let mut h = json!({"events":[{"id":1.0}]});
        assert!(ReceiptIndex::read(&h).is_err());
        h["events"] = json!([]);
        h["chronicle"] = json!({"tail":[{"id":2},{"id":2}]});
        assert!(ReceiptIndex::read(&h).is_err());
    }

    #[test]
    fn development_milestones_are_durable() {
        for kind in [
            "shelter_completed",
            "works_completed",
            "works_ruined",
            "works_repaired",
        ] {
            assert!(crate::chronicle::major(
                &json!({"domain":"development","kind":kind})
            ));
        }
    }
}

#[test]
fn validated_index_preserves_archive_only_sources_and_rejects_changed_headers() {
    use serde_json::json;
    let mut world =
        json!({"regional_graph":{"world":"test"},"society":{"people":{},"decisions":{}}});
    for day in 0..66 {
        crate::history::record(
            &mut world,
            "population",
            "birth",
            "home",
            json!({"quantity":1}),
            day,
            "recorded pregnancy",
            json!([]),
        );
    }
    let h = &mut world["setting_history"];
    h["events"] = json!([]);
    let view = ReceiptIndex::validated(h, 66 * crate::DAY).unwrap();
    assert_eq!(view.as_slice(), owned_rows(h).unwrap());
    assert_eq!(view.iter().count(), 66);
    drop(view);
    h["chronicle"]["index"]["1"] = json!(1);
    assert!(ReceiptIndex::validated(h, 66 * crate::DAY).is_err());
}
