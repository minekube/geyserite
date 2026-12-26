/**
 * Which files of its libraries Geyser uses, directly or through other files
 *
 * A changed file that isn't reached needs no port. Every other one does, whether a Rust header names it or not.
 */

import { Effect } from "effect";
import { readTexts } from "../git.js";
import { DEPENDENCIES, outOfScope } from "./upstreams.js";

const classOf = (path: string) => path.replace(/^.*src\/main\/java(?:-templates|_\d+)?\//, "").replace(/\.java$/, "").replace(/\//g, ".");
const packageOf = (name: string) => name.slice(0, name.lastIndexOf("."));

/** Class with its package -> path of its file */
type Classes = Map<string, string>;

/** The classes that a file names: by import, as part of its package, or with their full name */
export function namedClasses(path: string, source: string, classes: Classes, packages: Map<string, Map<string, string>>): string[] {
  const code = source.replace(/\/\*[\s\S]*?\*\/|\/\/[^\n]*/g, " ");
  const found: string[] = [];
  const open = [packageOf(classOf(path))];
  // `a.b.Outer.Inner` is in the file of `Outer`
  const add = (name: string) => {
    for (let it = name; it.includes("."); it = packageOf(it)) {
      const target = classes.get(it);
      if (target) return void found.push(target);
    }
  };
  for (const [, name, all] of code.matchAll(/\bimport\s+(?:static\s+)?([\w.]+?)(\.\*)?\s*;/g)) {
    add(name!);
    if (all) open.push(name!);
  }
  for (const [name] of code.matchAll(/\b(?:[a-z_]\w*\.){2,}[A-Z]\w*/g)) add(name);
  const near = open.flatMap((it) => packages.get(it) ?? []);
  if (near.length > 0) for (const word of new Set(code.match(/\b[A-Z]\w*/g))) for (const it of near) if (it.has(word)) found.push(it.get(word)!);
  return found;
}

/** The paths that can be reached from the given files. The files of libraries are named as `<library>/<path>`. */
export function findReached(from: Map<string, string>, libraries: Map<string, string>): Set<string> {
  const classes: Classes = new Map([...libraries.keys()].map((path) => [classOf(path), path]));
  const packages = new Map<string, Map<string, string>>();
  for (const [name, path] of classes) {
    const own = packages.get(packageOf(name)) ?? new Map<string, string>();
    own.set(name.slice(name.lastIndexOf(".") + 1), path);
    packages.set(packageOf(name), own);
  }
  const reached = new Set<string>();
  const queue = [...from].flatMap(([path, source]) => namedClasses(path, source, classes, packages));
  for (let path = queue.pop(); path; path = queue.pop()) {
    if (reached.has(path)) continue;
    reached.add(path);
    queue.push(...namedClasses(path, libraries.get(path)!, classes, packages));
  }
  return reached;
}

/** Everything of the libraries, as `<library>/<path>` */
export const readLibraries = Effect.fn("readLibraries")(function* (root: string, commits: Map<string, string>) {
  const all = yield* Effect.forEach(DEPENDENCIES.filter((it) => it.sources && commits.has(it.name)), (it) =>
    readTexts(`${root}/${it.path}`, commits.get(it.name)!, (path) => it.sources!.test(path) && !outOfScope(it, path)).pipe(
      Effect.map((files) => [...files].map(([path, source]) => [`${it.name}/${path}`, source] as const))), { concurrency: 4 });
  return new Map(all.flat());
});
