//! E2E Testing Infrastructure for Geyserite
//!
//! This crate provides tools for replaying recorded packet sessions against Geyserite
//! to ensure the Rust port behaves exactly like Java Geyser.
//!
//! # Architecture
//!
//! ```text
//! ┌─────────────────┐          ┌─────────────────┐
//! │ golden.jsonl    │          │  Rust Test      │
//! │ (reference)     │◀────────▶│  Harness        │
//! └─────────────────┘          └────────┬────────┘
//!                                       │
//!         ┌─────────────────────────────┼─────────────────────────┐
//!         │                             │                         │
//!         ▼                             ▼                         ▼
//! ┌───────────────┐           ┌─────────────────┐       ┌─────────────┐
//! │ Mock Bedrock  │◀─────────▶│    Geyserite    │◀─────▶│ Mock Java   │
//! │ Client        │ Bedrock   │    (under test) │ Java  │ Server      │
//! └───────────────┘ packets   └─────────────────┘       └─────────────┘
//! ```
//!
//! # Usage
//!
//! ```rust,ignore
//! use geyserite_test_harness::{TestHarness, Capture};
//!
//! #[tokio::test]
//! async fn test_login_sequence() {
//!     let capture = Capture::load("golden_files/java_geyser_login.jsonl").await?;
//!     let harness = TestHarness::from_capture(capture).await?;
//!     let result = harness.replay_and_compare().await?;
//!     assert!(result.all_match(), "Packets diverged: {:?}", result.divergences());
//! }
//! ```

pub mod capture;
pub mod client;
pub mod comparator;
pub mod compare;
pub mod error;
pub mod harness;
pub mod mock_bedrock;
pub mod mock_java;
pub mod process;

pub use capture::{Capture, CaptureEntry};
pub use comparator::{Comparator, CompareResult, Divergence};
pub use error::{HarnessError, HarnessResult};
pub use harness::TestHarness;
pub use mock_bedrock::MockBedrockClient;
pub use mock_java::MockJavaServer;
pub use process::{proxy_binary, Geyserite, JavaGeyser, JavaGeyserProcess, Paper, PaperServer};

// Re-export types from geyserite-debug for convenience
pub use geyserite_debug::{Direction, PacketData, PacketEntry, Protocol};
