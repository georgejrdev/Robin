//! Infrastructure adapters for Robin.
//!
//! Adapters implement the ports declared by `robin-core`.

#![deny(missing_docs)]
#![forbid(unsafe_code)]

pub mod catalog;
pub mod clipboard;
pub mod config;
pub mod files;
pub mod git;
pub mod monitor;
mod process;
pub mod translator;
pub mod watch;
