/**
 * What a change of our code has taken away from the ports
 *
 * Java and Rust say the same in different words, so most of a method can't be compared with certainty. But what
 * both had in common before a change can: a number, a name, a comparison that Java has and Rust no longer does is
 * worth a look. This needs no list of known findings, only the state before.
 */

import type { JavaMember } from "./java-members.js";
import type { RustItem } from "./rust-items.js";
import { plainName } from "./rust-facts.js";
import type { Token } from "./tokens.js";

/** What a piece of code consists of, with how often. The order isn't in it. */
export type Bag = Map<string, number>;

/** Nothing of the game: words of the languages, and what one of them needs more often */
const NOISE = new Set([
  "public", "private", "protected", "static", "final", "void", "int", "long", "float", "double", "boolean", "byte", "short", "char", "string", "return", "new", "this",
  "self", "let", "mut", "fn", "pub", "crate", "super", "if", "else", "for", "while", "loop", "match", "switch", "case", "default", "break", "continue", "in", "ref", "as",
  "var", "some", "none", "null", "ok", "err", "i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "f32", "f64", "usize", "bool", "str", "into", "from", "clone", "class", "instanceof",
  "option", "vec", "arc", "box", "rc", "result", "where", "dyn", "impl", "const", "use", "a", "it", "get", "set", "is", "has",
]);
/** Both sides have to have the same number of these. More of them are a mistake, too. */
const BALANCED = ["!", "<", "<=", ">", ">=", "==", "!=", "&&", "||"];

const asFloat = (number: string) => (/^\d*\.\d+/.test(number) ? String(Math.fround(Number(number))) : String(Number(number)));

function add(bag: Bag, key: string, count = 1) {
  bag.set(key, (bag.get(key) ?? 0) + count);
}

function addName(bag: Bag, name: string) {
  const plain = plainName(name);
  if (NOISE.has(plain)) return;
  add(bag, plain.replace(/^(?:get|is|has|set)(?=\w{3})/, ""));
  // `ByteEntityMetadata` and `MetadataType::Byte` have words in common
  const words = name.replace(/([a-z\d])(?=[A-Z])/g, "$1_").toLowerCase().split("_").filter((it) => it.length > 1 && !NOISE.has(it));
  if (words.length > 1) for (const it of words) add(bag, `~${it}`);
}

const endOf = (token: Token) => token.offset + token.text.length;

export function readBag(tokens: Token[]): Bag {
  const bag: Bag = new Map();
  for (let i = 0; i < tokens.length; i++) {
    const { kind, text, offset } = tokens[i]!;
    const [previous, next] = [tokens[i - 1], tokens[i + 1]];
    if (kind === "number") add(bag, `#${asFloat(text)}`);
    else if (kind === "name") addName(bag, text);
    else if (kind === "string") {
      const plain = text.replace(/^minecraft:/, "").toLowerCase();
      if (/^\w+$/.test(plain)) addName(bag, plain);
      else if (plain.trim().length > 0) add(bag, `"${plain}`);
    } else if ("!<>=&|".includes(text)) {
      const isDouble = next?.kind === "sign" && next.offset === offset + 1 && (next.text === "=" || ("&|".includes(text) && next.text === text));
      const isApart = !previous || (previous.kind !== "string" && endOf(previous) < offset);
      // `a!()` is a macro, `Vec<T>` a type
      if (text === "!" ? isDouble || !(previous?.kind === "name" && endOf(previous) === offset) : isApart) {
        const operator = isDouble ? text + next.text : text;
        if (BALANCED.includes(operator)) add(bag, `?${operator}`);
        if (isDouble) i++;
      }
    }
  }
  return bag;
}

export function mergeBags(bags: Iterable<Bag>): Bag {
  const all: Bag = new Map();
  for (const bag of bags) for (const [key, count] of bag) add(all, key, count);
  return all;
}

const bags = new WeakMap<object, Bag>();
function bagOf(it: { tokens: Token[] }): Bag {
  let bag = bags.get(it);
  if (!bag) bags.set(it, (bag = readBag(it.tokens)));
  return bag;
}

/** What both have, as often as both have it */
function common(java: Bag, rust: Bag): Bag {
  const found: Bag = new Map();
  for (const [key, count] of java) {
    const both = Math.min(count, rust.get(key) ?? 0);
    if (both > 0 && !key.startsWith("?")) found.set(key, both);
  }
  for (const it of BALANCED) if ((java.get(`?${it}`) ?? 0) === (rust.get(`?${it}`) ?? 0)) found.set(`?${it}`, 1);
  return found;
}

/** A Java method with the Rust code that belongs to it */
export interface Ported {
  path: string;
  member: JavaMember;
  /** Its functions, or the constants with the name of a field */
  items: RustItem[];
  /** With what they call */
  reached: RustItem[];
}

export interface PortedFile {
  path: string;
  source: string;
  /** Without those of tests */
  tokens: Token[];
}

export interface PortedClass {
  path: string;
  members: Ported[];
  /** The files that port the class */
  files: PortedFile[];
}

export interface Loss {
  path: string;
  member: string;
  line: number;
  /** `method` if it has lost its function, `part` if something in it */
  kind: "method" | "part" | "class";
  lost: string[];
  rust: string[];
}

const idOf = ({ file, owner, name }: RustItem) => `${file} ${owner ?? ""} ${name}`;
const placeOf = ({ file, line }: RustItem) => `${file}:${line}`;

function describe(key: string, before: number, after: number): string {
  if (key.startsWith("?")) return `the number of ${key.slice(1)}`;
  const name = key.startsWith("#") ? key.slice(1) : key.startsWith("~") ? key.slice(1) : key.startsWith("\"") ? `${key}"` : key;
  return before - after > 1 ? `${name} (${before - after} times)` : name;
}

function missing(before: Bag, after: Bag): { key: string; before: number; after: number }[] {
  return [...before].flatMap(([key, count]) => ((after.get(key) ?? 0) < count ? [{ key, before: count, after: after.get(key) ?? 0 }] : []));
}

/** Whole names say more than their words */
function describeAll(lost: { key: string; before: number; after: number }[]): string[] {
  const names = lost.filter((it) => !it.key.startsWith("~"));
  return (names.length > 0 ? names : lost).map((it) => describe(it.key, it.before, it.after));
}

function compareMember(before: Ported, after: Ported): Loss | null {
  if (before.items.length === 0) return null;
  const { path, member } = before;
  const loss = { path, member: `${member.type}.${member.name}`, line: member.line };
  if (after.items.length === 0) return { ...loss, kind: "method", lost: [`its ${before.items[0]!.kind} ${[...new Set(before.items.map((it) => it.name))].join(", ")}`], rust: before.items.map(placeOf) };
  const java = bagOf(member);
  const [old, now] = [before, after].map(({ items }) => common(java, mergeBags(items.map(bagOf)))) as [Bag, Bag];
  let lost = missing(old, now);
  if (lost.length === 0) return null;
  // What has moved into a new function is still there
  const known = new Set(before.reached.map(idOf));
  const moved = mergeBags(after.reached.filter((it) => !known.has(idOf(it))).map(bagOf));
  lost = lost.filter(({ key, before: count, after: left }) => (key.startsWith("?") ? moved.size === 0 : (moved.get(key) ?? 0) < count - left));
  return lost.length > 0 ? { ...loss, kind: "part", lost: describeAll(lost), rust: after.items.map(placeOf) } : null;
}

/** The files with more of everything that is lost, which is what moving code does */
function hasMoved(lost: ReturnType<typeof missing>, gains: Map<string, Bag>): boolean {
  return [...gains.values()].some((gain) => lost.every(({ key, before, after }) => (gain.get(key) ?? 0) >= before - after));
}

function compareClasses(before: PortedClass, after: PortedClass, gains: Map<string, Bag>): Loss[] {
  const losses = before.members.flatMap((it, i) => compareMember(it, after.members[i]!) ?? []);
  if (losses.length > 0 || before.files.length === 0) return losses;
  // What is in no function of a method: tables, helpers, and methods that Rust has in another form
  const java = mergeBags(before.members.map((it) => bagOf(it.member)));
  const [old, now] = [before, after].map(({ files }) => common(java, mergeBags(files.map(bagOf)))) as [Bag, Bag];
  const lost = missing(old, now).filter((it) => !it.key.startsWith("?"));
  if (lost.length === 0 || hasMoved(lost, gains)) return [];
  const name = before.path.split("/").at(-1)!.replace(".java", "");
  return [{ path: before.path, member: name, line: 1, kind: "class", lost: describeAll(lost), rust: before.files.map((it) => it.path) }];
}

/** Both have to be made with the same Java classes */
export function findLosses(before: Map<string, PortedClass>, after: Map<string, PortedClass>): Loss[] {
  const filesOf = (classes: Map<string, PortedClass>) => new Map([...classes.values()].flatMap((it) => it.files.map((file) => [file.path, file] as const)));
  const [old, now] = [filesOf(before), filesOf(after)];
  const gains = new Map<string, Bag>();
  for (const [path, file] of now) {
    const known = old.get(path);
    if (known?.source === file.source) continue;
    const had = known ? bagOf(known) : new Map<string, number>();
    gains.set(path, new Map([...bagOf(file)].map(([key, count]) => [key, count - (had.get(key) ?? 0)] as const).filter(([, count]) => count > 0)));
  }
  const isSame = (a: PortedClass, b: PortedClass) => a.files.length === b.files.length && a.files.every((it, i) => it.path === b.files[i]!.path && it.source === b.files[i]!.source);
  return [...before].flatMap(([path, it]) => {
    const other = after.get(path)!;
    return isSame(it, other) ? [] : compareClasses(it, other, gains);
  });
}
