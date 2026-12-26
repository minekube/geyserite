/**
 * The differences that somebody has looked at, with the reason why they are none
 *
 * They are in `data/explained.json`. A reason is about what Java does and where Rust does it. It counts for
 * the fields that are given: a class, one of its members, a kind of fact, or a single value.
 * With `gap` it says the opposite: this is missing in Rust. The checks fail until it is ported.
 *
 * `java` is a hash of what the reason is about. If Java changes that, the reason no longer counts until somebody
 * has read it again and says so with `bun run parity --confirm <class>`.
 */

import { basename } from "path";
import { Schema } from "effect";
import { FACT_KINDS } from "./java-facts.js";
import { dropCompilerWords } from "../sync/members.js";
import { memberName, type ParityFinding } from "./compare.js";
import { readJavaMembers } from "./java-members.js";

const Names = Schema.Union([Schema.NonEmptyString, Schema.mutable(Schema.Array(Schema.NonEmptyString))]);

export const ExplanationSchema = Schema.Struct({
  /** Name of the Java class, or of several */
  class: Names,
  member: Schema.optionalKey(Schema.NonEmptyString),
  kind: Schema.optionalKey(Schema.Literals(FACT_KINDS)),
  /** The value, or several of them */
  value: Schema.optionalKey(Names),
  reason: Schema.String.check(Schema.isPattern(/\S/)),
  gap: Schema.optionalKey(Schema.Literal(true)),
  java: Schema.mutableKey(Schema.optionalKey(Schema.NonEmptyString)),
});
export type Explanation = typeof ExplanationSchema.Type;

/** Without comments and what only the compiler reads */
function hashMembers(source: string, member: string | undefined): string {
  const members = readJavaMembers(source).filter((it) => !member || memberName(it) === member);
  return members.map((it) => dropCompilerWords(it.tokens).map(({ text }) => text).join(" ")).join("\n");
}

const asList = (it: string | string[] | undefined) => (it === undefined ? null : [it].flat());

export class Explanations {
  private readonly used = new Set<Explanation>();
  private readonly byClass = new Map<string, Explanation[]>();
  /** The reasons whose Java code has changed, or that nobody has confirmed */
  private readonly outdated = new Map<Explanation, string>();

  constructor(readonly all: Explanation[]) {
    for (const it of all) {
      for (const name of [it.class].flat()) this.byClass.set(name, [...(this.byClass.get(name) ?? []), it]);
    }
  }

  /** Compares the hashes with the sources of a Geyser. Without this call every reason counts. */
  checkJava(java: Map<string, string>) {
    const sources = new Map([...java].map(([path, source]) => [basename(path, ".java"), source] as const));
    this.outdated.clear();
    for (const it of this.all) {
      const hash = Bun.hash([it.class].flat().map((name) => hashMembers(sources.get(name) ?? "", it.member)).join("\n\n")).toString(16);
      if (it.java !== hash) this.outdated.set(it, hash);
    }
  }

  stale(): Explanation[] {
    return [...this.outdated.keys()];
  }

  /** Writes the hash of now into the reasons for a class, or into those without one */
  confirm(name: string | null): Explanation[] {
    const confirmed = this.stale().filter((it) => (name === null ? !it.java : [it.class].flat().includes(name)));
    for (const it of confirmed) {
      it.java = this.outdated.get(it)!;
      this.outdated.delete(it);
    }
    return confirmed;
  }

  find(finding: ParityFinding): Explanation | null {
    const found = this.byClass.get(basename(finding.javaPath, ".java"))?.find((it) => !this.outdated.has(it) &&
      (!it.member || it.member === finding.member) && (!it.kind || it.kind === finding.kind) &&
      (asList(it.value)?.includes(finding.value) ?? true));
    if (found) this.used.add(found);
    return found ?? null;
  }

  /** Those that explain nothing any more, as the code or Java has changed */
  unused(): Explanation[] {
    return this.all.filter((it) => !this.used.has(it) && !this.outdated.has(it));
  }
}
