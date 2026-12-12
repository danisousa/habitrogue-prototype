//! Inbox ingester: parses the JSONL lines the pi extension appends into raw pi facts.

use std::path::Path;

use serde::Deserialize;

use crate::store::PiFact;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    id: String,
    ts: String,
    #[serde(rename = "type")]
    kind: String,
    session_id: String,
    cwd: String,
    aborted: bool,
    is_child: bool,
    succeeded_edits: u32,
    failed_edits: u32,
}

/// The pi facts in the inbox at `path`, skipping malformed lines, or none if it does not exist yet; fails if it cannot be read.
pub fn read(path: &Path) -> std::io::Result<Vec<PiFact>> {
    let text = match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        text => text?,
    };
    Ok(text
        .lines()
        .filter_map(|line| serde_json::from_str::<Line>(line).ok())
        .map(|line| PiFact {
            id: line.id,
            ts: line.ts,
            kind: line.kind,
            session_id: line.session_id,
            cwd: line.cwd,
            aborted: line.aborted,
            is_child: line.is_child,
            succeeded_edits: line.succeeded_edits,
            failed_edits: line.failed_edits,
        })
        .collect())
}
