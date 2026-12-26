/** Which nested locks can make threads wait for each other for ever */

import type { Nesting } from "./nesting.js";
import { getOrInsert } from "./program.js";

export interface Problem {
  title: string;
  /** One for each pair of locks */
  examples: Nesting[];
}

export function findProblems(nestings: Nesting[]): Problem[] {
  return [...findTakenTwice(nestings), ...findCircles(nestings)];
}

/**
 * A thread that takes a lock twice waits for itself. That is also so if it only reads twice: a reader waits as soon as
 * another thread wants to write.
 */
function findTakenTwice(nestings: Nesting[]): Problem[] {
  return nestings
    .filter(({ held, taken }) => held.name === taken.name && held.kind !== "reentrant")
    .map((it) => ({ title: `${it.held.name} is taken twice`, examples: [it] }));
}

/** Locks that are taken in another order at another place, so that two threads can each have what the other wants */
function findCircles(nestings: Nesting[]): Problem[] {
  const after = new Map<string, Map<string, Nesting>>();
  for (const it of nestings) {
    if (it.held.name === it.taken.name) continue;
    const next = getOrInsert(after, it.held.name, () => new Map<string, Nesting>());
    if ((next.get(it.taken.name)?.path.length ?? Infinity) > it.path.length) next.set(it.taken.name, it);
  }
  const reachable = new Map([...after.keys()].map((it) => [it, findReachable(it, after)]));
  const done = new Set<string>();
  const problems: Problem[] = [];
  for (const [lock, others] of reachable) {
    if (done.has(lock) || !others.has(lock)) continue;
    const circle = [...others].filter((it) => reachable.get(it)?.has(lock)).sort();
    circle.forEach((it) => done.add(it));
    problems.push({
      title: `${circle.join(", ")} are taken in different orders`,
      examples: circle.flatMap((it) => [...after.get(it)!.values()].filter(({ taken }) => circle.includes(taken.name))),
    });
  }
  return problems;
}

function findReachable(from: string, after: Map<string, Map<string, Nesting>>): Set<string> {
  const found = new Set<string>();
  const queue = [from];
  for (let lock = queue.pop(); lock !== undefined; lock = queue.pop()) {
    for (const next of after.get(lock)?.keys() ?? []) {
      if (found.has(next)) continue;
      found.add(next);
      queue.push(next);
    }
  }
  return found;
}

export function describeProblem({ title, examples }: Problem): string {
  const lines = examples.map(({ held, heldAt, taken, path }) =>
    [`  ${held.name} (${held.kind}) is held from ${heldAt}`, `  while ${taken.name} (${taken.kind}) is taken:`,
      ...path.map(({ place }) => `    ${place}`)].join("\n")
  );
  return [title, ...lines].join("\n");
}
