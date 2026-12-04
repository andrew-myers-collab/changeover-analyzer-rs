//! Time split, data checks CO005 to CO007, candidate rules CO010 to CO014,
//! Pareto list, and the before and after comparison.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::model::{Data, Event, Finding, Step, CATEGORIES};
use crate::report::{fmt1, put, round1, text, Row, Val};
use crate::rules::Rules;

pub const LOW_N: usize = 3;

pub fn mins(seconds: f64) -> f64 {
    seconds / 60.0
}

/// 0 for a value that is not above 0.
fn floor0(x: f64) -> f64 {
    if x > 0.0 {
        x
    } else {
        0.0
    }
}

/// The part of [start, end) inside the stop window, or None.
fn clip(step: &Step, ev: &Event) -> Option<(i64, i64)> {
    let a = step.start.max(ev.stop_at);
    let b = step.end.min(ev.first_good_at);
    if b > a {
        Some((a, b))
    } else {
        None
    }
}

/// (internal, external) seconds of one step.
pub fn step_split(step: &Step, ev: &Event) -> (f64, f64) {
    let length = (step.end - step.start) as f64;
    let internal = match clip(step, ev) {
        Some((a, b)) => (b - a) as f64,
        None => 0.0,
    };
    (internal, length - internal)
}

/// Length of the union of the step intervals inside the stop window.
pub fn covered_seconds(steps: &[Step], ev: &Event) -> f64 {
    let mut spans: Vec<(i64, i64)> = steps.iter().filter_map(|s| clip(s, ev)).collect();
    spans.sort();
    let mut total: f64 = 0.0;
    let mut cur_end: Option<i64> = None;
    for (a, b) in spans {
        match cur_end {
            Some(e) if a <= e => {
                if b > e {
                    total += (b - e) as f64;
                    cur_end = Some(b);
                }
            }
            _ => {
                total += (b - a) as f64;
                cur_end = Some(b);
            }
        }
    }
    total
}

/// Times of one event, in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Times {
    pub total: f64,
    pub internal: f64,
    pub external: f64,
    pub covered: f64,
    pub unassigned: f64,
    pub overlap: f64,
}

pub fn event_times(ev: &Event, steps: &[Step]) -> Times {
    let total = (ev.first_good_at - ev.stop_at) as f64;
    let mut internal: f64 = 0.0;
    let mut external: f64 = 0.0;
    for s in steps {
        let (i, e) = step_split(s, ev);
        internal += i;
        external += e;
    }
    let covered = covered_seconds(steps, ev);
    Times {
        total,
        internal,
        external,
        covered,
        unassigned: floor0(total - covered),
        overlap: internal - covered,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub step: Step,
    pub rule_id: String,
    pub internal_min: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EventResult {
    pub event: Event,
    pub steps: Vec<Step>,
    pub times: Times,
    pub candidates: Vec<Candidate>,
    pub movable: f64,   // minutes
    pub projected: f64, // minutes
}

/// CO010 and CO011. A step gets one candidate finding; CO010 is tested first.
fn candidates(ev: &Event, steps: &[Step], rules: &Rules) -> Vec<Candidate> {
    let mut out = Vec::new();
    for s in steps {
        let (internal, _) = step_split(s, ev);
        if internal <= 0.0 {
            continue;
        }
        let rule_id = if rules.external_categories.contains(&s.cat()) && s.movable != "no" {
            "CO010"
        } else if s.movable == "yes" {
            "CO011"
        } else {
            continue;
        };
        out.push(Candidate { step: s.clone(), rule_id: rule_id.to_string(), internal_min: mins(internal) });
    }
    out
}

/// One result per event, in file order.
pub fn analyze(data: &Data, rules: &Rules) -> Vec<EventResult> {
    let mut by_event: HashMap<String, Vec<Step>> = HashMap::new();
    for s in data.steps.iter() {
        by_event.entry(s.event_id.clone()).or_insert_with(Vec::new).push(s.clone());
    }
    let mut results = Vec::new();
    for e in data.events.iter() {
        let steps: Vec<Step> = by_event.get(&e.event_id).cloned().unwrap_or_default();
        let times = event_times(e, &steps);
        let cands = candidates(e, &steps, rules);
        let mut movable: f64 = 0.0;
        for c in cands.iter() {
            movable += c.internal_min;
        }
        let projected = floor0(mins(times.total) - movable);
        results.push(EventResult { event: e.clone(), steps, times, candidates: cands, movable, projected });
    }
    results
}

/// CO005, CO006, CO007.
pub fn data_findings(data: &Data, rules: &Rules) -> Vec<Finding> {
    let mut out = Vec::new();
    // Work in microseconds, as the original rounds the pad to microseconds.
    let pad_us = (rules.window_pad_h * 3_600_000_000.0).round() as i64;
    let mut counts: HashMap<String, usize> = HashMap::new();
    for s in data.steps.iter() {
        *counts.entry(s.event_id.clone()).or_insert(0) += 1;
    }
    for e in data.events.iter() {
        if counts.get(&e.event_id).copied().unwrap_or(0) == 0 {
            out.push(Finding::new("CO005", &e.event_id, "", "event has no steps"));
        }
    }
    let mut by_id: HashMap<String, Event> = HashMap::new();
    for e in data.events.iter() {
        by_id.insert(e.event_id.clone(), e.clone());
    }
    for s in data.steps.iter() {
        if let Some(e) = by_id.get(&s.event_id) {
            let low = (e.stop_at * 1_000_000).saturating_sub(pad_us);
            let high = (e.first_good_at * 1_000_000).saturating_add(pad_us);
            if s.end * 1_000_000 <= low || s.start * 1_000_000 >= high {
                out.push(Finding::new("CO006", &s.event_id, &s.step_id, "step is far outside the changeover window"));
            }
        }
        if !CATEGORIES.contains(&s.category.as_str()) {
            let msg = format!("unknown category '{}', used as other", s.category);
            out.push(Finding::new("CO007", &s.event_id, &s.step_id, &msg));
        }
    }
    out
}

/// CO010 to CO014.
pub fn rule_findings(results: &[EventResult], rules: &Rules) -> Vec<Finding> {
    let mut out = Vec::new();
    for r in results {
        let eid = r.event.event_id.as_str();
        for c in r.candidates.iter() {
            let msg = if c.rule_id == "CO010" { "move outside the stop" } else { "step is marked movable" };
            out.push(Finding::new(&c.rule_id, eid, &c.step.step_id, msg));
        }
        let mut adj: f64 = 0.0;
        for s in r.steps.iter() {
            let (internal, _) = step_split(s, &r.event);
            let cat = s.cat();
            if internal > 0.0 && cat == "wait" {
                out.push(Finding::new("CO012", eid, &s.step_id, "waiting inside the stop"));
            }
            if cat == "adjust" || cat == "trial" {
                adj += internal;
            }
        }
        if adj * 100.0 > rules.adjust_share_pct * r.times.total {
            out.push(Finding::new("CO013", eid, "", "adjustment loss high"));
        }
        let unassigned = mins(r.times.unassigned);
        if unassigned > rules.gap_warn_min {
            let msg = format!("unassigned time {} min", fmt1(unassigned));
            out.push(Finding::new("CO014", eid, "", &msg));
        }
    }
    out
}

/// Sort by event, step, then rule ID. The sort is stable.
pub fn sort_findings(mut findings: Vec<Finding>) -> Vec<Finding> {
    findings.sort_by(|a, b| (&a.event_id, &a.step_id, &a.id).cmp(&(&b.event_id, &b.step_id, &b.id)));
    findings
}

fn sum(values: &[f64]) -> f64 {
    let mut t: f64 = 0.0;
    for v in values {
        t += *v;
    }
    t
}

pub fn median(values: &[f64]) -> f64 {
    let mut s: Vec<f64> = values.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    let n = s.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        s[n / 2]
    } else {
        (s[n / 2 - 1] + s[n / 2]) / 2.0
    }
}

/// Loss ranking per product pair (changeover minutes) or per category (internal minutes).
pub fn pareto(results: &[EventResult], by_pair: bool) -> Vec<Row> {
    let mut groups: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for r in results {
        if by_pair {
            groups.entry(r.event.pair()).or_insert_with(Vec::new).push(mins(r.times.total));
        } else {
            let mut per_cat: BTreeMap<String, f64> = BTreeMap::new();
            for s in r.steps.iter() {
                let (internal, _) = step_split(s, &r.event);
                *per_cat.entry(s.cat()).or_insert(0.0) += internal;
            }
            for (cat, sec) in per_cat {
                if sec > 0.0 {
                    groups.entry(cat).or_insert_with(Vec::new).push(mins(sec));
                }
            }
        }
    }
    let mut items: Vec<(f64, String, Vec<f64>)> = Vec::new();
    for (key, vals) in groups {
        items.push((sum(&vals), key, vals));
    }
    items.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(Ordering::Equal).then_with(|| a.1.cmp(&b.1)));
    let mut grand: f64 = 0.0;
    for it in items.iter() {
        grand += it.0;
    }
    let mut rows = Vec::new();
    let mut running: f64 = 0.0;
    for (loss, key, vals) in items {
        running += loss;
        let n = vals.len();
        let mut row = Row::new();
        put(&mut row, "key", text(&key));
        put(&mut row, "events", Val::Int(n as i64));
        put(&mut row, "loss_min", Val::Num(round1(loss)));
        put(&mut row, "mean_min", Val::Num(round1(loss / n as f64)));
        put(&mut row, "median_min", Val::Num(round1(median(&vals))));
        let share = if grand != 0.0 { round1(100.0 * loss / grand) } else { 0.0 };
        let cum = if grand != 0.0 { round1(100.0 * running / grand) } else { 0.0 };
        put(&mut row, "share_%", Val::Num(share));
        put(&mut row, "cum_%", Val::Num(cum));
        rows.push(row);
    }
    rows
}

fn compare_row(key: &str, before: &[f64], after: &[f64]) -> Row {
    let mb = if before.is_empty() { None } else { Some(median(before)) };
    let ma = if after.is_empty() { None } else { Some(median(after)) };
    let (delta, change) = match (mb, ma) {
        (Some(b), Some(a)) => {
            let change = if b != 0.0 { Val::Num(round1(100.0 * (a - b) / b)) } else { text("") };
            (Val::Num(round1(a - b)), change)
        }
        _ => (Val::Null, Val::Null),
    };
    let mut row = Row::new();
    put(&mut row, "key", text(key));
    put(&mut row, "n_before", Val::Int(before.len() as i64));
    put(&mut row, "median_before", match mb { Some(b) => Val::Num(round1(b)), None => Val::Null });
    put(&mut row, "n_after", Val::Int(after.len() as i64));
    put(&mut row, "median_after", match ma { Some(a) => Val::Num(round1(a)), None => Val::Null });
    put(&mut row, "delta_min", delta);
    put(&mut row, "change_%", change);
    let low = if before.len().min(after.len()) < LOW_N { "low n" } else { "" };
    put(&mut row, "low_n", text(low));
    row
}

/// Median changeover time per pair and overall. split is midnight of the split date
/// in seconds; without split the period labels before and after decide.
pub fn compare(results: &[EventResult], split: Option<i64>, before: &str, after: &str) -> Vec<Row> {
    let mut b: Vec<(String, f64)> = Vec::new();
    let mut a: Vec<(String, f64)> = Vec::new();
    for r in results {
        let item = (r.event.pair(), mins(r.times.total));
        match split {
            Some(t) => {
                if r.event.stop_at < t {
                    b.push(item);
                } else {
                    a.push(item);
                }
            }
            None => {
                if r.event.period == before {
                    b.push(item);
                } else if r.event.period == after {
                    a.push(item);
                }
            }
        }
    }
    let mut keys: BTreeSet<String> = BTreeSet::new();
    for (k, _) in b.iter().chain(a.iter()) {
        keys.insert(k.clone());
    }
    let mut rows = Vec::new();
    for k in keys.iter() {
        let kb: Vec<f64> = b.iter().filter(|x| &x.0 == k).map(|x| x.1).collect();
        let ka: Vec<f64> = a.iter().filter(|x| &x.0 == k).map(|x| x.1).collect();
        rows.push(compare_row(k, &kb, &ka));
    }
    let all_b: Vec<f64> = b.iter().map(|x| x.1).collect();
    let all_a: Vec<f64> = a.iter().map(|x| x.1).collect();
    rows.push(compare_row("overall", &all_b, &all_a));
    rows
}
