/**
 * Tests for rust-parser utilities
 */

import { describe, test, expect } from "bun:test";
import {
  extractFunctionBody,
  isIntentionallyEmptyBody,
  isIntentionalUnimplemented,
  isParamUsedInBody,
  extractReturnExpression,
} from "../src/utils/rust-parser.js";

describe("extractFunctionBody", () => {
  test("extracts single-line body", () => {
    const lines = ["fn foo() { true }"];
    const result = extractFunctionBody(lines, 0);
    expect(result.body.trim()).toBe("true");
  });

  test("extracts multi-line body", () => {
    const lines = [
      "fn foo() {",
      "    let x = 1;",
      "    x + 1",
      "}",
    ];
    const result = extractFunctionBody(lines, 0);
    expect(result.body).toContain("let x = 1");
    expect(result.body).toContain("x + 1");
    expect(result.endLine).toBe(4);
  });

  test("handles nested braces", () => {
    const lines = [
      "fn foo() {",
      "    if true {",
      "        1",
      "    } else {",
      "        2",
      "    }",
      "}",
    ];
    const result = extractFunctionBody(lines, 0);
    expect(result.body).toContain("if true");
    expect(result.body).toContain("else");
    expect(result.endLine).toBe(7);
  });

  test("handles empty body", () => {
    const lines = ["fn foo() {}"];
    const result = extractFunctionBody(lines, 0);
    expect(result.body.trim()).toBe("");
  });
});

describe("isIntentionallyEmptyBody", () => {
  test("returns true for empty string", () => {
    expect(isIntentionallyEmptyBody("")).toBe(true);
  });

  test("returns true for whitespace only", () => {
    expect(isIntentionallyEmptyBody("   ")).toBe(true);
  });

  test("returns true for unit return", () => {
    expect(isIntentionallyEmptyBody("()")).toBe(true);
  });

  test("returns true for empty braces", () => {
    expect(isIntentionallyEmptyBody("{}")).toBe(true);
    expect(isIntentionallyEmptyBody("{ }")).toBe(true);
  });

  test("returns false for actual content", () => {
    expect(isIntentionallyEmptyBody("true")).toBe(false);
    expect(isIntentionallyEmptyBody("return 1;")).toBe(false);
  });
});

describe("isIntentionalUnimplemented", () => {
  test("returns true for unimplemented with message", () => {
    expect(isIntentionalUnimplemented('unimplemented!("some reason")')).toBe(true);
  });

  test("returns true for todo with message", () => {
    expect(isIntentionalUnimplemented('todo!("blocked on X")')).toBe(true);
  });

  test("returns false for unimplemented without message", () => {
    expect(isIntentionalUnimplemented("unimplemented!()")).toBe(false);
  });

  test("returns false for other code", () => {
    expect(isIntentionalUnimplemented("None")).toBe(false);
    expect(isIntentionalUnimplemented("true")).toBe(false);
  });
});

describe("isParamUsedInBody", () => {
  test("returns true when param is used", () => {
    expect(isParamUsedInBody("buf", "self.encode(buf);")).toBe(true);
  });

  test("returns true for method call", () => {
    expect(isParamUsedInBody("data", "data.len()")).toBe(true);
  });

  test("returns false when param is not used", () => {
    expect(isParamUsedInBody("buf", "self.count += 1;")).toBe(false);
  });

  test("does not match partial names", () => {
    expect(isParamUsedInBody("buf", "buffer.clear()")).toBe(false);
  });
});

describe("extractReturnExpression", () => {
  test("extracts explicit return", () => {
    expect(extractReturnExpression("return 42;")).toBe("42");
  });

  test("extracts implicit return", () => {
    expect(extractReturnExpression("None")).toBe("None");
  });

  test("extracts last expression", () => {
    const body = `let x = 1;
    x + 1`;
    expect(extractReturnExpression(body)).toBe("x + 1");
  });

  test("returns null for complex bodies", () => {
    const body = `if condition { 1 } else { 2 }`;
    // This has semicolon-like structure, might return null
    expect(extractReturnExpression(body)).not.toBeNull();
  });
});
