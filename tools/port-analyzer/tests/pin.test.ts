import { afterAll, beforeAll, describe, expect, setDefaultTimeout, test } from "bun:test";
import { mkdtemp, rm } from "fs/promises";
import { tmpdir } from "os";
import { join } from "path";
import { Effect } from "effect";
import { findOpenWork, refuseDone } from "../src/sync/check.js";
import { findMoves, findObstacles, type Move, movePins } from "../src/sync/pin.js";
import type { Plan, PlannedFile, PlannedRevision } from "../src/sync/plan.js";

// They start git many times, which takes long on a busy machine
setDefaultTimeout(60_000);

const GEYSER = "upstream/GeyserMC/Geyser";
const DATA = "tools/port-analyzer/data";

const run = async (directory: string, ...args: string[]) =>
  (await Bun.$`git -C ${directory} -c user.name=a -c user.email=a@example.com -c protocol.file.allow=always ${args}`.quiet()).text().trim();

describe("a repository with a submodule", () => {
  let directory: string;
  let root: string;
  let first: string, second: string, side: string;
  const move = (from: string, to: string, how: Move["how"] = null): Move[] => [{ name: "Geyser", path: GEYSER, from, to, how }];
  const obstacles = async (moves: Move[]) => (await Effect.runPromise(findObstacles(root, moves))).map((it) => it.title);

  beforeAll(async () => {
    directory = await mkdtemp(join(tmpdir(), "geyserite-pins-"));
    const upstream = join(directory, "upstream");
    root = join(directory, "root");
    await run(directory, "init", "-qb", "main", upstream);
    const save = async (text: string) => {
      await Bun.write(join(upstream, "a"), text);
      await run(upstream, "add", ".");
      await run(upstream, "commit", "-qm", text);
      return await run(upstream, "rev-parse", "HEAD");
    };
    first = await save("1");
    second = await save("2");
    await run(upstream, "checkout", "-q", "-b", "side", first);
    side = await save("3");
    await run(directory, "init", "-qb", "main", root);
    await run(root, "submodule", "--quiet", "add", upstream, GEYSER);
    await run(join(root, GEYSER), "checkout", "-q", first);
    await Bun.write(join(root, DATA, "ported.json"), '{ "Geyser": { "a": "b" } }\n');
    await Bun.write(join(root, DATA, "target.json"), "{}\n");
    await run(root, "add", ".");
    await run(root, "commit", "-qm", "start");
  });
  afterAll(() => rm(directory, { recursive: true }));

  test("refuses what isn't there, and what would go back", async () => {
    expect(await obstacles(move(first, second))).toEqual([]);
    expect(await obstacles(move(first, "1".repeat(40)))).toEqual(["commits aren't there, fetch them"]);
    expect(await obstacles(move(second, side))).toEqual(["pins would go back or to another branch"]);
    expect(await obstacles(move(first, second, "tag"))).toEqual([]);
    expect(await obstacles(move(first, second, "build time"))).toEqual(["commits are only guessed from the time of the build, sync:resources --write remembers them"]);
  });

  test("refuses to write over changes", async () => {
    await Bun.write(join(root, GEYSER, "a"), "mine");
    expect(await obstacles(move(first, second))).toEqual(["files that the move writes have changes that aren't committed"]);
    await run(join(root, GEYSER), "checkout", "-q", "a");
  });

  test("moves the pin and stages it with the empty ledger", async () => {
    await Effect.runPromise(movePins(root, second, move(first, second)));
    expect(await run(root, "ls-files", "--stage", GEYSER)).toContain(second);
    expect(await run(join(root, GEYSER), "rev-parse", "HEAD")).toBe(second);
    expect((await run(root, "status", "--porcelain")).split("\n")).toEqual([`M  ${DATA}/ported.json`, `M  ${DATA}/target.json`, `M  ${GEYSER}`]);
    expect(await Bun.file(join(root, DATA, "target.json")).json()).toEqual({ geyser: second });
    expect(await Bun.file(join(root, DATA, "ported.json")).json()).toEqual({});
  });
});

const revision = (name: string, path: string, pinned: string | null, commit: string | null, version = "1"): PlannedRevision => ({
  name, path, pinned, before: { name, version: "1", commit: pinned, how: "tag" }, after: { name, version, commit, how: commit ? "tag" : "not found" }, onlyInPin: 0,
});
const plan = (files: Partial<PlannedFile>[], revisions: PlannedRevision[] = []): Plan => ({
  geyser: { from: "a", to: "b" }, revisions, leftOut: {},
  batches: [{ name: "Geyser/x", upstream: "Geyser", usesLater: [], files: files.map((it) => ({ upstream: "Geyser", path: "A.java", state: "done", rust: ["a.rs"], likely: [], missing: [], blob: "1", ...it }) as PlannedFile) }],
});

test("only submodules of our own that change are moved, dependencies first", () => {
  const revisions = [
    revision("math", "upstream/math", "1", "1"), revision("Protocol", "upstream/Protocol", "1", "2"), revision("adventure", "upstream/adventure", "1", null),
    revision("languages", `${GEYSER}/core/src/main/resources/languages`, "1", "2"),
  ];
  expect(findMoves(plan([], revisions)).map((it) => it.name)).toEqual(["Protocol", "Geyser"]);
});

test.each<[string, Plan, number]>([
  ["nothing", plan([{}]), 0],
  ["an open file", plan([{ state: "open" }]), 1],
  ["a value that a ported file doesn't mention", plan([{ missing: [{ member: "a", line: 1, kind: "number", value: "42", distance: "nowhere" }] }]), 1],
  ["the same in a file that somebody has compared", plan([{ compared: "a reviewer", missing: [{ member: "a", line: 1, kind: "number", value: "42", distance: "nowhere" }] }]), 0],
  ["a compared file that no Rust file names", plan([{ compared: "a reviewer", rust: [] }]), 1],
  ["a deleted file with a port", plan([{ blob: "gone", rust: ["a.rs"] }]), 1],
  ["a version without a commit, though it is the old one", plan([], [revision("math", "upstream/math", "1", null)]), 1],
  ["a new file without a port", plan([{ rust: [] }]), 1],
  ["a new file without a port, if somebody says why", plan([{ rust: [], because: "Rust has it in b.rs" }]), 0],
  ["a deleted file that never had a port", plan([{ rust: [], blob: "gone" }]), 0],
])("%s keeps the pin where it is", (_, it, problems) => {
  expect(findOpenWork(it)).toHaveLength(problems);
});

describe("sync:done", () => {
  const files = (...rust: string[][]) => plan(rust.map((it) => ({ rust: it }))).batches[0]!.files;

  test("takes files with a port, others only with a reason", () => {
    expect(refuseDone(files(["a.rs"]), undefined)).toBeNull();
    expect(refuseDone(files(["a.rs"], []), undefined)).toContain("No Rust file names 1 of these files:\n  A.java");
    expect(refuseDone(files([]), "Rust has it in b.rs")).toBeNull();
    expect(refuseDone(files([]), " ")).not.toBeNull();
  });

  test("a reason can't stand in for the comparison with a port", () => {
    expect(refuseDone(files(["a.rs"]), "looks fine")).toContain("one names A.java");
  });
});
