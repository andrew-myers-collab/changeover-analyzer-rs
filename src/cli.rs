//! Command line: changeover-analyzer-rs COMMAND --events FILE --steps FILE [options].

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::analysis::{analyze, compare, data_findings, mins, pareto, rule_findings, sort_findings, EventResult};
use crate::model::Finding;
use crate::readers::load;
use crate::report::{findings_text, finding_row, fmt1, fmt1_signed, num_of, put, render, round1, str_of, table, text, Row, Val};
use crate::rules::load_rules;
use crate::timeparse::parse_split;

/// Result of one run: exit code and the text for stdout and stderr.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub code: i32,
    pub out: String,
    pub err: String,
}

const FATAL: [&str; 4] = ["CO001", "CO002", "CO003", "CO004"];
const SUMMARY_COLS: [&str; 9] = [
    "event_id", "line", "from>to", "total", "internal", "external", "unassigned", "movable", "projected",
];
const CAND_COLS: [&str; 6] = ["event_id", "step_id", "step_name", "category", "internal_min", "rule_id"];
const PARETO_COLS: [&str; 7] = ["key", "events", "loss_min", "mean_min", "median_min", "share_%", "cum_%"];
const COMPARE_COLS: [&str; 8] = [
    "key", "n_before", "median_before", "n_after", "median_after", "delta_min", "change_%", "low_n",
];
const CHECK_COLS: [&str; 5] = ["id", "severity", "event_id", "step_id", "message"];

const USAGE: &str = "usage: changeover-analyzer-rs {check,summary,candidates,pareto,compare,demo} --events FILE --steps FILE [options]";

const HELP: &str = "usage: changeover-analyzer-rs COMMAND --events FILE --steps FILE [--format text|json|csv] [--rules RULES.json]

Split changeover time into internal and external time.

commands:
  check [--strict]                 print data findings CO001 to CO007
  summary [--line L]               one row per event, then a TOTAL row
  candidates [--min-minutes 1.0]   steps to move outside the stop
  pareto [--by pair|category]      loss ranking
  compare (--split YYYY-MM-DD | --before LABEL --after LABEL)
                                   median before and after
  demo                             run pareto, candidates and compare on the sample files

exit codes: 0 done; 1 check --strict with a finding; 2 usage or input error
";

struct Args {
    command: String,
    events: String,
    steps: String,
    format: String,
    rules: Option<String>,
    strict: bool,
    line: Option<String>,
    min_minutes: f64,
    by_pair: bool,
    split: Option<i64>,
    before: String,
    after: String,
}

enum Parsed {
    Help,
    Run(Args),
}

/// Options of one command: (name, takes a value). None for an unknown command.
fn options_for(command: &str) -> Option<Vec<(&'static str, bool)>> {
    let mut specs: Vec<(&'static str, bool)> = Vec::new();
    specs.push(("--help", false));
    if command == "demo" {
        return Some(specs);
    }
    specs.push(("--events", true));
    specs.push(("--steps", true));
    specs.push(("--format", true));
    specs.push(("--rules", true));
    match command {
        "check" => specs.push(("--strict", false)),
        "summary" => specs.push(("--line", true)),
        "candidates" => specs.push(("--min-minutes", true)),
        "pareto" => specs.push(("--by", true)),
        "compare" => {
            specs.push(("--split", true));
            specs.push(("--before", true));
            specs.push(("--after", true));
        }
        _ => return None,
    }
    Some(specs)
}

/// Exact option name, or a unique prefix of one.
fn resolve(specs: &[(&'static str, bool)], name: &str) -> Result<(&'static str, bool), String> {
    for spec in specs.iter() {
        if spec.0 == name {
            return Ok(*spec);
        }
    }
    let mut hits: Vec<(&'static str, bool)> = Vec::new();
    for spec in specs.iter() {
        if spec.0.starts_with(name) {
            hits.push(*spec);
        }
    }
    if hits.len() == 1 {
        return Ok(hits[0]);
    }
    if hits.is_empty() {
        return Err(format!("unrecognized arguments: {}", name));
    }
    let names: Vec<&str> = hits.iter().map(|h| h.0).collect();
    Err(format!("ambiguous option: {} could match {}", name, names.join(", ")))
}

/// A negative number is a value, not an option.
fn looks_like_option(s: &str) -> bool {
    if !s.starts_with('-') {
        return false;
    }
    let rest = &s[1..];
    let is_number = !rest.is_empty() && rest.parse::<f64>().is_ok() && rest.chars().next().map_or(false, |c| c.is_ascii_digit() || c == '.');
    !is_number
}

fn parse_args(args: &[String]) -> Result<Parsed, String> {
    if args.is_empty() {
        return Err("the following arguments are required: command".to_string());
    }
    let first = args[0].as_str();
    if first == "-h" || first == "--help" {
        return Ok(Parsed::Help);
    }
    let specs = match options_for(first) {
        Some(s) => s,
        None => {
            return Err(format!(
                "argument command: invalid choice: '{}' (choose from check, summary, candidates, pareto, compare, demo)",
                first
            ))
        }
    };
    let mut values: HashMap<String, String> = HashMap::new();
    let mut flags: HashSet<String> = HashSet::new();
    let mut i = 1;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "-h" {
            return Ok(Parsed::Help);
        }
        if !arg.starts_with("--") || arg == "--" {
            return Err(format!("unrecognized arguments: {}", arg));
        }
        let (name_part, inline) = match arg.find('=') {
            Some(p) => (&arg[..p], Some(arg[p + 1..].to_string())),
            None => (arg, None),
        };
        let (name, takes_value) = resolve(&specs, name_part)?;
        if name == "--help" {
            return Ok(Parsed::Help);
        }
        if takes_value {
            let value = match inline {
                Some(v) => v,
                None => {
                    if i + 1 >= args.len() || looks_like_option(&args[i + 1]) {
                        return Err(format!("argument {}: expected one argument", name));
                    }
                    i += 1;
                    args[i].clone()
                }
            };
            values.insert(name.to_string(), value);
        } else {
            if inline.is_some() {
                return Err(format!("argument {}: ignored explicit argument", name));
            }
            flags.insert(name.to_string());
        }
        i += 1;
    }

    let get = |k: &str| -> Option<String> { values.get(k).cloned() };
    let command = first.to_string();
    if command != "demo" {
        let mut missing: Vec<&str> = Vec::new();
        if get("--events").is_none() {
            missing.push("--events");
        }
        if get("--steps").is_none() {
            missing.push("--steps");
        }
        if !missing.is_empty() {
            return Err(format!("the following arguments are required: {}", missing.join(", ")));
        }
    }
    let format = get("--format").unwrap_or_else(|| "text".to_string());
    if format != "text" && format != "json" && format != "csv" {
        return Err(format!("argument --format: invalid choice: '{}' (choose from text, json, csv)", format));
    }
    let by = get("--by").unwrap_or_else(|| "pair".to_string());
    if by != "pair" && by != "category" {
        return Err(format!("argument --by: invalid choice: '{}' (choose from pair, category)", by));
    }
    let min_minutes = match get("--min-minutes") {
        Some(v) => match v.trim().parse::<f64>() {
            Ok(x) => x,
            Err(_) => return Err(format!("argument --min-minutes: invalid float value: '{}'", v)),
        },
        None => 1.0,
    };
    let split_text = get("--split").unwrap_or_default();
    let before = get("--before").unwrap_or_default();
    let after = get("--after").unwrap_or_default();
    let mut split: Option<i64> = None;
    if command == "compare" {
        if !split_text.is_empty() {
            split = parse_split(&split_text);
            if split.is_none() {
                return Err("--split needs the form YYYY-MM-DD".to_string());
            }
            if !before.is_empty() || !after.is_empty() {
                return Err("use --split or --before with --after, not both".to_string());
            }
        } else if before.is_empty() || after.is_empty() {
            return Err("compare needs --split or both --before and --after".to_string());
        }
    }
    Ok(Parsed::Run(Args {
        command,
        events: get("--events").unwrap_or_default(),
        steps: get("--steps").unwrap_or_default(),
        format,
        rules: get("--rules"),
        strict: flags.contains("--strict"),
        line: get("--line"),
        min_minutes,
        by_pair: by == "pair",
        split,
        before,
        after,
    }))
}

/// Run one command line (without the program name).
pub fn run(args: &[String]) -> Outcome {
    let mut o = Outcome { code: 0, out: String::new(), err: String::new() };
    match parse_args(args) {
        Err(msg) => {
            o.err = format!("{}\nchangeover-analyzer-rs: error: {}\n", USAGE, msg);
            o.code = 2;
        }
        Ok(Parsed::Help) => {
            o.out = HELP.to_string();
        }
        Ok(Parsed::Run(a)) => {
            if a.command == "demo" {
                demo(&mut o);
            } else {
                command(&a, &mut o);
            }
        }
    }
    o
}

fn is_fatal(f: &Finding) -> bool {
    FATAL.contains(&f.id.as_str())
}

pub fn summary_rows(results: &[EventResult]) -> Vec<Row> {
    let mut rows = Vec::new();
    for r in results {
        let mut row = Row::new();
        put(&mut row, "event_id", text(&r.event.event_id));
        put(&mut row, "line", text(&r.event.line));
        put(&mut row, "from>to", text(&r.event.pair()));
        put(&mut row, "total", Val::Num(round1(mins(r.times.total))));
        put(&mut row, "internal", Val::Num(round1(mins(r.times.internal))));
        put(&mut row, "external", Val::Num(round1(mins(r.times.external))));
        put(&mut row, "unassigned", Val::Num(round1(mins(r.times.unassigned))));
        put(&mut row, "movable", Val::Num(round1(r.movable)));
        put(&mut row, "projected", Val::Num(round1(r.projected)));
        rows.push(row);
    }
    rows
}

/// TOTAL row. With no rows the sums are the whole number 0, as in the original.
fn totals_row(rows: &[Row]) -> Row {
    let mut t = Row::new();
    put(&mut t, "event_id", text("TOTAL"));
    put(&mut t, "line", text(""));
    put(&mut t, "from>to", text(""));
    for c in SUMMARY_COLS.iter().skip(3) {
        if rows.is_empty() {
            put(&mut t, c, Val::Int(0));
        } else {
            let mut s: f64 = 0.0;
            for r in rows {
                s += num_of(r.get(*c));
            }
            put(&mut t, c, Val::Num(round1(s)));
        }
    }
    t
}

pub fn candidate_rows(results: &[EventResult], min_minutes: f64) -> Vec<Row> {
    let mut rows = Vec::new();
    for r in results {
        for c in r.candidates.iter() {
            if c.internal_min >= min_minutes {
                let mut row = Row::new();
                put(&mut row, "event_id", text(&r.event.event_id));
                put(&mut row, "step_id", text(&c.step.step_id));
                put(&mut row, "step_name", text(&c.step.step_name));
                put(&mut row, "category", text(&c.step.cat()));
                put(&mut row, "internal_min", Val::Num(round1(c.internal_min)));
                put(&mut row, "rule_id", text(&c.rule_id));
                rows.push(row);
            }
        }
    }
    rows
}

fn command(a: &Args, o: &mut Outcome) {
    let (rules, rule_errs) = load_rules(a.rules.as_deref());
    let data = load(&a.events, &a.steps);
    let mut base: Vec<Finding> = data.findings.clone();
    base.extend(rule_errs);

    if a.command == "check" {
        let mut all = base.clone();
        all.extend(data_findings(&data, &rules));
        let found = sort_findings(all);
        if a.format == "text" {
            let t = findings_text(&found);
            o.out = if t.is_empty() { "no findings\n".to_string() } else { format!("{}\n", t) };
        } else {
            let rows: Vec<Row> = found.iter().map(finding_row).collect();
            o.out = format!("{}\n", render("check", &CHECK_COLS, &rows, &found, &a.format, &[], ""));
        }
        o.code = if found.iter().any(|f| f.severity() == "error") {
            2
        } else if a.strict && !found.is_empty() {
            1
        } else {
            0
        };
        return;
    }

    if base.iter().any(is_fatal) {
        o.err = format!("{}\n", findings_text(&sort_findings(base)));
        o.code = 2;
        return;
    }
    let mut results = analyze(&data, &rules);
    let mut all = base.clone();
    all.extend(data_findings(&data, &rules));
    all.extend(rule_findings(&results, &rules));
    let mut found = sort_findings(all);
    let mut shown: Vec<Finding> = Vec::new();
    let mut footer = String::new();

    let (rows, cols): (Vec<Row>, Vec<&str>) = match a.command.as_str() {
        "summary" => {
            if let Some(line) = &a.line {
                if !line.is_empty() {
                    results.retain(|r| r.event.line == *line);
                }
            }
            let mut rows = summary_rows(&results);
            let total = totals_row(&rows);
            rows.push(total);
            let mut cov: f64 = 0.0;
            let mut ovl: f64 = 0.0;
            for r in results.iter() {
                cov += mins(r.times.covered);
                ovl += mins(r.times.overlap);
            }
            let internal_total = num_of(rows[rows.len() - 1].get("internal"));
            footer = format!(
                "internal sum {} min = covered {} + overlap {} (parallel work)",
                fmt1(internal_total),
                fmt1(cov),
                fmt1(ovl)
            );
            let ids: HashSet<String> = results.iter().map(|r| r.event.event_id.clone()).collect();
            found.retain(|f| f.event_id.is_empty() || ids.contains(&f.event_id));
            shown = found.iter().filter(|f| f.id != "CO010" && f.id != "CO011").cloned().collect();
            (rows, SUMMARY_COLS.to_vec())
        }
        "candidates" => (candidate_rows(&results, a.min_minutes), CAND_COLS.to_vec()),
        "pareto" => (pareto(&results, a.by_pair), PARETO_COLS.to_vec()),
        _ => (compare(&results, a.split, &a.before, &a.after), COMPARE_COLS.to_vec()),
    };
    o.out = format!("{}\n", render(&a.command, &cols, &rows, &found, &a.format, &shown, &footer));
    o.code = 0;
}

/// Sort candidates by internal minutes (largest first), then event and step.
fn by_size(x: &Row, y: &Row) -> Ordering {
    let a = num_of(x.get("internal_min"));
    let b = num_of(y.get("internal_min"));
    b.partial_cmp(&a)
        .unwrap_or(Ordering::Equal)
        .then_with(|| str_of(x.get("event_id")).cmp(&str_of(y.get("event_id"))))
        .then_with(|| str_of(x.get("step_id")).cmp(&str_of(y.get("step_id"))))
}

/// Run pareto, candidates and compare on the sample files. Print a 3-part report.
fn demo(o: &mut Outcome) {
    let root = env!("CARGO_MANIFEST_DIR");
    let events = format!("{}/samples/events.csv", root);
    let steps = format!("{}/samples/steps.csv", root);
    let (rules, _) = load_rules(None);
    let data = load(&events, &steps);
    if data.findings.iter().any(is_fatal) {
        o.err = format!("{}\n", findings_text(&sort_findings(data.findings.clone())));
        o.code = 1;
        return;
    }
    let results = analyze(&data, &rules);
    let mut s = String::new();

    let pairs: Vec<Row> = pareto(&results, true).into_iter().take(5).collect();
    s.push_str("1. Top 5 product pairs by changeover loss\n");
    s.push_str(&table(&["key", "events", "loss_min", "mean_min", "share_%", "cum_%"], &pairs));
    s.push('\n');

    let cands = candidate_rows(&results, 1.0);
    let mut total: f64 = 0.0;
    for c in cands.iter() {
        total += num_of(c.get("internal_min"));
    }
    let mut top = cands.clone();
    top.sort_by(by_size);
    top.truncate(8);
    s.push_str(&format!("\n2. Candidate steps to move outside the stop (largest 8 of {})\n", cands.len()));
    s.push_str(&table(&["event_id", "step_id", "step_name", "category", "internal_min", "rule_id"], &top));
    s.push('\n');
    s.push_str(&format!("total movable: {} min in {} steps\n", fmt1(total), cands.len()));

    let rows = compare(&results, None, "before", "after");
    s.push_str("\n3. Before and after\n");
    s.push_str(&table(&COMPARE_COLS, &rows));
    s.push('\n');
    let last = &rows[rows.len() - 1];
    s.push_str(&format!(
        "overall: median {} -> {} min ({} %)\n",
        fmt1(num_of(last.get("median_before"))),
        fmt1(num_of(last.get("median_after"))),
        fmt1_signed(num_of(last.get("change_%")))
    ));
    o.out = s;
    o.code = 0;
}
