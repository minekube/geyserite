#!/usr/bin/env bun
/**
 * Compares what each Java method, field and enum value mentions with its port, and the registered packets. See README.md.
 */

import { basename, join, relative } from "path";
import { parseArgs } from "util";
import { Console, Effect } from "effect";
import { NOTHING, readEvidence } from "./src/parity/coverage.js";
import { compareMembers, compareRegistrations, readGeyserSources } from "./src/parity/run.js";
import { compareChange, measure, type Shares } from "./src/parity/changes.js";
import { MISTAKES } from "./src/parity/mutations.js";
import { writeMeasured } from "./src/report/measured.js";
import { limited } from "./src/sync/plan.js";
import { describe, readUnread, writeUnread } from "./src/parity/unread.js";
import { findRevisions } from "./src/sync/upstreams.js";
import { findGeyserCommit, OUTPUT, readExplanations, readRustSources, ROOT, runCommand, UsageError, writeExplanations } from "./src/workspace.js";

const USAGE = `Usage: bun run parity [Java class...] [options]

Without a class or option it lists all findings in output/parity.json and fails if there are new ones.
A finding is a place to read. Port what is missing, or say in data/explained.json why nothing is.

  --to <commit>     Geyser commit to compare with (default: the one in data/target.json)
  --rust <commit>   Compare an older commit of this repository instead of the working tree
  --since <commit>  Only what the work since this commit of ours has taken away: what Java has, the port had, and now
                    hasn't. Run it before a commit with HEAD, and for a branch with the commit it started from
  --measure         Put mistakes into a copy of our code and say which share of them this finds.
                    data/measured.json keeps it for bun run report
  --map             Show which Rust function belongs to each Java method of the classes
  --confirm         The reasons in data/explained.json for the classes are still right, though Java has changed there.
                    Without a class: for all reasons that are new
  --accept          Take what is gone out of data/unread.json, the list of findings that nobody has read yet
  --accept-new      Put new findings there as well. For a new kind of finding or a move to a newer Geyser, not for a port.
                    What no Rust file mentions stays new until it is ported or has a reason`;

const { values: options, positionals: classes } = parseArgs({
  allowPositionals: true,
  options: {
    to: { type: "string", default: "target" }, rust: { type: "string" }, map: { type: "boolean", default: false },
    since: { type: "string" }, measure: { type: "boolean", default: false }, confirm: { type: "boolean", default: false },
    accept: { type: "boolean", default: false }, "accept-new": { type: "boolean", default: false }, help: { type: "boolean", short: "h", default: false },
  },
});

const compare = Effect.gen(function* () {
  const commit = yield* findGeyserCommit(options.to);
  const [java, rust, explanations, revisions, unread, evidence] = yield* Effect.all([
    readGeyserSources(commit), readRustSources(options.rust), readExplanations, findRevisions(ROOT, commit), readUnread, readEvidence,
  ], { concurrency: 6 });
  const { ported, ...report } = compareMembers(java, rust, explanations);
  const registrations = yield* compareRegistrations(java, rust, revisions, options.rust);

  if (options.confirm) {
    const confirmed = classes.length > 0 ? classes.flatMap((name) => explanations.confirm(name)) : explanations.confirm(null);
    yield* writeExplanations(explanations);
    for (const it of confirmed) yield* Console.log(`${[it.class].flat().join(", ")} ${it.member ?? ""}: ${it.reason}`);
    yield* Console.log(`${confirmed.length} reasons are confirmed`);
    return true;
  }

  if (classes.length > 0) {
    const isWanted = (path: string) => classes.includes(basename(path, ".java"));
    const unknown = classes.filter((name) => ![...java.keys()].some((path) => basename(path, ".java") === name));
    if (unknown.length > 0) return yield* new UsageError({ message: `Geyser ${commit} has no class ${unknown.join(", ")}` });
    const unported = [...java.keys()].filter((path) => isWanted(path) && !ported.has(path));
    for (const path of [...java.keys()].filter(isWanted)) yield* Console.log(`${path}: ${evidence.all.proofOf(path) ?? "nobody has looked how it is proven"}`);
    const findings = [...report.open, ...report.gaps].filter((it) => isWanted(it.javaPath));
    for (const it of findings) yield* Console.log(`${basename(it.javaPath)}:${it.line} ${it.member}: ${it.kind} ${it.owner ? `${it.owner}.` : ""}${it.value} is ${it.distance === "nowhere" ? "nowhere in Rust" : "only in Rust files of other classes"}`);
    if (options.map) for (const it of report.members.filter((member) => isWanted(member.javaPath))) {
      yield* Console.log(`${basename(it.javaPath)}:${it.line} ${it.member}(${it.parameters}) -> ${it.rust.join(", ") || "no function with this name"}`);
    }
    for (const path of unported) yield* Console.log(`No Rust file names ${path}, so there is nothing to compare`);
    yield* Console.log(`${findings.length} findings`);
    return findings.length + unported.length === 0;
  }

  const { fresh, gone } = unread.compare(report.open);
  if (options.accept || options["accept-new"]) {
    const isFresh = new Set(options["accept-new"] ? [] : fresh);
    yield* writeUnread(report.open.filter((it) => !isFresh.has(it)));
    yield* Console.log(`${gone} are out of data/unread.json, ${fresh.length} new ones are ${options["accept-new"] ? "in it" : "not in it, read them"}`);
    return isFresh.size === 0;
  }
  const file = join(OUTPUT, "parity.json");
  yield* Effect.promise(() => Bun.write(file, `${JSON.stringify({ geyser: commit, registrations, fresh, ...report }, null, 1)}\n`));
  const explained = report.explained.reduce((sum, it) => sum + it.count, 0);
  const mapped = report.members.filter((it) => it.rust.length > 0).length;
  yield* Console.log(`Geyser ${commit}
${report.members.length} Java methods of ported classes, ${mapped} have a Rust function with the same name
${report.open.length + explained + report.gaps.length} differences: ${explained} explained, ${report.open.length - fresh.length} nobody has read yet, ${fresh.length} new
${registrations.length} differences of registered packets, ${report.gaps.length} confirmed gaps, ${report.weak.length} that most likely are none (weak in output/parity.json)`);
  for (const it of registrations) yield* Console.log(`  ${it.subject}: ${it.problem} (${it.rust})`);
  const gaps = Map.groupBy(report.gaps, (it) => it.reason);
  for (const [reason, [first]] of gaps) yield* Console.log(`  ${first!.javaPath}:${first!.line} ${first!.member}: ${reason}`);
  for (const it of fresh.slice(0, 60)) yield* Console.log(`  ${it.javaPath}:${it.line} ${describe(it)}`);
  const proofs = Map.groupBy(java.keys(), (path) => evidence.all.proofOf(path));
  yield* Console.log(`Proven by unit tests only: ${proofs.get("unit")?.length ?? 0} classes, by nothing: ${(proofs.get(NOTHING) ?? []).map((it) => basename(it, ".java")).join(", ")}`);
  // oracle.json also has classes that only the build of Geyser makes
  const unknown = evidence.scenes.unknown(java.keys());
  if (unknown.length > 0) yield* Console.log(`Java has no class ${unknown.join(", ")} of data/coverage.json any more`);
  if (gone > 0) yield* Console.log(`${gone} findings of data/unread.json are gone, --accept takes them out`);
  for (const it of explanations.stale()) yield* Console.log(`  ${it.java ? "Java has changed, is this still right?" : "new reason, --confirm it:"} ${[it.class].flat().join(", ")} ${it.member ?? ""}: ${it.reason}`);
  for (const it of explanations.unused()) yield* Console.log(`  explains nothing any more: ${[it.class].flat().join(", ")} ${it.member ?? ""} ${[it.value ?? ""].flat().join(", ")}`);
  yield* Console.log(`Written to ${relative(process.cwd(), file)}`);
  return fresh.length + report.gaps.length === 0 && registrations.length === 0 && explanations.unused().length + explanations.stale().length + unknown.length === 0;
});

const showChanges = Effect.gen(function* () {
  const [java, before, after] = yield* Effect.all([Effect.flatMap(findGeyserCommit(options.to), readGeyserSources), readRustSources(options.since), readRustSources(options.rust)], { concurrency: 3 });
  const { losses, orders, findings: strong, weak } = compareChange(java, before, after);
  const findings = [...strong, ...weak];
  for (const it of losses) yield* Console.log(`${it.path}:${it.line} ${it.member} lost ${limited(it.lost, 8)} (${limited(it.rust, 2)})`);
  for (const it of findings) yield* Console.log(`${it.javaPath}:${it.line} ${describe(it)} is new (${limited(it.rustFiles, 2)})`);
  for (const it of orders) for (const value of it.values) yield* Console.log(`${it.file}: ${value}`);
  yield* Console.log(`${losses.length} Java methods or classes lost something, ${orders.length} files have another order, ${findings.length} new differences. Look at each, a change can be right.`);
  return losses.length + orders.length + findings.length === 0;
});

const showMeasure = Effect.gen(function* () {
  const [java, rust] = yield* Effect.all([Effect.flatMap(findGeyserCommit(options.to), readGeyserSources), readRustSources(options.rust)], { concurrency: 2 });
  const percent = (part: number, all: number) => (all === 0 ? "-" : `${Math.round((part / all) * 100)}%`).padStart(5);
  const line = (name: string, { all, compared, changed }: Shares) => `${name.padEnd(52)}${String(all).padStart(6)}${percent(compared, all)}${percent(changed, all)}`;
  const total: Shares = { all: 0, compared: 0, changed: 0 };
  const inMethods: Shares = { ...total };
  yield* Console.log(`One mistake in each file that has a place for it. The share that is found by the comparison alone, as for a new
port, and by --since, when somebody makes the mistake later.
${"".padEnd(52)}${"count".padStart(6)}${"new".padStart(5)}${"later".padStart(5)}`);
  for (const it of measure(java, rust)) {
    yield* Console.log(line(MISTAKES[it.mistake], it.inPorts));
    for (const key of ["all", "compared", "changed"] as const) (total[key] += it.inPorts[key], inMethods[key] += it.inMethods[key]);
  }
  yield* Console.log(`${line("all", total)}\n${line("those in functions of a Java method", inMethods)}`);
  // Only what is measured on the sources as they are is worth remembering
  const { all: count, compared, changed } = inMethods;
  if (!options.rust) yield* writeMeasured({ date: new Date().toISOString().slice(0, 10), count, compared: compared / count, changed: changed / count });
  return true;
});

if (options.help) console.log(USAGE);
else runCommand(options.measure ? showMeasure : options.since ? showChanges : compare);
