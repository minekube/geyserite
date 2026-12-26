/**
 * Compares what each Java member mentions with the Rust files whose header names its class
 *
 * This finds what an importer of whole files can't: a missing permission, a wrong color, a branch for a
 * case nobody ported. It proves nothing: a finding is a place to read, and code without findings can
 * still be wrong.
 */

import { basename } from "path";
import { extractPortedFromHeaders, JavaFiles } from "../../ported-from-parser.js";
import { findTestFiles } from "../analyzer/header-checker.js";
import { CONSTANT, type FactKind, type JavaFact, readFacts } from "./java-facts.js";
import { type JavaMember, readJavaMembers } from "./java-members.js";
import { plainName, readRustFacts, type RustFacts } from "./rust-facts.js";

/**
 * `nowhere`: no Rust file mentions it.
 * `elsewhere`: others do, but neither the port of this class nor a file it uses.
 */
export type Distance = "nowhere" | "elsewhere";

export interface ParityFinding {
  javaPath: string;
  member: string;
  memberKind: JavaMember["kind"];
  line: number;
  kind: FactKind;
  value: string;
  owner?: string;
  distance: Distance;
  rustFiles: string[];
}

export interface PortedMember {
  javaPath: string;
  member: string;
  parameters: number;
  line: number;
  /** `file:line` of the Rust functions with this name in the port of the class */
  rust: string[];
}

/** Constants of these types say something about Java, not about the game */
const LIBRARY_OWNERS = new Set([
  "StandardCharsets", "Locale", "TimeUnit", "Boolean", "Integer", "Long", "Float", "Double", "Short", "Byte", "IntArrays", "RenderingHints",
  "BufferedImage", "ElementType", "RetentionPolicy", "ChannelHandler", "ChannelOption", "RakChannelOption", "JsonNull", "BigInteger", "Bootstraps",
  "Pattern", "StandardOpenOption", "StandardCopyOption", "BuiltinFlags", "Opcodes", "Calendar", "Image", "Collectors",
  "Charsets", "Cipher", "DateTimeFormatter", "ObjectArrays", "ByteArrays", "IntComparators", "CloseFrame",
]);
/** What every class can have, and only Java calls */
const JAVA_METHODS = new Set(["toString", "hashCode", "equals", "compareTo", "builder", "build", "valueOf", "values", "serialize", "clone", "of"]);

/** Java often writes a double as the float it was, like 0.009999999776482582 for 0.01 */
const asFloat = (number: string) => (/^\d*\.\d+/.test(number) ? String(Math.fround(Number(number))) : number);

const isWord = (text: string) => /^[\w:]+$/.test(text);

/** The files of `crates/` that code in a file can mean with `use crate::a::b` or `super::a` */
function readUses(source: string, file: string, modules: Map<string, string>): string[] {
  const src = file.indexOf("/src/");
  if (src < 0) return [];
  const root = file.slice(0, src + 5);
  const own = file.slice(src + 5).replace(/\.rs$/, "").replace(/(^|\/)mod$/, "").split("/").filter(Boolean);
  const found = new Set<string>();
  const add = (path: string[]) => {
    // The end of the path is a type or function, or another module
    for (let length = path.length; length > 0; length--) {
      const target = modules.get(root + path.slice(0, length).join("/"));
      if (target) return void (target !== file && found.add(target));
    }
  };
  const uses = /\b(crate|super|self)((?:::\w+)+)(?:::\{([^;{}]*(?:\{[^;]*\}[^;{}]*)*)\})?/g;
  for (const match of source.matchAll(uses)) {
    const tail = match[2]!.split("::").filter(Boolean);
    let base: string[] = [];
    if (match[1] === "super") {
      base = own.slice(0, -1);
      while (tail[0] === "super") (tail.shift(), base = base.slice(0, -1));
    } else if (match[1] === "self") base = own;
    if (match[3]) for (const name of match[3].matchAll(/\w+(?:::\w+)*/g)) add([...base, ...tail, ...name[0].split("::")]);
    else add([...base, ...tail]);
  }
  return [...found];
}

class RustScope {
  private readonly names = new Set<string>();
  private readonly numbers = new Set<string>();
  private readonly texts: string[] = [];
  private readonly known = new Map<string, boolean>();

  constructor(facts: Iterable<RustFacts>) {
    for (const it of facts) {
      for (const name of it.names) this.names.add(name);
      for (const number of it.numbers) this.numbers.add(asFloat(number));
      this.texts.push(it.texts);
    }
  }

  private hasText(text: string) {
    return this.texts.some((it) => it.includes(text));
  }

  /** Whether Rust puts the text together, as in `format!("geyser.command.{name}")` */
  private hasPieces(text: string) {
    for (const { index } of text.matchAll(/[./_:](?=\w)/g)) {
      const [start, end] = [text.slice(0, index + 1), text.slice(index + 1)];
      const isStart = (it: string) => it.includes(`${start}{`) || it.includes(`${start}\0`) || it.endsWith(start);
      if (start.length > 5 && end.length > 1 && this.texts.some(isStart) && this.texts.some((it) => `\0${it}\0`.includes(`\0${end}\0`))) return true;
    }
    return false;
  }

  private hasName(name: string) {
    if (this.names.has(plainName(name))) return true;
    // A getter is often a field in Rust, or the other way round
    const plain = name.replace(/^(?:get|is|has|set)(?=[A-Z])/, "");
    return this.names.has(plainName(plain)) || this.names.has(`is${plainName(plain)}`) || this.names.has(`set${plainName(plain)}`);
  }

  has(fact: JavaFact): boolean {
    const key = `${fact.kind}:${fact.value}`;
    let has = this.known.get(key);
    if (has === undefined) this.known.set(key, (has = this.find(fact)));
    return has;
  }

  private find({ kind, value }: JavaFact): boolean {
    if (kind === "number") return this.numbers.has(asFloat(value)) || this.hasText(value);
    if (kind === "text") {
      const text = value.replace(/^minecraft:/, "");
      if (isWord(text) && this.names.has(plainName(text))) return true;
      // The parts around the arguments of a format
      return this.hasPieces(text) || text.split(/%(?:\d+\$)?[sdxf]|\{\}/).every((part) => part.trim().length < 2 || this.hasText(part));
    }
    if (kind === "packet") return this.hasName(value) || this.hasName(value.replace(/Packet$/, ""));
    // Rust has blocks, items and sounds by their identifiers
    if (kind === "constant" || CONSTANT.test(value)) return this.names.has(plainName(value)) || this.hasText(value.toLowerCase());
    return this.hasName(value);
  }
}

export interface ParityInput {
  /** Path in the repository of Geyser -> source */
  java: Map<string, string>;
  /** Path in this repository -> source */
  rust: Map<string, string>;
}

const pathFromPackage = (path: string) => path.replace(/^.*?src\/main\/java(?:-templates)?\//, "");

export interface RustIndex {
  /** Java path from the package on -> the Rust files that say they port it */
  ports: Map<string, string[]>;
  facts: Map<string, RustFacts>;
  /** Everything the port of a class can mean: its files, and those they use */
  scopeOf: (javaPath: string) => { own: RustScope; near: RustScope } | null;
  everything: RustScope;
  /** Names of the Java classes that are compared themselves */
  classes: Set<string>;
}

export function indexRust(rust: Map<string, string>, javaPaths: Iterable<string>): RustIndex {
  const paths = [...javaPaths];
  const java = new JavaFiles(paths);
  const tests = findTestFiles(new Map([...rust].map(([path, source]) => [`/${path}`, source])));
  const code = [...rust].filter(([path]) => !tests.has(`/${path}`));
  const facts = new Map(code.map(([path, source]) => [path, readRustFacts(source)]));
  const modules = new Map(code.map(([path]) => [path.replace(/(?:\/mod)?\.rs$/, ""), path]));
  const ports = new Map<string, string[]>();
  for (const [path, source] of code) {
    for (const ref of new Set(extractPortedFromHeaders(source))) {
      const javaPath = java.resolve(ref);
      if (javaPath) ports.set(javaPath, [...(ports.get(javaPath) ?? []), path]);
    }
  }
  const scopes = new Map<string, { own: RustScope; near: RustScope }>();
  const pick = (files: Iterable<string>) => [...files].flatMap((it) => facts.get(it) ?? []);
  return {
    ports,
    facts,
    everything: new RustScope(facts.values()),
    classes: new Set(paths.map(className)),
    scopeOf: (javaPath) => {
      const files = ports.get(javaPath);
      if (!files) return null;
      const key = files.join();
      let scope = scopes.get(key);
      if (!scope) {
        const uses = new Set(files.flatMap((it) => [it, ...readUses(rust.get(it)!, it, modules)]));
        scopes.set(key, (scope = { own: new RustScope(pick(files)), near: new RustScope(pick(uses)) }));
      }
      return scope;
    },
  };
}

/** Names that the class declares itself. Rust can call them as it likes, their values are compared instead. */
function declaredNames(members: JavaMember[]): Set<string> {
  return new Set(members.filter((it) => it.kind === "field").map((it) => it.name));
}

export const memberName = ({ type, name }: JavaMember) => `${type.split(".").slice(1).join(".")}${type.includes(".") ? "." : ""}${name}`;

export function compareClass(path: string, source: string, rust: RustIndex, only?: (member: JavaMember) => boolean): ParityFinding[] {
  const javaPath = pathFromPackage(path);
  const scope = rust.scopeOf(javaPath);
  if (!scope) return [];
  const members = readJavaMembers(source);
  const declared = declaredNames(members);
  const findings: ParityFinding[] = [];
  for (const member of members) {
    if (JAVA_METHODS.has(member.name) || (only && !only(member))) continue;
    for (const fact of readFacts(member)) {
      if (fact.kind === "call") continue;
      // Rust may call a method as it likes, mapMembers says which have no function of the same name
      if (fact.kind === "name" && member.kind !== "constant") continue;
      if (fact.kind === "constant" && ((!fact.owner && declared.has(fact.value)) || LIBRARY_OWNERS.has(fact.owner ?? "") || fact.value === "UTF_8")) continue;
      if (scope.own.has(fact) || scope.near.has(fact)) continue;
      const distance = rust.everything.has(fact) ? "elsewhere" : "nowhere";
      // Rust can call it as it likes, its value is compared where Java declares it
      if (distance === "nowhere" && fact.kind === "constant" && rust.classes.has(fact.owner ?? "")) continue;
      // A common number or name in another file says nothing
      if (distance === "elsewhere" && fact.kind === "number") continue;
      findings.push({
        javaPath: path, member: memberName(member), memberKind: member.kind, line: member.line, ...fact, distance,
        rustFiles: rust.ports.get(javaPath)!,
      });
    }
  }
  return findings;
}

/** Which Rust functions have the name of each Java method, in the files that port its class */
export function mapMembers(path: string, source: string, rust: RustIndex): PortedMember[] {
  const files = rust.ports.get(pathFromPackage(path)) ?? [];
  return readJavaMembers(source).filter((it) => it.kind === "method" && !it.isAbstract).map((it) => {
    const isConstructor = it.name === it.type.split(".").at(-1);
    const plain = plainName(it.name);
    const names = new Set(isConstructor ? ["new"] : [plain, plain.replace(/^(?:get|is|set)/, "")]);
    const found = files.flatMap((file) =>
      rust.facts.get(file)!.functions.filter((fn) => names.has(plainName(fn.name))).map((fn) => `${file}:${fn.line}`));
    return { javaPath: path, member: memberName(it), parameters: it.parameters, line: it.line, rust: found };
  });
}

export const className = (javaPath: string) => basename(javaPath, ".java");
