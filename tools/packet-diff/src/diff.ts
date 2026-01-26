/**
 * Diff algorithm for packet timelines
 *
 * Compares two packet capture timelines and identifies:
 * - First divergence point
 * - Missing packets
 * - Extra packets
 * - Field-level differences
 */

import type { PacketEntry, DiffResult, Difference, PacketDiff } from "./types.js";
import { normalizeTimeline, type NormalizationConfig, DEFAULT_NORMALIZATION } from "./normalize.js";

/**
 * Compare two packet timelines
 */
export function compareTimelines(
  packets1: PacketEntry[],
  packets2: PacketEntry[],
  config: NormalizationConfig = DEFAULT_NORMALIZATION
): DiffResult {
  // Normalize both timelines
  const normalized1 = normalizeTimeline(packets1, config);
  const normalized2 = normalizeTimeline(packets2, config);

  const differences: Difference[] = [];
  let divergenceIndex: number | null = null;
  let matchingPackets = 0;

  // Compare packet by packet
  const maxLength = Math.max(normalized1.length, normalized2.length);

  for (let i = 0; i < maxLength; i++) {
    const p1 = normalized1[i];
    const p2 = normalized2[i];

    if (!p1) {
      // File 2 has extra packet
      differences.push({
        index: i,
        type: "extra",
        packet2: p2,
      });
      if (divergenceIndex === null) divergenceIndex = i;
    } else if (!p2) {
      // File 1 has extra packet
      differences.push({
        index: i,
        type: "missing",
        packet1: p1,
      });
      if (divergenceIndex === null) divergenceIndex = i;
    } else {
      // Both packets exist, compare them
      const packetDiff = comparePackets(p1, p2, i);
      if (packetDiff) {
        differences.push({
          index: i,
          type: "mismatch",
          packet1: p1,
          packet2: p2,
          fields: packetDiff.differences.map((d) => d.field),
        });
        if (divergenceIndex === null) divergenceIndex = i;
      } else {
        matchingPackets++;
      }
    }
  }

  const firstDivergence =
    divergenceIndex !== null && differences.length > 0
      ? createPacketDiff(
          normalized1[divergenceIndex],
          normalized2[divergenceIndex],
          divergenceIndex
        )
      : null;

  return {
    divergenceIndex,
    differences,
    summary: {
      totalPackets: {
        file1: normalized1.length,
        file2: normalized2.length,
      },
      matchingPackets,
      firstDivergence,
    },
  };
}

/**
 * Compare two packets and return differences
 */
function comparePackets(
  p1: PacketEntry,
  p2: PacketEntry,
  index: number
): PacketDiff | null {
  const diffs: { field: string; value1: any; value2: any }[] = [];

  // Compare basic fields
  if (p1.dir !== p2.dir) {
    diffs.push({ field: "direction", value1: p1.dir, value2: p2.dir });
  }
  if (p1.proto !== p2.proto) {
    diffs.push({ field: "protocol", value1: p1.proto, value2: p2.proto });
  }
  if (p1.id !== p2.id) {
    diffs.push({ field: "packet_id", value1: p1.id, value2: p2.id });
  }
  if (p1.name !== p2.name) {
    diffs.push({ field: "packet_name", value1: p1.name, value2: p2.name });
  }
  if (p1.state !== p2.state) {
    diffs.push({ field: "state", value1: p1.state, value2: p2.state });
  }
  if (p1.size !== p2.size) {
    diffs.push({ field: "size", value1: p1.size, value2: p2.size });
  }

  // Compare packet data (deep comparison)
  const dataDiffs = compareObjects(p1.data, p2.data, "data");
  diffs.push(...dataDiffs);

  return diffs.length > 0
    ? {
        index,
        packet1: p1,
        packet2: p2,
        differences: diffs,
      }
    : null;
}

/**
 * Deep compare two objects
 */
function compareObjects(
  obj1: any,
  obj2: any,
  path: string
): { field: string; value1: any; value2: any }[] {
  const diffs: { field: string; value1: any; value2: any }[] = [];

  const keys1 = Object.keys(obj1 || {});
  const keys2 = Object.keys(obj2 || {});
  const allKeys = new Set([...keys1, ...keys2]);

  for (const key of allKeys) {
    const val1 = obj1?.[key];
    const val2 = obj2?.[key];
    const fieldPath = `${path}.${key}`;

    if (val1 === undefined && val2 !== undefined) {
      diffs.push({ field: fieldPath, value1: undefined, value2: val2 });
    } else if (val1 !== undefined && val2 === undefined) {
      diffs.push({ field: fieldPath, value1: val1, value2: undefined });
    } else if (typeof val1 !== typeof val2) {
      diffs.push({ field: fieldPath, value1: val1, value2: val2 });
    } else if (typeof val1 === "object" && val1 !== null && val2 !== null) {
      // Recursive comparison for nested objects
      const nestedDiffs = compareObjects(val1, val2, fieldPath);
      diffs.push(...nestedDiffs);
    } else if (val1 !== val2) {
      diffs.push({ field: fieldPath, value1: val1, value2: val2 });
    }
  }

  return diffs;
}

/**
 * Create PacketDiff from two packets
 */
function createPacketDiff(
  p1: PacketEntry | undefined,
  p2: PacketEntry | undefined,
  index: number
): PacketDiff | null {
  if (!p1 || !p2) return null;

  const diff = comparePackets(p1, p2, index);
  return diff;
}
