/**
 * Stub function detection for the port-analyzer
 *
 * FIXES APPLIED:
 * - "not needed for client" and similar messages in unimplemented! are LOW severity
 * - Added is_human_readable to SKIP_FUNCTION_NAMES
 * - Skip trait method signatures (declarations without bodies ending with `;`)
 * - Skip serialize/deserialize functions that have meaningful statements before Ok(())
 */

import type { StubFunction } from "../types.js";
import {
  STUB_RETURN_PATTERNS,
  SKIP_FUNCTION_NAMES,
  SKIP_FILE_PATTERNS,
  INTENTIONAL_UNIMPLEMENTED_PATTERNS,
  DEFAULT_DOC_PATTERNS,
  LEGITIMATE_NONE_TYPE_PATTERNS,
  INTENTIONAL_EMPTY_BODY_PATTERNS,
  LEGACY_CRATE_PATTERNS,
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
 * Patterns that indicate meaningful statements in function body
 * (side effects like writes, method calls on mutable refs, etc.)
 */
const MEANINGFUL_STATEMENT_PATTERNS: RegExp[] = [
  // Buffer writes (serialization)
  /\bbuf\.write_/,
  /\bbuf\.put_/,
  /\bbuf\.extend/,
  // Method calls that likely have side effects
  /\.serialize\s*\(/,
  /\.write\s*\(/,
  /\.send\s*\(/,
  /\.push\s*\(/,
  /\.insert\s*\(/,
  /\.set\s*\(/,
  /\.emit\s*\(/,
  /\.log\s*\(/,
  /\.trace\s*\(/,
  /\.debug\s*\(/,
  /\.info\s*\(/,
  /\.warn\s*\(/,
  /\.error\s*\(/,
  // Variable bindings with complex initialization (likely reading/processing)
  /let\s+\w+\s*=\s*[^;]+\?/,  // let x = something?; (error handling)
];

/**
 * Check if a function body has meaningful statements before the return
 *
 * This helps distinguish between:
 * - Stub: `fn serialize(&self, buf: &mut BytesMut, _version: i32) -> Result<(), ProtocolError> { Ok(()) }`
 * - Real: `fn serialize(&self, buf: &mut BytesMut, _version: i32) -> Result<(), ProtocolError> { buf.write_var_int(self.x); Ok(()) }`
 */
function bodyHasMeaningfulStatements(body: string, returnExpr: string): boolean {
  // Remove the return expression from the body
  const bodyWithoutReturn = body.replace(returnExpr, "").trim();

  // If there's nothing left, it's a stub
  if (bodyWithoutReturn.length === 0) {
    return false;
  }

  // Check if any meaningful patterns are present
  for (const pattern of MEANINGFUL_STATEMENT_PATTERNS) {
    if (pattern.test(bodyWithoutReturn)) {
      return true;
    }
  }

  // Check if there are any lines ending with semicolons (statements)
  // that aren't just comments
  const lines = bodyWithoutReturn.split("\n");
  for (const line of lines) {
    const trimmed = line.trim();
    // Skip empty lines and comments
    if (trimmed.length === 0 || trimmed.startsWith("//")) {
      continue;
    }
    // If there's a statement (ends with ;), it's meaningful
    if (trimmed.endsWith(";") && !trimmed.startsWith("//")) {
      return true;
    }
  }

  return false;
}

/**
 * Check if a function body indicates an intentional empty implementation
 * (e.g., packets with no data fields)
 */
function isIntentionalEmptyBody(body: string): boolean {
  for (const pattern of INTENTIONAL_EMPTY_BODY_PATTERNS) {
    if (pattern.test(body)) {
      return true;
    }
  }
  return false;
}

/**
 * Find stub functions in Rust source content
 */
export function findStubFunctions(content: string, filePath: string): StubFunction[] {
  const stubs: StubFunction[] = [];

  // Skip legacy crates entirely - they have many intentional stubs
  if (LEGACY_CRATE_PATTERNS.some((p) => p.test(filePath))) {
    return [];
  }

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

      // FIX: Skip if body contains comments indicating intentional empty implementation
      // (e.g., "Empty packet - no data to serialize")
      if (isIntentionalEmptyBody(trimmedBody)) {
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
          // Any unimplemented!/todo! WITH a message is LOW severity
          // (developer thought about it and documented why)
          let stubSeverity: "high" | "medium" | "low" = "high";
          if (macroExpr) {
            // Check if macro has ANY non-empty message (not just "(no message)" or empty quotes)
            const messageMatch = macroExpr.match(/"([^"]*)"/);
            const hasMessage = messageMatch && messageMatch[1].trim().length > 0;

            if (hasMessage) {
              // Has a message = developer documented it = LOW severity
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
        // FIX: Check if body has meaningful statements before the return
        // If there are statements with side effects, this is not a stub
        const hasMeaningfulStatements = bodyHasMeaningfulStatements(trimmedBody, returnExpr);
        if (hasMeaningfulStatements) {
          i = endLine;
          continue;
        }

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
