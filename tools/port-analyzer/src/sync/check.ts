/**
 * What has to be true before the pins move
 */

import { Effect } from "effect";
import type { Explanations } from "../parity/explained.js";
import { compareMembers, compareRegistrations, readGeyserSources } from "../parity/run.js";
import { describe, type Unread } from "../parity/unread.js";
import { GONE } from "./ledger.js";
import type { Plan } from "./plan.js";
import { compareResources } from "./resources.js";

export interface Problem {
  title: string;
  items: string[];
}

interface CheckInput {
  root: string;
  plan: Plan;
  rust: Map<string, string>;
  explained: Explanations;
  unread: Unread;
}

/** What the plan itself says */
export function findOpenWork(plan: Plan): Problem[] {
  const files = plan.batches.flatMap((batch) => batch.files);
  return withItems([
    { title: "files of the range are open (bun run sync:done <file> after porting one)", items: files.filter((file) => file.state === "open").map((file) => `${file.upstream}: ${file.path}`) },
    {
      title: "new things in files that are done aren't mentioned in Rust (port them, or explain them in data/explained.json)",
      items: files.filter((file) => file.state === "done").flatMap((file) => file.missing.map((it) => ({ file, ...it })))
        // First what no Rust file has at all
        .sort((a, b) => Number(a.distance === "elsewhere") - Number(b.distance === "elsewhere"))
        .map(({ file, line, kind, value, distance }) => `${file.path}:${line} ${kind} ${value}${distance === "elsewhere" ? " (only in Rust files of other classes)" : ""}`),
    },
    { title: "files that Java has deleted are still named by Rust files", items: files.filter((file) => file.blob === GONE && file.rust.length > 0).map((file) => `${file.path}: ${file.rust.join(", ")}`) },
    {
      title: "dependencies have a version whose commit wasn't found, look them up",
      items: plan.revisions.filter(({ before, after }) => !after.commit && before.version !== after.version).map(({ name, after }) => `${name} ${after.version}`),
    },
  ]);
}

export const withItems = (problems: Problem[]) => problems.filter((it) => it.items.length > 0);

export const findProblems = Effect.fn("findProblems")(function* ({ root, plan, rust, explained, unread }: CheckInput) {
  const revisions = plan.revisions.map(({ after }) => after);
  const [java, differences] = yield* Effect.all([readGeyserSources(plan.geyser.to), compareResources(root, plan.geyser.to, revisions)], { concurrency: 2 });
  const registrations = yield* compareRegistrations(java, rust, revisions);
  const { open, gaps } = compareMembers(java, rust, explained);
  return [...findOpenWork(plan), ...withItems([
    { title: "copied or generated files differ (bun run sync:resources --write)", items: differences.map((file) => `${file.problem}: ${file.path}`) },
    { title: "registrations differ", items: registrations.map((finding) => `${finding.subject}: ${finding.problem} (${finding.rust})`) },
    { title: "confirmed gaps are left", items: gaps.map((it) => `${it.javaPath}:${it.line} ${it.member}: ${it.reason}`) },
    { title: "findings of bun run parity are new", items: unread.compare(open).fresh.map((it) => `${it.javaPath}:${it.line} ${describe(it)}`) },
  ])];
});
