//! Input and option tests: each gives the documented exit code.

use std::path::PathBuf;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// Write a file into a temporary folder for this test and return its path.
fn temp_file(test: &str, name: &str, body: &str) -> String {
    let mut dir: PathBuf = std::env::temp_dir();
    dir.push(format!("changeover-rs-{}-{}", std::process::id(), test));
    std::fs::create_dir_all(&dir).expect("temp folder");
    dir.push(name);
    std::fs::write(&dir, body).expect("temp file");
    dir.to_string_lossy().to_string()
}

const EV_HEADER: &str = "event_id,line,from_product,to_product,stop_at,first_good_at,period\n";
const ST_HEADER: &str = "event_id,step_id,step_name,category,start,end,movable\n";

#[test]
fn no_command_is_a_usage_error() {
    let o = changeover::run(&[]);
    assert_eq!(o.code, 2);
    assert!(o.err.contains("usage:"));
}

#[test]
fn unknown_command_is_a_usage_error() {
    assert_eq!(changeover::run(&args(&["report"])).code, 2);
}

#[test]
fn wrong_option_is_a_usage_error() {
    let o = changeover::run(&args(&["summary", "--events", "samples/events.csv", "--steps", "samples/steps.csv", "--strict"]));
    assert_eq!(o.code, 2);
    let o = changeover::run(&args(&["pareto", "--events", "samples/events.csv", "--steps", "samples/steps.csv", "--format", "xml"]));
    assert_eq!(o.code, 2);
}

#[test]
fn missing_required_option_is_a_usage_error() {
    let o = changeover::run(&args(&["summary", "--events", "samples/events.csv"]));
    assert_eq!(o.code, 2);
    assert!(o.err.contains("--steps"));
}

#[test]
fn compare_needs_split_or_both_labels() {
    let base = ["compare", "--events", "samples/events.csv", "--steps", "samples/steps.csv"];
    assert_eq!(changeover::run(&args(&base)).code, 2);
    let mut bad = base.to_vec();
    bad.push("--split");
    bad.push("bad");
    assert_eq!(changeover::run(&args(&bad)).code, 2);
    let mut both = base.to_vec();
    both.extend_from_slice(&["--split", "2026-03-01", "--before", "before"]);
    assert_eq!(changeover::run(&args(&both)).code, 2);
    let mut one = base.to_vec();
    one.extend_from_slice(&["--before", "before"]);
    assert_eq!(changeover::run(&args(&one)).code, 2);
}

#[test]
fn bad_min_minutes_value_is_a_usage_error() {
    let o = changeover::run(&args(&["candidates", "--events", "samples/events.csv", "--steps", "samples/steps.csv", "--min-minutes", "many"]));
    assert_eq!(o.code, 2);
}

#[test]
fn equals_form_and_unique_prefix_work() {
    let full = changeover::run(&args(&["pareto", "--events", "samples/events.csv", "--steps", "samples/steps.csv", "--format", "csv"]));
    let short = changeover::run(&args(&["pareto", "--ev=samples/events.csv", "--st", "samples/steps.csv", "--form=csv"]));
    assert_eq!(full.code, 0);
    assert_eq!(full.out, short.out);
}

#[test]
fn help_exits_0() {
    let o = changeover::run(&args(&["--help"]));
    assert_eq!(o.code, 0);
    assert!(o.out.contains("usage:"));
    assert_eq!(changeover::run(&args(&["summary", "-h"])).code, 0);
}

#[test]
fn missing_file_gives_co001_and_exit_2() {
    let o = changeover::run(&args(&["summary", "--events", "no-such-events.csv", "--steps", "samples/steps.csv"]));
    assert_eq!(o.code, 2);
    assert!(o.err.contains("CO001 error - - cannot open file 'no-such-events.csv'"));
}

#[test]
fn empty_file_gives_missing_columns() {
    let e = temp_file("empty", "e.csv", "");
    let s = temp_file("empty", "s.csv", ST_HEADER);
    let o = changeover::run(&args(&["check", "--events", &e, "--steps", &s]));
    assert_eq!(o.code, 2);
    assert!(o.out.contains("'e.csv' misses column event_id, line, from_product, to_product, stop_at, first_good_at"));
}

#[test]
fn bad_value_gives_co001_and_exit_2() {
    let e = temp_file("badvalue", "e.csv", &format!("{}E1,L,A,B,2026-03-02T08:00,yesterday,\n", EV_HEADER));
    let s = temp_file("badvalue", "s.csv", ST_HEADER);
    let o = changeover::run(&args(&["check", "--events", &e, "--steps", &s]));
    assert_eq!(o.code, 2);
    assert_eq!(o.out, "CO001 error E1 - bad date-time 'yesterday'\n");
    let o = changeover::run(&args(&["summary", "--events", &e, "--steps", &s]));
    assert_eq!(o.code, 2);
    assert!(o.out.is_empty());
}

#[test]
fn check_strict_exits_1_on_a_warning_only() {
    let e = temp_file("strict", "e.csv", "event_id,line,from_product,to_product,stop_at,first_good_at\nE1,L,A,B,2026-03-02T08:00,2026-03-02T08:40\n");
    let s = temp_file("strict", "s.csv", "event_id,step_id,step_name,category,start,end\n");
    assert_eq!(changeover::run(&args(&["check", "--events", &e, "--steps", &s])).code, 0);
    assert_eq!(changeover::run(&args(&["check", "--strict", "--events", &e, "--steps", &s])).code, 1);
    assert_eq!(changeover::run(&args(&["summary", "--events", &e, "--steps", &s])).code, 0);
}

#[test]
fn bom_crlf_and_quoted_fields_are_read() {
    let e = temp_file("bom", "e.csv", "\u{feff}event_id,line,from_product,to_product,stop_at,first_good_at\r\nE1,L,A,B,2026-03-02T08:00,2026-03-02T08:40\r\n");
    let s = temp_file(
        "bom",
        "s.csv",
        "event_id,step_id,step_name,category,start,end\r\nE1,S1,\"Get die, \"\"big\"\" one\",mount,2026-03-02T08:00,2026-03-02T08:40\r\n",
    );
    let o = changeover::run(&args(&["check", "--events", &e, "--steps", &s]));
    assert_eq!(o.out, "no findings\n");
    let o = changeover::run(&args(&["candidates", "--events", &e, "--steps", &s, "--format", "csv"]));
    assert_eq!(o.code, 0);
    let s2 = temp_file(
        "bom",
        "s2.csv",
        "event_id,step_id,step_name,category,start,end,movable\nE1,S1,\"Get die, \"\"big\"\" one\",mount,2026-03-02T08:00,2026-03-02T08:40,yes\n",
    );
    let o = changeover::run(&args(&["candidates", "--events", &e, "--steps", &s2, "--format", "csv"]));
    assert_eq!(o.out, "event_id,step_id,step_name,category,internal_min,rule_id\nE1,S1,\"Get die, \"\"big\"\" one\",mount,40.0,CO011\n");
}

#[test]
fn bad_rules_file_gives_exit_2() {
    let r = temp_file("rules", "r.json", "[1, 2]");
    let o = changeover::run(&args(&["summary", "--events", "samples/events.csv", "--steps", "samples/steps.csv", "--rules", &r]));
    assert_eq!(o.code, 2);
    assert!(o.err.contains("cannot use rules file: top level must be an object"));
    let r = temp_file("rules", "r2.json", "{\"gap_warn_min\": }");
    let o = changeover::run(&args(&["check", "--events", "samples/events.csv", "--steps", "samples/steps.csv", "--rules", &r]));
    assert_eq!(o.code, 2);
    assert_eq!(o.out, "CO001 error - - cannot use rules file: Expecting value: line 1 column 18 (char 17)\n");
}

#[test]
fn json_strings_are_ascii_only() {
    assert_eq!(changeover::json::quote("a\"b\\c\u{e9}\n"), "\"a\\\"b\\\\c\\u00e9\\n\"");
}

#[test]
fn demo_exits_0_and_prints_three_parts() {
    let o = changeover::run(&args(&["demo"]));
    assert_eq!(o.code, 0);
    assert!(o.out.contains("1. Top 5 product pairs by changeover loss"));
    assert!(o.out.contains("total movable: 496.0 min in 51 steps"));
    assert!(o.out.contains("overall: median 72.0 -> 50.0 min (-30.6 %)"));
}
