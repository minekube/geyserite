//! Packet sequence comparator
//!
//! Compares actual packet sequences against expected (reference) sequences
//! to identify divergences and mismatches.

use crate::capture::{Capture, CaptureEntry};
use geyserite_debug::Direction;
use std::collections::HashSet;

/// Result of comparing two packet sequences
#[derive(Debug, Clone)]
pub struct CompareResult {
    /// Total packets in reference
    pub reference_count: usize,
    /// Total packets in actual
    pub actual_count: usize,
    /// Number of matching packets
    pub matches: usize,
    /// List of divergences found
    pub divergences: Vec<Divergence>,
    /// Index of first divergence (None if all match)
    pub first_divergence_index: Option<usize>,
    /// Missing packets (in reference but not in actual)
    pub missing_packets: Vec<String>,
    /// Extra packets (in actual but not in reference)
    pub extra_packets: Vec<String>,
}

impl CompareResult {
    /// Check if all packets match
    pub fn all_match(&self) -> bool {
        self.divergences.is_empty()
    }

    /// Get match percentage
    pub fn match_percentage(&self) -> f64 {
        if self.reference_count == 0 {
            return if self.actual_count == 0 { 100.0 } else { 0.0 };
        }
        (self.matches as f64 / self.reference_count as f64) * 100.0
    }

    /// Get summary string
    pub fn summary(&self) -> String {
        if self.all_match() {
            format!(
                "All {} packets match (100%)",
                self.reference_count
            )
        } else {
            format!(
                "{}/{} packets match ({:.1}%), {} divergences, first at index {}",
                self.matches,
                self.reference_count,
                self.match_percentage(),
                self.divergences.len(),
                self.first_divergence_index.unwrap_or(0)
            )
        }
    }
}

/// A divergence between expected and actual packets
#[derive(Debug, Clone)]
pub struct Divergence {
    /// Index in the sequence where divergence occurred
    pub index: usize,
    /// Type of divergence
    pub kind: DivergenceKind,
    /// Expected packet (if any)
    pub expected: Option<PacketSummary>,
    /// Actual packet (if any)
    pub actual: Option<PacketSummary>,
    /// Detailed message
    pub message: String,
}

/// Type of divergence
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DivergenceKind {
    /// Packet is missing from actual
    Missing,
    /// Extra packet in actual
    Extra,
    /// Packet ID mismatch
    IdMismatch,
    /// Packet name mismatch
    NameMismatch,
    /// Packet data mismatch
    DataMismatch,
    /// Packet direction mismatch
    DirectionMismatch,
    /// Packet order mismatch
    OrderMismatch,
}

/// Summary of a packet for comparison
#[derive(Debug, Clone)]
pub struct PacketSummary {
    pub packet_id: u32,
    pub packet_name: String,
    pub direction: Direction,
    pub size_bytes: usize,
}

impl From<&CaptureEntry> for PacketSummary {
    fn from(entry: &CaptureEntry) -> Self {
        Self {
            packet_id: entry.packet_id,
            packet_name: entry.packet_name.clone(),
            direction: entry.direction,
            size_bytes: entry.size_bytes,
        }
    }
}

/// Comparison configuration
#[derive(Debug, Clone)]
pub struct CompareConfig {
    /// Whether to compare packet order strictly
    pub strict_order: bool,
    /// Whether to compare packet data (not just names/IDs)
    pub compare_data: bool,
    /// Packets to ignore in comparison
    pub ignore_packets: HashSet<String>,
    /// Only compare specific directions
    pub direction_filter: Option<Direction>,
    /// Maximum divergences before stopping
    pub max_divergences: Option<usize>,
}

impl Default for CompareConfig {
    fn default() -> Self {
        Self {
            strict_order: false,
            compare_data: false,
            ignore_packets: HashSet::new(),
            direction_filter: None,
            max_divergences: None,
        }
    }
}

impl CompareConfig {
    /// Create a strict comparison config
    pub fn strict() -> Self {
        Self {
            strict_order: true,
            compare_data: true,
            ..Default::default()
        }
    }

    /// Add packet to ignore list
    pub fn ignore(mut self, packet_name: &str) -> Self {
        self.ignore_packets.insert(packet_name.to_string());
        self
    }

    /// Set direction filter
    pub fn direction(mut self, dir: Direction) -> Self {
        self.direction_filter = Some(dir);
        self
    }
}

/// Packet sequence comparator
pub struct Comparator {
    config: CompareConfig,
}

impl Comparator {
    /// Create a new comparator with default config
    pub fn new() -> Self {
        Self {
            config: CompareConfig::default(),
        }
    }

    /// Create a comparator with custom config
    pub fn with_config(config: CompareConfig) -> Self {
        Self { config }
    }

    /// Compare two captures
    pub fn compare(&self, reference: &Capture, actual: &Capture) -> CompareResult {
        let ref_entries = self.filter_entries(&reference.entries);
        let actual_entries = self.filter_entries(&actual.entries);

        if self.config.strict_order {
            self.compare_strict_order(&ref_entries, &actual_entries)
        } else {
            self.compare_packet_sets(&ref_entries, &actual_entries)
        }
    }

    /// Compare two vectors of capture entries
    pub fn compare_entries(
        &self,
        reference: &[CaptureEntry],
        actual: &[CaptureEntry],
    ) -> CompareResult {
        // Apply filters to both entry sets
        let ref_entries = self.filter_entries(reference);
        let actual_entries = self.filter_entries(actual);

        if self.config.strict_order {
            self.compare_strict_order(&ref_entries, &actual_entries)
        } else {
            self.compare_packet_sets(&ref_entries, &actual_entries)
        }
    }

    /// Filter entries based on config
    fn filter_entries<'a>(&self, entries: &'a [CaptureEntry]) -> Vec<&'a CaptureEntry> {
        entries
            .iter()
            .filter(|e| {
                // Apply direction filter
                if let Some(dir) = self.config.direction_filter {
                    if e.direction != dir {
                        return false;
                    }
                }
                // Apply ignore list
                if self.config.ignore_packets.contains(&e.packet_name) {
                    return false;
                }
                true
            })
            .collect()
    }

    /// Compare with strict order (index-by-index)
    fn compare_strict_order(
        &self,
        reference: &[&CaptureEntry],
        actual: &[&CaptureEntry],
    ) -> CompareResult {
        let mut divergences = Vec::new();
        let mut matches = 0;
        let mut first_divergence_index = None;

        let max_len = reference.len().max(actual.len());

        for i in 0..max_len {
            // Check max divergences limit
            if let Some(max) = self.config.max_divergences {
                if divergences.len() >= max {
                    break;
                }
            }

            let ref_entry = reference.get(i);
            let actual_entry = actual.get(i);

            match (ref_entry, actual_entry) {
                (Some(r), Some(a)) => {
                    if let Some(div) = self.compare_entries_at_index(i, r, a) {
                        if first_divergence_index.is_none() {
                            first_divergence_index = Some(i);
                        }
                        divergences.push(div);
                    } else {
                        matches += 1;
                    }
                }
                (Some(r), None) => {
                    if first_divergence_index.is_none() {
                        first_divergence_index = Some(i);
                    }
                    divergences.push(Divergence {
                        index: i,
                        kind: DivergenceKind::Missing,
                        expected: Some(PacketSummary::from(*r)),
                        actual: None,
                        message: format!("Missing packet: {}", r.packet_name),
                    });
                }
                (None, Some(a)) => {
                    if first_divergence_index.is_none() {
                        first_divergence_index = Some(i);
                    }
                    divergences.push(Divergence {
                        index: i,
                        kind: DivergenceKind::Extra,
                        expected: None,
                        actual: Some(PacketSummary::from(*a)),
                        message: format!("Extra packet: {}", a.packet_name),
                    });
                }
                (None, None) => unreachable!(),
            }
        }

        // Collect missing/extra packet names
        let ref_names: HashSet<_> = reference.iter().map(|e| e.packet_name.as_str()).collect();
        let actual_names: HashSet<_> = actual.iter().map(|e| e.packet_name.as_str()).collect();

        let missing_packets: Vec<String> = ref_names
            .difference(&actual_names)
            .map(|s| s.to_string())
            .collect();

        let extra_packets: Vec<String> = actual_names
            .difference(&ref_names)
            .map(|s| s.to_string())
            .collect();

        CompareResult {
            reference_count: reference.len(),
            actual_count: actual.len(),
            matches,
            divergences,
            first_divergence_index,
            missing_packets,
            extra_packets,
        }
    }

    /// Compare packet sets (unordered)
    fn compare_packet_sets(
        &self,
        reference: &[&CaptureEntry],
        actual: &[&CaptureEntry],
    ) -> CompareResult {
        let mut divergences = Vec::new();
        let mut matches = 0;

        // Count packets by name
        let mut ref_counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        let mut actual_counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();

        for entry in reference {
            *ref_counts.entry(&entry.packet_name).or_insert(0) += 1;
        }
        for entry in actual {
            *actual_counts.entry(&entry.packet_name).or_insert(0) += 1;
        }

        // Find missing and extra packets
        let mut missing_packets = Vec::new();
        let mut extra_packets = Vec::new();

        for (name, ref_count) in &ref_counts {
            let actual_count = actual_counts.get(name).copied().unwrap_or(0);
            if actual_count < *ref_count {
                let missing = *ref_count - actual_count;
                for _ in 0..missing {
                    missing_packets.push(name.to_string());
                    divergences.push(Divergence {
                        index: divergences.len(),
                        kind: DivergenceKind::Missing,
                        expected: Some(PacketSummary {
                            packet_id: 0,
                            packet_name: name.to_string(),
                            direction: Direction::ClientToProxy, // Placeholder
                            size_bytes: 0,
                        }),
                        actual: None,
                        message: format!("Missing packet: {}", name),
                    });
                }
            }
            matches += actual_count.min(*ref_count);
        }

        for (name, actual_count) in &actual_counts {
            let ref_count = ref_counts.get(name).copied().unwrap_or(0);
            if *actual_count > ref_count {
                let extra = *actual_count - ref_count;
                for _ in 0..extra {
                    extra_packets.push(name.to_string());
                    divergences.push(Divergence {
                        index: divergences.len(),
                        kind: DivergenceKind::Extra,
                        expected: None,
                        actual: Some(PacketSummary {
                            packet_id: 0,
                            packet_name: name.to_string(),
                            direction: Direction::ClientToProxy,
                            size_bytes: 0,
                        }),
                        message: format!("Extra packet: {}", name),
                    });
                }
            }
        }

        let first_divergence_index = if divergences.is_empty() { None } else { Some(0) };

        CompareResult {
            reference_count: reference.len(),
            actual_count: actual.len(),
            matches,
            divergences,
            first_divergence_index,
            missing_packets,
            extra_packets,
        }
    }

    /// Compare two entries at the same index
    fn compare_entries_at_index(
        &self,
        index: usize,
        reference: &CaptureEntry,
        actual: &CaptureEntry,
    ) -> Option<Divergence> {
        // Check packet ID
        if reference.packet_id != actual.packet_id {
            return Some(Divergence {
                index,
                kind: DivergenceKind::IdMismatch,
                expected: Some(PacketSummary::from(reference)),
                actual: Some(PacketSummary::from(actual)),
                message: format!(
                    "Packet ID mismatch: expected {} ({}), got {} ({})",
                    reference.packet_id, reference.packet_name,
                    actual.packet_id, actual.packet_name
                ),
            });
        }

        // Check packet name
        if reference.packet_name != actual.packet_name {
            return Some(Divergence {
                index,
                kind: DivergenceKind::NameMismatch,
                expected: Some(PacketSummary::from(reference)),
                actual: Some(PacketSummary::from(actual)),
                message: format!(
                    "Packet name mismatch: expected {}, got {}",
                    reference.packet_name, actual.packet_name
                ),
            });
        }

        // Check direction
        if reference.direction != actual.direction {
            return Some(Divergence {
                index,
                kind: DivergenceKind::DirectionMismatch,
                expected: Some(PacketSummary::from(reference)),
                actual: Some(PacketSummary::from(actual)),
                message: format!(
                    "Direction mismatch for {}: expected {:?}, got {:?}",
                    reference.packet_name, reference.direction, actual.direction
                ),
            });
        }

        // Check data if configured
        if self.config.compare_data {
            let ref_data = reference.data.as_raw_bytes();
            let actual_data = actual.data.as_raw_bytes();

            if ref_data != actual_data {
                return Some(Divergence {
                    index,
                    kind: DivergenceKind::DataMismatch,
                    expected: Some(PacketSummary::from(reference)),
                    actual: Some(PacketSummary::from(actual)),
                    message: format!(
                        "Data mismatch for {}: ref size={}, actual size={}",
                        reference.packet_name, reference.size_bytes, actual.size_bytes
                    ),
                });
            }
        }

        None
    }
}

impl Default for Comparator {
    fn default() -> Self {
        Self::new()
    }
}

/// Quick check if a capture contains all critical spawn packets
///
/// Uses prefix matching to handle packet name variants (e.g., "StartGame" matches "StartGamePacket")
pub fn check_spawn_sequence(capture: &Capture) -> SpawnSequenceResult {
    // Critical packets that must be present for spawn to complete
    // These are prefixes - will match both "StartGame" and "StartGamePacket"
    let critical_packets = [
        "StartGame",
        "BiomeDefinitionList",
        "LevelChunk",
        "PlayStatus", // PLAYER_SPAWN status
        "SetLocalPlayerAsInitialized",
    ];

    let mut found = Vec::new();
    let mut missing = Vec::new();

    for name in &critical_packets {
        if contains_packet_prefix(capture, name) {
            found.push(name.to_string());
        } else {
            missing.push(name.to_string());
        }
    }

    // Check for SetLocalPlayerAsInitialized specifically
    let has_initialized = contains_packet_prefix(capture, "SetLocalPlayerAsInitialized");

    SpawnSequenceResult {
        complete: missing.is_empty(),
        has_set_local_player_initialized: has_initialized,
        found_packets: found,
        missing_packets: missing,
    }
}

/// Check if capture contains a packet whose name starts with the given prefix
fn contains_packet_prefix(capture: &Capture, prefix: &str) -> bool {
    capture
        .entries
        .iter()
        .any(|e| e.packet_name.starts_with(prefix))
}

/// Result of spawn sequence check
#[derive(Debug, Clone)]
pub struct SpawnSequenceResult {
    /// Whether all critical packets are present
    pub complete: bool,
    /// Whether SetLocalPlayerAsInitialized was received
    pub has_set_local_player_initialized: bool,
    /// Packets that were found
    pub found_packets: Vec<String>,
    /// Packets that are missing
    pub missing_packets: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::CaptureData;
    use geyserite_debug::Protocol;

    fn make_entry(name: &str, id: u32, dir: Direction) -> CaptureEntry {
        CaptureEntry {
            timestamp_us: 0,
            direction: dir,
            protocol: Protocol::Bedrock,
            packet_id: id,
            packet_name: name.to_string(),
            session_state: "Test".to_string(),
            size_bytes: 0,
            data: CaptureData::Summary { size: 0 },
            framed_base64: None,
            payload_base64: None,
        }
    }

    #[test]
    fn test_compare_identical() {
        let entries = vec![
            make_entry("A", 1, Direction::ClientToProxy),
            make_entry("B", 2, Direction::ProxyToClient),
        ];

        let comparator = Comparator::new();
        let result = comparator.compare_entries(&entries, &entries);

        assert!(result.all_match());
        assert_eq!(result.matches, 2);
        assert!(result.divergences.is_empty());
    }

    #[test]
    fn test_compare_missing() {
        let reference = vec![
            make_entry("A", 1, Direction::ClientToProxy),
            make_entry("B", 2, Direction::ProxyToClient),
        ];
        let actual = vec![
            make_entry("A", 1, Direction::ClientToProxy),
        ];

        let comparator = Comparator::with_config(CompareConfig::strict());
        let result = comparator.compare_entries(&reference, &actual);

        assert!(!result.all_match());
        assert_eq!(result.divergences.len(), 1);
        assert_eq!(result.divergences[0].kind, DivergenceKind::Missing);
    }

    #[test]
    fn test_compare_extra() {
        let reference = vec![
            make_entry("A", 1, Direction::ClientToProxy),
        ];
        let actual = vec![
            make_entry("A", 1, Direction::ClientToProxy),
            make_entry("B", 2, Direction::ProxyToClient),
        ];

        let comparator = Comparator::with_config(CompareConfig::strict());
        let result = comparator.compare_entries(&reference, &actual);

        assert!(!result.all_match());
        assert_eq!(result.divergences.len(), 1);
        assert_eq!(result.divergences[0].kind, DivergenceKind::Extra);
    }

    #[test]
    fn test_compare_id_mismatch() {
        let reference = vec![
            make_entry("A", 1, Direction::ClientToProxy),
        ];
        let actual = vec![
            make_entry("A", 2, Direction::ClientToProxy), // Different ID
        ];

        let comparator = Comparator::with_config(CompareConfig::strict());
        let result = comparator.compare_entries(&reference, &actual);

        assert!(!result.all_match());
        assert_eq!(result.divergences[0].kind, DivergenceKind::IdMismatch);
    }

    #[test]
    fn test_unordered_compare() {
        let reference = vec![
            make_entry("A", 1, Direction::ClientToProxy),
            make_entry("B", 2, Direction::ProxyToClient),
        ];
        let actual = vec![
            make_entry("B", 2, Direction::ProxyToClient),
            make_entry("A", 1, Direction::ClientToProxy),
        ];

        // Unordered comparison should pass
        let comparator = Comparator::new();
        let result = comparator.compare_entries(&reference, &actual);
        assert!(result.all_match());

        // Strict order should fail
        let comparator = Comparator::with_config(CompareConfig::strict());
        let result = comparator.compare_entries(&reference, &actual);
        assert!(!result.all_match());
    }

    #[test]
    fn test_ignore_packets() {
        let reference = vec![
            make_entry("A", 1, Direction::ClientToProxy),
            make_entry("NetworkStackLatency", 999, Direction::ClientToProxy),
        ];
        let actual = vec![
            make_entry("A", 1, Direction::ClientToProxy),
        ];

        let config = CompareConfig::default().ignore("NetworkStackLatency");
        let comparator = Comparator::with_config(config);
        let result = comparator.compare_entries(&reference, &actual);

        assert!(result.all_match());
    }
}
