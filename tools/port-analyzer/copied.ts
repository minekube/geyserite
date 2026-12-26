#!/usr/bin/env bun
/**
 * Writes down what the original files of a copied library are, in data/copied.json. See README.md.
 */

import { join } from "path";
import { Console, Effect } from "effect";
import { COPIED, describeOriginal, readCopied } from "./src/analyzer/copied.js";
import { runCommand, UsageError } from "./src/workspace.js";

const USAGE = `Usage: bun run copied <path of our copy> <directory with the original>

Reads the original files of a library that data/copied.json names, and writes their ids and findings there.
The directory has to be the version that data/copied.json says, like ~/.cargo/registry/src/*/<name>-<version>.
Name a new library in data/copied.json first, with an empty "files".`;

runCommand(Effect.gen(function* () {
  const [path, directory] = process.argv.slice(2);
  if (!path || !directory) return yield* new UsageError({ message: USAGE });
  const libraries = yield* Effect.promise(readCopied);
  const library = libraries.find((it) => it.path.replace(/\/$/, "") === path.replace(/\/$/, ""));
  if (!library) return yield* new UsageError({ message: `data/copied.json has no ${path}\n\n${USAGE}` });
  const manifest = yield* Effect.tryPromise({
    try: () => Bun.file(join(directory, "Cargo.toml")).text(),
    catch: () => new UsageError({ message: `${directory} has no Cargo.toml` }),
  });
  if (!new RegExp(`^version = "${library.version.replace(/\./g, "\\.")}"$`, "m").test(manifest)) {
    return yield* new UsageError({ message: `${directory} isn't version ${library.version}` });
  }
  const names = (yield* Effect.promise(() => Array.fromAsync(new Bun.Glob("**/*.rs").scan(directory)))).filter((it) => !it.startsWith("target/")).sort();
  library.files = Object.fromEntries(yield* Effect.promise(() =>
    Promise.all(names.map(async (name) => [name, describeOriginal(await Bun.file(join(directory, name)).text())] as const))));
  yield* Effect.promise(() => Bun.write(COPIED, `${JSON.stringify(libraries, null, 1)}\n`));
  yield* Console.log(`${names.length} original files of ${library.name} ${library.version}`);
  return true;
}));
