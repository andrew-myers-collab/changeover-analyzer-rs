//! Rule tests: each rule ID fires and does not fire. Plus the worked example.

use changeover::analysis::{analyze, compare, covered_seconds, data_findings, median, pareto, rule_findings};
use changeover::model::{Data, Event, Finding, Step};
use changeover::report::{fmt1, round1, Val};
use changeover::rules::Rules;
use changeover::timeparse::parse_dt;

/// Time on 2026-03-02 like "08:00".
fn t(hhmm: &str) -> i64 {
    parse_dt(&format!("2026-03-02T{}", hhmm)).expect("test time")
}

fn ev(id: &str, stop: &str, good: &str) -> Event {
    Event {
        event_id: id.to_string(),
        line: "LINE-1".to_string(),
        from_product: "DEMO-A".to_string(),
        to_product: "DEMO-B".to_string(),
        stop_at: t(stop),
        first_good_at: t(good),
        period: String::new(),
    }
}

fn st(eid: &str, sid: &str, cat: &str, start: &str, end: &str, movable: &str) -> Step {
    Step {
        event_id: eid.to_string(),
        step_id: sid.to_string(),
        step_name: format!("step {}", sid),
        category: cat.to_string(),
        start: t(start),
        end: t(end),
        movable: movable.to_string(),
    }
}

fn data_of(events: Vec<Event>, steps: Vec<Step>) -> Data {
    Data { events, steps, findings: Vec::new() }
}

fn ids(findings: &[Finding]) -> Vec<(String, String)> {
    findings.iter().map(|f| (f.id.clone(), f.step_id.clone())).collect()
}

fn worked() -> Data {
    data_of(
        vec![ev("E1", "08:00", "08:40")],
        vec![
            st("E1", "S1", "prepare", "07:50", "08:10", ""),
            st("E1", "S2", "remove", "08:10", "08:20", ""),
            st("E1", "S3", "mount", "08:20", "08:30", ""),
            st("E1", "S4", "trial", "08:32", "08:40", ""),
        ],
    )
}

fn findings_of(data: &Data) -> Vec<Finding> {
    let rules = Rules::default();
    let results = analyze(data, &rules);
    rule_findings(&results, &rules)
}

#[test]
fn worked_example_matches_the_readme() {
    let data = worked();
    let results = analyze(&data, &Rules::default());
    let r = &results[0];
    assert_eq!(round1(r.times.total / 60.0), 40.0);
    assert_eq!(round1(r.times.internal / 60.0), 38.0);
    assert_eq!(round1(r.times.external / 60.0), 10.0);
    assert_eq!(round1(r.times.covered / 60.0), 38.0);
    assert_eq!(round1(r.times.unassigned / 60.0), 2.0);
    assert_eq!(round1(r.movable), 10.0);
    assert_eq!(round1(r.projected), 30.0);
    assert_eq!(r.candidates.len(), 1);
    assert_eq!(r.candidates[0].step.step_id, "S1");
    assert_eq!(r.candidates[0].rule_id, "CO010");
}

#[test]
fn co010_fires_for_prepare_inside_the_stop() {
    let f = findings_of(&worked());
    assert!(ids(&f).contains(&("CO010".to_string(), "S1".to_string())));
}

#[test]
fn co010_does_not_fire_when_movable_is_no() {
    let data = data_of(vec![ev("E1", "08:00", "08:40")], vec![st("E1", "S1", "prepare", "08:00", "08:40", "no")]);
    assert!(findings_of(&data).iter().all(|f| f.id != "CO010"));
}

#[test]
fn co010_does_not_fire_for_prepare_before_the_stop() {
    let data = data_of(vec![ev("E1", "08:00", "08:40")], vec![st("E1", "S1", "prepare", "07:30", "08:00", "")]);
    assert!(findings_of(&data).iter().all(|f| f.id != "CO010"));
}

#[test]
fn co011_fires_for_movable_yes_and_co010_wins() {
    let data = data_of(
        vec![ev("E1", "08:00", "08:40")],
        vec![
            st("E1", "S1", "clean", "08:00", "08:20", "yes"),
            st("E1", "S2", "prepare", "08:20", "08:40", "yes"),
        ],
    );
    let f = ids(&findings_of(&data));
    assert!(f.contains(&("CO011".to_string(), "S1".to_string())));
    assert!(f.contains(&("CO010".to_string(), "S2".to_string())));
    assert!(!f.contains(&("CO011".to_string(), "S2".to_string())));
}

#[test]
fn co012_fires_only_for_wait_inside_the_stop() {
    let data = data_of(
        vec![ev("E1", "08:00", "08:40")],
        vec![
            st("E1", "S1", "wait", "08:00", "08:10", ""),
            st("E1", "S2", "wait", "07:40", "08:00", ""),
            st("E1", "S3", "mount", "08:10", "08:40", ""),
        ],
    );
    let f = ids(&findings_of(&data));
    assert!(f.contains(&("CO012".to_string(), "S1".to_string())));
    assert!(!f.contains(&("CO012".to_string(), "S2".to_string())));
}

#[test]
fn co013_fires_above_the_share_and_not_at_it() {
    // adjust + trial = 16 of 40 minutes = 40 %: no finding.
    let at = data_of(
        vec![ev("E1", "08:00", "08:40")],
        vec![st("E1", "S1", "mount", "08:00", "08:24", ""), st("E1", "S2", "adjust", "08:24", "08:40", "")],
    );
    assert!(findings_of(&at).iter().all(|f| f.id != "CO013"));
    // 17 of 40 minutes: finding.
    let above = data_of(
        vec![ev("E1", "08:00", "08:40")],
        vec![st("E1", "S1", "mount", "08:00", "08:23", ""), st("E1", "S2", "trial", "08:23", "08:40", "")],
    );
    assert!(findings_of(&above).iter().any(|f| f.id == "CO013"));
}

#[test]
fn co014_fires_above_the_gap_and_not_at_it() {
    let at = data_of(vec![ev("E1", "08:00", "08:40")], vec![st("E1", "S1", "mount", "08:00", "08:38", "")]);
    assert!(findings_of(&at).iter().all(|f| f.id != "CO014"));
    let above = data_of(vec![ev("E1", "08:00", "08:40")], vec![st("E1", "S1", "mount", "08:00", "08:37", "")]);
    let f = findings_of(&above);
    let hit: Vec<&Finding> = f.iter().filter(|x| x.id == "CO014").collect();
    assert_eq!(hit.len(), 1);
    assert_eq!(hit[0].message, "unassigned time 3.0 min");
}

#[test]
fn co005_event_without_steps() {
    let data = data_of(vec![ev("E1", "08:00", "08:40"), ev("E2", "09:00", "09:40")], vec![st("E1", "S1", "mount", "08:00", "08:40", "")]);
    let f = data_findings(&data, &Rules::default());
    assert_eq!(ids(&f), vec![("CO005".to_string(), String::new())]);
    assert_eq!(f[0].event_id, "E2");
}

#[test]
fn co006_far_outside_and_inside_the_pad() {
    let data = data_of(
        vec![ev("E1", "08:00", "08:40")],
        vec![
            st("E1", "S1", "prepare", "03:00", "04:00", ""), // ends exactly 4 h before: far
            st("E1", "S2", "prepare", "03:00", "04:01", ""), // inside the pad
            st("E1", "S3", "clean", "12:40", "13:00", ""),   // starts exactly 4 h after: far
        ],
    );
    let f = ids(&data_findings(&data, &Rules::default()));
    assert_eq!(f, vec![("CO006".to_string(), "S1".to_string()), ("CO006".to_string(), "S3".to_string())]);
}

#[test]
fn co007_unknown_category_counts_as_other() {
    let data = data_of(vec![ev("E1", "08:00", "08:40")], vec![st("E1", "S1", "polish", "08:00", "08:40", "")]);
    let f = data_findings(&data, &Rules::default());
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].id, "CO007");
    assert_eq!(f[0].message, "unknown category 'polish', used as other");
    let rows = pareto(&analyze(&data, &Rules::default()), false);
    assert_eq!(rows[0].get("key"), Some(&Val::Str("other".to_string())));
}

#[test]
fn custom_external_categories_change_co010() {
    let data = data_of(vec![ev("E1", "08:00", "08:40")], vec![st("E1", "S1", "clean", "08:00", "08:40", "")]);
    let mut rules = Rules::default();
    assert!(rule_findings(&analyze(&data, &rules), &rules).iter().all(|f| f.id != "CO010"));
    rules.external_categories = vec!["clean".to_string()];
    assert!(rule_findings(&analyze(&data, &rules), &rules).iter().any(|f| f.id == "CO010"));
}

#[test]
fn parallel_steps_count_once_in_covered() {
    let e = ev("E1", "08:00", "08:40");
    let steps = vec![
        st("E1", "S1", "remove", "08:00", "08:20", ""),
        st("E1", "S2", "remove", "08:10", "08:30", ""),
        st("E1", "S3", "mount", "08:35", "08:50", ""),
    ];
    assert_eq!(covered_seconds(&steps, &e), 35.0 * 60.0);
    let results = analyze(&data_of(vec![e], steps), &Rules::default());
    let r = &results[0];
    assert_eq!(r.times.internal, 45.0 * 60.0);
    assert_eq!(r.times.overlap, 10.0 * 60.0);
}

#[test]
fn median_of_odd_and_even_counts() {
    assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
    assert_eq!(median(&[4.0, 1.0, 3.0, 2.0]), 2.5);
}

#[test]
fn compare_marks_low_n_and_blank_change_for_zero() {
    let mut a = ev("E1", "08:00", "08:40");
    a.period = "before".to_string();
    let mut b = ev("E2", "09:00", "09:30");
    b.period = "after".to_string();
    let rows = compare(&analyze(&data_of(vec![a, b], Vec::new()), &Rules::default()), None, "before", "after");
    let overall = &rows[rows.len() - 1];
    assert_eq!(overall.get("delta_min"), Some(&Val::Num(-10.0)));
    assert_eq!(overall.get("change_%"), Some(&Val::Num(-25.0)));
    assert_eq!(overall.get("low_n"), Some(&Val::Str("low n".to_string())));
}

#[test]
fn one_decimal_rounding_matches_the_original() {
    assert_eq!(fmt1(14.75), "14.8"); // exact half: to even
    assert_eq!(fmt1(5.25), "5.2"); // exact half: to even
    assert_eq!(fmt1(0.35), "0.3"); // 0.35 is a little below 0.35 in binary
    assert_eq!(fmt1(-0.04), "-0.0");
    assert_eq!(fmt1(99.96), "100.0");
    assert_eq!(fmt1(0.0), "0.0");
}

#[test]
fn date_time_errors_use_the_original_text() {
    assert_eq!(parse_dt("2026-03-02 08:00").unwrap_err(), "bad date-time '2026-03-02 08:00'");
    assert_eq!(
        parse_dt("2026-02-30T08:00").unwrap_err(),
        "day 30 must be in range 1..28 for month 2 in year 2026"
    );
    assert_eq!(parse_dt("2026-01-01T08:60").unwrap_err(), "unconverted data remains: 0");
    assert_eq!(parse_dt("2026-01-01T08:00:60").unwrap_err(), "second must be in 0..59, not 60");
    assert!(parse_dt("2024-02-29T08:00").is_ok());
    assert_eq!(parse_dt("1970-01-01T00:01:05").unwrap(), 65);
}
