/** The whole check, from the source to what is wrong with its locks */

import { EXCEPTIONS, Exceptions, OTHER_LOCKS, type Exception } from "./exceptions.js";
import { findNestings, type Unknown } from "./nesting.js";
import { findProblems, type Problem } from "./problems.js";
import { Program } from "./program.js";
import { createRustParser } from "./syntax.js";

/** Tests, tools and libraries of others that lie here */
const NOT_CHECKED =
  /(?:^|\/)(?:geyserite-test-harness|sctp-proto|target|tests?|benches|examples|testing\.rs|build\.rs)(?:\/|$)|(?:tests?|test_support|fake_provider)\.rs$/;

export interface Checked {
  functions: number;
  nestings: number;
  problems: Problem[];
  /** Exceptions that explain nothing anymore */
  unused: Exception[];
  unknown: Unknown;
}

export function isChecked(path: string): boolean {
  return path.endsWith(".rs") && !NOT_CHECKED.test(path);
}

export async function checkLocks(files: { path: string; source: string }[], known = EXCEPTIONS): Promise<Checked> {
  const parse = await createRustParser();
  const program = new Program(files.map(({ path, source }) => ({ path, root: parse(source) })));
  const exceptions = new Exceptions(known);
  const { nestings, unknown } = findNestings(program, exceptions);
  return {
    functions: program.functions.length,
    nestings: nestings.length,
    problems: findProblems(nestings),
    unused: exceptions.findUnused(),
    unknown: { ...unknown, locks: unknown.locks.filter(({ id }) => !OTHER_LOCKS.has(id)) },
  };
}
