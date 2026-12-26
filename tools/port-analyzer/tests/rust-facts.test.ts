import { expect, test } from "bun:test";
import { readRustFacts } from "../src/parity/rust-facts.js";

test("facts come from the program and not from its tests", () => {
  const facts = readRustFacts(`
    fn run() { say("program"); }
    #[cfg(test)]
    mod tests {
      fn helper() { say("helper"); }
      #[test]
      fn runs() { say("test"); }
    }
  `);
  expect(facts.functions.map((it) => it.name)).toEqual(["run"]);
  expect(facts.texts).toBe("program");
});

test("what makes a table of the binary counts, the other tests next to it don't", () => {
  const facts = readRustFacts(`
    static TABLE: &[u8] = include_bytes!("sounds.bin");
    #[cfg(test)]
    mod tests {
      fn read_sounds() { read("sounds.json") }
      #[test]
      fn sounds_table_fits() { check("table", read_sounds()); }
      #[test]
      fn every_sound_is_there() { say("test"); }
    }
    fn after() {}
  `);
  expect(facts.functions.map((it) => it.name)).toEqual(["read_sounds", "sounds_table_fits", "after"]);
  expect(facts.texts.split("\0")).toEqual(["sounds.bin", "sounds.json", "table"]);
});
