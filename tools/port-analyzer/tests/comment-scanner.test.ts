/**
 * Tests for comment-scanner module
 */

import { describe, test, expect } from "bun:test";
import { extractComments, classifyComment, findActionableComments } from "../src/scanner/comment-scanner.js";

describe("extractComments", () => {
  test("extracts line comments", () => {
    const content = `
let x = 1; // This is a comment
let y = 2;
    `;
    const comments = extractComments(content, "test.rs");
    expect(comments.length).toBe(1);
    expect(comments[0].content).toBe("This is a comment");
    expect(comments[0].type).toBe("line");
  });

  test("extracts doc comments", () => {
    const content = `
/// This is a doc comment
fn foo() {}
    `;
    const comments = extractComments(content, "test.rs");
    expect(comments.length).toBe(1);
    expect(comments[0].content).toBe("This is a doc comment");
    expect(comments[0].type).toBe("doc");
  });

  test("extracts module doc comments", () => {
    const content = `
//! This is a module doc
fn foo() {}
    `;
    const comments = extractComments(content, "test.rs");
    expect(comments.length).toBe(1);
    expect(comments[0].content).toBe("This is a module doc");
    expect(comments[0].type).toBe("doc");
  });

  test("extracts block comments", () => {
    const content = `
/* This is a
   block comment */
fn foo() {}
    `;
    const comments = extractComments(content, "test.rs");
    expect(comments.length).toBe(1);
    expect(comments[0].content).toContain("block comment");
    expect(comments[0].type).toBe("block");
  });

  test("extracts doc block comments", () => {
    const content = `
/** This is a doc block */
fn foo() {}
    `;
    const comments = extractComments(content, "test.rs");
    expect(comments.length).toBe(1);
    expect(comments[0].content).toBe("This is a doc block");
    expect(comments[0].type).toBe("doc-block");
  });

  test("ignores comments inside strings", () => {
    const content = `
let s = "// not a comment";
let t = '// also not a comment';
// this is a real comment
    `;
    const comments = extractComments(content, "test.rs");
    expect(comments.length).toBe(1);
    expect(comments[0].content).toBe("this is a real comment");
  });
});

describe("classifyComment", () => {
  test("classifies TODO as high severity", () => {
    const comment = {
      file: "test.rs",
      line: 1,
      type: "line" as const,
      content: "TODO: implement this",
    };
    const result = classifyComment(comment);
    expect(result).not.toBeNull();
    expect(result!.category).toBe("todo");
    expect(result!.severity).toBe("high");
  });

  test("classifies FIXME as high severity", () => {
    const comment = {
      file: "test.rs",
      line: 1,
      type: "line" as const,
      content: "FIXME: broken code",
    };
    const result = classifyComment(comment);
    expect(result).not.toBeNull();
    expect(result!.category).toBe("todo");
    expect(result!.severity).toBe("high");
  });

  test("classifies 'for now we' as high severity placeholder", () => {
    const comment = {
      file: "test.rs",
      line: 1,
      type: "line" as const,
      content: "For now, we just return None",
    };
    const result = classifyComment(comment);
    expect(result).not.toBeNull();
    expect(result!.category).toBe("placeholder");
    expect(result!.severity).toBe("high");
  });

  test("classifies 'skip for now' as medium severity", () => {
    const comment = {
      file: "test.rs",
      line: 1,
      type: "line" as const,
      content: "skip for now until we have proper support",
    };
    const result = classifyComment(comment);
    expect(result).not.toBeNull();
    expect(result!.category).toBe("skip");
    expect(result!.severity).toBe("medium");
  });

  test("does NOT classify skip_clientbound docs as actionable", () => {
    const comment = {
      file: "test.rs",
      line: 1,
      type: "doc" as const,
      content: "Use skip_clientbound() to maintain correct packet ID ordering when skipping",
    };
    const result = classifyComment(comment);
    // Should be null because it matches an exclusion pattern
    expect(result).toBeNull();
  });

  test("does NOT classify 'should be skipped' docs as actionable", () => {
    const comment = {
      file: "test.rs",
      line: 1,
      type: "doc" as const,
      content: "Whether this field should be skipped during serialization",
    };
    const result = classifyComment(comment);
    expect(result).toBeNull();
  });

  test("classifies NOTE as low severity", () => {
    const comment = {
      file: "test.rs",
      line: 1,
      type: "line" as const,
      content: "NOTE: this is important",
    };
    const result = classifyComment(comment);
    expect(result).not.toBeNull();
    expect(result!.category).toBe("todo");
    expect(result!.severity).toBe("low");
  });

  test("returns null for non-actionable comments", () => {
    const comment = {
      file: "test.rs",
      line: 1,
      type: "line" as const,
      content: "This is just a regular comment",
    };
    const result = classifyComment(comment);
    expect(result).toBeNull();
  });
});

describe("findActionableComments", () => {
  test("finds all actionable comments in content", () => {
    const content = `
// TODO: implement this
fn foo() {
    // NOTE: important
    let x = 1;
}
// FIXME: broken
    `;
    const actionable = findActionableComments(content, "test.rs");
    expect(actionable.length).toBe(3);
    expect(actionable.filter((a) => a.severity === "high").length).toBe(2);
    expect(actionable.filter((a) => a.severity === "low").length).toBe(1);
  });

  test("excludes skip function docs", () => {
    const content = `
/// Use skip_clientbound() to skip packet IDs
fn skip_clientbound(count: u32) {}

// skip for now - real issue
fn broken() {}
    `;
    const actionable = findActionableComments(content, "test.rs");
    // Only the "skip for now" comment should be flagged
    expect(actionable.length).toBe(1);
    expect(actionable[0].content).toContain("skip for now");
  });
});
