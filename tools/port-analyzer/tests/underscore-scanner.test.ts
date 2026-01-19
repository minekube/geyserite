/**
 * Tests for underscore-scanner module
 *
 * These tests verify the false positive fixes for underscore arguments.
 */

import { describe, test, expect } from "bun:test";
import { findUnderscoreArgs } from "../src/scanner/underscore-scanner.js";

describe("findUnderscoreArgs", () => {
  test("does NOT flag empty body functions (trait stubs)", () => {
    const content = `
impl MinecraftPacket for MyPacket {
    fn encode(&self, _buf: &mut BytesMut) {}
}
    `;
    const actionable = findUnderscoreArgs(content, "test.rs");
    expect(actionable.length).toBe(0);
  });

  test("does NOT flag unimplemented with explanation", () => {
    const content = `
impl MinecraftPacket for MyPacket {
    fn serialize(&self, _buf: &mut BytesMut) {
        unimplemented!("serialize not needed for client")
    }
}
    `;
    const actionable = findUnderscoreArgs(content, "test.rs");
    expect(actionable.length).toBe(0);
  });

  test("does NOT flag todo with explanation", () => {
    const content = `
fn process(&self, _data: Vec<u8>) {
    todo!("blocked on feature X")
}
    `;
    const actionable = findUnderscoreArgs(content, "test.rs");
    expect(actionable.length).toBe(0);
  });

  test("does NOT flag when param is used in body (without underscore)", () => {
    const content = `
fn process(&self, _buf: &mut BytesMut) {
    self.inner.encode(buf);
}
    `;
    const actionable = findUnderscoreArgs(content, "test.rs");
    expect(actionable.length).toBe(0);
  });

  test("DOES flag truly unused params with substantial body", () => {
    const content = `
fn process(&self, _data: Vec<u8>) {
    self.count += 1;
    self.notify_observers();
}
    `;
    const actionable = findUnderscoreArgs(content, "test.rs");
    expect(actionable.length).toBe(1);
    expect(actionable[0].content).toContain("_data");
  });

  test("does NOT flag params in test functions", () => {
    const content = `
#[cfg(test)]
mod tests {
    fn test_something(_unused: u32) {
        assert!(true);
    }
}
    `;
    const actionable = findUnderscoreArgs(content, "test.rs");
    expect(actionable.length).toBe(0);
  });

  test("does NOT flag regular snake_case params", () => {
    const content = `
fn process(&self, java_id: u32) {
    println!("{}", java_id);
}
    `;
    const actionable = findUnderscoreArgs(content, "test.rs");
    expect(actionable.length).toBe(0);
  });

  test("does NOT flag very short bodies", () => {
    const content = `
fn is_empty(&self, _x: u32) {
    true
}
    `;
    const actionable = findUnderscoreArgs(content, "test.rs");
    expect(actionable.length).toBe(0);
  });
});
