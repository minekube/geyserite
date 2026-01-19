/**
 * Stub function detection for the port-analyzer
 *
 * FIXES APPLIED:
 * - "not needed for client" and similar messages in unimplemented! are LOW severity
 * - Added is_human_readable to SKIP_FUNCTION_NAMES
 * - Skip trait method signatures (declarations without bodies ending with `;`)
 */

import type { StubFunction } from "../types.js";
import {
  STUB_RETURN_PATTERNS,
  SKIP_FUNCTION_NAMES,
  SKIP_FILE_PATTERNS,
  INTENTIONAL_UNIMPLEMENTED_PATTERNS,
  DEFAULT_DOC_PATTERNS,
  LEGITIMATE_NONE_TYPE_PATTERNS,
} from "../config.js";
import {
  extractFunctionBody,
  findImplBlockType,
  hasDocCommentPattern,
  extractReturnExpression,
  isFunctionDefinition,
  extractFunctionSignature,
  isTraitMethodSignature,
} from "../utils/rust-parser.js";

/**
 * Find stub functions in Rust source content
 */
export function findStubFunctions(content: string, filePath: string): StubFunction[] {
  const stubs: StubFunction[] = [];
  const lines = content.split("\n");

  // Check if this is a serialization file (more lenient with Ok(()) returns)
  const isSerdeFile = SKIP_FILE_PATTERNS.some((p) => p.test(filePath));

  // Track if we're inside a #[cfg(test)] block
  let testModuleDepth = 0;

  let i = 0;
  while (i < lines.length) {
    const line = lines[i];

    // Track entering/exiting #[cfg(test)] modules
    if (line.includes("#[cfg(test)]")) {
      testModuleDepth++;
    }

    // Simple brace tracking for test module scope
    if (testModuleDepth > 0 && line.match(/^}\s*$/)) {
      testModuleDepth--;
    }

    // Skip functions inside test modules
    if (testModuleDepth > 0) {
      i++;
      continue;
    }

    // Look for function definitions
    const fnMatch = isFunctionDefinition(line);
    if (fnMatch) {
      const fnName = fnMatch[3];
      const fnStartLine = i + 1;

      // Skip trait method signatures (declarations without bodies ending with `;`)
      // These are not stubs - they're trait method declarations that implementors must implement
      if (isTraitMethodSignature(lines, i)) {
        i++;
        continue;
      }

      // Skip test functions and common non-stub patterns
      if (fnName.startsWith("test_") || fnName === "new" || fnName === "default") {
        i++;
        continue;
      }

      // Skip known trait method names that are typically valid minimal implementations
      if (SKIP_FUNCTION_NAMES.has(fnName)) {
        i++;
        continue;
      }

      // Check for doc comments indicating default/intentional behavior
      if (hasDocCommentPattern(lines, i, DEFAULT_DOC_PATTERNS)) {
        i++;
        continue;
      }

      // Check if this function is inside an impl block for a type that
      // legitimately returns None (e.g., ConsoleCommandSource)
      const implType = findImplBlockType(lines, i);
      if (implType) {
        const typeLower = implType.toLowerCase();
        const isLegitimateNone = LEGITIMATE_NONE_TYPE_PATTERNS.some((p) =>
          p.test(typeLower)
        );
        if (isLegitimateNone) {
          i++;
          continue;
        }
      }

      // Extract function body
      const { body, endLine } = extractFunctionBody(lines, i);
      const trimmedBody = body.trim();

      // Skip if body is too complex (likely real implementation)
      if (trimmedBody.split("\n").length > 5) {
        i = endLine;
        continue;
      }

      // Get function signature
      const signature = extractFunctionSignature(lines, i);

      // Check for empty body
      if (trimmedBody === "" || trimmedBody === "()" || trimmedBody === "{}") {
        stubs.push({
          file: filePath,
          line: fnStartLine,
          name: fnName,
          signature: signature.substring(0, Math.min(signature.length, 100)),
          stubType: "empty",
          returnExpr: null,
          severity: "high",
        });
        i = endLine;
        continue;
      }

      // Check for panic/unimplemented/todo in body
      if (/\b(panic!|unimplemented!|todo!)\s*\(/.test(trimmedBody)) {
        const nonCommentBody = trimmedBody
          .replace(/\/\/.*$/gm, "")
          .replace(/\/\*[\s\S]*?\*\//g, "");
        if (/^\s*(panic!|unimplemented!|todo!)\s*\(/.test(nonCommentBody)) {
          const macroMatch = trimmedBody.match(
            /(panic!|unimplemented!|todo!)\s*\([^)]*\)/
          );
          const macroExpr = macroMatch?.[0] || null;

          // Determine severity based on message content
          let stubSeverity: "high" | "medium" | "low" = "high";
          if (macroExpr) {
            // FIX: Check if message indicates intentional non-implementation
            const isIntentional = INTENTIONAL_UNIMPLEMENTED_PATTERNS.some((p) =>
              p.test(macroExpr)
            );
            if (isIntentional) {
              stubSeverity = "low";
            }
          }

          stubs.push({
            file: filePath,
            line: fnStartLine,
            name: fnName,
            signature: signature.substring(0, Math.min(signature.length, 100)),
            stubType: "panic_unimplemented",
            returnExpr: macroExpr,
            severity: stubSeverity,
          });
          i = endLine;
          continue;
        }
      }

      // Check for stub return patterns
      const returnExpr = extractReturnExpression(trimmedBody);
      if (returnExpr) {
        for (const { pattern, severity, desc } of STUB_RETURN_PATTERNS) {
          if (pattern.test(returnExpr)) {
            // Skip Ok(()) in serde files
            if (isSerdeFile && desc === "Ok(())") {
              break;
            }

            stubs.push({
              file: filePath,
              line: fnStartLine,
              name: fnName,
              signature: signature.substring(0, Math.min(signature.length, 100)),
              stubType: "default_return",
              returnExpr: desc,
              severity,
            });
            break;
          }
        }
      }

      i = endLine;
      continue;
    }

    i++;
  }

  return stubs;
}

/**
 * Calculate stub statistics
 */
export function calculateStubStats(stubs: StubFunction[]): {
  total: number;
  emptyBodies: number;
  defaultReturns: number;
  panicUnimplemented: number;
  singleLineTrivial: number;
  highSeverity: number;
  mediumSeverity: number;
  lowSeverity: number;
} {
  return {
    total: stubs.length,
    emptyBodies: stubs.filter((s) => s.stubType === "empty").length,
    defaultReturns: stubs.filter((s) => s.stubType === "default_return").length,
    panicUnimplemented: stubs.filter((s) => s.stubType === "panic_unimplemented")
      .length,
    singleLineTrivial: stubs.filter((s) => s.stubType === "single_line_trivial")
      .length,
    highSeverity: stubs.filter((s) => s.severity === "high").length,
    mediumSeverity: stubs.filter((s) => s.severity === "medium").length,
    lowSeverity: stubs.filter((s) => s.severity === "low").length,
  };
}
