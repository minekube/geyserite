//! Debugging and packet capture infrastructure for Geyserite
//!
//! This crate provides tools for capturing, analyzing, and comparing packet timelines
//! to enable systematic debugging of protocol translation issues.
//!
//! # Features
//!
//! - **Safe packet timelines** - Persist metadata-only trace-v2 records at both protocol boundaries
//! - **Fail-closed export** - Reject raw/full payloads and secret-shaped metadata before disk I/O
//! - **Minimal Overhead** - Zero-cost when disabled, < 5% when enabled
//! - **Filtering** - Configurable packet inclusion/exclusion rules

pub mod config;
pub mod error;
pub mod recorder;
pub mod security;
pub mod timeline;
pub mod writer;

pub use config::CaptureConfig;
pub use error::{CaptureError, CaptureResult};
pub use recorder::PacketRecorder;
pub use security::{scan_for_secrets, SecretKind};
pub use timeline::{
    Direction, PacketData, PacketEntry, PacketTimeline, PayloadClassification, Protocol,
    RedactionKind, TRACE_V2_SCHEMA, TRACE_V2_VERSION,
};
