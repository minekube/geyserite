/**
 * How far we are behind the upstreams: every commit since our pins, what it touches, and what is left of it
 *
 * What is left comes from the plan, so both always say the same.
 */

import { Effect } from "effect";
import { type Commit, git, listCommits, readBlobs } from "../git.js";
import { compareSources } from "./members.js";
import { countStates, limited, type Plan, type PlannedFile, short } from "./plan.js";
import { DEPENDENCIES, GEYSER, outOfScope, type Upstream } from "./upstreams.js";

/**
 * `open` and `done`: has files that the plan lists, and something or nothing is left to port.
 * `resources`: only files that `sync:resources` copies or generates from.
 * `replaced`: later commits have undone it, or changed the same files back.
 * `platforms`: only code of other platforms. `nothing`: only builds, tests, comments and documents.
 */
export type CommitState = "open" | "done" | "resources" | "replaced" | "platforms" | "nothing";

export interface CommitStatus extends Omit<Commit, "files"> {
  state: CommitState;
  /** Whether it changes which dependencies Geyser builds with */
  movesDependencies: boolean;
  files: { path: string; state: PlannedFile["state"]; methods: string[]; rust: string[] }[];
  /** Numbers of the batches in the plan */
  batches: number[];
}

export interface UpstreamStatus {
  name: string;
  path: string;
  /** Where our submodule is */
  pin: { commit: string; date: string } | null;
  /** What the newest Geyser builds with, or its own newest commit */
  wanted: { commit: string; date: string } | null;
  /** Commits that our pin has, but the wanted one doesn't. Then our pin is of another branch, or too new. */
  onlyInPin: number;
  commits: CommitStatus[];
  /** Commits that Geyser doesn't build with yet, null if this clone doesn't know the main branch */
  unused: number | null;
}

export interface Status {
  geyser: { pin: string; code: string; newest: string; date: string };
  /** Commits of Geyser after the one our code goes by */
  newerThanCode: number;
  upstreams: UpstreamStatus[];
}

const isResource = (path: string) => /\/src\/main\/resources\/|^texts\//.test(path) || path.endsWith(".nbt");
const isPlatform = (upstream: Upstream, path: string) => /another platform|parts that Standalone/.test(outOfScope(upstream, path) ?? "");

/** What a commit is about, without its content */
export function classify(upstream: Upstream, commit: Commit, planned: Map<string, PlannedFile>): CommitState {
  const states = commit.files.flatMap(({ path }) => planned.get(path)?.state ?? []);
  if (states.includes("open")) return "open";
  if (states.includes("done")) return "done";
  const counts = (path: string) => (upstream === GEYSER || upstream.sources) && path.endsWith(".java") && !outOfScope(upstream, path);
  if (commit.files.some(({ path }) => counts(path) && !planned.has(path))) return "replaced";
  if (commit.files.some(({ path }) => (upstream.sources ? isResource(path) && !outOfScope(upstream, path) : /\.(?:json|nbt|properties)$/.test(path)))) return "resources";
  if (commit.files.some(({ path }) => isPlatform(upstream, path))) return "platforms";
  return "nothing";
}

const dateOf = (repository: string, commit: string) => git(repository, "log", "-1", "--format=%cs", commit);

const readUpstream = Effect.fn("readUpstream")(function* (root: string, upstream: Upstream, pin: string | null, wanted: string | null, onlyInPin: number, plan: Plan) {
  const repository = `${root}/${upstream.path}`;
  const planned = new Map(plan.batches.flatMap((batch, i) => (batch.upstream === upstream.name ? batch.files.map((file) => [file.path, { file, batch: i + 1 }] as const) : [])));
  const leftOut = new Set(Object.values(plan.leftOut[upstream.name] ?? {}).flat());
  const known = new Map<string, PlannedFile>([
    ...[...leftOut].map((path) => [path, { state: "nothing" } as PlannedFile] as const), ...[...planned].map(([path, { file }]) => [path, file] as const),
  ]);
  const at = Effect.fnUntraced(function* (commit: string | null) {
    return commit ? { commit, date: yield* dateOf(repository, commit) } : null;
  });
  const commits = pin && wanted ? yield* listCommits(repository, pin, wanted) : [];
  // A clone of a single commit doesn't know the main branch
  const unused = wanted && upstream !== GEYSER ? yield* git(repository, "rev-list", "--count", "--first-parent", `${wanted}..origin/HEAD`).pipe(Effect.map(Number), Effect.orElseSucceed(() => null)) : 0;

  // Only files of the plan are read, whatever else a commit touches
  const contents = yield* readBlobs(repository, commits.flatMap((it) => it.files.filter(({ path }) => planned.has(path)).flatMap(({ before, after }) => [before, after].filter((id) => id !== null))));
  const decoder = new TextDecoder();
  const textOf = (id: string | null) => (id ? decoder.decode(contents.get(id)) : "");
  return {
    name: upstream.name, path: upstream.path, pin: yield* at(pin), wanted: yield* at(wanted), onlyInPin, unused,
    commits: commits.map((commit): CommitStatus => ({
      id: commit.id, date: commit.date, subject: commit.subject,
      state: classify(upstream, commit, known),
      movesDependencies: upstream === GEYSER && commit.files.some(({ path }) => path === "gradle/libs.versions.toml" || DEPENDENCIES.some((it) => it.submodule === path)),
      files: commit.files.flatMap(({ path, before, after }) => {
        const file = planned.get(path)?.file;
        if (!file) return [];
        const touched = new Set(compareSources(textOf(before), textOf(after)).members.map((it) => it.name.split(".").slice(1).join(".")));
        const members = file.members.filter((it) => touched.has(it.name));
        const rust = [...new Set(members.flatMap((it) => it.rust))];
        return [{ path, state: file.state, methods: members.map((it) => it.name), rust: rust.length > 0 ? rust : file.rust }];
      }),
      batches: [...new Set(commit.files.flatMap(({ path }) => planned.get(path)?.batch ?? []))].sort((a, b) => a - b),
    })),
  } satisfies UpstreamStatus;
});

export const readStatus = Effect.fn("readStatus")(function* (root: string, plan: Plan, code: string) {
  const { from, to } = plan.geyser;
  const repository = `${root}/${GEYSER.path}`;
  const upstreams = yield* Effect.all([
    readUpstream(root, GEYSER, from, to, 0, plan),
    ...plan.revisions.map(({ name, pinned, before, after, onlyInPin }) => readUpstream(root, DEPENDENCIES.find((it) => it.name === name)!, pinned ?? before.commit, after.commit, onlyInPin, plan)),
  ], { concurrency: 4 });
  const newerThanCode = Number(yield* git(repository, "rev-list", "--count", "--first-parent", `${code}..${to}`));
  return { geyser: { pin: from, code, newest: to, date: yield* dateOf(repository, to) }, newerThanCode, upstreams } satisfies Status;
});

const WORDS: Record<CommitState, string> = {
  open: "open", done: "done", resources: "only resources", replaced: "replaced by later ones", platforms: "only other platforms", nothing: "no code",
};

const countCommits = (commits: CommitStatus[]) => {
  const counts = Map.groupBy(commits, (it) => it.state);
  return (Object.keys(WORDS) as CommitState[]).flatMap((state) => (counts.has(state) ? [`${counts.get(state)!.length} ${WORDS[state]}`] : [])).join(", ");
};

/** What the terminal shows */
export function summarize(status: Status, plan: Plan): string {
  const { geyser, upstreams, newerThanCode } = status;
  const { open, done } = countStates(plan);
  const lines = [
    newerThanCode === 0 ? `Our code goes by the newest Geyser, ${short(geyser.newest)} of ${geyser.date}.`
      : `Geyser has ${newerThanCode} commits after ${short(geyser.code)}, which our code goes by. The newest is ${short(geyser.newest)} of ${geyser.date}.`,
    `Of the files that changed since the pin ${short(geyser.pin)}, ${done} are confirmed as ported and ${open} are open.`, "",
  ];
  for (const it of upstreams) {
    const range = !it.wanted ? "nobody knows which commit Geyser builds with, look it up"
      : it.pin?.commit === it.wanted.commit ? `at ${short(it.wanted.commit)}, nothing new`
      : `${short(it.pin?.commit ?? null)} (${it.pin?.date ?? "-"}) to ${short(it.wanted.commit)} (${it.wanted.date}), ${it.commits.length} commits: ${countCommits(it.commits) || "none"}`;
    const notes = [
      it.onlyInPin > 0 ? `our pin has ${it.onlyInPin} commits that the wanted one doesn't` : "",
      it.unused === null ? `nobody knows whether there are newer ones: git -C ${it.path} remote set-head origin --auto` : it.unused > 0 ? `${it.unused} newer ones that Geyser doesn't build with yet` : "",
    ].filter(Boolean);
    lines.push(`${it.name.padEnd(14)}${range}${notes.map((note) => `\n${" ".repeat(14)}${note}`).join("")}`);
  }
  const left = plan.batches.map((batch, i) => ({ number: i + 1, name: batch.name, open: batch.files.filter((it) => it.state === "open").length })).filter((it) => it.open > 0);
  if (left.length > 0) lines.push("", `Port in this order: ${limited(left.map((it) => `${it.number}. ${it.name} (${it.open})`), 12)}`);
  return lines.join("\n");
}

export function formatStatus(status: Status, plan: Plan): string {
  const lines = ["# How far we are behind", "", "```", summarize(status, plan), "```", "",
    "The numbers in the column Batch are those of `sync-plan.md`, port them from small to large. A commit is done when every file it touched is.", ""];
  const cell = (text: string) => text.replace(/\|/g, "\\|");
  for (const { name, commits } of status.upstreams) {
    if (commits.length === 0) continue;
    lines.push(`## ${name}`, "", "| Commit | Date | What | State | Batch | Methods | Rust |", "|---|---|---|---|---|---|---|");
    for (const it of commits) {
      const methods = it.files.flatMap((file) => file.methods.map((method) => `${file.path.split("/").at(-1)!.replace(".java", "")}.${method}`));
      const rust = [...new Set(it.files.flatMap((file) => file.rust))].map((place) => place.replace(/^crates\//, ""));
      lines.push(`| ${short(it.id)} | ${it.date} | ${cell(it.subject)} | ${WORDS[it.state]}${it.movesDependencies ? ", moves dependencies" : ""} | ${it.batches.join(", ")} | ${cell(limited(methods, 6))} | ${limited(rust, 4)} |`);
    }
    lines.push("");
  }
  return lines.join("\n");
}
