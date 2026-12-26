//! Players, servers and processes for the end-to-end tests. `e2e/README.md` says what each of the tests
//! proves and how to run it.

pub mod client;
pub mod collector;
pub mod compare;
pub mod process;

pub use process::{proxy_binary, Geyserite, JavaGeyser, Paper, PaperServer, Program};
