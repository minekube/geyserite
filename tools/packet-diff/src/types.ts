/**
 * Types for packet capture timeline format
 */

export type Direction = "C→P" | "P→C" | "P→S" | "S→P";
export type Protocol = "Bedrock" | "Java";

export interface PacketData {
  size?: number;
  [key: string]: any;
}

export interface PacketEntry {
  ts: number;           // Timestamp in microseconds
  dir: Direction;       // Direction
  proto: Protocol;      // Protocol
  id: number;           // Packet ID
  name: string;         // Packet name
  state: string;        // Session state
  size: number;         // Size in bytes
  data: PacketData;     // Packet data
}

export interface PacketTimeline {
  packets: PacketEntry[];
  sessionId?: string;
  metadata?: {
    source: string;
    capturedAt: string;
  };
}

export interface NormalizationRule {
  field: string;
  rule: "relative" | "sequential" | "ignore";
}

export interface DiffResult {
  divergenceIndex: number | null;
  differences: Difference[];
  summary: {
    totalPackets: { file1: number; file2: number };
    matchingPackets: number;
    firstDivergence: PacketDiff | null;
  };
}

export interface Difference {
  index: number;
  type: "missing" | "extra" | "mismatch";
  packet1?: PacketEntry;
  packet2?: PacketEntry;
  fields?: string[];
}

export interface PacketDiff {
  index: number;
  packet1: PacketEntry;
  packet2: PacketEntry;
  differences: {
    field: string;
    value1: any;
    value2: any;
  }[];
}
