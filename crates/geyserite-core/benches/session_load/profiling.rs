//! Where the processor time goes, with the profiler of the standalone version

#[path = "../../../geyserite-standalone/src/profiling/cpu.rs"]
#[allow(dead_code, reason = "the standalone version also draws it")]
mod cpu;
#[path = "../../../geyserite-standalone/src/profiling/stack.rs"]
mod stack;
#[path = "../../../geyserite-standalone/src/profiling/symbols.rs"]
mod symbols;

use std::collections::{HashMap, HashSet};
use std::time::Duration;

/// Prints which functions run the most in this time, on their own and with all they call. Blocks.
pub fn print_cpu_profile(duration: Duration) {
    let report = cpu::sample(duration).expect("a profile");
    let (mut own, mut with_calls) = (HashMap::<String, isize>::new(), HashMap::<String, isize>::new());
    let mut all = 0;
    for (stack, count) in &report.data {
        let names: Vec<_> = stack.frames.iter().flatten().map(|symbol| symbol.name()).collect();
        all += count;
        // Most of the libraries have no callers, see `stack`
        *own.entry(names.first().cloned().unwrap_or_default()).or_default() += count;
        for name in names.into_iter().collect::<HashSet<_>>() {
            *with_calls.entry(name).or_default() += count;
        }
    }
    for (title, functions) in [("On their own", own), ("With all they call", with_calls)] {
        println!("{title}, of {all} samples:");
        let mut functions: Vec<_> = functions.into_iter().collect();
        functions.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        for (function, count) in functions.iter().take(60) {
            println!("{:>5.1} % {}", *count as f64 * 100.0 / all as f64, function.chars().take(160).collect::<String>());
        }
    }
}
