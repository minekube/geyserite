/**
 * Moves the submodules to the commits that belong together
 */

import { join } from "path";
import { Data, Effect } from "effect";
import { git } from "../git.js";
import type { Problem } from "./check.js";
import { short, type Plan } from "./plan.js";
import { GEYSER, type HowFound } from "./upstreams.js";

export class PinError extends Data.TaggedError("PinError")<{ message: string }> {}

export interface Move {
  name: string;
  /** Of the submodule, from the root */
  path: string;
  from: string;
  to: string;
  how: HowFound | null;
}

const LEDGER = "tools/port-analyzer/data/ported.json";
const TARGET = "tools/port-analyzer/data/target.json";

/** Which submodules move. The languages are a submodule of Geyser and go with it. */
export function findMoves({ geyser, revisions }: Plan): Move[] {
  return [
    ...revisions.filter((it) => !it.path.startsWith(`${GEYSER.path}/`)).flatMap(({ name, path, pinned, after }) => (pinned && after.commit ? [{ name, path, from: pinned, to: after.commit, how: after.how }] : [])),
    { name: GEYSER.name, path: GEYSER.path, from: geyser.from, to: geyser.to, how: null },
  ].filter((it) => it.from !== it.to);
}

/** Why the files that a move writes can't be touched now */
export const findObstacles = Effect.fn("findObstacles")(function* (root: string, moves: Move[]) {
  const changed = (yield* git(root, "status", "--porcelain", "--", ...moves.map((it) => it.path), LEDGER, TARGET)).split("\n").filter(Boolean);
  const absent: string[] = [];
  const backwards: string[] = [];
  for (const { name, path, from, to } of moves) {
    const repository = join(root, path);
    const has = yield* git(repository, "cat-file", "-e", `${to}^{commit}`).pipe(Effect.as(true), Effect.orElseSucceed(() => false));
    if (!has) absent.push(`${name} ${to}`);
    else if (name === GEYSER.name && (yield* git(repository, "merge-base", from, to)) !== from) backwards.push(`${name}: ${short(to)} doesn't contain ${short(from)}`);
  }
  return [
    { title: "files that the move writes have changes that aren't committed", items: changed },
    { title: "commits aren't there, fetch them", items: absent },
    // Another clone can have other branches, and a later branch can have an older commit
    { title: "commits are only guessed from the time of the build, sync:resources --write remembers them", items: moves.filter((it) => it.how === "build time").map((it) => `${it.name} ${short(it.to)}`) },
    { title: "pins would go back or to another branch", items: backwards },
  ].filter((it) => it.items.length > 0) satisfies Problem[];
});

/** Whether every Java file of the wanted Geyser has a port */
export const checkExtract = Effect.fn("checkExtract")(function* (root: string, geyser: string) {
  const command = ["bun", "run", "extract.ts", "--check", "--geyser", geyser];
  const { code, output } = yield* Effect.promise(async () => {
    const child = Bun.spawn(command, { cwd: join(root, "tools/port-analyzer"), stdout: "pipe", stderr: "pipe" });
    const [text, error, code] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text(), child.exited]);
    return { code, output: `${text}${error}` };
  });
  const reasons = output.split("PORT INCOMPLETE:")[1]?.split("\n").map((it) => it.trim()).filter((it) => it.startsWith("❌"));
  return code === 0 ? [] : [{ title: "extract --check fails", items: reasons ?? [output.slice(-500)] }] satisfies Problem[];
});

/** Moves the submodules, and empties the ledger, which was about the way to them. Everything is staged and nothing committed. */
export const movePins = Effect.fn("movePins")(function* (root: string, geyser: string, moves: Move[]) {
  for (const { path, to } of moves) {
    const repository = join(root, path);
    yield* git(repository, "checkout", "--quiet", "--detach", to);
    // Submodules of a submodule, as far as they were there before
    yield* git(repository, "submodule", "update", "--quiet").pipe(
      Effect.mapError(({ message }) => new PinError({ message: `${path} has moved, but not its own submodules: ${message}` })));
    yield* git(root, "add", "--", path);
  }
  yield* Effect.promise(() => Promise.all([
    Bun.write(join(root, LEDGER), "{}\n"), Bun.write(join(root, TARGET), `${JSON.stringify({ geyser }, null, 1)}\n`),
  ]));
  yield* git(root, "add", "--", LEDGER, TARGET);
});
