/**
 * Tests for config patterns
 */

import { describe, test, expect } from "bun:test";
import { ACTIONABLE_PATTERNS } from "../src/config.js";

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

  test("only temporary code is actionable", () => {
    const matches = (comment: string) => ACTIONABLE_PATTERNS.some((p) => p.pattern.test(comment));
    expect(matches("Temporary until the registry exists")).toBe(true);
    expect(matches("This is a temporary workaround")).toBe(true);
    expect(matches("An assisted check reaches a different temporary endpoint each time")).toBe(false);
  });
});
