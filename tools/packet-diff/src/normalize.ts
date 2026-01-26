/**
 * Normalization rules for packet timelines
 *
 * Handles differences that don't matter for comparison:
 * - Relative timestamps (convert absolute → relative)
 * - Sequential IDs (session IDs, entity IDs)
 * - Ignored fields (platform-specific data)
 */

import type { PacketEntry, NormalizationRule } from "./types.js";

export interface NormalizationConfig {
  rules: NormalizationRule[];
  ignoreFields?: string[];
}

/**
 * Normalize a timeline for comparison
 */
export function normalizeTimeline(
  packets: PacketEntry[],
  config: NormalizationConfig
): PacketEntry[] {
  if (packets.length === 0) return packets;

  // Convert timestamps to relative (offset from first packet)
  const firstTs = packets[0].ts;

  return packets.map((packet, index) => {
    const normalized = { ...packet };

    // Normalize timestamp to relative offset
    normalized.ts = packet.ts - firstTs;

    // Apply field-specific normalization rules
    for (const rule of config.rules) {
      if (rule.field === "timestamp" && rule.rule === "relative") {
        // Already handled above
      } else if (rule.field === "session_id" && rule.rule === "sequential") {
        // Replace session IDs with sequential numbers
        // This is handled in the diff algorithm
      }
    }

    // Remove ignored fields
    if (config.ignoreFields) {
      for (const field of config.ignoreFields) {
        if (field in normalized.data) {
          delete normalized.data[field];
        }
      }
    }

    return normalized;
  });
}

/**
 * Default normalization config
 */
export const DEFAULT_NORMALIZATION: NormalizationConfig = {
  rules: [
    { field: "timestamp", rule: "relative" },
    { field: "session_id", rule: "sequential" },
  ],
  ignoreFields: [
    // Platform-specific fields that can vary
    "platform_data",
    "device_id",
    "client_random_id",
  ],
};

/**
 * Normalize packet for detailed comparison
 */
export function normalizePacket(packet: PacketEntry): PacketEntry {
  return {
    ...packet,
    // Deep clone data to avoid mutations
    data: JSON.parse(JSON.stringify(packet.data)),
  };
}
