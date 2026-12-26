#!/usr/bin/env bun
/**
 * Compares what each Java method, field and enum value mentions with its port, and the registered packets. See README.md.
 */

import { basename, join, relative } from "path";
import { parseArgs } from "util";
import { Console, Effect } from "effect";
import { NOTHING, readCoverage } from "./src/parity/coverage.js";
import { compareMembers, compareRegistrations, readGeyserSources } from "./src/parity/run.js";
import { describe, readUnread, writeUnread } from "./src/parity/unread.js";
import { findRevisions } from "./src/sync/upstreams.js";
import { findGeyserCommit, OUTPUT, readExplanations, readRustSources, ROOT, runCommand, UsageError } from "./src/workspace.js";

const USAGE = `Usage: bun run parity [Java class...] [options]

Without a class it lists all findings in output/parity.json and fails if there are new ones.
A finding is a place to read. Port what is missing, or say in data/explained.json why nothing is.

  --to <commit>     Geyser commit to compare with (default: the one in data/target.json)
  --rust <commit>   Compare an older commit of this repository instead of the working tree
  --map             Show which Rust function belongs to each Java method of the classes
  --accept          Put the findings that nobody has read yet into data/unread.json`;

const { values: options, positionals: classes } = parseArgs({
  allowPositionals: true,
  options: {
    to: { type: "string", default: "target" }, rust: { type: "string" }, map: { type: "boolean", default: false },
    accept: { type: "boolean", default: false }, help: { type: "boolean", short: "h", default: false },
  },
});

const compare = Effect.gen(function* () {
  const commit = yield* findGeyserCommit(options.to);
  const [java, rust, explanations, revisions, unread, coverage] = yield* Effect.all([
    readGeyserSources(commit), readRustSources(options.rust), readExplanations, findRevisions(ROOT, commit), readUnread, readCoverage,
  ], { concurrency: 6 });
  const { ported, ...report } = compareMembers(java, rust, explanations);
  const registrations = yield* compareRegistrations(java, rust, revisions);

  if (classes.length > 0) {
    const isWanted = (path: string) => classes.includes(basename(path, ".java"));
    const unknown = classes.filter((name) => ![...java.keys()].some((path) => basename(path, ".java") === name));
    if (unknown.length > 0) return yield* new UsageError({ message: `Geyser ${commit} has no class ${unknown.join(", ")}` });
    const unported = [...java.keys()].filter((path) => isWanted(path) && !ported.has(path));
    for (const path of [...java.keys()].filter(isWanted)) yield* Console.log(`${path}: ${coverage.proofOf(path) ?? "nobody has looked how it is proven"}`);
    const findings = [...report.open, ...report.gaps].filter((it) => isWanted(it.javaPath));
    for (const it of findings) yield* Console.log(`${basename(it.javaPath)}:${it.line} ${it.member}: ${it.kind} ${it.owner ? `${it.owner}.` : ""}${it.value} is ${it.distance === "nowhere" ? "nowhere in Rust" : "only in Rust files of other classes"}`);
    if (options.map) for (const it of report.members.filter((member) => isWanted(member.javaPath))) {
      yield* Console.log(`${basename(it.javaPath)}:${it.line} ${it.member}(${it.parameters}) -> ${it.rust.join(", ") || "no function with this name"}`);
    }
    for (const path of unported) yield* Console.log(`No Rust file names ${path}, so there is nothing to compare`);
    yield* Console.log(`${findings.length} findings`);
    return findings.length + unported.length === 0;
  }

  if (options.accept) {
    yield* writeUnread(report.open);
    yield* Console.log(`${report.open.length} findings are in data/unread.json`);
    return true;
  }
  const { fresh, gone } = unread.compare(report.open);
  const file = join(OUTPUT, "parity.json");
  yield* Effect.promise(() => Bun.write(file, `${JSON.stringify({ geyser: commit, registrations, fresh, ...report }, null, 1)}\n`));
  const explained = report.explained.reduce((sum, it) => sum + it.count, 0);
  const mapped = report.members.filter((it) => it.rust.length > 0).length;
  yield* Console.log(`Geyser ${commit}
${report.members.length} Java methods of ported classes, ${mapped} have a Rust function with the same name
${report.open.length + explained + report.gaps.length} differences: ${explained} explained, ${report.open.length - fresh.length} nobody has read yet, ${fresh.length} new
${registrations.length} differences of registered packets, ${report.gaps.length} confirmed gaps`);
  for (const it of registrations) yield* Console.log(`  ${it.subject}: ${it.problem} (${it.rust})`);
  const gaps = Map.groupBy(report.gaps, (it) => it.reason);
  for (const [reason, [first]] of gaps) yield* Console.log(`  ${first!.javaPath}:${first!.line} ${first!.member}: ${reason}`);
  for (const it of fresh.slice(0, 60)) yield* Console.log(`  ${it.javaPath}:${it.line} ${describe(it)}`);
  const proofs = Map.groupBy(java.keys(), (path) => coverage.proofOf(path));
  yield* Console.log(`Proven by unit tests only: ${proofs.get("unit")?.length ?? 0} classes, by nothing: ${(proofs.get(NOTHING) ?? []).map((it) => basename(it, ".java")).join(", ")}`);
  const unknown = coverage.unknown(java.keys());
  if (unknown.length > 0) yield* Console.log(`Java has no class ${unknown.join(", ")} of data/coverage.json any more`);
  if (gone > 0) yield* Console.log(`${gone} findings of data/unread.json are gone, --accept takes them out`);
  for (const it of explanations.unused()) yield* Console.log(`  explains nothing any more: ${[it.class].flat().join(", ")} ${it.member ?? ""} ${[it.value ?? ""].flat().join(", ")}`);
  yield* Console.log(`Written to ${relative(process.cwd(), file)}`);
  return fresh.length + report.gaps.length === 0 && registrations.length === 0 && explanations.unused().length + unknown.length === 0;
});

if (options.help) console.log(USAGE);
else runCommand(compare);
