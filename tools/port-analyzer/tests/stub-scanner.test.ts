import { describe, test, expect } from "bun:test";
import { findMacroCalls } from "../src/scanner/macro-scanner.js";
import { findStubFunctions } from "../src/scanner/stub-scanner.js";

const find = (content: string) =>
  findStubFunctions(content, "test.rs").map((it) => [it.name, it.returnExpr ?? it.stubType, it.severity]);

describe("findStubFunctions", () => {
  test("finds functions that do nothing, return a constant or panic", () => {
    expect(find(`
fn empty(&self) {}
fn none(&self) -> Option<u32> { return None; }
fn default() -> Config { Default::default() }
fn zero(&self) -> usize { 0 }
fn yes(&self) -> bool { true }
fn commented(&self) {
    // later
}
fn panics(&self) { unimplemented!("not {}", "now") }`)).toEqual([
      ["empty", "empty", "high"],
      ["none", "None", "high"],
      ["default", "Default::default()", "high"],
      ["zero", "0", "medium"],
      ["yes", "true", "low"],
      ["commented", "empty", "high"],
      ["panics", 'unimplemented!("not {}", "now")', "high"],
    ]);
  });

  test("reports default bodies of traits and explained functions as low", () => {
    expect(find("trait Class { fn tick(&self) {} }")).toEqual([["tick", "empty", "low"]]);
    expect(find("impl Class for Squid { fn tick(&self) {} }")).toEqual([["tick", "empty", "high"]]);
    expect(find("/// Java does nothing either\nfn tick(&self) {}")).toEqual([["tick", "empty", "low"]]);
    expect(find("fn tick(&self) {\n    // As in Java\n}")).toEqual([["tick", "empty", "low"]]);
    expect(find("/// Ported from: org/geysermc/Foo.java\nfn tick(&self) {}")).toEqual([["tick", "empty", "high"]]);
    expect(find("/// Not implemented by design\nfn tick(&self) {}")).toEqual([["tick", "empty", "high"]]);
  });

  test("no comment excuses a function that is missing", () => {
    expect(find('/// As in Java\nfn tick(&self) { todo!("later") }')).toEqual([["tick", 'todo!("later")', "high"]]);
    expect(find("trait Class { fn tick(&self) { unimplemented!() } }")).toEqual([["tick", "unimplemented!()", "high"]]);
    expect(find('/// As in Java\nfn tick(&self) { panic!("no parent") }')).toEqual([["tick", 'panic!("no parent")', "low"]]);
  });

  test("another system can do what this one can't", () => {
    const linux = '#[cfg(target_os = "linux")]\nfn read(it: &File) -> Option<usize> { it.read() }';
    const others = '#[cfg(not(target_os = "linux"))]\nfn read(_: &File) -> Option<usize> { None }';
    expect(find(`${linux}\n${others}`)).toEqual([["read", "None", "low"]]);
    expect(find(others)).toEqual([["read", "None", "high"]]);
    expect(find(`${linux.replace("it.read()", "None")}\n${others}`).map((it) => it[2])).toEqual(["high", "high"]);
    // Without a condition it is another function
    expect(find(`${linux}\nimpl A { fn read(&self) -> Option<usize> { None } }`)).toEqual([["read", "None", "high"]]);
  });

  test("a hash can be the same for all values", () => {
    expect(find("impl Hash for A { fn hash<H: Hasher>(&self, _: &mut H) {} }")).toEqual([["hash", "empty", "low"]]);
    expect(find("impl A { fn hash(&self) {} }")).toEqual([["hash", "empty", "high"]]);
  });

  test("a comment has to say what Java does", () => {
    expect(find("/// Sends it to the Java server\nfn tick(&self) {}")).toEqual([["tick", "empty", "high"]]);
    expect(find("/// The Java inventory ID\nfn id(&self) -> i32 { 0 }")).toEqual([["id", "0", "medium"]]);
  });

  test("leaves out functions that do something, signatures and tests", () => {
    expect(find("fn a(&self) { self.x = 1; }\nfn b(&self) -> bool { self.b() }")).toEqual([]);
    expect(find("trait A { fn a(&self); }")).toEqual([]);
    expect(find("#[cfg(test)]\nmod tests { fn a() {} }\n#[test]\nfn b() {}")).toEqual([]);
  });
});

test("findMacroCalls finds macros with and without a message", () => {
  const calls = findMacroCalls(`
fn a() {
    todo!();
    // todo!()
    let it = "todo!()";
    unimplemented!("{} is missing", it)
}
#[cfg(test)]
mod tests { fn b() { todo!() } }`, "test.rs");
  expect(calls.map(({ line, macro, message }) => [line, macro, message])).toEqual([
    [3, "todo", "(no message)"],
    [6, "unimplemented", "{} is missing"],
  ]);
});
