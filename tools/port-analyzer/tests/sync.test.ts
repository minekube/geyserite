import { describe, expect, test } from "bun:test";
import { join } from "path";
import { Effect } from "effect";
import { compareSources } from "../src/sync/members.js";
import { areaOf, findUses, orderBatches } from "../src/sync/order.js";
import { blobId, compareResources } from "../src/sync/resources.js";
import { buildTime, DEPENDENCIES, findRevisions, GEYSER, outOfScope, readVersions } from "../src/sync/upstreams.js";
import { findGeyserCommit, ROOT } from "../src/workspace.js";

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
