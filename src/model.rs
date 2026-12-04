//! Records shared by all modules. Times are whole seconds from 1970-01-01.

pub const CATEGORIES: [&str; 10] = [
    "prepare", "transport", "remove", "mount", "adjust", "trial", "clean", "inspect", "wait", "other",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub event_id: String,
    pub line: String,
    pub from_product: String,
    pub to_product: String,
    pub stop_at: i64,
    pub first_good_at: i64,
    pub period: String,
}

impl Event {
    /// Product pair key "from>to".
    pub fn pair(&self) -> String {
        format!("{}>{}", self.from_product, self.to_product)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub event_id: String,
    pub step_id: String,
    pub step_name: String,
    pub category: String,
    pub start: i64,
    pub end: i64,
    pub movable: String,
}

impl Step {
    /// Category for the arithmetic. An unknown category counts as "other".
    pub fn cat(&self) -> String {
        if CATEGORIES.contains(&self.category.as_str()) {
            self.category.clone()
        } else {
            "other".to_string()
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub id: String,
    pub event_id: String,
    pub step_id: String,
    pub message: String,
}

impl Finding {
    pub fn new(id: &str, event_id: &str, step_id: &str, message: &str) -> Finding {
        Finding {
            id: id.to_string(),
            event_id: event_id.to_string(),
            step_id: step_id.to_string(),
            message: message.to_string(),
        }
    }

    pub fn severity(&self) -> &'static str {
        match self.id.as_str() {
            "CO001" | "CO002" | "CO003" | "CO004" => "error",
            "CO005" | "CO006" | "CO007" | "CO012" | "CO014" => "warning",
            _ => "info",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Data {
    pub events: Vec<Event>,
    pub steps: Vec<Step>,
    pub findings: Vec<Finding>,
}
