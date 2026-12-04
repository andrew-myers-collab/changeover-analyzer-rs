//! Golden tests: the output of the port must equal the output of the original.
//! cargo runs integration tests with the package root as the working folder.

fn read(path: &str) -> String {
    match std::fs::read_to_string(path) {
        Ok(t) => t.replace("\r\n", "\n"),
        Err(e) => panic!("cannot read {}: {}", path, e),
    }
}

fn case(name: &str) {
    let cases = read("golden/cases.txt");
    let prefix = format!("{}|", name);
    let line = match cases.lines().find(|l| l.starts_with(prefix.as_str())) {
        Some(l) => l.to_string(),
        None => panic!("case {} is not in golden/cases.txt", name),
    };
    let parts: Vec<&str> = line.split('|').collect();
    assert_eq!(parts.len(), 3, "bad line in cases.txt: {}", line);
    let code: i32 = parts[1].parse().expect("exit code");
    let args: Vec<String> = parts[2].split(' ').map(|s| s.to_string()).collect();
    let o = changeover::run(&args);
    assert_eq!(o.out.replace("\r\n", "\n"), read(&format!("golden/{}.out", name)), "stdout of {}", name);
    assert_eq!(o.err.replace("\r\n", "\n"), read(&format!("golden/{}.err", name)), "stderr of {}", name);
    assert_eq!(o.code, code, "exit code of {}", name);
}

#[test]
fn golden_summary_json() {
    case("summary_json");
}

#[test]
fn golden_summary_text() {
    case("summary_text");
}

#[test]
fn golden_summary_line2_csv() {
    case("summary_line2_csv");
}

#[test]
fn golden_candidates_json() {
    case("candidates_json");
}

#[test]
fn golden_candidates_min13_text() {
    case("candidates_min13_text");
}

#[test]
fn golden_pareto_pair_json() {
    case("pareto_pair_json");
}

#[test]
fn golden_pareto_category_text() {
    case("pareto_category_text");
}

#[test]
fn golden_compare_period_json() {
    case("compare_period_json");
}

#[test]
fn golden_compare_split_text() {
    case("compare_split_text");
}

#[test]
fn golden_check_clean_text() {
    case("check_clean_text");
}

#[test]
fn golden_check_bad_json() {
    case("check_bad_json");
}

#[test]
fn golden_summary_bad_steps() {
    case("summary_bad_steps");
}

#[test]
fn golden_edge_summary_json() {
    case("edge_summary_json");
}

#[test]
fn golden_edge_summary_text() {
    case("edge_summary_text");
}

#[test]
fn golden_edge_candidates_csv() {
    case("edge_candidates_csv");
}

#[test]
fn golden_edge_pareto_category_json() {
    case("edge_pareto_category_json");
}

#[test]
fn golden_edge_compare_text() {
    case("edge_compare_text");
}

#[test]
fn golden_edge_compare_split_json() {
    case("edge_compare_split_json");
}

#[test]
fn golden_edge_check_strict() {
    case("edge_check_strict");
}

#[test]
fn golden_edge_rules_custom_json() {
    case("edge_rules_custom_json");
}

#[test]
fn golden_edge_line_nomatch_json() {
    case("edge_line_nomatch_json");
}

#[test]
fn golden_edge_line_nomatch_text() {
    case("edge_line_nomatch_text");
}

#[test]
fn golden_defects_check_json() {
    case("defects_check_json");
}

#[test]
fn golden_defects_check_text() {
    case("defects_check_text");
}

#[test]
fn golden_defects_check_csv() {
    case("defects_check_csv");
}

#[test]
fn golden_defects_summary() {
    case("defects_summary");
}

#[test]
fn golden_rules_bad_check() {
    case("rules_bad_check");
}

#[test]
fn golden_missing_file_check() {
    case("missing_file_check");
}

#[test]
fn golden_rules_missing_summary() {
    case("rules_missing_summary");
}

#[test]
fn every_case_in_the_file_has_a_test() {
    let cases = read("golden/cases.txt");
    let count = cases.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).count();
    assert_eq!(count, 29);
}

#[test]
fn golden_demo() {
    let o = changeover::run(&["demo".to_string()]);
    assert_eq!(o.code, 0);
    assert_eq!(o.out.replace("\r\n", "\n"), read("golden/demo.out"));
    assert!(o.err.is_empty());
}
