/**
 * What has to be true before the pins move
 */

import { Effect } from "effect";
import type { Explanations } from "../parity/explained.js";
import { compareMembers, compareRegistrations, readGeyserSources } from "../parity/run.js";
import { describe, type Unread } from "../parity/unread.js";
import { GONE } from "./ledger.js";
import { limited, type Plan, type PlannedFile } from "./plan.js";
import { compareResources } from "./resources.js";

export interface Problem {
  title: string;
  items: string[];
}

interface CheckInput {
  root: string;
  plan: Plan;
  rust: Map<string, string>;
  /** Where `rust` is from, if not from the working tree */
  rustCommit?: string | undefined;
  explained: Explanations;
  unread: Unread;
}

/** Nobody could find the port of such a file, so it can't be done just like that */
const hasNoPort = ({ rust, blob }: PlannedFile) => rust.length === 0 && blob !== GONE;
const needsReason = (file: PlannedFile) => file.state === "done" && hasNoPort(file) && !file.because;

/** Why `sync:done` can't take these files */
export function refuseDone(files: PlannedFile[], because: string | undefined): string | null {
  if (because !== undefined && !because.trim()) return "--because needs a reason";
  const without = files.filter(hasNoPort);
  if (because) {
    const named = files.filter((it) => !hasNoPort(it));
    return named.length > 0 ? `--because is for files that no Rust file names, but one names ${limited(named.map((it) => it.path), 5)}` : null;
  }
  if (without.length === 0) return null;
  const list = without.slice(0, 40).map((it) => `  ${it.path}${it.likely.length > 0 ? ` (maybe ${limited(it.likely, 3)})` : ""}`);
  return `No Rust file names ${without.length} of these files:\n${list.join("\n")}${without.length > 40 ? `\n  and ${without.length - 40} more` : ""}
Add "Ported from:" where the port is. If there is none, say why with --because, file by file.`;
}

/** What the plan itself says */
export function findOpenWork(plan: Plan): Problem[] {
  const files = plan.batches.flatMap((batch) => batch.files);
  return withItems([
    { title: "files of the range are open (bun run sync:done <file> after porting one)", items: files.filter((file) => file.state === "open").map((file) => `${file.upstream}: ${file.path}`) },
    {
      title: "new things in files that are done aren't mentioned in Rust (port them, or explain them in data/explained.json)",
      items: files.filter((file) => file.state === "done" && !file.compared).flatMap((file) => file.missing.map((it) => ({ file, ...it })))
        // First what no Rust file has at all
        .sort((a, b) => Number(a.distance === "elsewhere") - Number(b.distance === "elsewhere"))
        .map(({ file, line, kind, value, distance }) => `${file.path}:${line} ${kind} ${value}${distance === "elsewhere" ? " (only in Rust files of other classes)" : ""}`),
    },
    {
      title: "files are done, but no Rust file names them (add the header, or bun run sync:done <file> --because <reason>)",
      items: files.filter(needsReason).map((file) => `${file.upstream}: ${file.path}${file.likely.length > 0 ? ` (maybe ${file.likely.join(", ")})` : ""}`),
    },
    { title: "files that Java has deleted are still named by Rust files", items: files.filter((file) => file.blob === GONE && file.rust.length > 0).map((file) => `${file.path}: ${file.rust.join(", ")}`) },
    {
      title: "dependencies have a version whose commit wasn't found, look it up and write it into data/versions.json",
      items: plan.revisions.filter(({ after }) => !after.commit).map(({ name, after }) => `${name} ${after.version}`),
    },
  ]);
}

/** What `compared` keeps out of the open work, so that nobody takes it for proven name by name */
export const countCompared = (plan: Plan) => {
  const files = plan.batches.flatMap((batch) => batch.files).filter((file) => file.state === "done" && file.compared);
  return { files: files.length, names: files.reduce((sum, file) => sum + file.missing.length, 0) };
};

export const withItems = (problems: Problem[]) => problems.filter((it) => it.items.length > 0);

export const findProblems = Effect.fn("findProblems")(function* ({ root, plan, rust, rustCommit, explained, unread }: CheckInput) {
  const revisions = plan.revisions.map(({ after }) => after);
  const [java, differences] = yield* Effect.all([readGeyserSources(plan.geyser.to), compareResources(root, plan.geyser.to, revisions)], { concurrency: 2 });
  const registrations = yield* compareRegistrations(java, rust, revisions, rustCommit);
  const { open, gaps } = compareMembers(java, rust, explained);
  return [...findOpenWork(plan), ...withItems([
    { title: "copied or generated files differ (bun run sync:resources --write)", items: differences.map((file) => `${file.problem}: ${file.path}`) },
    { title: "registrations differ", items: registrations.map((finding) => `${finding.subject}: ${finding.problem} (${finding.rust})`) },
    { title: "confirmed gaps are left", items: gaps.map((it) => `${it.javaPath}:${it.line} ${it.member}: ${it.reason}`) },
    { title: "findings of bun run parity are new", items: unread.compare(open).fresh.map((it) => `${it.javaPath}:${it.line} ${describe(it)}`) },
  ])];
});
