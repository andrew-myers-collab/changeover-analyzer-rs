//! Report rows and their text, JSON and CSV forms.

use std::collections::BTreeMap;

use crate::json::quote;
use crate::model::Finding;

/// One cell of a report row.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Null,
    Int(i64),
    Num(f64),
    Str(String),
}

/// A report row. The map keeps the keys sorted, as the JSON report needs.
pub type Row = BTreeMap<String, Val>;

pub fn put(row: &mut Row, key: &str, v: Val) {
    row.insert(key.to_string(), v);
}

pub fn text(s: &str) -> Val {
    Val::Str(s.to_string())
}

/// Number with one decimal. Exact halves go to the even digit (as the original does).
pub fn fmt1(x: f64) -> String {
    if x.is_nan() {
        return "nan".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".to_string() } else { "-inf".to_string() };
    }
    let negative = x.is_sign_negative();
    // 80 decimals give the exact binary value for every number this tool makes.
    let exact = format!("{:.80}", x.abs());
    let dot = match exact.find('.') {
        Some(d) => d,
        None => exact.len(),
    };
    let int_part = &exact[..dot];
    let frac: Vec<u8> = if dot < exact.len() { exact[dot + 1..].bytes().collect() } else { Vec::new() };
    let first = if frac.is_empty() { b'0' } else { frac[0] };
    let second = if frac.len() > 1 { frac[1] } else { b'0' };
    let rest_nonzero = frac.iter().skip(2).any(|d| *d != b'0');
    let mut digits: Vec<u8> = int_part.bytes().collect();
    digits.push(first);
    let round_up = if second > b'5' {
        true
    } else if second < b'5' {
        false
    } else if rest_nonzero {
        true
    } else {
        (first - b'0') % 2 == 1
    };
    if round_up {
        let mut k = digits.len();
        loop {
            if k == 0 {
                digits.insert(0, b'1');
                break;
            }
            k -= 1;
            if digits[k] == b'9' {
                digits[k] = b'0';
            } else {
                digits[k] += 1;
                break;
            }
        }
    }
    let last = digits.len() - 1;
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    for d in digits[..last].iter() {
        out.push(*d as char);
    }
    out.push('.');
    out.push(digits[last] as char);
    out
}

/// Number with one decimal and a sign, as "+12.5" or "-3.0".
pub fn fmt1_signed(x: f64) -> String {
    if x.is_sign_negative() || x.is_nan() {
        fmt1(x)
    } else {
        format!("+{}", fmt1(x))
    }
}

/// Round to one decimal, the same way as fmt1.
pub fn round1(x: f64) -> f64 {
    match fmt1(x).parse::<f64>() {
        Ok(v) => v,
        Err(_) => x,
    }
}

/// Numeric value of a cell (0 for text and empty cells).
pub fn num_of(v: Option<&Val>) -> f64 {
    match v {
        Some(Val::Int(i)) => *i as f64,
        Some(Val::Num(x)) => *x,
        _ => 0.0,
    }
}

/// Text value of a cell ("" for numbers and empty cells).
pub fn str_of(v: Option<&Val>) -> String {
    match v {
        Some(Val::Str(s)) => s.clone(),
        _ => String::new(),
    }
}

fn cell(v: Option<&Val>) -> String {
    match v {
        None | Some(Val::Null) => "-".to_string(),
        Some(Val::Int(i)) => i.to_string(),
        Some(Val::Num(x)) => fmt1(*x),
        Some(Val::Str(s)) => s.clone(),
    }
}

fn pad(s: &str, width: usize, right: bool) -> String {
    let fill = " ".repeat(width.saturating_sub(s.chars().count()));
    if right {
        format!("{}{}", fill, s)
    } else {
        format!("{}{}", s, fill)
    }
}

/// Aligned text table. Numeric columns are right aligned.
pub fn table(columns: &[&str], rows: &[Row]) -> String {
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|r| columns.iter().map(|c| cell(r.get(*c))).collect())
        .collect();
    let mut widths: Vec<usize> = Vec::new();
    let mut numeric: Vec<bool> = Vec::new();
    for (i, c) in columns.iter().enumerate() {
        let mut w = c.chars().count();
        for row in cells.iter() {
            w = w.max(row[i].chars().count());
        }
        widths.push(w);
        let mut all_num = true;
        for r in rows.iter() {
            let ok = match r.get(*c) {
                None | Some(Val::Null) | Some(Val::Int(_)) | Some(Val::Num(_)) => true,
                Some(Val::Str(s)) => s.is_empty(),
            };
            if !ok {
                all_num = false;
            }
        }
        numeric.push(all_num);
    }
    let mut lines: Vec<String> = Vec::new();
    let header: Vec<String> = columns.iter().map(|c| c.to_string()).collect();
    lines.push(table_line(&header, &widths, &numeric));
    for row in cells.iter() {
        lines.push(table_line(row, &widths, &numeric));
    }
    lines.join("\n")
}

fn table_line(vals: &[String], widths: &[usize], numeric: &[bool]) -> String {
    let parts: Vec<String> = vals
        .iter()
        .enumerate()
        .map(|(i, v)| pad(v, widths[i], numeric[i]))
        .collect();
    parts.join("  ").trim_end().to_string()
}

/// One line per finding: "ID severity event step message".
pub fn findings_text(findings: &[Finding]) -> String {
    let lines: Vec<String> = findings
        .iter()
        .map(|f| {
            let eid = if f.event_id.is_empty() { "-" } else { f.event_id.as_str() };
            let sid = if f.step_id.is_empty() { "-" } else { f.step_id.as_str() };
            format!("{} {} {} {} {}", f.id, f.severity(), eid, sid, f.message)
        })
        .collect();
    lines.join("\n")
}

/// A finding as a report row (the columns of the check command).
pub fn finding_row(f: &Finding) -> Row {
    let mut row = Row::new();
    put(&mut row, "id", text(&f.id));
    put(&mut row, "severity", text(f.severity()));
    put(&mut row, "event_id", text(&f.event_id));
    put(&mut row, "step_id", text(&f.step_id));
    put(&mut row, "message", text(&f.message));
    row
}

fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn csv_text(columns: &[&str], rows: &[Row]) -> String {
    let mut lines: Vec<String> = Vec::new();
    let header: Vec<String> = columns.iter().map(|c| csv_field(c)).collect();
    lines.push(header.join(","));
    for r in rows.iter() {
        let vals: Vec<String> = columns
            .iter()
            .map(|c| {
                let v = r.get(*c);
                let shown = match v {
                    Some(Val::Str(s)) if s.is_empty() => String::new(),
                    _ => cell(v),
                };
                csv_field(&shown)
            })
            .collect();
        lines.push(vals.join(","));
    }
    lines.join("\n").trim_end_matches('\n').to_string()
}

fn json_value(v: &Val) -> String {
    match v {
        Val::Null => "null".to_string(),
        Val::Int(i) => i.to_string(),
        Val::Num(x) => {
            if x.is_nan() {
                "NaN".to_string()
            } else if x.is_infinite() {
                if *x > 0.0 { "Infinity".to_string() } else { "-Infinity".to_string() }
            } else {
                fmt1(*x)
            }
        }
        Val::Str(s) => quote(s),
    }
}

/// A list of rows, indented as the second level of the JSON report.
fn json_rows(rows: &[Row]) -> String {
    if rows.is_empty() {
        return "[]".to_string();
    }
    let mut items: Vec<String> = Vec::new();
    for r in rows.iter() {
        if r.is_empty() {
            items.push("    {}".to_string());
            continue;
        }
        let entries: Vec<String> = r
            .iter()
            .map(|(k, v)| format!("      {}: {}", quote(k), json_value(v)))
            .collect();
        items.push(format!("    {{\n{}\n    }}", entries.join(",\n")));
    }
    format!("[\n{}\n  ]", items.join(",\n"))
}

/// JSON report with sorted keys and an indent of 2.
pub fn json_doc(command: &str, rows: &[Row], findings: &[Finding]) -> String {
    let frows: Vec<Row> = findings.iter().map(finding_row).collect();
    format!(
        "{{\n  \"command\": {},\n  \"findings\": {},\n  \"rows\": {}\n}}",
        quote(command),
        json_rows(&frows),
        json_rows(rows)
    )
}

/// Output text of a report command. text_findings is the part shown in text form.
pub fn render(
    command: &str,
    columns: &[&str],
    rows: &[Row],
    findings: &[Finding],
    fmt: &str,
    text_findings: &[Finding],
    footer: &str,
) -> String {
    if fmt == "json" {
        return json_doc(command, rows, findings);
    }
    if fmt == "csv" {
        return csv_text(columns, rows);
    }
    let mut parts: Vec<String> = vec![table(columns, rows)];
    if !footer.is_empty() {
        parts.push(footer.to_string());
    }
    if !text_findings.is_empty() {
        parts.push(format!("findings:\n{}", findings_text(text_findings)));
    }
    parts.join("\n")
}
