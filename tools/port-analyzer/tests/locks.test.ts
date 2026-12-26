/**
 * Tests for the check of the locks
 */

import { describe, expect, test } from "bun:test";
import { checkLocks, isChecked } from "../src/locks/check.js";
import { EXCEPTIONS, OTHER_LOCKS, type Exception } from "../src/locks/exceptions.js";
import { expandMacros } from "../src/locks/syntax.js";

const TYPES = `
use std::sync::{Arc, Weak};
use parking_lot::{Mutex, ReentrantMutex, RwLock};
pub struct Alpha { one: RwLock<u32>, beta: Arc<Beta>, state: ReentrantMutex<u32> }
pub struct Beta { two: Mutex<u32>, alpha: Weak<Alpha>, things: RwLock<Vec<Arc<dyn Thing>>> }
pub trait Thing { fn poke(&self, beta: &Beta); }
impl Alpha {
    pub fn one(&self) -> &RwLock<u32> { &self.one }
    pub fn value(&self) -> u32 { *self.one.read() }
}
impl Beta {
    pub fn bump(&self, by: u32) { *self.two.lock() += by; }
    fn with<T>(&self, run: impl FnOnce(&u32) -> T) -> T { let two = self.two.lock(); run(&two) }
}
`;

async function check(source: string, exceptions: Exception[] = []) {
  const files = [{ path: "example/src/lib.rs", source: TYPES + source }];
  const { problems, unused, unknown } = await checkLocks(files, exceptions);
  return { titles: problems.map((it) => it.title), problems, unused, unknown };
}

const titlesOf = async (methods: string) => (await check(`impl Alpha { ${methods} }`)).titles;

const ONE_TWICE = ["Alpha.one is taken twice"];
const TWO_TWICE = ["Beta.two is taken twice"];

describe("a lock that is taken twice", () => {
  test("in the arguments of a call, as it was when a player left", async () => {
    const source = `
      pub struct Session { upstream: RwLock<Upstream> }
      pub struct Upstream { reason: Option<String> }
      impl Upstream { fn disconnect_reason(&self) -> Option<String> { self.reason.clone() } }
      impl Session {
          pub fn upstream(&self) -> &RwLock<Upstream> { &self.upstream }
          pub fn disconnect(&self, message: &str) { self.disconnect_with(message) }
          fn disconnect_with(&self, message: &str) { if self.upstream.read().reason.is_none() { tell(message); } }
      }
      async fn read_client(session: Arc<Session>) {
          loop {
              tokio::select! {
                  received = receive() => handle(received),
                  () = closed() => {
                      session.disconnect(&end_message(session.upstream().read().disconnect_reason()));
                      break;
                  }
              }
          }
      }`;
    const { titles, problems } = await check(source);
    expect(titles).toEqual(["Session.upstream is taken twice"]);
    expect(problems[0]!.examples[0]!.path.map((it) => it.id)).toEqual([
      "read_client", "Session::disconnect", "Session::disconnect_with",
    ]);
    const fixed = source.replace(
      "session.disconnect(&end_message(session.upstream().read().disconnect_reason()));",
      "let reason = session.upstream().read().disconnect_reason(); session.disconnect(&end_message(reason));",
    );
    expect(fixed).not.toBe(source);
    expect((await check(fixed)).titles).toEqual([]);
  });

  test("by a guard in a variable", async () => {
    expect(await titlesOf("fn a(&self) { let one = self.one.write(); self.value(); }")).toEqual(ONE_TWICE);
    expect(await titlesOf("fn a(&self) { let one = &*self.one.read(); self.value(); }")).toEqual(ONE_TWICE);
    // Only one of the branches lets go of it
    expect(await titlesOf("fn a(&self) { let one = self.one.write(); if x { drop(one); return; } self.value(); }"))
      .toEqual(ONE_TWICE);
  });

  test("by a temporary value that lives longer than it looks", async () => {
    expect(await titlesOf("fn a(&self) { match *self.one().read() { 0 => {} _ => { self.value(); } } }")).toEqual(ONE_TWICE);
    expect(await titlesOf("fn a(&self) { if let 0 = *self.one.read() {} else { self.value(); } }")).toEqual(ONE_TWICE);
    expect(await titlesOf("fn a(&self) { for _ in 0..*self.one.read() { self.value(); } }")).toEqual(ONE_TWICE);
  });

  test("through a trait", async () => {
    const source = `
      struct Real;
      impl Thing for Real { fn poke(&self, beta: &Beta) { beta.things.write().clear(); } }
      impl Beta { fn all(&self) { for thing in self.things.read().iter() { thing.poke(self); } } }`;
    expect((await check(source)).titles).toEqual(["Beta.things is taken twice"]);
  });

  test("in a closure that runs under the lock", async () => {
    expect((await check("impl Beta { fn a(&self) { self.with(|_| self.bump(1)); } }")).titles).toEqual(TWO_TWICE);
  });

  test("through a function that returns the guard", async () => {
    const source = `impl Beta {
      fn locked(&self) -> MutexGuard<'_, u32> { self.two.lock() }
      fn a(&self) { let two = self.locked(); self.bump(1); }
    }`;
    expect((await check(source)).titles).toEqual(TWO_TWICE);
  });
});

describe("the type of a variable", () => {
  test("is that of its block", async () => {
    // Each time another variable with the same name comes later
    for (const body of [
      "let one = self.one.write(); let run = |it: &Beta| 1; it.value();",
      "let one = self.one.write(); it.value(); { let it = 5; }",
      "let one = self.one.write(); it.value(); let it = it.value();",
      "let one = self.one.write(); if let Some(it) = unknown() {} it.value();",
      "if let Some(it) = unknown() {} else { let one = self.one.write(); it.value(); }",
      "let one = self.one.write(); match unknown() { Some(it) => {} _ => { it.value(); } }",
      "let one = self.one.write(); for it in unknown() {} it.value();",
    ]) {
      expect({ body, titles: await titlesOf(`fn a(&self, it: &Alpha) { ${body} }`) }).toEqual({ body, titles: ONE_TWICE });
    }
    expect(await titlesOf("fn a(&self) { let one = &self.one; let one = one.write(); self.value(); }")).toHaveLength(0);
  });

  test("comes out of a tuple, a slice or an arm of select", async () => {
    for (const body of [
      "if let (0, Some(it)) = (count(), self.beta.alpha.upgrade()) { let one = self.one.write(); it.value(); }",
      "for it in all { let one = self.one.write(); it.value(); }",
      "tokio::select! { it = async { &all[0] } => { let one = self.one.write(); it.value(); } }",
      "let it = &all[1]; let one = self.one.write(); it.value();",
    ]) {
      expect({ body, titles: await titlesOf(`fn a(&self, all: &[Arc<Alpha>]) { ${body} }`) }).toEqual({ body, titles: ONE_TWICE });
    }
  });

  test("is that of the closure, or of the method that everybody has", async () => {
    const source = `
      pub struct Form;
      impl Form { fn on_values(self, run: impl FnOnce(&Alpha, u32) + 'static) -> Self { self } }
      pub struct Entity { alpha: Arc<Alpha> }
      impl Entity { fn base(&self) -> &Alpha { &self.alpha } }`;
    for (const body of [
      "unknown().on_values(|it, _| { let one = it.one.write(); it.value(); });",
      "let one = self.one.write(); unknown().base().value();",
    ]) {
      const { titles } = await check(`${source} impl Alpha { fn a(&self) { ${body} } }`);
      expect({ body, titles }).toEqual({ body, titles: ONE_TWICE });
    }
  });

  test("is asked for if something looks like a lock", async () => {
    const { unknown } = await check("fn a(socket: &Socket) { unknown().lock(); socket.read(); socket.read(&mut buffer); }");
    expect(unknown.locks.map(({ id }) => id)).toEqual(["a"]);
    // The one of the console is known, but not another function with its name
    expect((await check("fn start() { unknown().lock(); }")).unknown.locks).toHaveLength(1);
    const calls = await check("fn a(it: &Alpha) { unknown().value(); it.value(); unknown().foreign(); }");
    expect([calls.unknown.calls, calls.unknown.allCalls]).toEqual([1, 2]);
  });
});

describe("two locks", () => {
  const FORWARDS = "impl Alpha { fn forwards(&self) { let one = self.one.write(); self.beta.bump(*one); } }";
  const BACKWARDS = `impl Beta { fn backwards(&self) {
    let two = self.two.lock();
    if let Some(alpha) = self.alpha.upgrade() { alpha.value(); }
  } }`;

  test("in different orders", async () => {
    expect((await check(FORWARDS)).titles).toEqual([]);
    expect((await check(BACKWARDS)).titles).toEqual([]);
    const { titles, problems } = await check(FORWARDS + BACKWARDS);
    expect(titles).toEqual(["Alpha.one, Beta.two are taken in different orders"]);
    expect(problems[0]!.examples.map((it) => it.path.map(({ id }) => id))).toEqual([
      ["Alpha::forwards", "Beta::bump"], ["Beta::backwards", "Alpha::value"],
    ]);
  });

  test("with an exception that explains it", async () => {
    const needed = { way: ["Beta::backwards", "Alpha::value"], held: "Beta.two", reason: "for the test" };
    const other = { way: ["Beta::backwards", "Beta::bump"], reason: "for the test" };
    const { titles, unused } = await check(FORWARDS + BACKWARDS, [needed, other]);
    expect(titles).toEqual([]);
    expect(unused).toEqual([other]);
  });
});

describe("nothing is wrong", () => {
  test("if the first guard is gone", async () => {
    for (const body of [
      "let one = *self.one.read(); self.value();",
      "let one = self.one.write(); drop(one); self.value();",
      "{ let one = self.one.write(); } self.value();",
      "if *self.one.read() == 0 { self.value(); }",
      "let _ = self.one.write(); self.value();",
    ]) {
      expect({ body, titles: await titlesOf(`fn a(&self) { ${body} }`) }).toEqual({ body, titles: [] });
    }
  });

  test("if it doesn't wait, or happens somewhere else", async () => {
    expect(await titlesOf("fn a(&self) { let one = self.one.read(); let again = self.one.try_read(); }")).toEqual([]);
    expect(await titlesOf("fn a(&self) { let state = self.state.lock(); self.state.lock(); }")).toEqual([]);
    const spawned = "fn a(self: &Arc<Self>) { let one = self.one.read(); tokio::spawn(async move { self.value(); }); }";
    expect(await titlesOf(spawned)).toEqual([]);
    // That runs at once if it is the turn of the session already
    expect(await titlesOf("fn a(&self) { let one = self.one.read(); self.ensure_in_event_loop(|| self.value()); }"))
      .toEqual(ONE_TWICE);
  });

  test("if only a test does it", async () => {
    const twice = "impl Alpha { fn a(&self) { let one = self.one.write(); self.value(); } }";
    expect((await check(`#[cfg(test)] mod tests { ${twice} }`)).titles).toEqual([]);
    expect((await check(twice)).titles).toEqual(ONE_TWICE);
  });
});

test("macros become code on the same lines", () => {
  const source = `tokio::select! {
    biased;
    Some(it) = queue.recv(), if is_open(1, 2) => run(it),
    _ = &mut stop => {
        return;
    }
    else => break,
}
debug!(error = ?error, "text");
matches!(*a.read(), Some(_) if b.is_open());
include_str!("file");`;
  const expanded = expandMacros(source);
  expect(expanded.split("\n").length).toBe(source.split("\n").length);
  expect(expanded.replace(/\s+/g, " ")).toBe(
    `match () { _ if { let Some(it) = queue.recv(); is_open(1, 2) } => run(it), `
      + `_ if { let _ = &mut stop ; true } => { return; }, _ => break, } `
      + `debug (error = error, "text"); matches (*a.read() , b.is_open()); include_str!("file");`,
  );
});

test("tests and the libraries of others are left out", () => {
  expect(["core/src/session/session.rs", "standalone/src/main.rs"].every(isChecked)).toBe(true);
  const others = [
    "core/src/network/tests.rs", "core/tests/all.rs", "core/src/entity/vehicle/vehicle_tests.rs", "core/build.rs",
    "sctp-proto/src/lib.rs", "geyserite-test-harness/src/process.rs", "core/README.md",
  ];
  expect(others.filter(isChecked)).toEqual([]);
});

test("every exception has a reason", () => {
  const reasons = [...EXCEPTIONS, ...OTHER_LOCKS].map((it) => it.reason);
  expect(reasons.filter((it) => it.length < 20)).toEqual([]);
});
