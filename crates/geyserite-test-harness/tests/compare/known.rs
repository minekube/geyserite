//! Differences that are meant to be there

use std::collections::BTreeMap;

use geyserite_test_harness::compare::Finding;

/// The packet, a part of the path of the field, and why it may differ
const KNOWN: [(&str, &str, &str); 0] = [];

/// Counts them, so that nobody forgets that they exist
#[derive(Default)]
pub struct Known {
    counts: BTreeMap<(&'static str, &'static str, &'static str), usize>,
}

impl Known {
    pub fn is_known(&mut self, finding: &Finding) -> bool {
        let known = KNOWN.iter().find(|(packet, path, _)| *packet == finding.packet && finding.difference.path.contains(path));
        known.is_some_and(|known| {
            *self.counts.entry(*known).or_default() += 1;
            true
        })
    }

    pub fn report(&self) {
        for ((packet, path, why), count) in &self.counts {
            println!("{count} times {packet}{path} may differ: {why}");
        }
    }
}
