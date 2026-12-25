import { describe, test, expect } from "bun:test";
import { countTestLines, readComments, readFunctions, readModuleFiles } from "../src/utils/rust-parser.js";

describe("readComments", () => {
  test("ignores what looks like a comment or a quote in strings and lifetimes", () => {
    const comments = readComments(`
fn get<'a>(it: &'a str) -> &'a str { // one
    let _ = ("// no", 'x', '\\'', '"', r#"/* no " // no */"#, b"// no"); /* two */
    /// three
    /* four /* nested */ still four */
}`);
    expect(comments.map((it) => it.content)).toEqual(["one", "two", "three", "four /* nested */ still four"]);
    expect(comments.map((it) => it.line)).toEqual([2, 3, 4, 5]);
  });

  test("knows doc comments", () => {
    const types = (source: string) => readComments(source).map((it) => it.type);
    expect(types("//! a\n/// b\n// c\n//// d\n/** e */\n/* f */")).toEqual(["doc", "doc", "line", "line", "doc-block", "block"]);
  });
});

describe("readFunctions", () => {
  test("knows what a function belongs to", () => {
    const functions = readFunctions(`
fn free() { 1 }
trait Class { fn default_body(&self) {} fn signature(&self); }
entity_methods! {
    fn declared(_cx) -> bool { false }
}
impl Squid { pub(crate) const fn own(&self) { let it = if a { b } else { c }; } }
impl<'a> Class for Squid<'a> where for<'b> F: Fn(&'b str) {
    #[inline]
    fn overridden(&self) { fn nested() {} }
}`);
    expect(functions.map(({ name, owner }) => [name, owner])).toEqual([
      ["free", "none"],
      ["default_body", "trait"],
      ["declared", "trait"],
      ["own", "impl"],
      ["overridden", "trait-impl"],
      ["nested", "none"],
    ]);
  });

  test("reads signatures over several lines, bodies and comments", () => {
    const [it] = readFunctions(`
/// Java's \`Foo.bar\`
#[inline]
pub async fn bar(
    &self,
    _hand: Hand, // unused
) -> Option<()> {
    // Nothing "to do"
    call("a } string")
}`);
    expect(it!.line).toBe(4);
    expect(it!.signature).toBe("fn bar( &self, _hand: Hand, ) -> Option<()>");
    expect(it!.body).toBe('call("a } string")');
    expect(it!.comments).toBe("Java's `Foo.bar`\nunused\nNothing \"to do\"");
  });

  test("only the item after a test attribute is test code", () => {
    const functions = readFunctions(`
#[cfg(test)]
mod tests;
fn after_module() {}
#[cfg(test)]
pub(crate) fn state() {}
fn after_function() {}
#[cfg(test)]
use a::{b, c};
fn after_use() {}
#[tokio::test]
async fn single() {}
#[cfg(any(test, feature = "test-utils"))]
mod support { fn helper() { if a { b } } }
#[cfg(feature = "testing")]
fn last() {}`);
    const isTest = Object.fromEntries(functions.map((it) => [it.name, it.isTest]));
    expect(isTest).toEqual({
      after_module: false, state: true, after_function: false, after_use: false, single: true, helper: true, last: false,
    });
  });
});

test("readModuleFiles finds the modules in files of their own", () => {
  const modules = readModuleFiles(`
#[cfg(test)]
mod tests;
#[cfg(test)] #[path = "x.rs"] pub(crate) mod testing;
#[cfg(test)]
mod inline {}
pub mod r#type;
// mod comment;`);
  expect(modules).toEqual([
    { name: "tests", path: undefined, isTest: true },
    { name: "testing", path: "x.rs", isTest: true },
    { name: "type", path: undefined, isTest: false },
  ]);
});

test("countTestLines counts test code once", () => {
  expect(countTestLines("fn a() {}\n#[cfg(test)]\nmod tests {\n\n    #[test]\n    fn b() {}\n}\nfn c() {}\n")).toBe(5);
});
