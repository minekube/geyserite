//! Finds the functions that addresses belong to
//!
//! No Java counterpart: the JVM has tools of its own for this, like Flight Recorder.

use std::collections::{HashMap, HashSet};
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

/// The functions with the highest weights as text: on their own, as the last ones of this project
/// before a library takes over, and with all they call
pub fn describe(report: &Report) -> String {
    const SHOWN: usize = 100;
    const LONGEST_NAME: usize = 160;

    let is_ours = |name: &&String| {
        let name = name.trim_start_matches(['<', '&']);
        ["geyserite", "bedrock", "nbtx", "rak_rs"].iter().any(|it| name.starts_with(it))
    };
    let mut lists = [(); 3].map(|()| HashMap::<String, isize>::new());
    for (stack, weight) in &report.data {
        let names: Vec<_> = stack.frames.iter().flatten().map(Symbol::name).collect();
        *lists[0].entry(names.first().cloned().unwrap_or_default()).or_default() += weight;
        *lists[1].entry(names.iter().find(is_ours).cloned().unwrap_or_default()).or_default() += weight;
        for name in names.into_iter().collect::<HashSet<_>>() {
            *lists[2].entry(name).or_default() += weight;
        }
    }
    let all: isize = report.data.values().sum();
    let mut text = format!("{all} in all\n");
    for (title, functions) in ["On their own", "In this project", "With all they call"].iter().zip(lists) {
        text += &format!("{title}:\n");
        let mut functions: Vec<_> = functions.into_iter().collect();
        functions.sort_by_key(|(_, weight)| std::cmp::Reverse(*weight));
        for (function, weight) in functions.iter().take(SHOWN) {
            let name: String = function.chars().take(LONGEST_NAME).collect();
            text += &format!("{:>5.1} % {name}\n", *weight as f64 * 100.0 / all as f64);
        }
    }
    text
}
