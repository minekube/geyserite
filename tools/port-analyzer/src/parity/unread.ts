/**
 * The findings that nobody has read yet
 *
 * `data/unread.json` only lets new ones stand out. It says nothing about whether they matter, and it should
 * get shorter: a finding leaves it when it is ported, or explained in `data/explained.json`. What no Rust file at
 * all mentions is not for this list, as it is the strongest sign of a gap: somebody has to say why it is none.
 */

import { join } from "path";
import { Effect } from "effect";
import type { ParityFinding } from "./compare.js";

const FILE = join(import.meta.dir, "../../data/unread.json");

/** Without the line, which moves with every change above it */
export const describe = ({ member, kind, owner, value }: ParityFinding) => `${member}: ${kind} ${owner ? `${owner}.` : ""}${value}`;

/** The name of a method says little, as Rust can have another one */
const isNowhere = (it: ParityFinding) => it.distance === "nowhere" && it.kind !== "method";

const group = (findings: ParityFinding[]) => {
  const groups: Record<string, string[]> = {};
  for (const it of findings.filter((finding) => !isNowhere(finding))) (groups[it.javaPath] ??= []).push(describe(it));
  return Object.fromEntries(Object.entries(groups).sort(([a], [b]) => (a < b ? -1 : 1)).map(([path, items]) => [path, [...new Set(items)].sort()]));
};

export class Unread {
  private readonly known: Set<string>;

  constructor(groups: Record<string, string[]>) {
    this.known = new Set(Object.entries(groups).flatMap(([path, items]) => items.map((it) => `${path} ${it}`)));
  }

  compare(findings: ParityFinding[]) {
    const now = new Set(findings.map((it) => `${it.javaPath} ${describe(it)}`));
    return {
      fresh: findings.filter((it) => isNowhere(it) || !this.known.has(`${it.javaPath} ${describe(it)}`)),
      gone: [...this.known].filter((it) => !now.has(it)).length,
    };
  }
}

export const readUnread = Effect.promise(async () => new Unread((await Bun.file(FILE).exists()) ? await Bun.file(FILE).json() : {}));

export const writeUnread = (findings: ParityFinding[]) => Effect.promise(async () => void (await Bun.write(FILE, `${JSON.stringify(group(findings), null, 1)}\n`)));
