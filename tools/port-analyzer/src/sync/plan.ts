/**
 * What a move of the Geyser pin needs: every changed file with the Rust code it belongs to, in an order
 * in which each batch finds what it needs
 */

import { basename } from "path";
import { Effect } from "effect";
import { NOT_PORTED } from "../config.js";
import { type ChangedFile, listChanges, listFiles, readBlobs } from "../git.js";
import { compareClass, indexRust, mapMembers, type ParityFinding, type RustIndex } from "../parity/compare.js";
import type { Coverage } from "../parity/coverage.js";
import type { Explanations } from "../parity/explained.js";
import { compareSources, type JavaChange } from "./members.js";
import { GONE, type Ledger } from "./ledger.js";
import { findUses, orderBatches } from "./order.js";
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
  rust: string[];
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

function planFile(sources: Sources, change: ChangedFile, rust: RustIndex, { ledger, explained, coverage }: Pick<PlanInput, "ledger" | "explained" | "coverage">): PlannedFile {
  const { upstream, before, after, blobs } = sources;
  const { path } = change;
  const ported = rust.ports.get(pathFromPackage(path)) ?? [];
  const blob = blobs.get(path) ?? GONE;
  const file: PlannedFile = { upstream: upstream.name, ...change, state: "open", rust: ported, members: [], missing: [], blob, proof: upstream === GEYSER ? coverage.proofOf(path) : null };
  const settle = (reason: string): PlannedFile => ({ ...file, state: "nothing", reason });

  const reason = outOfScope(upstream, path);
  if (reason) return settle(reason);
  if (!path.endsWith(".java")) return settle("are resources, sync:resources compares them");
  const notPorted = NOT_PORTED.find(({ pattern }) => pattern.test(`/${path}`))?.reason;
  if (notPorted) return settle(notPorted);

  if (change.status === "deleted") {
    if (ported.length === 0) return settle("are gone, and no Rust file names them");
  } else if (change.status === "changed" && upstream !== GEYSER && ported.length === 0) {
    return settle("changed, but no Rust file claims to port them, so nothing gets outdated");
  } else {
    const source = after.get(path)!;
    const difference: JavaChange = before.has(path) ? compareSources(before.get(path)!, source) : compareSources("", source);
    if (difference.kind === "none") return settle("differ only in comments or imports");
    const rustOf = new Map(mapMembers(path, source, rust).map((it) => [`${it.member}:${it.line}`, it.rust]));
    const isNested = (type: string) => type.includes(".");
    file.members = difference.members.map(({ name, change: kind, line, member }) => {
      const short = `${isNested(member.type) ? `${member.type.split(".").slice(1).join(".")}.` : ""}${member.name}`;
      return { name: name.split(".").slice(1).join("."), change: kind, line, rust: rustOf.get(`${short}:${line}`) ?? [] };
    });
    const fresh = new Map(difference.members.map((it) => [it.line, it.newFacts]));
    file.missing = compareClass(path, source, rust)
      .filter((it) => fresh.get(it.line)?.has(`${it.kind}:${it.value}`) && (explained.find(it)?.gap ?? !explained.find(it)))
      .map(({ member, line, kind, value, owner, distance }) => ({ member, line, kind, value, owner, distance }));
  }
  return ledger[upstream.name]?.[path] === blob ? { ...file, state: "done" } : file;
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
  const revisions = DEPENDENCIES.map((it, i): PlannedRevision => ({
    name: it.name, path: it.path, pinned: pins.get(it.name) ?? null, before: before[i]!, after: after[i]!,
  }));

  // Our pin decides what is ported, not what the old Geyser would have needed
  const moved = DEPENDENCIES.flatMap((upstream, i) => {
    const [start, end] = [pins.get(upstream.name) ?? before[i]!.commit, after[i]!.commit];
    return upstream.sources && start && end && start !== end ? [{ upstream, start, end }] : [];
  });
  const all = yield* Effect.all([
    ...moved.map(({ upstream, start, end }) => readSources(root, upstream, start, end)), readSources(root, GEYSER, from, to),
  ], { concurrency: 4 });

  const index = indexRust(rust, all.flatMap((it) => it.paths));
  const leftOut: Plan["leftOut"] = {};
  const batches: PlannedBatch[] = [];
  for (const sources of all) {
    const files = sources.changes.map((it) => planFile(sources, it, index, input));
    const byPath = new Map(files.filter((it) => it.state !== "nothing").map((it) => [it.path, it]));
    for (const { reason, path } of files) if (reason) ((leftOut[sources.upstream.name] ??= {})[reason] ??= []).push(path);
    const java = new Map([...byPath.keys()].map((path) => [path, sources.after.get(path) ?? sources.before.get(path)!]));
    const isGeyser = sources.upstream === GEYSER;
    const ordered = isGeyser ? orderBatches(byPath.keys(), findUses(java)) : byPath.size > 0 ? [{ area: "all", files: [...byPath.keys()].sort(), usesLater: [] }] : [];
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
    ...plan.revisions.map(({ name, pinned, before, after }) => {
      const note = after.how === "not found" ? "**not found, look it up**" : after.how;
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
      lines.push(`| ${mark}${it.path.replace(/^.*src\/main\/java(?:-templates)?\/org\//, "")} | +${it.added} -${it.removed} | ${limited(rust, 3) || "**none**"} | ${it.proof ?? ""} | ${cell(limited(members, 8))} | ${cell(limited(missing, 6))} |`);
    }
    lines.push("");
  });
  if (files.length === 0) lines.push("Nothing to port.", "");
  return lines.join("\n");
}
