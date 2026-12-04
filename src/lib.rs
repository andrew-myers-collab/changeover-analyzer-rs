//! Changeover step log analyzer. Splits each changeover into internal and
//! external time, lists movable steps, ranks the loss, and compares periods.

pub mod analysis;
pub mod cli;
pub mod csvread;
pub mod json;
pub mod model;
pub mod readers;
pub mod report;
pub mod rules;
pub mod timeparse;

pub use cli::{run, Outcome};
