//! Compares what two proxies send to the same client. `tests/compare` uses it to hold Geyserite
//! against the Java Geyser.
//!
//! Every packet becomes a [`Tree`] of its fields, so all of them can be compared in the same way and
//! the report can say which field differs.

mod blocks;
mod diff;
mod entities;
mod recording;
mod tree;

pub use diff::{diff, Difference};
pub use recording::{compare_steps, Finding, Recording, Step};
pub use tree::Tree;
