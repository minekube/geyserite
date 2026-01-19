/**
 * Macro detection for unimplemented!, todo!, panic! calls
 */

import type { MacroCall } from "../types.js";
import { MACRO_PATTERNS } from "../config.js";

/**
 * Find macro calls (unimplemented!, todo!, panic!) in Rust source content
 */
export function findMacroCalls(content: string, filePath: string): MacroCall[] {
  const macroCalls: MacroCall[] = [];
  const lines = content.split("\n");

  // Track if we're inside a #[cfg(test)] block
  let testModuleDepth = 0;

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const lineNum = i + 1;

    // Track entering/exiting #[cfg(test)] modules
    if (line.includes("#[cfg(test)]")) {
      testModuleDepth++;
    }
    if (testModuleDepth > 0 && line.match(/^}\s*$/)) {
      testModuleDepth--;
    }

    // Skip macros inside test modules
    if (testModuleDepth > 0) {
      continue;
    }

    for (const { pattern, macro } of MACRO_PATTERNS) {
      const match = line.match(pattern);
      if (match) {
        macroCalls.push({
          file: filePath,
          line: lineNum,
          macro,
          message: match[1] || "(no message)",
        });
      }
    }
  }

  return macroCalls;
}

/**
 * Calculate macro statistics
 */
export function calculateMacroStats(macroCalls: MacroCall[]): {
  total: number;
  unimplemented: number;
  todo: number;
  panic: number;
} {
  return {
    total: macroCalls.length,
    unimplemented: macroCalls.filter((m) => m.macro === "unimplemented").length,
    todo: macroCalls.filter((m) => m.macro === "todo").length,
    panic: macroCalls.filter((m) => m.macro === "panic").length,
  };
}
