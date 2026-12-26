/**
 * Finds functions that do nothing, only return a constant or panic
 *
 * Every finding is reported. It has the severity "low" if the reason is known: it is the default
 * body of a trait method, like a method that subclasses override in Java, or the comments of the
 * function say what Java does, or another system has a function that does something, or it is the
 * `hash` of a type, which can be the same for all values. `todo!` and `unimplemented!` have no such reason.
 */

import type { StubFunction } from "../types.js";
import { EXPLAINED_BY_JAVA, PANIC_BODY, STUB_RETURN_PATTERNS, UNFINISHED_BODY } from "../config.js";
import { readFunctions } from "../utils/rust-parser.js";

type Constant = Pick<StubFunction, "stubType" | "returnExpr" | "severity">;

/** What the body consists of, or null if it does more than returning a constant */
export function constantBody(body: string): Constant | null {
  const expression = body.replace(/^return\b\s*/, "").replace(/;$/, "").trim();
  if (expression === "" || expression === "()") return { stubType: "empty", returnExpr: null, severity: "high" };
  if (PANIC_BODY.test(expression)) return { stubType: "panic_unimplemented", returnExpr: expression, severity: "high" };
  const match = STUB_RETURN_PATTERNS.find(({ pattern }) => pattern.test(expression));
  return match ? { stubType: "default_return", returnExpr: match.desc, severity: match.severity } : null;
}

export function findStubFunctions(content: string, filePath: string): StubFunction[] {
  const stubs: StubFunction[] = [];
  const functions = readFunctions(content);
  // What a system can't do is left out there on purpose, if others do it
  const doneForSome = new Set(functions.filter((it) => it.isForSome && !it.isTest && !constantBody(it.body)).map((it) => it.name));
  for (const { name, line, signature, body, comments, owner, isForSome, isTest } of functions) {
    const constant = isTest ? null : constantBody(body);
    if (!constant) continue;
    const isExplained = !UNFINISHED_BODY.test(constant.returnExpr ?? "") && (
      owner === "trait" || EXPLAINED_BY_JAVA.test(comments) || (isForSome && doneForSome.has(name)) || /^fn hash<\w+: (?:\w+::)*Hasher>/.test(signature)
    );
    stubs.push({
      file: filePath,
      line,
      name,
      signature: signature.slice(0, 100),
      ...constant,
      severity: isExplained ? "low" : constant.severity,
    });
  }
  return stubs;
}

export function calculateStubStats(stubs: StubFunction[]) {
  const count = (test: (stub: StubFunction) => boolean) => stubs.filter(test).length;
  return {
    total: stubs.length,
    emptyBodies: count((it) => it.stubType === "empty"),
    defaultReturns: count((it) => it.stubType === "default_return"),
    panicUnimplemented: count((it) => it.stubType === "panic_unimplemented"),
    highSeverity: count((it) => it.severity === "high"),
    mediumSeverity: count((it) => it.severity === "medium"),
    lowSeverity: count((it) => it.severity === "low"),
  };
}
