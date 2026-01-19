/**
 * Missing header detection for the port-analyzer
 */

import { basename, relative } from "path";
import type { MissingHeader } from "../types.js";

/**
 * Check if a file has a "Ported from:" header
 *
 * @param content - File content
 * @param filePath - Full file path
 * @param geyseritePath - Root path of geyserite
 * @returns MissingHeader if header is missing, null otherwise
 */
export function checkForPortedHeader(
  content: string,
  filePath: string,
  geyseritePath: string
): MissingHeader | null {
  // Only check geyserite-core files (the main port)
  const relPath = relative(geyseritePath, filePath);
  if (!relPath.startsWith("crates/geyserite-core/")) {
    return null;
  }

  // Skip mod.rs files - they're just module declarations
  if (basename(filePath) === "mod.rs" || basename(filePath) === "lib.rs") {
    return null;
  }

  // Check for "Ported from:" in the first 30 lines
  const lines = content.split("\n").slice(0, 30);
  const hasPortedFrom = lines.some((line) => /ported\s+from:/i.test(line));

  if (!hasPortedFrom) {
    return {
      file: filePath,
      reason: "Missing 'Ported from:' header - cannot trace back to Java source",
    };
  }

  return null;
}
