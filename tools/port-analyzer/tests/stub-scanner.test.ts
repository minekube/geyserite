/**
 * Tests for stub-scanner module
 *
 * These tests verify the false positive fixes for stub detection.
 */

import { describe, test, expect } from "bun:test";
import { findStubFunctions } from "../src/scanner/stub-scanner.js";

describe("findStubFunctions", () => {
  test("marks 'not needed for client' as LOW severity", () => {
    const content = `
fn serialize(&self, _buf: &mut BytesMut) {
    unimplemented!("MerchantOffers serialize not needed for client")
}
    `;
    const stubs = findStubFunctions(content, "test.rs");
    expect(stubs.length).toBe(1);
    expect(stubs[0].severity).toBe("low");
    expect(stubs[0].stubType).toBe("panic_unimplemented");
  });

  test("marks 'intentionally' not implemented as LOW severity", () => {
    const content = `
fn process(&self) {
    unimplemented!("intentionally not implemented for this use case")
}
    `;
    const stubs = findStubFunctions(content, "test.rs");
    expect(stubs.length).toBe(1);
    expect(stubs[0].severity).toBe("low");
  });

  test("marks generic todo!() as HIGH severity", () => {
    const content = `
fn process(&self) {
    todo!()
}
    `;
    const stubs = findStubFunctions(content, "test.rs");
    expect(stubs.length).toBe(1);
    expect(stubs[0].severity).toBe("high");
  });

  test("skips is_human_readable serde method", () => {
    const content = `
impl Deserializer for MyDeserializer {
    fn is_human_readable(&self) -> bool {
        false
    }
}
    `;
    const stubs = findStubFunctions(content, "de.rs");
    expect(stubs.length).toBe(0);
  });

  test("detects None stub as HIGH severity", () => {
    const content = `
fn get_value(&self) -> Option<u32> {
    None
}
    `;
    const stubs = findStubFunctions(content, "test.rs");
    expect(stubs.length).toBe(1);
    expect(stubs[0].severity).toBe("high");
    expect(stubs[0].stubType).toBe("default_return");
  });

  test("detects Default::default() stub as HIGH severity", () => {
    const content = `
fn get_config(&self) -> Config {
    Default::default()
}
    `;
    const stubs = findStubFunctions(content, "test.rs");
    expect(stubs.length).toBe(1);
    expect(stubs[0].severity).toBe("high");
  });

  test("skips test functions", () => {
    const content = `
fn test_something() {
    None
}
    `;
    const stubs = findStubFunctions(content, "test.rs");
    expect(stubs.length).toBe(0);
  });

  test("skips new and default functions", () => {
    const content = `
fn new() -> Self {
    Default::default()
}

fn default() -> Self {
    Self {}
}
    `;
    const stubs = findStubFunctions(content, "test.rs");
    expect(stubs.length).toBe(0);
  });

  test("skips Console/Dummy/Mock types returning None", () => {
    const content = `
impl CommandSource for ConsoleCommandSource {
    fn connection(&self) -> Option<&Connection> {
        None
    }
}
    `;
    const stubs = findStubFunctions(content, "test.rs");
    expect(stubs.length).toBe(0);
  });

  test("skips functions with doc comments indicating optional", () => {
    const content = `
/// Returns None if the entity is not a player
fn as_player(&self) -> Option<&Player> {
    None
}
    `;
    const stubs = findStubFunctions(content, "test.rs");
    expect(stubs.length).toBe(0);
  });

  test("detects 0 return as MEDIUM severity", () => {
    const content = `
fn get_count(&self) -> usize {
    0
}
    `;
    const stubs = findStubFunctions(content, "test.rs");
    expect(stubs.length).toBe(1);
    expect(stubs[0].severity).toBe("medium");
  });

  test("detects false return as MEDIUM severity", () => {
    const content = `
fn is_valid(&self) -> bool {
    false
}
    `;
    const stubs = findStubFunctions(content, "test.rs");
    expect(stubs.length).toBe(1);
    expect(stubs[0].severity).toBe("medium");
  });

  test("skips functions inside #[cfg(test)] modules", () => {
    const content = `
#[cfg(test)]
mod tests {
    fn helper() -> Option<u32> {
        None
    }
}
    `;
    const stubs = findStubFunctions(content, "test.rs");
    expect(stubs.length).toBe(0);
  });
});
