//! Robin's domain model and ports.
//!
//! This crate performs no I/O: it opens no files, spawns no processes, reads no
//! clock, and touches no network. Collaborators are supplied by the caller, so
//! every rule here can be exercised without an environment.

#![deny(missing_docs)]
#![forbid(unsafe_code)]

pub mod catalog;
pub mod clipboard;
pub mod config;
pub mod diff;
pub mod files;
pub mod git;
pub mod language;
pub mod monitor;
pub mod sanitize;
pub mod translator;
pub mod watch;
