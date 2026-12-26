import { describe, test, expect } from "bun:test";
import { checkForPortedHeader, findOrphanFiles, findRustOnlyReason, findTestFiles } from "../src/analyzer/header-checker.js";
import { extractPortedFromHeaders, JavaFiles, readJavaHistory } from "../ported-from-parser.js";

const core = "/repo/crates/geyserite-core";
const check = (content: string, file = "src/a.rs") => checkForPortedHeader(content, `${core}/${file}`, "/repo");

describe("checkForPortedHeader", () => {
  test("wants the origin or the reason why there is none", () => {
    expect(check("//! Ported from: org/geysermc/geyser/A.java")).toBeNull();
    expect(check("//! No Java counterpart: Java gets this from Netty.")).toBeNull();
    expect(check("//! No Java counterpart:\nuse a;")).not.toBeNull();
    expect(check("//! Does something")).not.toBeNull();
    expect(check("struct A;\n" + "\n".repeat(40) + "/// Ported from: org/B.java\nstruct B;")).toBeNull();
  });

  test("checks the files of every crate that can have behavior of Java", () => {
    expect(check("mod a;", "src/mod.rs")).toBeNull();
    expect(check("#[cfg(test)]\nmod tests { fn a() {} }", "src/mod.rs")).toBeNull();
    expect(check("fn a() {}", "src/mod.rs")).not.toBeNull();
    expect(checkForPortedHeader("", "/repo/crates/bedrock-protocol-rs/src/a.rs", "/repo")).not.toBeNull();
    expect(checkForPortedHeader("", "/repo/crates/rak-rs/src/a.rs", "/repo")).not.toBeNull();
    expect(checkForPortedHeader("", "/repo/crates/geyserite-test-harness/src/a.rs", "/repo")).toBeNull();
  });
});

test("findRustOnlyReason reads the whole paragraph", () => {
  const reason = findRustOnlyReason("//! Memory\n//!\n//! No Java counterpart: the JVM has\n//! its own tools.\n//!\n//! More");
  expect(reason).toBe("the JVM has its own tools.");
  expect(findRustOnlyReason("//! Ported from: a.java")).toBeNull();
});

test("findTestFiles follows the declarations of the modules", () => {
  const files = findTestFiles(new Map([
    [`${core}/src/lib.rs`, "#[cfg(test)]\nmod world_tests;\n#[cfg(test)]\nmod item_table;\nmod skin;"],
    [`${core}/src/world_tests.rs`, ""],
    [`${core}/src/skin.rs`, "#[cfg(test)] mod testing;"],
    [`${core}/src/skin/testing.rs`, ""],
    [`${core}/src/skin/testing/more.rs`, ""],
    [`${core}/src/mount.rs`, '#[cfg(test)]\n#[path = "mount_tests.rs"]\nmod tests;'],
    [`${core}/src/mount_tests.rs`, ""],
    [`${core}/examples/one.rs`, ""],
    [`${core}/src/contests.rs`, ""],
    [`${core}/src/item_table.rs`, "fn read_items() {}\n#[test]\nfn items_table_fits() {}"],
    [`${core}/benches/load/main.rs`, ""],
    [`${core}/build.rs`, ""],
  ]));
  expect([...files].map((it) => it.slice(core.length + 1)).sort()).toEqual([
    "benches/load/main.rs", "build.rs", "examples/one.rs", "src/mount_tests.rs", "src/skin/testing.rs", "src/skin/testing/more.rs", "src/world_tests.rs",
  ]);
});

test("findOrphanFiles finds what no module declares", () => {
  const files = findOrphanFiles(new Map([
    [`${core}/src/lib.rs`, 'mod skin;\nmod r#type;\ninclude!("table.rs");'],
    [`${core}/src/skin/mod.rs`, "pub mod cape;\n// mod old;"],
    [`${core}/src/skin/cape.rs`, "mod art;"],
    [`${core}/src/skin/cape/art.rs`, ""],
    [`${core}/src/skin/old.rs`, ""],
    [`${core}/src/type.rs`, ""],
    [`${core}/src/table.rs`, ""],
    [`${core}/tests/any.rs`, ""],
  ]));
  expect(files.map((it) => it.slice(core.length + 1))).toEqual(["src/skin/old.rs"]);
});

test("extractPortedFromHeaders reads every form of a reference", () => {
  expect(extractPortedFromHeaders(`
//! Ported from: org/geysermc/geyser/GeyserImpl.java (the start)
/// Ported from: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/Constants.java
//! Ported from:
//! - org.geysermc.geyser.waypoint.Style.java
//! - \`org/geysermc/mcprotocollib/ToolData.Rule\`
//! - Level of the sound
//! Ported from: org/geysermc/geyser/api/event/java/A.java,
//!              org/geysermc/geyser/api/event/java/B.java,
//!              org/geysermc/geyser/api/event/java/C.java
//! See org/geysermc/geyser/D.java`)).toEqual([
    "org/geysermc/geyser/GeyserImpl.java",
    "org/geysermc/geyser/Constants.java",
    "org/geysermc/geyser/waypoint/Style.java",
    "org/geysermc/mcprotocollib/ToolData.java",
    "org/geysermc/geyser/api/event/java/A.java",
    "org/geysermc/geyser/api/event/java/B.java",
    "org/geysermc/geyser/api/event/java/C.java",
  ]);
});

test("JavaFiles completes the end of a path if one file has it", () => {
  const files = new JavaFiles(["A/core/src/main/java/org/a/entity/Pig.java", "B/src/main/java/org/b/Pig.java", "B/src/main/java/org/b/Cow.java"]);
  expect(files.resolve("org/b/Pig.java")).toBe("org/b/Pig.java");
  expect(files.resolve("entity/Pig.java")).toBe("org/a/entity/Pig.java");
  expect(files.resolve("Pig.java")).toBeNull();
  expect(files.resolve("org/a/Cow.java")).toBeNull();
});

test("JavaFiles knows the files that are generated from templates", () => {
  const files = new JavaFiles(["math/api/src/main/template/integer/org/math/Vector3_E_.template", "math/api/src/main/template/float/org/math/GenericMath.template"]);
  expect(files.resolve("org/math/Vector3i.java")).toBe("org/math/Vector3i.java");
  expect(files.resolve("org/math/Vector3f.java")).toBeNull();
  expect(files.resolve("org/math/GenericMath.java")).toBe("org/math/GenericMath.java");
});

test("readJavaHistory takes the newest commit that touched a file", () => {
  const log = ["D\ta/Old.java", "A\tb/Old.java", "", "M\ta/Old.java", "A\ta/Back.java", "D\ta/Back.java"].join("\n");
  expect(readJavaHistory(log)).toEqual({ existing: ["b/Old.java", "a/Back.java"], removed: ["a/Old.java"] });
});
