/**
 * Finds the Rust functions of a Java method, and everything that they reach
 */

import { type Condition, readConditions } from "./conditions.js";
import type { JavaMember } from "./java-members.js";
import { plainName, type RustFacts } from "./rust-facts.js";
import { readRustItems, type RustItem } from "./rust-items.js";
import type { Token } from "./tokens.js";

const isSign = (token: Token | undefined, text: string) => token?.kind === "sign" && token.text === text;

/** How far calls are followed. What is further away has little to do with the method. */
const DEPTH = 2;
/** With more functions of one name nobody knows which one is meant */
const MOST_CANDIDATES = 2;

const isConstructor = ({ name, type }: JavaMember) => name === type.split(".").at(-1);
const withoutPrefix = (name: string) => name.replace(/^(?:get|is|has|set)(?=\w{2})/, "");
const typeOf = ({ type }: JavaMember) => plainName(type.split(".").at(-1)!);

export class RustCode {
  private readonly items = new Map<string, RustItem[]>();
  private readonly byName = new Map<string, RustItem[]>();
  private readonly byOrigin = new Map<string, RustItem[]>();
  private readonly used = new Map<RustItem, RustItem[][]>();
  private readonly facts = new Map<RustItem, RustFacts>();
  private readonly conditions = new Map<RustItem, Condition[]>();

  /** `sources` are the files without those that only have tests */
  constructor(sources: Iterable<readonly [string, string]>) {
    for (const [file, source] of sources) {
      const items = readRustItems(file, source);
      this.items.set(file, items);
      for (const it of items) {
        const name = plainName(it.name);
        const same = this.byName.get(name);
        if (same) same.push(it);
        else this.byName.set(name, [it]);
        for (const origin of it.origins) {
          const key = origin.split(/[.#$]/).slice(-2).map(plainName).join(".");
          this.byOrigin.set(key, [...(this.byOrigin.get(key) ?? []), it]);
        }
      }
    }
  }

  itemsOf(files: string[]): RustItem[] {
    return files.flatMap((it) => this.items.get(it) ?? []);
  }

  /** The functions that say they are from the method, or have its name in the files that port its class */
  functionsOf(member: JavaMember, files: string[]): RustItem[] {
    const type = typeOf(member);
    const name = plainName(member.name);
    const named = this.byOrigin.get(`${type}.${name}`) ?? [];
    const names = new Set(isConstructor(member) ? ["new"] : [name, withoutPrefix(name)]);
    let same = this.itemsOf(files).filter((it) => it.kind === "function" && names.has(plainName(it.name)));
    // Several classes can be in one file, and each has its own `translate`
    const ofType = same.filter((it) => it.owner && plainName(it.owner) === type);
    if (ofType.length > 0) same = ofType;
    return [...new Set([...named, ...same])];
  }

  /** For each name that an item calls or refers to, everything that is called like that */
  private usesOf(item: RustItem): RustItem[][] {
    let uses = this.used.get(item);
    if (uses) return uses;
    const names = new Set<string>();
    item.tokens.forEach((token, i) => {
      if (token.kind !== "name") return;
      if (isSign(item.tokens[i + 1], "(") || isSign(item.tokens[i - 1], ":") || /^[A-Z][A-Z_\d]+$/.test(token.text)) names.add(plainName(token.text));
    });
    uses = [...names].flatMap((name) => {
      const candidates = this.byName.get(name);
      return candidates ? [candidates] : [];
    });
    this.used.set(item, uses);
    return uses;
  }

  /**
   * The items, and what they call or name, as far as that is clear. What `isOther` stays out: the port of another
   * method is compared with that one.
   */
  reach(items: RustItem[], files: string[], isOther: (item: RustItem) => boolean, most = DEPTH): RustItem[] {
    const found = new Set(items);
    let level = items;
    for (let depth = 0; depth < most && level.length > 0; depth++) {
      const next: RustItem[] = [];
      for (const item of level) {
        for (const candidates of this.usesOf(item)) {
          const near = candidates.filter((it) => it.file === item.file || files.includes(it.file));
          for (const it of near.length > 0 ? near : candidates.length <= MOST_CANDIDATES ? candidates : []) {
            if (!found.has(it) && !isOther(it)) (found.add(it), next.push(it));
          }
        }
      }
      level = next;
    }
    return [...found];
  }

  factsOf(item: RustItem): RustFacts {
    let facts = this.facts.get(item);
    if (!facts) {
      const texts: string[] = [];
      facts = { names: new Set([plainName(item.name)]), texts: "", numbers: new Set(), functions: [] };
      if (item.owner) facts.names.add(plainName(item.owner));
      for (const it of item.tokens) {
        if (it.kind === "name") facts.names.add(plainName(it.text));
        else if (it.kind === "string") texts.push(it.text);
        else if (it.kind === "number") facts.numbers.add(it.text);
      }
      facts.texts = texts.join("\0");
      this.facts.set(item, facts);
    }
    return facts;
  }

  conditionsOf(item: RustItem): Condition[] {
    let conditions = this.conditions.get(item);
    if (!conditions) this.conditions.set(item, (conditions = readConditions(item.tokens)));
    return conditions;
  }
}
