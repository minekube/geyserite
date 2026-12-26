/**
 * Puts changed files into batches, and the batches into an order in which each finds what it needs
 */

import { readTokens } from "../parity/tokens.js";

/** The part of Geyser a file belongs to, like `translator/protocol/java` or `api/entity` */
export function areaOf(path: string): string {
  const match = /src\/main\/java(?:-templates)?\/org\/geysermc\/(?:geyser\/)?(.*)$/.exec(path);
  if (!match) return path.startsWith("core/src/main/resources/") ? "resources" : path.split("/")[0]!;
  const directories = match[1]!.split("/").slice(0, -1);
  if (path.startsWith("bootstrap/")) return "standalone";
  const depth = directories[0] === "translator" && directories[1] === "protocol" ? 4 : 2;
  return directories.slice(0, depth).join("/") || "geyser";
}

const className = (path: string) => path.slice(path.lastIndexOf("/") + 1).replace(/\.java$/, "");
const packageOf = (path: string) => path.replace(/^.*src\/main\/java(?:-templates)?\//, "").replace(/\/[^/]+$/, "");

/** Which of the files each file uses. Java needs no import for classes of the same package. */
export function findUses(sources: Map<string, string>): Map<string, Set<string>> {
  const byPackage = new Map([...sources.keys()].map((path) => [`${packageOf(path)}/${className(path)}`, path]));
  return new Map([...sources].map(([path, source]) => {
    const used = new Set<string>();
    for (const it of source.matchAll(/^import\s+(?:static\s+)?([\w.]+)/gm)) {
      const parts = it[1]!.split(".");
      const end = parts.findIndex((part) => /^[A-Z]/.test(part));
      const target = end >= 0 && byPackage.get(parts.slice(0, end + 1).join("/"));
      if (target) used.add(target);
    }
    for (const token of readTokens(source, "java")) {
      const target = token.kind === "name" && /^[A-Z]/.test(token.text) && byPackage.get(`${packageOf(path)}/${token.text}`);
      if (target) used.add(target);
    }
    used.delete(path);
    return [path, used] as const;
  }));
}

export interface Batch {
  area: string;
  files: string[];
  /** Areas that come later although this one uses them, as both use each other */
  usesLater: string[];
}

/** Always takes the area next that needs the fewest files of the areas that are left */
export function orderBatches(files: Iterable<string>, uses: Map<string, Set<string>>): Batch[] {
  const areas = new Map<string, string[]>();
  for (const path of files) areas.set(areaOf(path), [...(areas.get(areaOf(path)) ?? []), path]);
  const needs = new Map([...areas].map(([area, paths]) => {
    const counts = new Map<string, number>();
    for (const target of paths.flatMap((it) => [...(uses.get(it) ?? [])])) {
      if (areaOf(target) !== area) counts.set(areaOf(target), (counts.get(areaOf(target)) ?? 0) + 1);
    }
    return [area, counts] as const;
  }));
  const left = new Set([...areas.keys()].sort());
  const missing = (area: string) => [...needs.get(area)!].filter(([it]) => left.has(it) && it !== area);
  const neededBy = (area: string) => [...left].reduce((sum, it) => sum + (needs.get(it)!.get(area) ?? 0), 0);
  const batches: Batch[] = [];
  while (left.size > 0) {
    const score = (area: string) => missing(area).reduce((sum, [, count]) => sum + count, 0);
    const next = [...left].sort((a, b) => score(a) - score(b) || neededBy(b) - neededBy(a) || a.localeCompare(b))[0]!;
    batches.push({ area: next, files: areas.get(next)!.sort(), usesLater: missing(next).map(([area]) => area).sort() });
    left.delete(next);
  }
  return batches;
}
