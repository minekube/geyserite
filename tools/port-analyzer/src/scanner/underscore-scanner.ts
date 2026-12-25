/**
 * Finds parameters that a function ignores although it does something, which can mean that a part
 * of the Java method is missing
 *
 * Every finding is reported. It has the severity "low" if the reason is known: the signature comes
 * from a trait, the function is used as a value of a type with this signature, or the comments of
 * the function say what Java does.
 */

import { EXPLAINED_BY_JAVA } from "../config.js";
import type { ActionableComment } from "../types.js";
import { readFunctions } from "../utils/rust-parser.js";
import { constantBody } from "./stub-scanner.js";

/** `functionValues` are the names of the functions that any file uses as a value */
export function findUnderscoreArgs(
  content: string,
  filePath: string,
  functionValues: ReadonlySet<string> = new Set()
): ActionableComment[] {
  const actionable: ActionableComment[] = [];
  for (const { name, line, signature, body, comments, owner, isTest } of readFunctions(content)) {
    // Bodies that do nothing are findings of the stub scanner
    if (isTest || constantBody(body)) continue;
    const isExplained = owner === "trait" || owner === "trait-impl" || functionValues.has(name)
      || EXPLAINED_BY_JAVA.test(comments);
    for (const [, param] of signature.matchAll(/[(,]\s*(_\w+)\s*(?=[:,)])/g)) {
      if (new RegExp(`\\b${param}\\b`).test(body)) continue;
      actionable.push({
        file: filePath,
        line,
        type: "line",
        content: `Unused parameter ${param} in function ${name} - may indicate missing port`,
        category: "underscore_arg",
        severity: isExplained ? "low" : "medium",
      });
    }
  }
  return actionable;
}
