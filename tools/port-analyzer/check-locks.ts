#!/usr/bin/env bun

/** Looks for locks that can make threads wait for each other for ever. See "Locks" in the README. */

import { readdir, readFile } from "fs/promises";
import { join, resolve } from "path";
import { checkLocks, isChecked } from "./src/locks/check.js";
import { describeProblem } from "./src/locks/problems.js";

const crates = resolve(process.argv[2] ?? join(import.meta.dir, "../../crates"));
const paths = (await readdir(crates, { recursive: true })).filter(isChecked).sort();
const files = await Promise.all(paths.map(async (path) => ({ path, source: await readFile(join(crates, path), "utf8") })));
const { functions, nestings, problems, unused, unknown } = await checkLocks(files);

for (const problem of problems) console.error(`${describeProblem(problem)}\n`);
for (const { way, held, taken } of unused) {
  console.error(`This exception explains nothing anymore: ${[held, ...way, taken].filter(Boolean).join(" > ")}\n`);
}
for (const { place } of unknown.locks) console.error(`Is this a lock? Its type is not known: ${place}\n`);
console.log(`${files.length} files, ${functions} functions, ${nestings} times a lock is taken while another one is held`);
console.log(`${unknown.calls} of ${unknown.allCalls} calls that could mean a method of ours are left out, as their type is not known`);
if (problems.length + unused.length + unknown.locks.length > 0) {
  console.log("Let go of the first lock earlier, or explain in src/locks/exceptions.ts why this can't happen.");
  process.exit(1);
}
