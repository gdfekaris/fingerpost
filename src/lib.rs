//! Fingerpost: a command-line test for Markdown documentation.
//!
//! The core modules are pure: they take strings and values and return
//! values. File reads and the clock live in `files` and `cli`, and the model
//! is reached only through the `Provider` trait.

pub mod answer;
pub mod cli;
pub mod date;
pub mod files;
pub mod lint;
pub mod pages;
pub mod prompts;
pub mod provider;
pub mod questions;
pub mod report;
pub mod route;
pub mod run;
