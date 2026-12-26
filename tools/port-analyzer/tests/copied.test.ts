import { describe, expect, test } from "bun:test";
import { Effect } from "effect";
import { readdir } from "fs/promises";
import { join } from "path";
import { type CopiedLibrary, describeOriginal, findCopied, readCopied } from "../src/analyzer/copied.js";
import { findActionableComments } from "../src/scanner/comment-scanner.js";
import { ROOT } from "../src/workspace.js";

const original = "// TODO: faster\nfn check() -> bool { false }\n// TODO: faster\nfn b() { todo!() }";
const library: CopiedLibrary = {
  path: "crates/a/", name: "a", version: "1", source: "https://example.com/a", commit: "1", licence: "MIT", files: { "src/lib.rs": describeOriginal(original) },
};
const ours = (content: string, file = "crates/a/src/lib.rs") => {
  const copied = findCopied([library], file, content);
  return findActionableComments(content, file).filter((it) => copied?.isOurs("comment", it.content) ?? true).map((it) => it.content.trim());
};

describe("a copied library", () => {
  test("what its authors left open isn't our debt", () => {
    expect(ours(original)).toEqual([]);
    expect(findCopied([library], "crates/a/src/lib.rs", original)!.isUnchanged).toBe(true);
    const copied = findCopied([library], "crates/a/src/lib.rs", original)!;
    expect([copied.isOurs("function", "check"), copied.isOurs("function", "check"), copied.isOurs("macro", "todo (no message)")]).toEqual([false, true, false]);
  });

  test("a TODO that we add is, also with the words of the original", () => {
    expect(ours(`${original}\n// TODO: give back the room`)).toEqual(["TODO: give back the room"]);
    expect(ours(`${original}\n// TODO: faster`)).toEqual(["TODO: faster"]);
    expect(ours("// TODO: faster", "crates/a/src/ours.rs")).toEqual(["TODO: faster"]);
    expect(findCopied([library], "crates/a/src/ours.rs", "")!.original).toBeNull();
  });

  test("ends at its directory", () => {
    expect(findCopied([library], "crates/ab/src/lib.rs", original)).toBeNull();
    expect(ours(original, "crates/ab/src/lib.rs")).toHaveLength(2);
  });
});

test("data/copied.json is complete, and what it names is there with its licence", async () => {
  for (const it of await Effect.runPromise(readCopied)) {
    expect(it.path).toMatch(/^crates\/.+\/$/);
    expect(it.source).toStartWith("https://");
    expect(it.commit).toMatch(/^[\da-f]{40}$/);
    const directory = await readdir(join(ROOT, it.path));
    expect(directory.some((name) => name.startsWith("LICENSE"))).toBe(true);
    const files = await Promise.all(Object.entries(it.files).map(async ([name, file]) => {
      const here = Bun.file(join(ROOT, it.path, name));
      return (await here.exists()) && findCopied([it], `${it.path}${name}`, await here.text())!.isUnchanged ? [file] : [];
    }));
    expect(files.flat().length).toBeGreaterThan(0);
  }
});
