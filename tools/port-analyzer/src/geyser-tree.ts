/**
 * Writes the sources of a Geyser commit into a directory, for what reads files instead of git
 */

import { mkdir, readdir, rename, rm } from "fs/promises";
import { join } from "path";
import { Effect } from "effect";
import { git } from "./git.js";
import { GEYSER } from "./sync/upstreams.js";
import { findGeyserCommit, OUTPUT, ROOT, UsageError } from "./workspace.js";

const TREES = join(OUTPUT, "geyser");

/** The directory with the sources. Only the last commit that was asked for is kept. */
export const unpackGeyser = Effect.fn("unpackGeyser")(function* (name: string) {
  const commit = yield* findGeyserCommit(name);
  const directory = join(TREES, commit);
  const kept = yield* Effect.promise(() => readdir(TREES).catch(() => [] as string[]));
  if (kept.includes(commit)) return directory;
  // Under its name only when it is complete
  const unfinished = join(TREES, `unfinished-${process.pid}`);
  yield* Effect.promise(() => mkdir(unfinished, { recursive: true }));
  const archive = join(unfinished, "geyser.tar");
  yield* git(join(ROOT, GEYSER.path), "archive", "--output", archive, commit, "--", "api", "ap", "bootstrap", "common", "core/src/main/java");
  const { exitCode, stderr } = yield* Effect.promise(() => Bun.$`tar -xf ${archive} -C ${unfinished}`.quiet().nothrow());
  if (exitCode !== 0) return yield* new UsageError({ message: `Can't unpack Geyser ${commit}: ${stderr}` });
  yield* Effect.promise(async () => {
    await rm(archive);
    // Somebody else can have been faster
    await rename(unfinished, directory).catch(() => rm(unfinished, { recursive: true }));
    await Promise.all(kept.filter((it) => /^[\da-f]{40}$/.test(it)).map((it) => rm(join(TREES, it), { recursive: true, force: true })));
  });
  return directory;
});
