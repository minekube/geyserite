//! Where the processor time goes, with the profiler of the standalone version

#[path = "../../../geyserite-standalone/src/profiling/cpu.rs"]
#[allow(dead_code, reason = "the standalone version also draws it")]
mod cpu;
#[path = "../../../geyserite-standalone/src/profiling/stack.rs"]
mod stack;
#[path = "../../../geyserite-standalone/src/profiling/symbols.rs"]
mod symbols;

pub use cpu::functions;
