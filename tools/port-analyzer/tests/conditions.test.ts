import { describe, expect, test } from "bun:test";
import { compareConditions, readConditions } from "../src/parity/conditions.js";
import { readTokens } from "../src/parity/tokens.js";

const java = (code: string) => readConditions(readTokens(code, "java"));
const rust = (code: string) => readConditions(readTokens(code, "rust"));
const compare = (a: string, b: string) => compareConditions(java(a), rust(b)).map((it) => `${it.java} / ${it.rust}`);

describe("conditions that ask the same", () => {
  test.each([
    ["if (item.getAge() > 42) { run(); }", "if item.age > 42 { run() }"],
    ["if (item.getAge() > 42) return;", "if item.age() <= 42 { run() }"],
    ["if (age > 42) run();", "if age >= 43 { run() }"],
    ["if (42 < age) run();", "if age > 42 { run() }"],
    ["if (entity == null) { return; }", "let Some(entity) = session.entity else { return };"],
    ["if (entity != null) run(entity);", "if let Some(it) = entity { run(it) }"],
    ["if (!session.isSneaking() || a.getB() < c) return;", "if session.sneaking() && a.b >= c { run() }"],
    ["if ((flags & 1) != 0 && player.isAlive()) run();", "if player.is_alive() && flags & 1 != 0 { run() }"],
    ["return getHealth() < getMaxHealth();", "self.max_health() > self.health()"],
    ["if (name.equals(\"a\")) run();", "if name == \"a\" { run() }"],
    ["if (isOpen == false) return;", "if is_open { run() }"],
    ["while (left > 0) { left--; }", "while left > 0 { left -= 1 }"],
  ])("%s", (a, b) => {
    expect(java(a).length).toBeGreaterThan(0);
    expect(compare(a, b)).toEqual([]);
  });
});

describe("conditions that ask something else", () => {
  test.each([
    ["if (age > 42) run();", "if age >= 42 { run() }", "not age<43 / not age<42"],
    ["if (x.getAge() < limit) run();", "if x.age <= limit { run() }", "age<limit / not limit<age"],
    ["if (session.isSneaking()) return;", "if session.is_sneaking() { run() }", "not sneaking / sneaking"],
    ["if (entity == null) return;", "if entity.is_none() { run() }", "not entity=null / entity=null"],
    ["if (type == BOAT) run();", "if BOAT != type { run() }", "boat=type / not boat=type"],
    ["return a.getHealth() < b;", "a.health <= b", "health<b / b<health"],
  ])("%s", (a, b, difference) => {
    expect(compare(a, b)).toEqual([difference]);
  });
});

test("types with arguments are no comparisons", () => {
  expect(java("Map<String, List<Integer>> a = new HashMap<>();")).toEqual([]);
  expect(rust("let a: Vec<Vec<u8>> = b.collect::<Vec<_>>(); let c = |x| -> Option<u8> { x };")).toEqual([]);
});
