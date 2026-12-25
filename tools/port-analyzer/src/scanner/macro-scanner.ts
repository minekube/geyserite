/**
 * Finds `unimplemented!`, `todo!` and panics that say so
 */

import type { MacroCall } from "../types.js";
import { readMacroCalls } from "../utils/rust-parser.js";

export function findMacroCalls(content: string, filePath: string): MacroCall[] {
  const calls: MacroCall[] = [];
  for (const { macro, line, argument } of readMacroCalls(content)) {
    const message = /^"([\s\S]*?)"/.exec(argument)?.[1] || "(no message)";
    if (macro === "todo" || macro === "unimplemented" || (macro === "panic" && /not implemented|unimplemented/i.test(message))) {
      calls.push({ file: filePath, line, macro, message });
    }
  }
  return calls;
}
