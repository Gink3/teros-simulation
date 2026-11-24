//! Expected DATA only, borrowed from one immutable typed proposal. No validity,
//! receipt, resource, day, permission or world result is retained here.
use super::Proposal;
use serde_json::{json, Value};
use std::cell::OnceCell;

pub(super) struct Expected<'a> {
    source: &'a Proposal,
    value: OnceCell<Value>,
}
impl<'a> Expected<'a> {
    pub(super) fn new(source: &'a Proposal) -> Self {
        Self { source, value: OnceCell::new() }
    }
    pub(super) fn matches(&self, proposal: &Proposal, actual: &Value) -> bool {
        crate::profiling::counts(|| [("cofounding.proposal_json.comparisons", 1)]);
        // The borrowed source cannot mutate while this context exists. A
        // different proposal (even equal-valued) always serializes itself;
        // identity only selects immutable data and never establishes validity.
        if !std::ptr::eq(self.source, proposal) {
            crate::profiling::counts(|| [("cofounding.proposal_json.foreign_constructions", 1)]);
            return actual == &json!(proposal);
        }
        if self.value.get().is_some() {
            crate::profiling::counts(|| [("cofounding.proposal_json.reuses", 1)]);
        }
        actual == self.value.get_or_init(|| {
            crate::profiling::counts(|| [("cofounding.proposal_json.constructions", 1)]);
            json!(proposal)
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/common/cofounding.rs"]
mod named_fixture;
#[cfg(test)]
mod tests {
    use super::*;
    use super::named_fixture::*;
    use crate::residents::cofounding::registry;

    fn pending() -> Proposal {
        let (mut world, ids)=fixture();registry::initialize_drafts(&mut world).unwrap();
        proposal(&world,"pact/1","a",&ids,1)
    }
    #[test]
    fn exact_json_comparison_keeps_all_fields_types_and_array_order_without_rebuilding_expected() {
        let p=pending();let original=json!(p);let expected=Expected::new(&p);
        let mut cases=vec![original.clone(),Value::Null,json!(true),json!("proposal"),json!(0),json!([])];
        for key in original.as_object().unwrap().keys() {
            let mut missing=original.clone();missing.as_object_mut().unwrap().remove(key);cases.push(missing);
            for value in [Value::Null,json!(true),json!("changed"),json!([]),json!({"extra":true})] {
                let mut changed=original.clone();changed[key]=value;cases.push(changed);
            }
            if let Some(n)=original[key].as_i64() {let mut changed=original.clone();changed[key]=json!(n as f64);cases.push(changed);}
        }
        let mut extra=original.clone();extra["extra"]=json!(true);cases.push(extra);
        let mut nested=original.clone();nested["households"]["a"]["extra"]=json!(0);cases.push(nested);
        for field in ["members","adults"] {
            let mut changed=original.clone();changed["households"]["a"][field].as_array_mut().unwrap().reverse();cases.push(changed);
        }
        let profile=crate::profiling::Session::start().unwrap();
        for actual in &cases {assert_eq!(expected.matches(&p,actual),actual==&json!(p),"{actual}");}
        let measured=profile.finish();
        assert_eq!(measured["counters"]["cofounding.proposal_json.constructions"],1);
        assert_eq!(measured["counters"]["cofounding.proposal_json.comparisons"],cases.len() as u64);
        assert_eq!(measured["counters"]["cofounding.proposal_json.reuses"],cases.len() as u64-1);
    }
    #[test]
    fn foreign_and_equal_value_proposals_always_compare_their_own_fresh_representation() {
        let p=pending();let mut foreign=p.clone();let actual=json!(p);let expected=Expected::new(&p);
        let profile=crate::profiling::Session::start().unwrap();
        assert!(expected.matches(&p,&actual));assert!(expected.matches(&foreign,&actual));
        foreign.id="another proposal".into();assert!(!expected.matches(&foreign,&actual));
        assert!(expected.matches(&foreign,&json!(foreign)));assert!(expected.matches(&p,&actual));
        let measured=profile.finish();assert_eq!(measured["counters"]["cofounding.proposal_json.constructions"],1);
        assert_eq!(measured["counters"]["cofounding.proposal_json.foreign_constructions"],3);
        assert_eq!(measured["counters"]["cofounding.proposal_json.reuses"],1);
    }
    #[test]
    fn warm_expected_data_still_rechecks_each_named_receipt_ballot_and_day_and_stays_lazy() {
        let (mut world,ids)=fixture();registry::initialize_drafts(&mut world).unwrap();
        let p=proposal(&world,"pact/1","a",&ids,1);register(&mut world,&p,1);
        respond(&mut world,&p,"a",2);respond(&mut world,&p,"b",2);
        let book=book(&world,2);assert!(book.valid(2));assert!(!book.valid(1));
        let mut agreement=book.records["pact/1"].agreement.clone();let expected=Expected::new(&agreement.proposal);
        let profile=crate::profiling::Session::start().unwrap();assert!(agreement.valid_with(&expected));
        let original=agreement.responses["a"].clone();
        agreement.responses.get_mut("a").unwrap().decision["cofounding_context"]["proposal"]["timber"]=json!(-1);
        assert!(!agreement.valid_with(&expected));agreement.responses.insert("a".into(),original.clone());
        agreement.responses.get_mut("a").unwrap().votes[0].accepts=!original.votes[0].accepts;
        assert!(!agreement.valid_with(&expected));agreement.responses.insert("a".into(),original.clone());
        agreement.responses.get_mut("a").unwrap().day=100;
        assert!(!agreement.valid_with(&expected));agreement.responses.insert("a".into(),original);
        assert!(agreement.valid_with(&expected));
        let measured=profile.finish();assert_eq!(measured["counters"]["cofounding.proposal_json.constructions"],1);
        assert!(measured["counters"]["cofounding.proposal_json.reuses"].as_u64().unwrap()>0);
        drop(expected);agreement.proposal.id.clear();
        let profile=crate::profiling::Session::start().unwrap();assert!(!agreement.valid());
        let measured=profile.finish();assert_eq!(measured["counters"]["cofounding.proposal_json.constructions"].as_u64().unwrap_or(0),0);
        assert_eq!(measured["counters"]["cofounding.proposal_json.comparisons"].as_u64().unwrap_or(0),0);
    }
    #[test]
    fn nested_unwinding_and_fresh_public_contexts_do_not_share_expected_data() {
        let p=pending();let actual=json!(p);let outer=Expected::new(&p);
        let profile=crate::profiling::Session::start().unwrap();assert!(outer.matches(&p,&actual));
        let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let inner=Expected::new(&p);assert!(inner.matches(&p,&actual));panic!("named caller exits");
        }));assert!(result.is_err());
        let mut changed=actual.clone();changed["id"]=json!("changed receipt");
        assert!(!outer.matches(&p,&changed));assert!(outer.matches(&p,&actual));
        let next=Expected::new(&p);assert!(next.matches(&p,&actual));
        let measured=profile.finish();assert_eq!(measured["counters"]["cofounding.proposal_json.constructions"],3);
        assert_eq!(measured["counters"]["cofounding.proposal_json.reuses"],2);
    }

}
