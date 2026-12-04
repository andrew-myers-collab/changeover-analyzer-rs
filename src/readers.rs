//! Read the event file and the step file. Report CO001 to CO004.

use std::collections::HashSet;

use crate::csvread;
use crate::model::{Data, Event, Finding, Step};
use crate::timeparse::parse_dt;

const EVENT_REQUIRED: [&str; 6] = ["event_id", "line", "from_product", "to_product", "stop_at", "first_good_at"];
const STEP_REQUIRED: [&str; 6] = ["event_id", "step_id", "step_name", "category", "start", "end"];

/// File name without the folder part.
pub fn base_name(path: &str) -> String {
    match path.rfind(|c: char| c == '/' || c == '\\') {
        Some(i) => path[i + 1..].to_string(),
        None => path.to_string(),
    }
}

/// Read a UTF-8 text file and drop a byte order mark. None when it cannot be read.
pub fn read_text(path: &str) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    if text.starts_with('\u{feff}') {
        Some(text[3..].to_string())
    } else {
        Some(text)
    }
}

/// Return the header and the (row number, row) pairs. Add CO001 for a missing file or column.
fn read_rows(path: &str, required: &[&str], findings: &mut Vec<Finding>) -> (Vec<String>, Vec<(usize, Vec<String>)>) {
    let name = base_name(path);
    let text = match read_text(path) {
        Some(t) => t,
        None => {
            findings.push(Finding::new("CO001", "", "", &format!("cannot open file '{}'", name)));
            return (Vec::new(), Vec::new());
        }
    };
    let mut rows = csvread::parse(&text);
    let header = if rows.is_empty() { Vec::new() } else { rows.remove(0) };
    let mut missing: Vec<String> = Vec::new();
    for col in required {
        if !header.iter().any(|h| h.as_str() == *col) {
            missing.push(col.to_string());
        }
    }
    if !missing.is_empty() {
        let msg = format!("'{}' misses column {}", name, missing.join(", "));
        findings.push(Finding::new("CO001", "", "", &msg));
        return (header, Vec::new());
    }
    let mut out = Vec::new();
    let mut n: usize = 2;
    for row in rows {
        if row.is_empty() {
            continue; // blank line
        }
        out.push((n, row));
        n += 1;
    }
    (header, out)
}

/// Value of one column, trimmed. A short row gives "". With a repeated header name the last one wins.
fn field(header: &[String], row: &[String], key: &str) -> String {
    let mut idx: Option<usize> = None;
    for (i, h) in header.iter().enumerate() {
        if h == key {
            idx = Some(i);
        }
    }
    match idx {
        Some(i) => match row.get(i) {
            Some(v) => v.trim().to_string(),
            None => String::new(),
        },
        None => String::new(),
    }
}

/// Read both files. A row with an error is left out and gets a finding.
pub fn load(events_path: &str, steps_path: &str) -> Data {
    let mut data = Data::default();
    let mut known: HashSet<String> = HashSet::new(); // every event_id seen, also the ones left out
    let mut valid: HashSet<String> = HashSet::new(); // events that are kept

    let (eh, erows) = read_rows(events_path, &EVENT_REQUIRED, &mut data.findings);
    for (n, row) in erows.iter() {
        let eid = field(&eh, row, "event_id");
        if eid.is_empty() {
            data.findings.push(Finding::new("CO001", "", "", &format!("events line {}: empty event_id", n)));
            continue;
        }
        if known.contains(&eid) {
            data.findings.push(Finding::new("CO002", &eid, "", "duplicate event_id"));
            continue;
        }
        known.insert(eid.clone());
        let stop = match parse_dt(&field(&eh, row, "stop_at")) {
            Ok(v) => v,
            Err(m) => {
                data.findings.push(Finding::new("CO001", &eid, "", &m));
                continue;
            }
        };
        let good = match parse_dt(&field(&eh, row, "first_good_at")) {
            Ok(v) => v,
            Err(m) => {
                data.findings.push(Finding::new("CO001", &eid, "", &m));
                continue;
            }
        };
        if good <= stop {
            data.findings.push(Finding::new("CO003", &eid, "", "first_good_at is not after stop_at"));
            continue;
        }
        valid.insert(eid.clone());
        data.events.push(Event {
            event_id: eid,
            line: field(&eh, row, "line"),
            from_product: field(&eh, row, "from_product"),
            to_product: field(&eh, row, "to_product"),
            stop_at: stop,
            first_good_at: good,
            period: field(&eh, row, "period"),
        });
    }

    let mut seen_steps: HashSet<(String, String)> = HashSet::new();
    let (sh, srows) = read_rows(steps_path, &STEP_REQUIRED, &mut data.findings);
    for (n, row) in srows.iter() {
        let eid = field(&sh, row, "event_id");
        let sid = field(&sh, row, "step_id");
        if eid.is_empty() || sid.is_empty() {
            let msg = format!("steps line {}: empty event_id or step_id", n);
            data.findings.push(Finding::new("CO001", &eid, &sid, &msg));
            continue;
        }
        if !known.contains(&eid) {
            data.findings.push(Finding::new("CO004", &eid, &sid, "step names an unknown event"));
            continue;
        }
        let key = (eid.clone(), sid.clone());
        if seen_steps.contains(&key) {
            data.findings.push(Finding::new("CO002", &eid, &sid, "duplicate step_id in this event"));
            continue;
        }
        seen_steps.insert(key);
        let start = match parse_dt(&field(&sh, row, "start")) {
            Ok(v) => v,
            Err(m) => {
                data.findings.push(Finding::new("CO001", &eid, &sid, &m));
                continue;
            }
        };
        let end = match parse_dt(&field(&sh, row, "end")) {
            Ok(v) => v,
            Err(m) => {
                data.findings.push(Finding::new("CO001", &eid, &sid, &m));
                continue;
            }
        };
        if end < start {
            data.findings.push(Finding::new("CO003", &eid, &sid, "step end is before start"));
            continue;
        }
        let movable = field(&sh, row, "movable").to_lowercase();
        if !(movable.is_empty() || movable == "yes" || movable == "no") {
            let msg = format!("bad movable value '{}'", movable);
            data.findings.push(Finding::new("CO001", &eid, &sid, &msg));
            continue;
        }
        if !valid.contains(&eid) {
            continue; // the event was left out for its own error
        }
        data.steps.push(Step {
            event_id: eid,
            step_id: sid,
            step_name: field(&sh, row, "step_name"),
            category: field(&sh, row, "category").to_lowercase(),
            start,
            end,
            movable,
        });
    }
    data
}
