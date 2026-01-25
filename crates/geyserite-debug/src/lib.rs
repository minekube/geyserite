//! Debugging and packet capture infrastructure for Geyserite
//!
//! This crate provides tools for capturing, analyzing, and comparing packet timelines
//! to enable systematic debugging of protocol translation issues.
//!
//! # Features
//!
//! - **Packet Timeline Recording** - Capture semantic packet data at both protocol boundaries
//! - **JSONL Export** - Human-readable, Git-friendly format for packet captures
//! - **Minimal Overhead** - Zero-cost when disabled, < 5% when enabled
//! - **Filtering** - Configurable packet inclusion/exclusion rules

pub mod timeline;
pub mod recorder;
pub mod writer;
pub mod error;
pub mod config;

pub use timeline::{PacketTimeline, PacketEntry, PacketData, Direction, Protocol};
pub use recorder::PacketRecorder;
pub use config::CaptureConfig;
pub use error::{CaptureError, CaptureResult};
