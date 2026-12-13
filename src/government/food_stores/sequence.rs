//! Reuse a replayed ledger only across scheduler steps with exclusive world
//! ownership. A new receipt invalidates it before mutation. Public jobs,
//! checkpoints and terminal validation all replay independently.
use super::Book;
use serde_json::Value;
use std::cell::RefCell;

thread_local! {
    static ACTIVE: RefCell<Option<(usize, Option<Book>)>> = const { RefCell::new(None) };
}

pub(crate) fn invalidate() {
    ACTIVE.with(|cell| {
        if let Some((_, book)) = cell.borrow_mut().as_mut() {
            *book = None;
        }
    });
}

pub(super) fn load(
    world: &Value,
    replay: impl FnOnce() -> Result<Book, super::Error>,
) -> Result<Book, super::Error> {
    let root = world as *const Value as usize;
    if let Some(book) = ACTIVE.with(|cell| {
        cell.borrow()
            .as_ref()
            .filter(|(id, _)| *id == root)
            .and_then(|(_, book)| book.clone())
    }) {
        return Ok(book);
    }
    let result = replay()?;
    ACTIVE.with(|cell| {
        if let Some((_, book)) = cell.borrow_mut().as_mut().filter(|(id, _)| *id == root) {
            *book = Some(result.clone());
        }
    });
    Ok(result)
}

struct Reset;
impl Drop for Reset {
    fn drop(&mut self) {
        ACTIVE.with(|cell| cell.replace(None));
    }
}

pub(crate) fn step(
    world: &mut Value,
    book: &mut Option<Book>,
    profile: Option<&mut crate::scheduler::StageProfile>,
) -> crate::Result<Value> {
    ACTIVE.with(|cell| {
        assert!(cell.borrow().is_none());
        cell.replace(Some((world as *const Value as usize, book.take())));
    });
    let _reset = Reset;
    let sample = match profile {
        Some(p) => crate::scheduler::process_day_profiled(world, p),
        None => crate::scheduler::process_day(world),
    }?;
    *book = ACTIVE.with(|cell| cell.take().unwrap().1);
    Ok(sample)
}
