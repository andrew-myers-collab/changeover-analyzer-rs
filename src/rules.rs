//! Rules file: optional JSON object. A key that the file leaves out keeps its default.

use crate::json::{self, Json};
use crate::model::Finding;

#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub external_categories: Vec<String>,
    pub adjust_share_pct: f64,
    pub gap_warn_min: f64,
    pub window_pad_h: f64,
}

impl Default for Rules {
    fn default() -> Rules {
        Rules {
            external_categories: vec!["prepare".to_string(), "transport".to_string()],
            adjust_share_pct: 40.0,
            gap_warn_min: 2.0,
            window_pad_h: 4.0,
        }
    }
}

/// Return the rules and a CO001 finding when the file cannot be used.
pub fn load_rules(path: Option<&str>) -> (Rules, Vec<Finding>) {
    let mut rules = Rules::default();
    let mut findings = Vec::new();
    if let Some(p) = path {
        if let Err(msg) = apply_file(p, &mut rules) {
            findings.push(Finding::new("CO001", "", "", &format!("cannot use rules file: {}", msg)));
        }
    }
    (rules, findings)
}

/// Text of a file error in the form of the original tool.
fn os_error_text(e: &std::io::Error, path: &str) -> String {
    if e.kind() == std::io::ErrorKind::NotFound {
        format!("[Errno 2] No such file or directory: '{}'", path.replace('\\', "\\\\"))
    } else {
        e.to_string()
    }
}

/// Last value of the key (a repeated key: the last one wins).
fn lookup(pairs: &[(String, Json)], key: &str) -> Option<Json> {
    let mut found: Option<Json> = None;
    for (k, v) in pairs.iter() {
        if k.as_str() == key {
            found = Some(v.clone());
        }
    }
    found
}

fn apply_file(path: &str, rules: &mut Rules) -> Result<(), String> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => return Err(os_error_text(&e, path)),
    };
    let text = match String::from_utf8(bytes) {
        Ok(t) => t,
        Err(_) => return Err("the file is not UTF-8 text".to_string()),
    };
    let text = if text.starts_with('\u{feff}') { text[3..].to_string() } else { text };
    let raw = json::parse(&text)?;
    let pairs = match raw {
        Json::Obj(p) => p,
        _ => return Err("top level must be an object".to_string()),
    };
    let keys = ["external_categories", "adjust_share_pct", "gap_warn_min", "window_pad_h"];
    for key in keys.iter() {
        let value = match lookup(&pairs, key) {
            Some(v) => v,
            None => continue,
        };
        if *key == "external_categories" {
            let mut cats: Vec<String> = Vec::new();
            let mut ok = true;
            match value {
                Json::Arr(items) => {
                    for item in items {
                        match item {
                            Json::Str(s) => cats.push(s.to_lowercase()),
                            _ => ok = false,
                        }
                    }
                }
                _ => ok = false,
            }
            if !ok {
                return Err(format!("bad value for {}", key));
            }
            rules.external_categories = cats;
        } else {
            let n = match value {
                Json::Num(x) => x,
                _ => return Err(format!("bad value for {}", key)),
            };
            if *key == "adjust_share_pct" {
                rules.adjust_share_pct = n;
            } else if *key == "gap_warn_min" {
                rules.gap_warn_min = n;
            } else {
                rules.window_pad_h = n;
            }
        }
    }
    Ok(())
}
