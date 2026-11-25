//! Local JSON-lines inspection of one immutable loaded snapshot at a time.
use crate::{
    util::{array, i, whole},
    Result,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, Write},
    path::Path,
};

/// Input framing budget, not a limit on world size, history, or report output.
pub const MAX_REQUEST_BYTES: usize = 1024 * 1024;

pub fn summary(world: &Value) -> Value {
    let population = world["society"]["people"]
        .as_object()
        .map_or(0, |m| m.values().filter(|p| p["alive"] == true).count());
    let mut summary=json!({"day":world["regional_graph"]["simulation_day"],"living_residents":population,"sites":array(&world["regional_graph"]["sites"]).len(),"seed":world["seed"],"world":world["regional_graph"]["world"]});
    if world["generation_settings"].get("food_aid").is_some()||world["society"].get("food_aid").is_some()||world["setting_history"].get("food_aid_model").is_some(){
        summary["food_aid"]=json!({"request":world["generation_settings"]["food_aid"],
            "active_offers":world["society"]["food_aid"]["active"].as_object().map(|m|m.len()),
            "households_with_transfers":world["society"]["food_aid"]["transfers"].as_object().map(|m|m.len())});
    }
    if let Some(requests)=crate::residents::food_aid::requests::policy::summary(world){summary["food_requests"]=requests;}
    summary
}
struct Snapshot {
    world: crate::native_document::NativeDocument,
    base_metadata: Value,
    input: String,
    revision: u64,
    sha256: String,
    bytes: usize,
}
impl Snapshot {
    fn load(input: &str, revision: u64) -> Result<Self> {
        let path = Path::new(input.strip_prefix("res://").unwrap_or(input));
        let file = fs::File::open(path).map_err(|e| format!("Read {input}: {e}"))?;
        let (mut world, stats) = crate::native_document::NativeDocument::read_hashed(file)
            .map_err(|e| format!("Parse {input}: {e}"))?;
        let base_metadata=world.with_world(|world| -> Result<Value> {
        if world["kind"] != "teros_setting_export"
            || world.get("format_version").is_some_and(|v| v != 1)
            || !world["regional_graph"].is_object()
            || !whole(&world["regional_graph"]["simulation_day"], 0, 1_000_000)
        {
            return Err(
                "Inspection session requires a supported setting export with a valid completed day"
                    .into(),
            );
        }
        let errors = crate::scheduler::cursor_errors(&world);
        if !errors.is_empty() {
            return Err(errors.join("; "));
        }
        let graph=&world["regional_graph"];
        Ok(json!({"world":graph["world"],"seed":world["seed"],"completed_day":graph["simulation_day"],"observed_day":graph.get("day_work").map(|v|i(&v["day"])).unwrap_or(i(&graph["simulation_day"]))}))
        })??;
        Ok(Self {
            world,
            base_metadata,
            input: input.to_owned(),
            revision,
            sha256: stats.sha256,
            bytes: usize::try_from(stats.bytes)
                .map_err(|_| "Inspection source size exceeds native address range")?,
        })
    }

    fn metadata(&self) -> Value {
        let mut value = self.base_metadata.clone();
        value.as_object_mut().unwrap().extend(json!({"revision":self.revision,"input":self.input,"source_sha256":self.sha256,"source_bytes":self.bytes,"validation_scope":"Export header and durable cursor only; each inspection retains its documented coverage. Use validate for complete world integrity."}).as_object().unwrap().clone());
        value
    }
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Summary {
        #[serde(default)]
        id: Value,
        #[serde(default)]
        if_revision: Option<u64>,
    },
    Workload {
        #[serde(default)]
        id: Value,
        #[serde(default)]
        if_revision: Option<u64>,
    },
    Decision {
        #[serde(default)]
        id: Value,
        #[serde(default)]
        if_revision: Option<u64>,
        decision_id: String,
    },
    Event {
        #[serde(default)]
        id: Value,
        #[serde(default)]
        if_revision: Option<u64>,
        event_id: i64,
    },
    Reload {
        #[serde(default)]
        id: Value,
        #[serde(default)]
        if_revision: Option<u64>,
        #[serde(default)]
        input: Option<String>,
    },
    Close {
        #[serde(default)]
        id: Value,
        #[serde(default)]
        if_revision: Option<u64>,
    },
}
impl Request {
    fn id(&self) -> &Value {
        match self {
            Self::Summary { id, .. }
            | Self::Workload { id, .. }
            | Self::Decision { id, .. }
            | Self::Event { id, .. }
            | Self::Reload { id, .. }
            | Self::Close { id, .. } => id,
        }
    }
    fn revision(&self) -> Option<u64> {
        match self {
            Self::Summary { if_revision, .. }
            | Self::Workload { if_revision, .. }
            | Self::Decision { if_revision, .. }
            | Self::Event { if_revision, .. }
            | Self::Reload { if_revision, .. }
            | Self::Close { if_revision, .. } => *if_revision,
        }
    }
}
enum Frame {
    Eof,
    Line,
    Oversized,
}
/// Drain oversized frames through newline so the following request stays usable.
fn frame(reader: &mut impl BufRead, buffer: &mut Vec<u8>) -> Result<Frame> {
    buffer.clear();
    let mut oversized = false;
    loop {
        let bytes = reader
            .fill_buf()
            .map_err(|e| format!("Read inspection request: {e}"))?;
        if bytes.is_empty() {
            return Ok(if oversized {
                Frame::Oversized
            } else if buffer.is_empty() {
                Frame::Eof
            } else {
                Frame::Line
            });
        }
        let newline = bytes.iter().position(|v| *v == b'\n');
        let length = newline.map_or(bytes.len(), |n| n + 1);
        if !oversized {
            if length > MAX_REQUEST_BYTES - buffer.len() {
                oversized = true;
                buffer.clear();
            } else {
                buffer.extend_from_slice(&bytes[..length]);
            }
        }
        reader.consume(length);
        if newline.is_some() {
            return Ok(if oversized {
                Frame::Oversized
            } else {
                Frame::Line
            });
        }
    }
}
fn send(writer: &mut impl Write, value: &Value) -> Result<()> {
    serde_json::to_writer(&mut *writer, value)
        .map_err(|e| format!("Write inspection response: {e}"))?;
    writer
        .write_all(b"\n")
        .and_then(|_| writer.flush())
        .map_err(|e| format!("Flush inspection response: {e}"))
}
fn error(snapshot: &Snapshot, number: u64, id: Value, kind: &str, message: String) -> Value {
    json!({"kind":"teros_inspection_response","format_version":1,"request_number":number,"id":id,"ok":false,"error":{"kind":kind,"message":message},"snapshot":snapshot.metadata()})
}
/// Serve until EOF/close. Domain/parser errors are responses; transport errors
/// terminate the session. A reload never discards the last successfully loaded view.
pub fn serve(input: &str, reader: &mut impl BufRead, writer: &mut impl Write) -> Result<()> {
    let mut snapshot = Snapshot::load(input, 1)?;
    send(
        writer,
        &json!({"kind":"teros_inspection_ready","format_version":1,"capabilities":crate::capabilities::report(),"snapshot":snapshot.metadata()}),
    )?;
    let mut buffer = Vec::new();
    let mut number = 0u64;
    loop {
        let next = frame(reader, &mut buffer)?;
        if matches!(next, Frame::Eof) {
            return Ok(());
        }
        number = number
            .checked_add(1)
            .ok_or("Inspection request counter exhausted")?;
        if matches!(next, Frame::Oversized) {
            send(
                writer,
                &error(
                    &snapshot,
                    number,
                    Value::Null,
                    "request_too_large",
                    format!("Request exceeds {MAX_REQUEST_BYTES} bytes including newline"),
                ),
            )?;
            continue;
        }
        let request: Request = match serde_json::from_slice(&buffer) {
            Ok(value) => value,
            Err(e) => {
                send(
                    writer,
                    &error(
                        &snapshot,
                        number,
                        Value::Null,
                        "invalid_request",
                        e.to_string(),
                    ),
                )?;
                continue;
            }
        };
        let id = request.id().clone();
        if request
            .revision()
            .is_some_and(|revision| revision != snapshot.revision)
        {
            send(
                writer,
                &error(
                    &snapshot,
                    number,
                    id,
                    "stale_snapshot",
                    "Requested snapshot revision is no longer loaded".into(),
                ),
            )?;
            continue;
        }
        let reload = matches!(request, Request::Reload { .. });
        let closing = matches!(request, Request::Close { .. });
        let result = match request {
            Request::Summary { .. } => snapshot.world.with_world(|w| summary(w)),
            Request::Workload { .. } => snapshot
                .world
                .with_world(|w| crate::workload::report(w))
                .and_then(|r| r),
            Request::Decision { decision_id, .. } => snapshot
                .world
                .with_world(|w| crate::decision_inspection::report(w, &decision_id))
                .and_then(|r| r),
            Request::Event { event_id, .. } => snapshot
                .world
                .with_world(|w| crate::event_inspection::report(w, event_id))
                .and_then(|r| r),
            Request::Reload { input, .. } => {
                let path = input.unwrap_or_else(|| snapshot.input.clone());
                if path.is_empty() {
                    Err("Reload requires a nonempty input path".into())
                } else {
                    let revision = snapshot
                        .revision
                        .checked_add(1)
                        .ok_or("Inspection snapshot revision exhausted")?;
                    Snapshot::load(&path, revision).map(|next| {
                        snapshot = next;
                        json!({"reloaded":true})
                    })
                }
            }
            Request::Close { .. } => Ok(json!({"closing":true})),
        };
        match result {
            Ok(data) => send(
                writer,
                &json!({"kind":"teros_inspection_response","format_version":1,"request_number":number,"id":id,"ok":true,"data":data,"snapshot":snapshot.metadata()}),
            )?,
            Err(message) => send(
                writer,
                &error(
                    &snapshot,
                    number,
                    id,
                    if reload {
                        "reload_failed"
                    } else {
                        "query_failed"
                    },
                    message,
                ),
            )?,
        }
        if closing {
            return Ok(());
        }
    }
}
