/**
 * What a move of the Geyser pin needs: every changed file with the Rust code it belongs to, in an order
 * in which each batch finds what it needs
 */

import { basename } from "path";
import { Effect } from "effect";
import { NOT_PORTED } from "../config.js";
import { type ChangedFile, git, listChanges, listFiles, readBlobs } from "../git.js";
import { Comparison, indexRust, memberName, type ParityFinding, type RustIndex } from "../parity/compare.js";
import type { Coverage } from "../parity/coverage.js";
import type { Explanations } from "../parity/explained.js";
import { compareSources, type JavaChange } from "./members.js";
import { readGeyserSources } from "../parity/run.js";
import { comparedBy, contentOf, GONE, type Ledger, reasonOf } from "./ledger.js";
import { findUses, orderBatches } from "./order.js";
import { findReached, readLibraries } from "./reached.js";
import { findPlaces, readTypes } from "./places.js";
import { DEPENDENCIES, findRevisions, GEYSER, outOfScope, type Revision, type Upstream } from "./upstreams.js";

/**
 * `open`: has to be ported or checked.
 * `done`: `sync:done` says that exactly this content is ported.
 * `nothing`: needs no work, `reason` says why.
 */
export type State = "open" | "done" | "nothing";

export interface PlannedMember {
  name: string;
  change: "added" | "removed" | "changed";
  line: number;
  /** `file:line` of the functions with this name in the port of the class */
  rust: string[];
}

export interface PlannedFile {
  upstream: string;
  path: string;
  status: ChangedFile["status"];
  added: number;
  removed: number;
  state: State;
  reason?: string;
  /** The files whose header names the Java file */
  rust: string[];
  /** If there are none, the files with a type of the same name. Somebody has to look whether they are the port. */
  likely: string[];
  /** Why a file that is done has no Rust file */
  because?: string;
  /** Who has read all of a file that is done against Rust */
  compared?: string;
  members: PlannedMember[];
  /** What the new version mentions, the old one didn't, and the Rust code doesn't either */
  missing: Pick<ParityFinding, "member" | "line" | "kind" | "value" | "owner" | "distance">[];
  /** The content to port */
  blob: string;
  /** What has shown that the port of the class works, for classes of Geyser that somebody has looked at */
  proof: string | null;
}

export interface PlannedBatch {
  name: string;
  upstream: string;
  usesLater: string[];
  files: PlannedFile[];
}

export interface PlannedRevision {
  name: string;
  path: string;
  /** What our submodule is at */
  pinned: string | null;
  /** What the old and the new Geyser build with */
  before: Revision;
  after: Revision;
  /** Commits that our submodule has, but the wanted one doesn't. Then the pin has to go back, or to another branch. */
  onlyInPin: number;
}

export interface Plan {
  geyser: { from: string; to: string };
  revisions: PlannedRevision[];
  batches: PlannedBatch[];
  /** Upstream -> reason -> the files that need no work because of it */
  leftOut: Record<string, Record<string, string[]>>;
}

const pathFromPackage = (path: string) => path.replace(/^.*?src\/main\/java(?:-templates)?\//, "");

interface Sources {
  upstream: Upstream;
  changes: ChangedFile[];
  before: Map<string, string>;
  after: Map<string, string>;
  /** Path -> id of the content after */
  blobs: Map<string, string>;
  /** Every Java file, before or after */
  paths: string[];
}

const readSources = Effect.fn("readSources")(function* (root: string, upstream: Upstream, from: string, to: string) {
  const repository = `${root}/${upstream.path}`;
  const [changes, old, blobs] = yield* Effect.all([
    listChanges(repository, from, to), listFiles(repository, from), listFiles(repository, to),
  ], { concurrency: 3 });
  const java = changes.filter(({ path }) => path.endsWith(".java"));
  const ids = (files: Map<string, string>) => java.flatMap(({ path }) => files.get(path) ?? []);
  const contents = yield* readBlobs(repository, [...ids(old), ...ids(blobs)]);
  const decoder = new TextDecoder();
  const texts = (files: Map<string, string>) =>
    new Map(java.flatMap(({ path }) => (files.has(path) ? [[path, decoder.decode(contents.get(files.get(path)!))] as const] : [])));
  const paths = [...new Set([...old.keys(), ...blobs.keys()])].filter((it) => it.endsWith(".java"));
  return { upstream, changes, before: texts(old), after: texts(blobs), blobs, paths } satisfies Sources;
});

interface Places {
  rust: RustIndex;
  comparison: Comparison;
  /** Files of libraries that Geyser uses, as `<library>/<path>` */
  reached: Set<string>;
  /** Name of a Rust type -> files */
  types: Map<string, string[]>;
}

function planFile(sources: Sources, change: ChangedFile, { rust, comparison, reached, types }: Places, { ledger, explained, coverage }: Pick<PlanInput, "ledger" | "explained" | "coverage">): PlannedFile {
  const { upstream, before, after, blobs } = sources;
  const { path } = change;
  const ported = rust.ports.get(pathFromPackage(path)) ?? [];
  const likely = ported.length > 0 ? [] : findPlaces(basename(path, ".java"), types, upstream.crate);
  const blob = blobs.get(path) ?? GONE;
  const file: PlannedFile = { upstream: upstream.name, ...change, state: "open", rust: ported, likely, members: [], missing: [], blob, proof: upstream === GEYSER ? coverage.proofOf(path) : null };
  const settle = (reason: string): PlannedFile => ({ ...file, state: "nothing", reason });

  const reason = outOfScope(upstream, path);
  if (reason) return settle(reason);
  if (!path.endsWith(".java")) return settle("are resources, sync:resources compares them");
  const notPorted = NOT_PORTED.find(({ pattern }) => pattern.test(`/${path}`))?.reason;
  if (notPorted) return settle(notPorted);

  if (change.status === "deleted") {
    if (ported.length + likely.length === 0) return settle("are gone, and no Rust file has them");
  } else if (upstream !== GEYSER && ported.length === 0 && !reached.has(`${upstream.name}/${path}`)) {
    return settle("aren't used by Geyser, nor by anything it uses");
  } else {
    const source = after.get(path)!;
    const difference: JavaChange = before.has(path) ? compareSources(before.get(path)!, source) : compareSources("", source);
    if (difference.kind === "none") return settle("differ only in comments, imports or annotations for the compiler");
    const { findings, methods } = comparison.compareClass(path);
    const rustOf = new Map(methods.map((it) => [`${it.member}:${it.line}`, it.rust]));
    file.members = difference.members.map(({ name, change: kind, line, member }) => {
      return { name: name.split(".").slice(1).join("."), change: kind, line, rust: rustOf.get(`${memberName(member)}:${line}`) ?? [] };
    });
    // Several enum values can be on one line
    const fresh = new Map(difference.members.map((it) => [`${memberName(it.member)}:${it.line}`, it.newFacts]));
    // What isn't a fact of the Java method counts if the method has changed
    const isFresh = ({ member, line, kind, value }: ParityFinding) => {
      const facts = fresh.get(`${member}:${line}`);
      return !!facts && (["condition", "method", "order"].includes(kind) || facts.has(`${kind}:${value}`));
    };
    file.missing = findings.filter((it) => isFresh(it) && (explained.find(it)?.gap ?? !explained.find(it)))
      .map(({ member, line, kind, value, owner, distance }) => ({ member, line, kind, value, owner, distance }));
  }
  const entry = ledger[upstream.name]?.[path];
  return contentOf(entry) === blob ? { ...file, state: "done", because: reasonOf(entry), compared: comparedBy(entry) } : file;
}

export interface PlanInput {
  root: string;
  from: string;
  to: string;
  rust: Map<string, string>;
  ledger: Ledger;
  explained: Explanations;
  coverage: Coverage;
  /** Upstream -> commit that our submodule is at */
  pins: Map<string, string>;
}

export const makePlan = Effect.fn("makePlan")(function* (input: PlanInput) {
  const { root, from, to, rust, pins } = input;
  const [before, after] = yield* Effect.all([findRevisions(root, from), findRevisions(root, to)], { concurrency: 2 });
  const revisions = yield* Effect.forEach(DEPENDENCIES, Effect.fnUntraced(function* (it, i) {
    const [pinned, wanted] = [pins.get(it.name) ?? null, after[i]!.commit];
    const onlyInPin = pinned && wanted ? Number(yield* git(`${root}/${it.path}`, "rev-list", "--count", `${wanted}..${pinned}`)) : 0;
    return { name: it.name, path: it.path, pinned, before: before[i]!, after: after[i]!, onlyInPin } satisfies PlannedRevision;
  }), { concurrency: 4 });

  // Our pin decides what is ported, not what the old Geyser would have needed
  const moved = DEPENDENCIES.flatMap((upstream, i) => {
    const [start, end] = [pins.get(upstream.name) ?? before[i]!.commit, after[i]!.commit];
    return upstream.sources && start && end && start !== end ? [{ upstream, start, end }] : [];
  });
  const [java, libraries] = yield* Effect.all([
    readGeyserSources(to), readLibraries(root, new Map(after.flatMap(({ name, commit }) => (commit ? [[name, commit] as const] : [])))),
  ], { concurrency: 2 });
  const all = yield* Effect.all([
    ...moved.map(({ upstream, start, end }) => readSources(root, upstream, start, end)), readSources(root, GEYSER, from, to),
  ], { concurrency: 4 });

  const index = indexRust(rust, all.flatMap((it) => it.paths));
  const comparison = new Comparison(new Map([...java, ...all.flatMap((it) => [...it.after])]), index);
  const places: Places = { rust: index, comparison, reached: findReached(java, libraries), types: readTypes(rust) };
  input.explained.checkJava(java);
  const leftOut: Plan["leftOut"] = {};
  const batches: PlannedBatch[] = [];
  for (const sources of all) {
    const files = sources.changes.map((it) => planFile(sources, it, places, input));
    const byPath = new Map(files.filter((it) => it.state !== "nothing").map((it) => [it.path, it]));
    for (const { reason, path } of files) if (reason) ((leftOut[sources.upstream.name] ??= {})[reason] ??= []).push(path);
    const texts = new Map([...byPath.keys()].map((path) => [path, sources.after.get(path) ?? sources.before.get(path)!]));
    const isGeyser = sources.upstream === GEYSER;
    const ordered = isGeyser ? orderBatches(byPath.keys(), findUses(texts)) : byPath.size > 0 ? [{ area: "all", files: [...byPath.keys()].sort(), usesLater: [] }] : [];
    for (const { area, files: paths, usesLater } of ordered) {
      batches.push({ name: `${sources.upstream.name}/${area}`, upstream: sources.upstream.name, usesLater, files: paths.map((it) => byPath.get(it)!) });
    }
  }
  return { geyser: { from, to }, revisions, batches, leftOut } satisfies Plan;
});

export const short = (commit: string | null) => commit?.slice(0, 9) ?? "-";
const cell = (text: string) => text.replace(/\|/g, "\\|").replace(/\n/g, "\\n");
export const limited = (items: string[], count: number) => items.slice(0, count).join(", ") + (items.length > count ? ` and ${items.length - count} more` : "");

export function countStates(plan: Plan): Record<Exclude<State, "nothing">, number> {
  const files = plan.batches.flatMap((it) => it.files);
  return { open: files.filter((it) => it.state === "open").length, done: files.filter((it) => it.state === "done").length };
}

export function formatPlan(plan: Plan): string {
  const { open, done } = countStates(plan);
  const files = plan.batches.flatMap((it) => it.files);
  const lines = [
    `# Geyser ${short(plan.geyser.from)} to ${short(plan.geyser.to)}`, "",
    `${open} files are open and ${done} are done, in ${plan.batches.length} batches. Take the batches from top to bottom.`,
    "Generated by `bun run sync:plan`, the JSON file next to it has every member and every finding.", "",
    "| Upstream | Our pin | Old Geyser | New Geyser | Version | Found by |", "|---|---|---|---|---|---|",
    ...plan.revisions.map(({ name, pinned, before, after, onlyInPin }) => {
      const note = `${after.how === "not found" ? "**not found, look it up**" : after.how}${onlyInPin > 0 ? `, **our pin has ${onlyInPin} commits that it doesn't have**` : ""}`;
      const mark = pinned && before.commit && pinned !== before.commit ? `**${short(pinned)}**` : short(pinned);
      return `| ${name} | ${mark} | ${short(before.commit)} | ${short(after.commit)} | ${after.version ?? "-"} | ${note} |`;
    }), "",
    "A bold pin isn't what the pinned Geyser builds with. A commit found by build time is the newest one of all",
    "branches at that time; compare it with the sources jar if anything looks odd.", "",
    "| # | Batch | Files | Open | New things that Rust doesn't mention | Also uses later batches |", "|---|---|---|---|---|---|",
    ...plan.batches.map(({ name, files: own, usesLater }, i) =>
      `| ${i + 1} | ${name} | ${own.length} | ${own.filter((it) => it.state === "open").length} | ${own.reduce((sum, it) => sum + it.missing.length, 0)} | ${limited(usesLater, 4)} |`), "",
    "## No work", "", ...Object.entries(plan.leftOut).flatMap(([name, reasons]) => [
      `${name}:`, "", ...Object.entries(reasons).sort((a, b) => b[1].length - a[1].length)
        .map(([reason, { length, 0: first }]) => `- ${length === 1 ? basename(first!) : `${length} files`}: ${reason}`), "",
    ]),
  ];
  plan.batches.forEach(({ name, files: own }, i) => {
    lines.push(`## ${i + 1}. ${name}`, "", "| Java | Lines | Rust | Proven by | Changed | Not mentioned in Rust |", "|---|---|---|---|---|---|");
    for (const it of own) {
      const mark = it.state === "done" ? "done: " : it.status === "changed" ? "" : `**${it.status}** `;
      const members = it.members.map(({ name: member, change, line, rust }) => `${{ added: "+", removed: "-", changed: "" }[change]}${member}:${line}${rust[0] ? ` (${rust[0].split("/").at(-1)})` : ""}`);
      const missing = it.missing.map(({ value, owner, line }) => `${owner ? `${owner}.` : ""}${value.slice(0, 60)}:${line}`);
      const rust = it.rust.map((file) => file.replace(/^crates\//, ""));
      lines.push(`| ${mark}${it.path.replace(/^.*src\/main\/java(?:-templates)?\/org\//, "")} | +${it.added} -${it.removed} | ${limited(rust, 3) || (it.likely.length > 0 ? `**none**, maybe ${limited(it.likely.map((file) => file.replace(/^crates\//, "")), 3)}` : "**none**")} | ${it.proof ?? ""} | ${cell(limited(members, 8))} | ${cell(limited(missing, 6))} |`);
    }
    lines.push("");
  });
  if (files.length === 0) lines.push("Nothing to port.", "");
  return lines.join("\n");
}
