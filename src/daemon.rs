//! Private campaign worker. The parent publishes immutable generations under
//! its branch lock. This process owns one warm world and sleeps on stdin
//! between requests. It never advances time on its own.
use super::{i, load, load_document, path, resolved_path, save, scheduler, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};
use teros_simulation::{campaign, infestations, live_zones, native_document::NativeDocument};

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Command {
    Warm {
        input: String,
        generation: String,
    },
    Run {
        input: String,
        generation: String,
        next: String,
        output: String,
        page: String,
        slot: String,
        days: i64,
        site: String,
        seconds: Option<i64>,
        clock: Option<i64>,
    },
}

struct Cached {
    document: NativeDocument,
    generation: String,
    day: i64,
}

fn validate(world: &mut Value) -> Result<()> {
    if world["regional_graph"].get("day_work").is_some() {
        return Err("Live campaigns require a completed day".into());
    }
    let errors = scheduler::validate_checkpoint(world);
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    Ok(())
}

fn request(cache: &mut Option<Cached>, bytes: &[u8]) -> Result<Value> {
    let cmd: Command =
        serde_json::from_slice(bytes).map_err(|e| format!("Invalid campaign request: {e}"))?;
    let (input, generation) = match &cmd {
        Command::Warm { input, generation }
        | Command::Run {
            input, generation, ..
        } => (input, generation),
    };
    if generation.is_empty() {
        return Err("Missing source generation".into());
    }
    // Move, never clone, the owner. Any error drops the draft so the next
    // request reloads the parent's committed generation, even on late failure.
    let reused = cache.as_ref().is_some_and(|c| c.generation == *generation);
    let mut state = if reused {
        cache.take().unwrap()
    } else {
        *cache = None;
        let mut document = load_document(input)?;
        let day = document.with_world(|world| -> Result<i64> {
            validate(world)?;
            Ok(i(&world["regional_graph"]["simulation_day"]))
        })??;
        Cached {
            document,
            generation: generation.clone(),
            day,
        }
    };
    if let Command::Run {
        next,
        output,
        page,
        slot,
        days,
        site,
        seconds,
        clock,
        ..
    } = cmd
    {
        if next.is_empty()
            || next == state.generation
            || !(0..=1_000_000 - state.day).contains(&days)
            || seconds.is_some_and(|v| !(0..86400).contains(&v))
        {
            return Err("Invalid campaign generation or elapsed time".into());
        }
        if path(&output).exists()
            || path(&page).exists()
            || resolved_path(&output)? == resolved_path(&page)?
        {
            return Err("Expected fresh world and page destinations".into());
        }
        let player = load(&slot)?;
        if !player["playable_region"]["campaign"].is_object()
            || clock.is_some_and(|v| {
                v < 0 || player["clock_state"]["seconds"].as_f64() != Some(v as f64)
            })
            || player["fixture"]["floor"]["rendering"]["construction_window"]["window"]["site"]
                != site
        {
            return Err("Expected matching campaign, clock and settlement".into());
        }
        state.document.with_world(|world| -> Result<()> {
            infestations::player::apply(world, &player)?;
            let mut sequence = scheduler::DaySequence::new(world);
            for _ in 0..days {
                sequence.step(None)?;
            }
            scheduler::refresh_export_metadata(world);
            validate(world)?;
            // Both destinations are in the parent's unpublished staging
            // directory. A partial pair can never become a committed branch.
            save(world, &output)?;
            // NativeDocument::read normalizes integral floats. The warm
            // owner and page must hash exactly like a restarted process.
            teros_simulation::util::canonicalize_in_place(world);
            let mut bundle = campaign::export(world, &site)?;
            live_zones::project(world, &player, &mut bundle);
            save(&bundle, &page)
        })??;
        state.day += days;
        state.generation = next;
    }
    let response = json!({"ok":true,"day":state.day,"reused":reused});
    *cache = Some(state);
    Ok(response)
}

pub(super) fn serve() -> Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut cache = None;
    let mut frame = Vec::new();
    loop {
        frame.clear();
        let size = input
            .by_ref()
            .take(65537)
            .read_until(b'\n', &mut frame)
            .map_err(|e| e.to_string())?;
        if size == 0 {
            return Ok(());
        }
        if size > 65536 || !frame.ends_with(b"\n") {
            return Err("Invalid campaign request frame".into());
        }
        let reply =
            request(&mut cache, &frame).unwrap_or_else(|error| json!({"ok":false,"error":error}));
        writeln!(output, "{reply}")
            .and_then(|_| output.flush())
            .map_err(|e| e.to_string())?;
    }
}
