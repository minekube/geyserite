import { describe, test, expect } from "bun:test";
import { findUnderscoreArgs } from "../src/scanner/underscore-scanner.js";
import { readFunctionValues } from "../src/utils/rust-parser.js";

const find = (content: string) =>
  findUnderscoreArgs(content, "test.rs").map((it) => [/_\w+/.exec(it.content)![0], it.severity]);

describe("findUnderscoreArgs", () => {
  test("finds ignored parameters, also in signatures over several lines", () => {
    expect(find("fn process(&self, _data: Vec<u8>) { self.count += 1; }")).toEqual([["_data", "medium"]]);
    expect(find("fn process(\n    &self,\n    java_id: i32,\n    _hand: Hand,\n) {\n    self.use_it(java_id);\n}"))
      .toEqual([["_hand", "medium"]]);
  });

  test("reports parameters with a known reason as low", () => {
    expect(find("impl Class for Squid { fn tick(&self, _cx: Cx) { self.swim(); } }")).toEqual([["_cx", "low"]]);
    expect(find("entity_methods! { fn tick(_cx, hand: Hand) { other(hand) } }")).toEqual([["_cx", "low"]]);
    expect(find("/// Java ignores the hand here too\nfn interact(_hand: Hand) { swing(); }")).toEqual([["_hand", "low"]]);
    expect(find("impl Squid { fn tick(&self, _cx: Cx) { self.swim(); } }")).toEqual([["_cx", "medium"]]);
  });

  test("knows that a table of functions dictates their signatures", () => {
    const values = new Set(readFunctionValues("use a::B::other;\nconst T: Table = [Goat::set_horns, Goat::new()];"));
    expect([...values]).toEqual(["set_horns"]);
    const goat = "impl Goat { fn set_horns(&self, _cx: Cx) { self.swim(); } }";
    expect(findUnderscoreArgs(goat, "test.rs", values).map((it) => it.severity)).toEqual(["low"]);
  });

  test("leaves out used parameters, stubs and tests", () => {
    expect(find("fn a(_x: i32) { call(_x); }")).toEqual([]);
    expect(find("fn a(_x: i32) {}\nfn b(_x: i32) -> bool { true }")).toEqual([]);
    expect(find("#[cfg(test)]\nmod tests { fn a(_x: i32) { call(); } }")).toEqual([]);
  });
});
