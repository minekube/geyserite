//! Finds the functions that addresses belong to
//!
//! No Java counterpart: the JVM has tools of its own for this, like Flight Recorder.

use std::collections::HashMap;
use std::ffi::c_void;

use pprof::{Frames, Report, Symbol};

/// The functions at every address that was asked for, inlined ones first
#[derive(Default)]
struct Symbols(HashMap<usize, Vec<Symbol>>);

impl Symbols {
    /// The address is where a call returns to, which can already be the next function
    fn at(&mut self, address: usize) -> &[Symbol] {
        self.0.entry(address).or_insert_with(|| {
            let mut symbols = Vec::new();
            backtrace::resolve(address.wrapping_sub(1) as *mut c_void, |symbol| {
                symbols.push(Symbol {
                    name: symbol.name().map(|name| name.as_bytes().to_vec()),
                    addr: None,
                    lineno: None,
                    filename: None,
                });
            });
            symbols
        })
    }
}

/// A report about stacks of return addresses, the innermost first, with a weight for each
pub fn report(root: &str, stacks: impl IntoIterator<Item = (Vec<usize>, isize)>) -> Report {
    let mut symbols = Symbols::default();
    let mut report = Report { data: HashMap::new(), timing: Default::default() };
    for (addresses, weight) in stacks {
        let frames = addresses.iter().map(|address| symbols.at(*address).to_vec());
        let stack = Frames {
            frames: frames.filter(|symbols| !symbols.is_empty()).collect(),
            thread_name: root.into(),
            thread_id: 0,
            sample_timestamp: std::time::UNIX_EPOCH,
        };
        *report.data.entry(stack).or_default() += weight;
    }
    report
}

/// The function that contains the address, without looking at what is inlined there
pub fn function(address: usize) -> Option<Vec<u8>> {
    Symbols::default().at(address).last()?.name.clone()
}
