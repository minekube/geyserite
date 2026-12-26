import { describe, expect, setDefaultTimeout, test } from "bun:test";
import { mkdtemp, rm } from "fs/promises";
import { tmpdir } from "os";
import { join } from "path";
import { Effect } from "effect";
import { type Commit, listCommits } from "../src/git.js";
import { compareSources } from "../src/sync/members.js";
import { areaOf, findUses, orderBatches } from "../src/sync/order.js";
import { findPlaces, readTypes } from "../src/sync/places.js";
import { findReached } from "../src/sync/reached.js";
import { blobId, compareResources } from "../src/sync/resources.js";
import type { PlannedFile } from "../src/sync/plan.js";
import { classify, type CommitState } from "../src/sync/status.js";
import { buildTime, DEPENDENCIES, findRevisions, GEYSER, outOfScope, readVersions } from "../src/sync/upstreams.js";
import { findGeyserCommit, ROOT } from "../src/workspace.js";

// They start git many times, which takes long on a busy machine
setDefaultTimeout(60_000);

describe("versions of the dependencies", () => {
  test("reads both forms of the version catalog", () => {
    const versions = readVersions('[versions]\nprotocol-codec = "3.0.0-1"\n[libraries]\nmath = { group = "a", name = "b", version = "2.0" }\n');
    expect([versions.get("protocol-codec"), versions.get("math")]).toEqual(["3.0.0-1", "2.0"]);
  });

  test("a snapshot says when it was built", () => {
    expect(buildTime("26.4.1-20261217.182706-1")).toBe("2026-12-17T18:27:06Z");
    expect(buildTime("5.2.0")).toBeNull();
  });

  test("other platforms and descriptions need no port", () => {
    const protocol = DEPENDENCIES.find((it) => it.name === "Protocol")!;
    expect(outOfScope(GEYSER, "bootstrap/spigot/src/main/java/A.java")).not.toBeNull();
    expect(outOfScope(GEYSER, "core/src/main/java/org/geysermc/geyser/A.java")).toBeNull();
    expect(outOfScope(protocol, "bedrock-codec/src/main/java/org/a/package-info.java")).toBe("only document a package");
    expect(outOfScope(protocol, "bedrock-codec/src/test/java/org/a/ATest.java")).not.toBeNull();
    expect(outOfScope(protocol, "bedrock-codec/src/main/java/org/a/A.java")).toBeNull();
  });
});

describe("compareSources", () => {
  const source = (body: string, imports = "") => `package a;\n${imports}\nclass A {\n${body}\n}`;

  test("comments and imports are no change", () => {
    expect(compareSources(source("int a = 1;"), source("// why\nint a  =  1;", "import b.C;")).kind).toBe("none");
  });

  test("annotations for the compiler are no change, others are", () => {
    const plain = source("Text text(Text a, Text[] b) { return a; }");
    expect(compareSources(plain, source('@Override @Contract(value = "_ -> (new)") @ApiStatus.Internal @NotNull Text text(final @Nullable Text a, @NonNull Text @NotNull [] b) { return a; }')).kind).toBe("none");
    expect(compareSources(plain, source("@Subscribe Text text(Text a, Text[] b) { return a; }")).kind).toBe("members");
  });

  test("names the methods that changed and what is new in them", () => {
    const { members } = compareSources(
      source('void a() { call(5); }\nvoid b() {}\nvoid c() { say("x1"); }'),
      source('void a() { call(6); }\nvoid c() { say("x1"); }\nvoid d(int e) { say("x1"); }'),
    );
    expect(members.map((it) => [it.change, it.name, [...it.newFacts]])).toEqual([
      ["changed", "A.a(0)", ["number:6"]], ["added", "A.d(1)", ["name:d"]], ["removed", "A.b(0)", []],
    ]);
  });
});

describe("files of libraries that no Rust file names", () => {
  const library = (path: string) => `Protocol/codec/src/main/java/org/a/${path}.java`;
  const libraries = new Map([
    [library("Packet"), "package org.a; class Packet { Data data; }"],
    [library("Data"), "package org.a; import org.a.sub.*; class Data { Used used; }"],
    [library("sub/Used"), "package org.a.sub; class Used { org.a.other.Full.Inner it; }"],
    [library("sub/Unused"), "package org.a.sub; import org.a.Packet; class Unused {}"],
    [library("other/Full"), "package org.a.other; class Full { /* Unknown */ }"],
    [library("other/Unknown"), "package org.a.other; class Unknown {}"],
  ]);

  test("count as far as Geyser reaches them", () => {
    const reached = findReached(new Map([["core/src/main/java/org/g/A.java", "package org.g; import org.a.Packet; class A {}"]]), libraries);
    expect([...reached].sort()).toEqual([library("Data"), library("Packet"), library("other/Full"), library("sub/Used")]);
  });

  test("their port is most likely the type of the same name", () => {
    const types = readTypes(new Map([
      ["crates/bedrock/book.rs", "pub struct BookEditPacket { a: u8 }\nmacro! {\n    pub enum Kind { A }\n}"], ["crates/java/book.rs", "struct Kind;\n// a struct Comment is none"],
    ]));
    expect(findPlaces("BookEditSerializer_v924", types)).toEqual(["crates/bedrock/book.rs"]);
    expect(findPlaces("Kind", types)).toEqual(["crates/bedrock/book.rs", "crates/java/book.rs"]);
    expect(findPlaces("Kind", types, "crates/java/")).toEqual(["crates/java/book.rs"]);
    expect(findPlaces("Comment", types)).toEqual([]);
  });
});

describe("order of the batches", () => {
  const path = (name: string) => `core/src/main/java/org/geysermc/geyser/${name}.java`;

  test("an area comes after what it uses", () => {
    const files = new Map([
      [path("session/Session"), "package org.geysermc.geyser.session;\nimport org.geysermc.geyser.registry.Items;\nclass Session {}"],
      [path("registry/Items"), "package org.geysermc.geyser.registry;\nimport org.geysermc.geyser.level.Block;\nclass Items {}"],
      [path("level/Block"), "package org.geysermc.geyser.level;\nclass Block {}"],
    ]);
    const batches = orderBatches(files.keys(), findUses(files));
    expect(batches.map((it) => [it.area, it.usesLater])).toEqual([["level", []], ["registry", []], ["session", []]]);
  });

  test("areas that use each other say so", () => {
    const uses = new Map([[path("a/A"), new Set([path("b/B")])], [path("b/B"), new Set([path("a/A")])]]);
    expect(orderBatches(uses.keys(), uses).map((it) => it.usesLater)).toEqual([["b"], []]);
  });

  test("translators of packets are one area for each side", () => {
    expect(areaOf(path("translator/protocol/java/level/JavaExplodeTranslator"))).toBe("translator/protocol/java/level");
  });
});

test("a file has the id that git gives it", () => {
  expect(blobId(new TextEncoder().encode("hello\n"))).toBe("ce013625030ba8dba906f756967f9e9ca394464a");
});

// Needs the submodules, which a checkout for the other tests may not have
const hasUpstreams = await Bun.file(join(ROOT, GEYSER.path, ".git")).exists();
test.skipIf(!hasUpstreams)("the copied and generated files are those of the Geyser we go by", async () => {
  const differences = await Effect.runPromise(Effect.gen(function* () {
    const commit = yield* findGeyserCommit("target");
    return yield* compareResources(ROOT, commit, yield* findRevisions(ROOT, commit));
  }));
  expect(differences.map((it) => `${it.problem}: ${it.path}`)).toEqual([]);
}, 60_000);

describe("commits since a pin", () => {
  const file = (path: string, state: PlannedFile["state"]) => [path, { state } as PlannedFile] as const;
  const source = (name: string) => `core/src/main/java/org/geysermc/geyser/${name}.java`;
  const planned = new Map([file(source("Open"), "open"), file(source("Done"), "done"), file(source("Comment"), "nothing")]);
  const commit = (...paths: string[]): Commit => ({ id: "a", date: "", subject: "", files: paths.map((path) => ({ path, before: null, after: "b" })) });

  test.each([
    ["open", [source("Done"), source("Open")]],
    ["done", [source("Done"), "README.md"]],
    ["replaced", [source("AddedAndDeleted")]],
    ["resources", ["core/src/main/resources/bedrock/a.json", "bootstrap/spigot/src/main/java/A.java"]],
    ["platforms", ["bootstrap/spigot/src/main/java/A.java"]],
    ["nothing", [source("Comment"), "build.gradle.kts", "core/src/test/java/org/A.java"]],
  ])("a commit is %s", (state, paths) => {
    expect(classify(GEYSER, commit(...paths), planned)).toBe(state as CommitState);
  });

  test("files of the mappings are resources", () => {
    const mappings = DEPENDENCIES.find((it) => it.name === "mappings")!;
    expect(classify(mappings, commit("items.json"), new Map())).toBe("resources");
  });

  test("a merge is one commit with everything it brings in", async () => {
    const directory = await mkdtemp(join(tmpdir(), "geyserite-commits-"));
    try {
      const run = async (...args: string[]) => (await Bun.$`git -C ${directory} -c user.name=a -c user.email=a@example.com ${args}`.quiet()).text();
      const save = async (path: string, text: string, message: string) => {
        await Bun.write(join(directory, path), text);
        await run("add", ".");
        await run("commit", "-qm", message);
      };
      await run("init", "-qb", "main");
      await save("a", "1", "first");
      await run("checkout", "-qb", "side");
      await save("ä", "1", "side 1");
      await save("ä", "2", "side 2");
      await run("checkout", "-q", "main");
      await save("a", "2", "second\tpart");
      await run("merge", "-q", "--no-ff", "-m", "merged", "side");
      const commits = await Effect.runPromise(listCommits(directory, "main~2", "main"));
      expect(commits.map((it) => [it.subject, it.files.map(({ path, before, after }) => [path, before === null, after === blobId(new TextEncoder().encode("2"))])])).toEqual([
        ["merged", [["ä", true, true]]], ["second\tpart", [["a", false, true]]],
      ]);
    } finally {
      await rm(directory, { recursive: true });
    }
  });
});
