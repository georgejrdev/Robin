//! Robin's terminal user interface.
//!
//! The crate is split so the state machine and the layout rules can be tested
//! without a terminal:
//!
//! - [`app`] holds the screen state and turns keys and worker results into
//!   actions;
//! - [`ui`] is pure rendering over [`ratatui`];
//! - [`run`] owns the terminal, the threads, and the event loop;
//! - [`tree`] and [`language_list`] are the two list models;
//! - [`shortcuts`] is the contextual key guide.

#![deny(missing_docs)]
#![forbid(unsafe_code)]

pub mod app;
pub mod language_list;
pub mod run;
pub mod shortcuts;
pub mod tree;
pub mod ui;
