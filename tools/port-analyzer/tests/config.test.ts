/**
 * Tests for config patterns
 */

import { describe, test, expect } from "bun:test";
import {
  ACTIONABLE_PATTERNS,
  SKIP_COMMENT_EXCLUSIONS,
  INTENTIONAL_UNIMPLEMENTED_PATTERNS,
  SKIP_FUNCTION_NAMES,
} from "../src/config.js";

describe("ACTIONABLE_PATTERNS", () => {
  test("includes TODO pattern", () => {
    const todoPattern = ACTIONABLE_PATTERNS.find(
      (p) => p.category === "todo" && p.severity === "high" && /todo/i.test(p.pattern.source)
    );
    expect(todoPattern).toBeDefined();
    expect(todoPattern!.pattern.test("TODO: implement this")).toBe(true);
  });

  test("includes FIXME pattern", () => {
    const fixmePattern = ACTIONABLE_PATTERNS.find(
      (p) => p.category === "todo" && /fixme/i.test(p.pattern.source)
    );
    expect(fixmePattern).toBeDefined();
    expect(fixmePattern!.pattern.test("FIXME: broken")).toBe(true);
  });

  test("skip patterns are specific enough", () => {
    const skipPatterns = ACTIONABLE_PATTERNS.filter((p) => p.category === "skip");

    // "skip for now" should match
    const skipForNow = skipPatterns.find((p) => p.pattern.test("skip for now"));
    expect(skipForNow).toBeDefined();

    // Generic "skip" in documentation should NOT match
    const docSkip = "Use this to skip packet IDs";
    const matches = skipPatterns.some((p) => p.pattern.test(docSkip));
    expect(matches).toBe(false);
  });
});

describe("SKIP_COMMENT_EXCLUSIONS", () => {
  test("excludes skip_clientbound function docs", () => {
    const comment = "Use skip_clientbound() to maintain ordering";
    const isExcluded = SKIP_COMMENT_EXCLUSIONS.some((p) => p.test(comment));
    expect(isExcluded).toBe(true);
  });

  test("excludes 'should be skipped' docs", () => {
    const comment = "Whether this field should be skipped";
    const isExcluded = SKIP_COMMENT_EXCLUSIONS.some((p) => p.test(comment));
    expect(isExcluded).toBe(true);
  });

  test("excludes fn skip_ definitions", () => {
    const comment = "fn skip_packet_id()";
    const isExcluded = SKIP_COMMENT_EXCLUSIONS.some((p) => p.test(comment));
    expect(isExcluded).toBe(true);
  });

  test("does NOT exclude real skip issues", () => {
    const comment = "skip for now until we fix the bug";
    const isExcluded = SKIP_COMMENT_EXCLUSIONS.some((p) => p.test(comment));
    expect(isExcluded).toBe(false);
  });
});

describe("INTENTIONAL_UNIMPLEMENTED_PATTERNS", () => {
  test("matches 'not needed for client'", () => {
    const msg = "serialize not needed for client";
    const isIntentional = INTENTIONAL_UNIMPLEMENTED_PATTERNS.some((p) => p.test(msg));
    expect(isIntentional).toBe(true);
  });

  test("matches 'intentionally not implemented'", () => {
    const msg = "intentionally not implemented";
    const isIntentional = INTENTIONAL_UNIMPLEMENTED_PATTERNS.some((p) => p.test(msg));
    expect(isIntentional).toBe(true);
  });

  test("matches 'by design'", () => {
    const msg = "not supported by design";
    const isIntentional = INTENTIONAL_UNIMPLEMENTED_PATTERNS.some((p) => p.test(msg));
    expect(isIntentional).toBe(true);
  });

  test("does NOT match generic unimplemented", () => {
    const msg = "todo: implement later";
    const isIntentional = INTENTIONAL_UNIMPLEMENTED_PATTERNS.some((p) => p.test(msg));
    expect(isIntentional).toBe(false);
  });
});

describe("SKIP_FUNCTION_NAMES", () => {
  test("includes serde methods", () => {
    expect(SKIP_FUNCTION_NAMES.has("serialize_element")).toBe(true);
    expect(SKIP_FUNCTION_NAMES.has("next_key")).toBe(true);
    expect(SKIP_FUNCTION_NAMES.has("is_human_readable")).toBe(true);
  });

  test("includes common trait methods", () => {
    expect(SKIP_FUNCTION_NAMES.has("fmt")).toBe(true);
    expect(SKIP_FUNCTION_NAMES.has("clone")).toBe(true);
    expect(SKIP_FUNCTION_NAMES.has("from")).toBe(true);
    expect(SKIP_FUNCTION_NAMES.has("into")).toBe(true);
  });

  test("includes factory methods", () => {
    expect(SKIP_FUNCTION_NAMES.has("empty")).toBe(true);
    expect(SKIP_FUNCTION_NAMES.has("none")).toBe(true);
  });
});
