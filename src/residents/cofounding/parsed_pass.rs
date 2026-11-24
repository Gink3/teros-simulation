//! Parsed data only during the closed frontier pass. Every consumer still
//! validates current world/time/resources; public loads and commits stay fresh.
//! All stored-book writers invalidate this one-entry snapshot. It must never
//! span external callbacks, arbitrary book mutation, or public kernel returns.
use super::registry::Registry;
use serde_json::Value;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Identity { state_world: usize, graph_world: usize }
fn string_buffer(value: &Value) -> Option<usize> {
    value.as_str().filter(|s| !s.is_empty()).map(|s| s.as_ptr() as usize)
}
impl Identity {
    fn of(state: &Value, graph: &Value) -> Option<Self> {
        Some(Self { state_world: string_buffer(&state["world"])?, graph_world: string_buffer(&graph["world"])? })
    }
}
struct Entry { source_world: usize, book: Rc<Registry> }
struct Context { identity: Option<Identity>, entry: Option<Entry> }
thread_local! { static ACTIVE: RefCell<Option<Context>> = const { RefCell::new(None) }; }

// These identities only select immutable parsed DATA inside one controlled
// operation. They never establish validity/permission. Raw book writes are
// centralized in registry::store and always invalidate, even for equal IDs.
pub(crate) struct Pass { previous: Option<Context> }
impl Pass {
    pub(crate) fn begin(state: &Value, graph: &Value) -> Self {
        let context = Context { identity: Identity::of(state, graph), entry: None };
        Self { previous: ACTIVE.with(|slot| slot.replace(Some(context))) }
    }
}
impl Drop for Pass {
    fn drop(&mut self) {
        // A nested pass may have published into an outer world's raw storage.
        // Restore only its identity; never restore an older parsed entry.
        if let Some(previous) = self.previous.as_mut() { previous.entry = None; }
        ACTIVE.with(|slot| { slot.replace(self.previous.take()); });
    }
}
fn matches(context: &Context, state: &Value, graph: &Value) -> bool {
    context.identity.is_some() && context.identity == Identity::of(state, graph)
}
pub(super) fn get(state: &Value, graph: &Value) -> Option<Rc<Registry>> {
    let source_world = string_buffer(&state["frontier"]["cofounding_drafts"]["world"])?;
    ACTIVE.with(|slot| {
        let active = slot.borrow(); let context = active.as_ref()?;
        if !matches(context, state, graph) { return None; }
        let entry = context.entry.as_ref()?;
        if entry.source_world != source_world { return None; }
        Some(Rc::clone(&entry.book))
    })
}
pub(super) fn remember(state: &Value, graph: &Value, book: Registry) -> Result<Rc<Registry>, Registry> {
    let Some(source_world) = string_buffer(&state["frontier"]["cofounding_drafts"]["world"]) else { return Err(book); };
    ACTIVE.with(|slot| {
        let mut active = slot.borrow_mut();
        let Some(context) = active.as_mut().filter(|c| matches(c, state, graph)) else { return Err(book); };
        let book = Rc::new(book);
        context.entry = Some(Entry { source_world, book: Rc::clone(&book) });
        Ok(book)
    })
}
pub(super) fn invalidate() {
    ACTIVE.with(|slot| {
        if let Some(context) = slot.borrow_mut().as_mut() {
            context.entry = None;
            crate::profiling::counts(|| [("cofounding.registry.scoped_invalidations", 1)]);
        }
    });
}

#[cfg(test)]
#[path = "../../../tests/common/cofounding.rs"]
mod named_fixture;
#[cfg(test)]
mod tests {
    use super::*;
    use super::named_fixture::*;
    use crate::residents::cofounding::{self, registry, camp, daily, FOUND_TERMS};
    use serde_json::json;

    fn pending() -> (Value, cofounding::Proposal) {
        let (mut world, ids) = fixture();
        registry::initialize_drafts(&mut world).unwrap();
        let p = proposal(&world,"pact/1","a",&ids,1);
        register(&mut world,&p,1); (world,p)
    }
    fn observed(world: &Value, day: i64) -> Result<usize,String> {
        registry::with_read(&world["society"],&world["regional_graph"],day,|book|Ok(book.records.len()))
    }
    fn started() -> (Value, cofounding::Proposal) {
        let (mut world, ids) = fixture();
        registry::initialize_drafts(&mut world).unwrap();
        let mut p=proposal(&world,"pact/1","a",&ids,1);p.terms=FOUND_TERMS.into();
        register(&mut world,&p,1);respond(&mut world,&p,"a",2);respond(&mut world,&p,"b",2);
        let id=action(&mut world,&p,"a","cofounding_camp",3);
        assert!(camp::start(&mut world,&p.id,&id,3).unwrap().get("history_id").is_some());
        (world,p)
    }
    fn offers(world:&Value,p:&cofounding::Proposal)->Result<Value,String> {
        let rows=daily::offers(&world["society"],&world["regional_graph"],
            &world["society"]["frontier"]["parties"]["a"],&p.households["a"].adults,4)?;
        let rows:serde_json::Map<String,Value>=rows.into_iter().map(|(key,row)|
            (key,json!({"weight":row.weight,"crew":row.crew,"context":row.context}))).collect();
        Ok(Value::Object(rows))
    }
    #[test]
    fn readonly_pass_reuses_data_but_keeps_all_current_validation_and_no_world_mutation() {
        let(world,_)=pending();let before=serde_json::to_vec(&world).unwrap();
        let profile=crate::profiling::Session::start_with_callers(true).unwrap();
        {
            let _pass=Pass::begin(&world["society"],&world["regional_graph"]);
            assert_eq!(observed(&world,1).unwrap(),1);
            assert_eq!(observed(&world,1).unwrap(),1);
        }
        assert_eq!(observed(&world,1).unwrap(),1);
        let report=profile.finish();
        for key in ["cofounding.registry.load","cofounding.registry.validate"] {
            assert_eq!(report["components"][key]["calls"],3);
        }
        assert_eq!(report["components"]["cofounding.registry.decode"]["calls"],2);
        assert_eq!(report["counters"]["cofounding.registry.records_examined"],3);
        assert_eq!(report["counters"]["cofounding.registry.scoped_hits"],1);
        assert_eq!(serde_json::to_vec(&world).unwrap(),before);
    }
    #[test]
    fn an_official_named_publication_invalidates_and_exposes_the_new_book_immediately() {
        let(mut world,_)=pending();let ids=vec!["b".to_owned(),"c".to_owned()];
        let p=proposal(&world,"pact/2","c",&ids,1);
        let profile=crate::profiling::Session::start().unwrap();
        let _pass=Pass::begin(&world["society"],&world["regional_graph"]);
        assert_eq!(observed(&world,1).unwrap(),1);assert_eq!(observed(&world,1).unwrap(),1);
        register(&mut world,&p,1);
        assert_eq!(observed(&world,1).unwrap(),2);
        let report=profile.finish();
        assert_eq!(report["counters"]["cofounding.registry.scoped_hits"],1);
        assert_eq!(report["counters"]["cofounding.registry.scoped_invalidations"],1);
        assert_eq!(book(&world,1).records.len(),2);
        assert_eq!(world["setting_history"]["events"].as_array().unwrap().last().unwrap()["kind"],"cofounding_proposed");
    }
    #[test]
    fn warm_data_never_grants_stale_camp_claim_ledger_or_worker_authority() {
        let(mut world,p)=started();
        let profile=crate::profiling::Session::start().unwrap();
        let _pass=Pass::begin(&world["society"],&world["regional_graph"]);
        observed(&world,4).unwrap();let before=offers(&world,&p).unwrap();assert!(!before.as_object().unwrap().is_empty());
        world["society"]["frontier"]["parties"]["a"]["cofounding_camp"]=json!("foreign");
        let expected=registry::load(&world["society"],&world["regional_graph"],4).unwrap_err();
        assert_eq!(observed(&world,4).unwrap_err(),expected);
        world["society"]["frontier"]["parties"]["a"]["cofounding_camp"]=json!(p.id);
        world["society"]["frontier"]["parties"]["a"]["ledger"]["cofounding_supplied_timber"]=json!(1);
        let expected=registry::load(&world["society"],&world["regional_graph"],4).unwrap_err();
        assert_eq!(observed(&world,4).unwrap_err(),expected);
        world["society"]["frontier"]["parties"]["a"]["ledger"]["cofounding_supplied_timber"]=json!(0);
        for variant in 0..4 {
            let saved=world.clone();
            match variant {
                0=>world["society"]["frontier"]["parties"]["a"]["fatigue"]=json!(6),
                1=>{for id in &p.households["a"].adults {world["society"]["people"][id]["alive"]=json!(false);}},
                2=>{for id in &p.households["a"].adults {world["society"]["people"][id]["location"]=json!("elsewhere");}},
                _=>{world["society"]["labor"]["day"]=json!(4);for id in &p.households["a"].adults {world["society"]["labor"]["claims"][id]=json!("other work");}},
            }
            // A clone has distinct source identities and takes ordinary decode.
            let fresh=world.clone();let actual=offers(&world,&p);let expected=offers(&fresh,&p);
            assert_eq!(actual,expected,"current authority variant {variant}");
            assert_ne!(actual.unwrap(),before);
            // Restore only changed current fields, retaining the scoped source identities.
            world["society"]["frontier"]["parties"]["a"]=saved["society"]["frontier"]["parties"]["a"].clone();
            world["society"]["people"]=saved["society"]["people"].clone();
            world["society"]["labor"]=saved["society"]["labor"].clone();
        }
        assert!(profile.finish()["counters"]["cofounding.registry.scoped_hits"].as_u64().unwrap()>0);
    }
    #[test]
    fn identical_ids_do_not_share_data_and_time_or_later_public_calls_still_decode() {
        let(mut world,_)=pending();
        {
            let _pass=Pass::begin(&world["society"],&world["regional_graph"]);
            assert_eq!(observed(&world,1).unwrap(),1);
            let mut foreign=world.clone();foreign["society"]["frontier"]["cofounding_drafts"]["records"]=json!({});
            assert_eq!(observed(&foreign,1).unwrap(),0);
            assert_eq!(observed(&world,1).unwrap(),1);
            assert_eq!(observed(&world,0).unwrap_err(),registry::load(&world["society"],&world["regional_graph"],0).unwrap_err());
        }
        world["society"]["frontier"]["cofounding_drafts"]["records"]=json!({});
        let _pass=Pass::begin(&world["society"],&world["regional_graph"]);
        assert_eq!(observed(&world,1).unwrap(),0);
    }
    #[test]
    fn nested_passes_and_unwinding_never_restore_an_older_parsed_entry() {
        let(mut world,_)=pending();
        let _outer=Pass::begin(&world["society"],&world["regional_graph"]);
        assert_eq!(observed(&world,1).unwrap(),1);
        let mut foreign=world.clone();foreign["society"]["frontier"]["cofounding_drafts"]["records"]=json!({});
        {
            let _inner=Pass::begin(&foreign["society"],&foreign["regional_graph"]);
            assert_eq!(observed(&foreign,1).unwrap(),0);
            // Even a nested operation altering the outer source forces a fresh read.
            world["society"]["frontier"]["cofounding_drafts"]["records"]=json!({});
        }
        assert_eq!(observed(&world,1).unwrap(),0);
        let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _inner=Pass::begin(&foreign["society"],&foreign["regional_graph"]);
            observed(&foreign,1).unwrap();panic!("deliberate operation unwind");
        }));
        assert!(result.is_err());
        assert_eq!(observed(&world,1).unwrap(),0);
    }
    #[test]
    fn natural_active_month_keeps_whole_native_jobs_and_partial_reload_exact() {
        use crate::{geography, history, scheduler, native_document::NativeDocument, util};
        let options=json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,
            "biome":"forest","initialization":"settlers","settler-parties":16,
            "arrival-layout":"clustered","food-support":"catchment",
            "founding-households":"varied_v1","founding-spacing":"local_claims_v1",
            "founding-communities":"cofounding_v4","frontier-farming":"household_v1",
            "household-planning":"food_work_v1","recovery-planning":"recovery_planning_v1",
            "recovery-danger-scale":16,"food-aid":"household_food_aid_v1",
            "food-aid-offered-meals":1,"food-aid-retained-meals":2,"food-aid-offer-days":1});
        let mut plain=geography::generate(&options).unwrap();
        scheduler::initialize(&mut plain).unwrap();history::sample(&mut plain,0);
        let mut doc=NativeDocument::from_value(plain.clone());
        let mut hits=0;let mut reused_records=0;let mut invalidations=0;
        for day in 1..=30 {
            // The ordinary path is an independent census owner/reference, not
            // an unoptimized registry implementation. Release parity also
            // requires the pinned parent; these checks do not replace it.
            let expected=if day==16 {
                let mut jobs=0;
                loop {
                    assert!(scheduler::process_job(&mut plain).unwrap().is_none());
                    jobs+=1;assert!(jobs<10000);
                    if util::i(&plain["regional_graph"]["day_work"]["stage"])>=21 {break;}
                }
                let profile=crate::profiling::Session::start_with_callers(true).unwrap();
                for _ in 0..jobs {
                    assert!(doc.with_world(scheduler::process_job).unwrap().unwrap().is_none());
                }
                let measured=profile.finish();
                hits+=util::i(&measured["counters"]["cofounding.registry.scoped_hits"]);
                reused_records+=util::i(&measured["counters"]["cofounding.registry.scoped_reused_records"]);
                invalidations+=util::i(&measured["counters"]["cofounding.registry.scoped_invalidations"]);
                assert_eq!(serde_json::to_vec(&doc).unwrap(),serde_json::to_vec(&plain).unwrap());
                let saved=serde_json::to_vec(&doc).unwrap();
                doc=NativeDocument::read(saved.as_slice()).unwrap();
                plain=serde_json::from_slice(&saved).unwrap();util::canonicalize_in_place(&mut plain);
                let errors=scheduler::validate_checkpoint(&mut plain);assert!(errors.is_empty(),"{errors:?}");
                assert_eq!(doc.with_world(scheduler::validate_checkpoint).unwrap(),errors);
                scheduler::process_day(&mut plain).unwrap()
            }else {scheduler::process_day(&mut plain).unwrap()};
            let profile=crate::profiling::Session::start_with_callers(true).unwrap();
            let actual=doc.with_world(scheduler::process_day).unwrap().unwrap();
            let measured=profile.finish();
            hits+=util::i(&measured["counters"]["cofounding.registry.scoped_hits"]);
            reused_records+=util::i(&measured["counters"]["cofounding.registry.scoped_reused_records"]);
            invalidations+=util::i(&measured["counters"]["cofounding.registry.scoped_invalidations"]);
            assert_eq!(serde_json::to_vec(&actual).unwrap(),serde_json::to_vec(&expected).unwrap(),"day {day} job");
            assert_eq!(serde_json::to_vec(&doc).unwrap(),serde_json::to_vec(&plain).unwrap(),"day {day} whole owner");
        }
        assert!(hits>0,"closed frontier pass must actually reuse parsed data");
        assert!(reused_records>0,"must reuse a naturally populated registry, not just an empty book");
        assert!(invalidations>0,"natural named publications must invalidate parsed data");
        assert!(!registry::load(&plain["society"],&plain["regional_graph"],30).unwrap().records.is_empty());
        let errors=scheduler::validate_checkpoint(&mut plain);assert!(errors.is_empty(),"{errors:?}");
        assert_eq!(doc.with_world(scheduler::validate_checkpoint).unwrap(),errors);
        assert!(util::i(&doc.storage_report()["retained_prior_rows"])>=30);
    }

}
