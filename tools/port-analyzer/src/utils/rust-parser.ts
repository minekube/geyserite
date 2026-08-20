/**
 * Rust code parsing utilities for the port-analyzer
 */

import type { FunctionBodyResult } from "../types.js";

/**
 * Extract a function's body from the code
 *
 * @param lines - Array of source code lines
 * @param startLine - Index of the line containing the function definition
 * @returns The function body and the line number where it ends
 */
export function extractFunctionBody(lines: string[], startLine: number): FunctionBodyResult {
  // Find opening brace
  let braceLineIdx = startLine;
  while (braceLineIdx < lines.length && !lines[braceLineIdx].includes("{")) {
    braceLineIdx++;
  }

  if (braceLineIdx >= lines.length) {
    return { body: "", endLine: startLine + 1 };
  }

  const braceLine = lines[braceLineIdx];
  const bracePos = braceLine.indexOf("{");

  // Check for single-line function: fn foo() { body }
  const closeBraceOnSameLine = braceLine.lastIndexOf("}");
  if (closeBraceOnSameLine > bracePos) {
    // Extract content between braces
    const body = braceLine.substring(bracePos + 1, closeBraceOnSameLine).trim();
    return { body, endLine: braceLineIdx + 1 };
  }

  let bodyContent = "";
  let braceCount = 1;

  // Get content after opening brace on same line
  const afterBrace = braceLine.substring(bracePos + 1);
  bodyContent = afterBrace;
  braceCount += (afterBrace.match(/\{/g) || []).length - (afterBrace.match(/\}/g) || []).length;

  let k = braceLineIdx + 1;
  while (k < lines.length && braceCount > 0) {
    const bodyLine = lines[k];
    const openBraces = (bodyLine.match(/\{/g) || []).length;
    const closeBraces = (bodyLine.match(/\}/g) || []).length;
    braceCount += openBraces - closeBraces;

    if (braceCount > 0) {
      bodyContent += "\n" + bodyLine;
    } else {
      // This line contains the final closing brace
      const closeBraceIdx = bodyLine.lastIndexOf("}");
      if (closeBraceIdx > 0) {
        bodyContent += "\n" + bodyLine.substring(0, closeBraceIdx);
      }
    }
    k++;
  }

  return { body: bodyContent.trim(), endLine: k };
}

/**
 * Check if a function body is intentionally empty
 *
 * Returns true for:
 * - Empty body: {}
 * - Unit return: ()
 * - Just whitespace
 */
export function isIntentionallyEmptyBody(body: string): boolean {
  const trimmed = body.trim();
  return trimmed === "" || trimmed === "()" || trimmed === "{ }" || trimmed === "{}";
}

/**
 * Check if a function body is an intentional unimplemented with explanation
 *
 * Returns true for:
 * - unimplemented!("some explanation")
 * - todo!("some explanation")
 */
export function isIntentionalUnimplemented(body: string): boolean {
  const trimmed = body.trim();
  return /^(unimplemented!|todo!)\s*\(\s*"[^"]+"\s*\)\s*;?\s*$/.test(trimmed);
}

/**
 * Check if a parameter name is used in the function body
 *
 * @param paramName - The parameter name without leading underscore
 * @param body - The function body
 */
export function isParamUsedInBody(paramName: string, body: string): boolean {
  // Check if the param name (without underscore) appears in the body
  // Use word boundary to avoid false matches
  const regex = new RegExp(`\\b${escapeRegExp(paramName)}\\b`, "g");
  return regex.test(body);
}

/**
 * Escape special regex characters
 */
function escapeRegExp(string: string): string {
  return string.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/**
 * Find the impl block type for a function
 *
 * Looks backwards from the function to find the impl block
 * and returns the type being implemented for.
 */
export function findImplBlockType(lines: string[], fnLineIndex: number): string | null {
  for (let j = fnLineIndex - 1; j >= Math.max(0, fnLineIndex - 30); j--) {
    const prevLine = lines[j];
    const implMatch = prevLine.match(/impl\s+(?:\w+\s+for\s+)?(\w+)/);
    if (implMatch) {
      return implMatch[1];
    }
    // Stop if we hit another fn definition
    if (prevLine.match(/^\s*(pub\s+)?(async\s+)?fn\s+\w+/)) {
      break;
    }
  }
  return null;
}

/**
 * Check if preceding lines contain doc comments with specific patterns.
 *
 * Scans the full contiguous doc-comment block directly above the function (walking
 * upward through `///`/`//!` lines, blank lines, and attributes like `#[...]` until
 * hitting a non-comment/non-attribute/non-blank line), not just a fixed lookback
 * window. A fixed small window (previously 5 lines) produces false positives on
 * legitimately long, well-cited doc comments - common in this codebase's
 * "Ported from: Java's X.method(), which does Y" style documentation - where the
 * recognized phrase (e.g. "matches Java") sits further up the block than a short
 * window would reach.
 */
export function hasDocCommentPattern(lines: string[], fnLineIndex: number, patterns: RegExp[]): boolean {
  let j = fnLineIndex - 1;
  while (j >= 0) {
    const prevLine = lines[j];
    const trimmed = prevLine.trim();

    if (trimmed.length === 0 || trimmed.startsWith("#[") || trimmed.startsWith("#![")) {
      // Blank line or attribute (e.g. #[allow(...)]) - keep walking up through the block.
      j--;
      continue;
    }

    if (trimmed.startsWith("///") || trimmed.startsWith("//!")) {
      const docLower = prevLine.toLowerCase();
      for (const pattern of patterns) {
        if (pattern.test(docLower)) {
          return true;
        }
      }
      j--;
      continue;
    }

    // Hit a non-comment, non-attribute, non-blank line - the doc block ends here.
    break;
  }
  return false;
}

/**
 * Extract the return expression from a simple function body
 */
export function extractReturnExpression(body: string): string | null {
  const trimmed = body.trim();

  // Check for explicit return
  const returnMatch = trimmed.match(/return\s+([^;]+)\s*;?\s*$/);
  if (returnMatch) {
    return returnMatch[1].trim();
  }

  // Check for implicit return (last expression without semicolon)
  // Only if body is a single expression
  if (!trimmed.includes(";") && !trimmed.includes("\n")) {
    return trimmed;
  }

  // Last line might be an implicit return
  const lines = trimmed.split("\n");
  const lastLine = lines[lines.length - 1].trim();
  if (!lastLine.endsWith(";") && lastLine.length > 0) {
    return lastLine;
  }

  return null;
}

/**
 * Check if a line starts a function definition
 */
export function isFunctionDefinition(line: string): RegExpMatchArray | null {
  return line.match(/^\s*(pub\s+)?(async\s+)?fn\s+(\w+)\s*(?:<[^>]*>)?\s*\(/);
}

/**
 * Extract function signature (up to the opening brace)
 */
export function extractFunctionSignature(lines: string[], startLine: number): string {
  let signature = "";
  let i = startLine;

  while (i < lines.length) {
    const line = lines[i];
    signature += line;

    if (line.includes("{")) {
      // Include everything up to the opening brace
      const braceIdx = signature.indexOf("{");
      return signature.substring(0, braceIdx).trim();
    }

    signature += " ";
    i++;
  }

  return signature.trim();
}

/**
 * Check if a function definition is a trait method signature (declaration without body)
 *
 * Trait method signatures end with `;` after the return type or closing `)`,
 * without an opening brace `{`. They look like:
 *   fn method_name(&self) -> ReturnType;
 *   fn method_name(&mut self, arg: Type);
 *
 * Unlike actual function definitions which have:
 *   fn method_name(&self) -> ReturnType { body }
 *
 * @param lines - Array of source code lines
 * @param startLine - Index of the line containing the function definition
 * @returns true if this is a trait method signature (declaration without body)
 */
export function isTraitMethodSignature(lines: string[], startLine: number): boolean {
  // Scan from the function line to find either `{` (has body) or `;` (no body)
  // Account for multi-line signatures
  let parenDepth = 0;
  let angleDepth = 0;

  for (let i = startLine; i < Math.min(lines.length, startLine + 15); i++) {
    const line = lines[i];

    for (let j = 0; j < line.length; j++) {
      const char = line[j];
      const prevChar = j > 0 ? line[j - 1] : "";

      // Track parentheses for function params
      if (char === "(") parenDepth++;
      else if (char === ")") parenDepth--;

      // Track angle brackets for generics, but be careful with `->` arrow
      // `<` opens a generic, `>` closes BUT only if not part of `->`
      if (char === "<") {
        angleDepth++;
      } else if (char === ">" && prevChar !== "-") {
        // Only decrement if not part of `->` arrow
        if (angleDepth > 0) angleDepth--;
      }

      // Found opening brace at top level - this is a function with body
      if (char === "{" && parenDepth === 0 && angleDepth === 0) {
        return false;
      }

      // Found semicolon at top level - this is a trait method signature
      if (char === ";" && parenDepth === 0 && angleDepth === 0) {
        return true;
      }
    }
  }

  // If we didn't find either, assume it's not a trait signature
  return false;
}
