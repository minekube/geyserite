/**
 * What changed in a Java file, member by member. Comments, imports and spaces don't count.
 */

import { type JavaMember, readJavaMembers } from "../parity/java-members.js";
import { readFacts } from "../parity/java-facts.js";
import { readTokens } from "../parity/tokens.js";

export interface MemberChange {
  change: "added" | "removed" | "changed";
  name: string;
  /** In the new version, or in the old one if it was removed */
  line: number;
  member: JavaMember;
  /** What the new version mentions and the old one didn't, as `kind:value` */
  newFacts: Set<string>;
}

export interface JavaChange {
  /** `none` if only comments or imports differ, `declaration` if it is what the class extends or implements */
  kind: "none" | "declaration" | "members";
  members: MemberChange[];
}

const textOf = (member: JavaMember) => member.tokens.map((it) => `${it.kind[0]}${it.text}`).join(" ");
const nameOf = ({ type, name, parameters, kind }: JavaMember) => `${type}.${name}${kind === "method" ? `(${parameters})` : ""}`;

function byKey(members: JavaMember[]): Map<string, JavaMember> {
  const seen = new Map<string, number>();
  return new Map(members.map((it) => {
    const key = nameOf(it);
    const count = seen.get(key) ?? 0;
    seen.set(key, count + 1);
    return [count ? `${key}#${count}` : key, it] as const;
  }));
}

function codeOf(source: string): string {
  return readTokens(source, "java").map((it) => it.text).join(" ").replace(/\b(?:import|package) [^;]*; ?/g, "");
}

const factKeys = (members: JavaMember[]) => new Set(members.flatMap(readFacts).map((it) => `${it.kind}:${it.value}`));

export function compareSources(before: string, after: string): JavaChange {
  if (codeOf(before) === codeOf(after)) return { kind: "none", members: [] };
  const [old, now] = [readJavaMembers(before), readJavaMembers(after)];
  const [oldByKey, nowByKey] = [byKey(old), byKey(now)];
  const known = factKeys(old);
  const newFacts = (member: JavaMember) => new Set([...factKeys([member])].filter((it) => !known.has(it)));
  const members: MemberChange[] = [];
  for (const [key, member] of nowByKey) {
    const previous = oldByKey.get(key);
    if (previous && textOf(previous) === textOf(member)) continue;
    members.push({ change: previous ? "changed" : "added", name: key, line: member.line, member, newFacts: newFacts(member) });
  }
  for (const [key, member] of oldByKey) {
    if (!nowByKey.has(key)) members.push({ change: "removed", name: key, line: member.line, member, newFacts: new Set() });
  }
  return { kind: members.length > 0 ? "members" : "declaration", members };
}
