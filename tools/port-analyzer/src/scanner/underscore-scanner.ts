/**
 * Underscore argument detection for the port-analyzer
 *
 * FIXES APPLIED:
 * - Check function body context before flagging underscore params
 * - Skip if body is empty (intentional trait stub)
 * - Skip if body is unimplemented!("explanation")
 * - Skip if param is actually used in body
 * - Skip if the function's doc comment already documents the param as
 *   intentionally unused (same DEFAULT_DOC_PATTERNS/hasDocCommentPattern
 *   convention the stub-scanner uses) - otherwise every properly-documented
 *   "parameter intentionally unused, matches Java: ..." default trait method
 *   gets flagged anyway, which is a false positive the docs already resolve.
 */

import { DEFAULT_DOC_PATTERNS } from "../config.js";
import type { ActionableComment } from "../types.js";
import {
  extractFunctionBody,
  hasDocCommentPattern,
  isIntentionallyEmptyBody,
  isIntentionalUnimplemented,
  isParamUsedInBody,
} from "../utils/rust-parser.js";

/**
 * Find underscore-prefixed parameters that may indicate missing port logic
 *
 * Only flags parameters where:
 * 1. The function body is NOT empty (intentional trait stub)
 * 2. The function body is NOT just unimplemented!("explanation")
 * 3. The parameter is NOT used in the body (even without underscore)
 */
export function findUnderscoreArgs(
  content: string,
  filePath: string
): ActionableComment[] {
  const actionable: ActionableComment[] = [];
  const lines = content.split("\n");

  // Track if we're inside a #[cfg(test)] block
  let testModuleDepth = 0;

  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    const lineNum = i + 1;

    // Track entering #[cfg(test)] modules
    if (line.includes("#[cfg(test)]")) {
      testModuleDepth++;
    }

    // Track exiting test modules (simplified brace tracking)
    if (testModuleDepth > 0 && line.match(/^}\s*$/)) {
      testModuleDepth--;
    }

    // Skip functions inside test modules
    if (testModuleDepth > 0) {
      i++;
      continue;
    }

    // Look for function definitions with underscore-prefixed parameters
    const fnMatch = line.match(/fn\s+(\w+)/);
    if (fnMatch) {
      // Match underscore-prefixed params: must have word boundary before underscore
      // This prevents matching snake_case names like "java_id"
      const underscoreParams = line.match(/\b_(\w+)\s*:/g);
      if (underscoreParams) {
        // Extract the function body
        const { body, endLine } = extractFunctionBody(lines, i);

        // Skip if body is intentionally empty/trivial
        if (isIntentionallyEmptyBody(body)) {
          i = endLine;
          continue;
        }

        // Skip if body is just unimplemented!/todo! with explanation
        if (isIntentionalUnimplemented(body)) {
          i = endLine;
          continue;
        }

        // Skip if the doc comment directly above the function already explains
        // the unused parameter(s) are intentional (e.g. "parameter intentionally
        // unused ... matches Java: ...").
        if (hasDocCommentPattern(lines, i, DEFAULT_DOC_PATTERNS)) {
          i = endLine;
          continue;
        }

        // Check each underscore param
        for (const param of underscoreParams) {
          const paramName = param.replace(/\s*:$/, "").trim();
          const bareParamName = paramName.substring(1); // Remove leading underscore

          // Skip if the param is actually used in the body (passed to another fn)
          if (isParamUsedInBody(bareParamName, body)) {
            continue;
          }

          // Only flag if body has substantial content
          const trimmedBody = body.trim();
          if (trimmedBody.length < 5) {
            continue;
          }

          actionable.push({
            file: filePath,
            line: lineNum,
            type: "line",
            content: `Unused parameter ${paramName} in function ${fnMatch[1]} - may indicate missing port`,
            category: "underscore_arg",
            severity: "medium",
          });
        }

        i = endLine;
        continue;
      }
    }
    i++;
  }

  return actionable;
}
