//! Fingerpost: a command-line test for Markdown documentation.
//!
//! `pages`, `lint`, and `date` are pure: they take strings and values and
//! return values. File reads and the clock live in `files` and `cli`.

pub mod cli;
pub mod date;
pub mod files;
pub mod lint;
pub mod pages;
