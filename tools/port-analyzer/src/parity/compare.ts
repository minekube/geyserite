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
import { compareConditions, readConditions } from "./conditions.js";
import { findOtherOrder, readNameLists } from "./order.js";
import { readAssignments, RowIndex } from "./rows.js";
import { RustCode } from "./rust-code.js";
import type { Ported, PortedClass, PortedFile } from "./losses.js";
import { plainName, readRustFacts, type RustFacts, withoutTests } from "./rust-facts.js";
import type { RustItem } from "./rust-items.js";
import { readTokens } from "./tokens.js";

/**
 * `nowhere`: no Rust file mentions it.
 * `elsewhere`: others do, but neither the port of this class nor a file it uses.
 * `class`: the port of the class does, but not the functions of this method, or not next to the name it belongs to.
 * `here`: it is there, but different.
 */
export type Distance = "nowhere" | "elsewhere" | "class" | "here";

export interface ParityFinding {
  javaPath: string;
  member: string;
  memberKind: JavaMember["kind"];
  line: number;
  kind: FactKind;
  value: string;
  owner?: string;
  distance: Distance;
  /** Why it most likely is no gap, but says something if it is new */
  weak?: string;
  rustFiles: string[];
}

export interface PortedMember {
  javaPath: string;
  member: string;
  parameters: number;
  line: number;
  /** `file:line` of the Rust functions with this name in the port of the class */
  rust: string[];
  state: MethodState;
}

/**
 * What the comparison says about a method.
 * `same`: it has a function, and everything that was compared is in it. That is no proof that it does the same.
 * `thin`: it has a function, but mentions nothing that could be compared.
 * `inlined`: it has no function, but the port of a method that calls it has everything it mentions.
 * `accessor`: only reads or writes a field, or hands over to another method.
 * `different`: there are findings.
 */
export type MethodState = "same" | "thin" | "inlined" | "accessor" | "different";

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

export class RustScope {
  private readonly names: Set<string>[] = [];
  private readonly numbers = new Set<string>();
  private readonly texts: string[] = [];
  private dense: string[] | null = null;
  private readonly known = new Map<string, boolean>();

  constructor(facts: Iterable<RustFacts>) {
    for (const it of facts) {
      this.names.push(it.names);
      for (const number of it.numbers) this.numbers.add(asFloat(number));
      if (it.texts) this.texts.push(it.texts);
    }
  }

  private isNamed(name: string) {
    return this.names.some((it) => it.has(name));
  }

  /** As a whole word at least, `abc` isn't `abcd` */
  private hasText(text: string) {
    const isEdge = (it: string, at: number) => at < 0 || at >= it.length || !/\w/.test(it[at]!);
    return this.texts.some((it) => {
      for (let at = it.indexOf(text); at >= 0; at = it.indexOf(text, at + 1)) {
        if ((!/^\w/.test(text) || isEdge(it, at - 1)) && (!/\w$/.test(text) || isEdge(it, at + text.length))) return true;
      }
      return false;
    });
  }

  /** Without spaces, which mean nothing in JSON */
  private hasDense(text: string) {
    if (!/^\s*[{["]/.test(text)) return false;
    this.dense ??= this.texts.map((it) => it.replace(/\s/g, ""));
    const wanted = text.replace(/\s/g, "");
    return this.dense.some((it) => it.includes(wanted));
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
    if (this.isNamed(plainName(name))) return true;
    // A getter is often a field in Rust, or the other way round
    const plain = name.replace(/^(?:get|is|has|set)(?=[A-Z])/, "");
    return this.isNamed(plainName(plain)) || this.isNamed(`is${plainName(plain)}`) || this.isNamed(`set${plainName(plain)}`);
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
      if (isWord(text) && this.isNamed(plainName(text))) return true;
      // The parts around the arguments of a format, line by line. `%disconnect` is a key, not a number and text.
      const hasParts = () => text.split(/%(?:\d+\$)?[sdxf]|\{\}|\n/).every((part) => part.trim().length < 2 || this.hasText(part) || this.hasDense(part));
      return this.hasText(text) || this.hasPieces(text) || hasParts();
    }
    if (kind === "packet") return this.hasName(value) || this.hasName(value.replace(/Packet$/, ""));
    // Rust has blocks, items and sounds by their identifiers
    if (kind === "constant" || CONSTANT.test(value)) return this.isNamed(plainName(value)) || this.hasText(value.toLowerCase());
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
  code: RustCode;
  rowsOf: (file: string) => RowIndex;
  /** The names of each enum and list of a file, in their order */
  listsOf: (file: string) => string[][];
  fileOf: (file: string) => PortedFile;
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
  const rows = new Map<string, RowIndex>();
  const lists = new Map<string, string[][]>();
  const portedFiles = new Map<string, PortedFile>();
  const fileOf = (path: string) => {
    let file = portedFiles.get(path);
    if (!file) portedFiles.set(path, (file = { path, source: rust.get(path)!, tokens: withoutTests(readTokens(rust.get(path)!, "rust")) }));
    return file;
  };
  const pick = (files: Iterable<string>) => [...files].flatMap((it) => facts.get(it) ?? []);
  return {
    ports,
    facts,
    everything: new RustScope(facts.values()),
    classes: new Set(paths.map(className)),
    code: new RustCode(code),
    rowsOf: (file) => {
      let index = rows.get(file);
      if (!index) rows.set(file, (index = new RowIndex(fileOf(file).tokens)));
      return index;
    },
    listsOf: (file) => {
      let found = lists.get(file);
      if (!found) lists.set(file, (found = readNameLists(fileOf(file).tokens)));
      return found;
    },
    fileOf,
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

export const memberName = ({ type, name }: JavaMember) => `${type.split(".").slice(1).join(".")}${type.includes(".") ? "." : ""}${name}`;

/** Names of calls that say nothing about the game */
const COMMON_CALLS = new Set(["get", "add", "put", "of", "equals", "size", "remove", "contains", "map", "stream", "toString", "length", "isEmpty", "run", "accept", "apply", "test", "close", "next", "from"]);
/** From how many methods on, and in which share of them, a call has the same name in Rust */
const USUAL = { methods: 4, share: 0.7 };

interface Unit {
  path: string;
  javaPath: string;
  member: JavaMember;
  facts: JavaFact[];
  functions: RustItem[];
  scope: RustScope | null;
}

/**
 * Compares classes with their ports. It needs all classes, not only those of interest: they say what
 * a constant is, which calls have a function, and which names usually stay the same.
 */
export class Comparison {
  private readonly units = new Map<string, Unit[]>();
  /** Name of a constant with its class -> what it is declared as */
  private readonly declarations = new Map<string, JavaFact[]>();
  /** Name of a method -> names of the Rust functions that it has */
  private readonly functionNames = new Map<string, Set<string>>();
  /** The Rust functions that belong to a method, and to which */
  private readonly ported = new Map<RustItem, Set<JavaMember>>();
  private readonly calls = new Map<string, { all: number; same: number }>();
  /** Name of a method -> the methods that call it */
  private readonly callers = new Map<string, Unit[]>();
  private readonly nearScopes = new Map<RustItem, RustScope>();
  private hasLearned = false;

  constructor(java: Map<string, string>, private readonly rust: RustIndex) {
    for (const [path, source] of java) {
      const javaPath = pathFromPackage(path);
      const files = rust.ports.get(javaPath) ?? [];
      const units = readJavaMembers(source).flatMap((it) => [it, ...readAssignments(it)]).map((member): Unit => {
        const functions = member.kind === "method" && !member.isAbstract ? rust.code.functionsOf(member, files) : [];
        return { path, javaPath, member, facts: readFacts(member), functions, scope: null };
      });
      this.units.set(path, units);
      for (const { member, facts, functions } of units) {
        if (member.kind === "field" || member.kind === "constant") {
          this.declarations.set(`${member.type.split(".").at(-1)}.${member.name}`, facts.filter((it) => ["text", "number"].includes(it.kind)));
        } else if (functions.length > 0) {
          for (const it of functions) this.ported.set(it, (this.ported.get(it) ?? new Set()).add(member));
          const names = this.functionNames.get(member.name) ?? new Set();
          for (const it of functions) names.add(plainName(it.name));
          this.functionNames.set(member.name, names);
        }
      }
    }
  }

  /** Which calls usually keep their name, from all methods that have a function */
  private learnCalls() {
    if (this.hasLearned) return;
    this.hasLearned = true;
    for (const unit of [...this.units.values()].flat()) {
      for (const { kind, value } of unit.facts) if (kind === "call") this.callers.set(value, [...(this.callers.get(value) ?? []), unit]);
      if (unit.functions.length === 0) continue;
      const scope = this.scopeOf(unit);
      for (const { kind, value } of unit.facts) {
        if (kind !== "call") continue;
        const count = this.calls.get(value) ?? { all: 0, same: 0 };
        count.all++;
        if (this.hasCall(scope, value)) count.same++;
        this.calls.set(value, count);
      }
    }
  }

  private reach({ functions, javaPath }: Unit, depth?: number): RustItem[] {
    return this.rust.code.reach(functions, this.rust.ports.get(javaPath) ?? [], (it) => this.ported.has(it), depth);
  }

  /** What the functions of the method mention, with those that they call and no other method has */
  private scopeOf(unit: Unit): RustScope {
    return (unit.scope ??= new RustScope(this.reach(unit).map((it) => this.rust.code.factsOf(it))));
  }

  private hasCall(scope: RustScope, name: string): boolean {
    return scope.has({ kind: "call", value: name }) || [...(this.functionNames.get(name) ?? [])].some((it) => scope.has({ kind: "call", value: it }));
  }

  /** Whether a call should be there under the name it has in Java, or the name of the function it became */
  private isExpected(name: string): boolean {
    if (COMMON_CALLS.has(name)) return false;
    const { all, same } = this.calls.get(name)!;
    if (all >= USUAL.methods) return same / all >= USUAL.share;
    return this.functionNames.has(name) && !/^(?:get|is|has)[A-Z]/.test(name);
  }

  /** A constant can be written as its value. The value has to say something, `1` is everywhere. */
  private hasValue(scope: RustScope, { kind, value, owner }: JavaFact, unit: Unit): boolean {
    if (kind !== "constant") return false;
    const facts = this.declarations.get(`${owner ?? unit.member.type.split(".").at(-1)}.${value}`);
    return !!facts && facts.length > 0 && facts.every((it) => scope.has(it));
  }

  /** A constructor that only fills fields. In Rust a literal does that, wherever it is. */
  private isPlainConstructor({ member, facts }: Unit): boolean {
    return member.name === member.type.split(".").at(-1) && readConditions(member.tokens).length === 0 &&
      !facts.some((it) => it.kind === "call" && this.functionNames.has(it.value) && !COMMON_CALLS.has(it.value));
  }

  private isUnimportant(fact: JavaFact, unit: Unit): boolean {
    // Rust can call a method as it likes, `method` says which have no function
    if (fact.kind === "name") return unit.member.kind !== "constant";
    return fact.kind === "constant" && (LIBRARY_OWNERS.has(fact.owner ?? "") || fact.value === "UTF_8" || fact.value === "VALUES");
  }

  /** How close the port gets to a fact that isn't where it should be */
  private distanceOf(fact: JavaFact, own: { own: RustScope; near: RustScope }): Distance {
    if (own.own.has(fact) || own.near.has(fact)) return "class";
    return this.rust.everything.has(fact) ? "elsewhere" : "nowhere";
  }

  /** Rust can call a constant of Geyser as it likes, its value is compared where Java declares it */
  private isRenamed(fact: JavaFact, distance: Distance, { member }: Unit): boolean {
    return fact.kind === "constant" && distance === "nowhere" &&
      (this.declarations.has(`${fact.owner ?? member.type.split(".").at(-1)}.${fact.value}`) || this.rust.classes.has(fact.owner ?? ""));
  }

  /** The facts of an enum value or a constant that don't stand next to its name in Rust */
  private missingInRow(unit: Unit): JavaFact[] {
    let missing = unit.facts.filter((it) => ["number", "text", "constant"].includes(it.kind) && !this.isUnimportant(it, unit));
    for (const file of this.rust.ports.get(unit.javaPath)!) {
      for (const row of this.rust.rowsOf(file).rowsOf(unit.member.name)) {
        // Rust can have a match for each argument, with one of them next to the name
        const scope = new RustScope([factsOf(row)]);
        missing = missing.filter((it) => !scope.has(it) && !this.hasValue(scope, it, unit));
        if (missing.length === 0) return [];
      }
    }
    return missing;
  }

  private compare(unit: Unit): { findings: ParityFinding[]; state: MethodState } {
    const { member, facts, functions, path, javaPath } = unit;
    const own = this.rust.scopeOf(javaPath);
    const findings: ParityFinding[] = [];
    if (!own || JAVA_METHODS.has(member.name)) return { findings, state: "accessor" };
    const add = (fact: JavaFact, distance: Distance, weak?: string) => findings.push({
      javaPath: path, member: memberName(member), memberKind: member.kind, line: member.line, ...fact, distance, rustFiles: this.rust.ports.get(javaPath)!,
      ...(weak ? { weak } : this.isRenamed(fact, distance, unit) ? { weak: "its value is compared where Java declares it" } : {}),
    });
    const isDifferent = () => findings.some((it) => !it.weak);

    if (functions.length === 0) {
      const isRow = member.kind === "constant" || (member.kind === "field" && member.isStatic);
      const rowMisses = new Set(isRow && this.rust.ports.get(javaPath)!.some((it) => this.rust.rowsOf(it).has(member.name)) ? this.missingInRow(unit) : []);
      for (const fact of facts) {
        if (fact.kind === "call" || this.isUnimportant(fact, unit)) continue;
        const isOwn = fact.kind === "constant" && (!fact.owner || fact.owner === member.type.split(".").at(-1)) && this.declarations.has(`${member.type.split(".").at(-1)}.${fact.value}`);
        if (isOwn || (!rowMisses.has(fact) && (own.own.has(fact) || own.near.has(fact) || this.hasValue(own.near, fact, unit)))) continue;
        // `format!("color.{name}")` has the text without naming it
        if (rowMisses.has(fact) && fact.kind === "text" && plainName(fact.value).endsWith(plainName(member.name)) && own.own.has(fact)) continue;
        const distance = this.distanceOf(fact, own);
        add(fact, distance, distance === "elsewhere" && fact.kind === "number" ? "a file that has nothing to do with it has the number" : undefined);
      }
      if (member.kind !== "method" || member.isAbstract) return { findings, state: isDifferent() ? "different" : "thin" };
      if (isAccessor(member) || this.isPlainConstructor(unit)) return { findings, state: isDifferent() ? "different" : "accessor" };
      if (!isDifferent() && this.isInlined(unit)) return { findings, state: "inlined" };
      add({ kind: "method", value: member.name }, "nowhere");
      return { findings, state: "different" };
    }

    const scope = this.scopeOf(unit);
    let compared = 0;
    for (const fact of facts) {
      if (this.isUnimportant(fact, unit)) continue;
      if (fact.kind === "call") {
        if (!this.isExpected(fact.value)) continue;
        compared++;
        if (!this.hasCall(scope, fact.value)) add(fact, own.own.has(fact) ? "class" : "elsewhere");
        continue;
      }
      compared++;
      if (scope.has(fact) || this.hasValue(scope, fact, unit)) continue;
      add(fact, this.distanceOf(fact, own));
    }
    const theirs = readConditions(member.tokens);
    if (theirs.length > 0) {
      const ours = this.reach(unit, 1).flatMap((it) => this.rust.code.conditionsOf(it));
      const asked = new Set(ours.map((it) => it.asks));
      compared += theirs.filter((it) => asked.has(it.asks)).length;
      for (const it of compareConditions(theirs, ours)) add({ kind: "condition", value: `${it.java} / ${it.rust}` }, "here");
    }
    return { findings, state: isDifferent() ? "different" : compared > 0 ? "same" : "thin" };
  }

  /**
   * Whether a method that calls this one has everything that it mentions, or one function of the port has it, which
   * then is this method under another name. What two methods share says too little for the second.
   */
  private isInlined(unit: Unit): boolean {
    const { member, facts, javaPath } = unit;
    const wanted = facts.filter((it) => ["constant", "text", "number", "packet"].includes(it.kind) || (it.kind === "call" && this.calls.has(it.value) && this.isExpected(it.value)));
    if (wanted.length < 2) return false;
    const hasAll = (scope: RustScope) => wanted.every((fact) => (fact.kind === "call" ? this.hasCall(scope, fact.value) : scope.has(fact) || this.hasValue(scope, fact, unit)));
    if ((this.callers.get(member.name) ?? []).some((it) => it.javaPath === javaPath && it.functions.length > 0 && hasAll(this.scopeOf(it)))) return true;
    if (wanted.filter((it) => it.kind !== "call").length < 2) return false;
    const files = this.rust.ports.get(javaPath)!;
    return this.rust.code.itemsOf(files).some((it) => it.kind === "function" && hasAll(this.nearScopeOf(it, files)));
  }

  private nearScopeOf(item: RustItem, files: string[]): RustScope {
    let scope = this.nearScopes.get(item);
    if (!scope) this.nearScopes.set(item, (scope = new RustScope(this.rust.code.reach([item], files, (it) => this.ported.has(it), 1).map((it) => this.rust.code.factsOf(it)))));
    return scope;
  }

  /** Every class that a Rust file names, for `findLosses` */
  portedClasses(): Map<string, PortedClass> {
    const reach = (unit: Unit) => this.reach(unit);
    return new Map([...this.units].map(([path, units]) => {
      const files = this.rust.ports.get(pathFromPackage(path)) ?? [];
      const constantsOf = ({ name }: JavaMember) => this.rust.code.itemsOf(files).filter((it) => it.kind === "constant" && plainName(it.name) === plainName(name));
      return [path, {
        path, files: files.map(this.rust.fileOf),
        members: units.map((unit): Ported => {
          const items = unit.member.kind === "method" ? unit.functions : constantsOf(unit.member);
          return { path, member: unit.member, items, get reached() { return this.items.length > 0 ? reach(unit) : []; } };
        }),
      }] as const;
    }));
  }

  /** The values of the enums of a class in another order than the lists with the same names */
  private compareOrders(path: string): ParityFinding[] {
    const javaPath = pathFromPackage(path);
    const files = this.rust.ports.get(javaPath) ?? [];
    const enums = Map.groupBy((this.units.get(path) ?? []).filter((it) => it.member.kind === "constant"), (it) => it.member.type);
    return [...enums.values()].flatMap((units) => {
      const values = units.map((it) => it.member.name);
      const orders = files.flatMap((file) => this.rust.listsOf(file)).flatMap((list) => findOtherOrder(values, list) ?? []);
      const isSomewhereRight = orders.includes("same");
      return [...new Set(orders)].filter((it) => it !== "same").map((value): ParityFinding => {
        const { member } = units.find((it) => value.startsWith(`${it.member.name} `))!;
        return {
          javaPath: path, member: member.type.split(".").at(-1)!, memberKind: "constant", line: member.line, kind: "order", value, distance: "here", rustFiles: files,
          ...(isSomewhereRight ? { weak: "another list has the order of Java" } : {}),
        };
      });
    });
  }

  /** `weak` is what most likely is no gap */
  compareClass(path: string): { findings: ParityFinding[]; weak: ParityFinding[]; methods: PortedMember[] } {
    this.learnCalls();
    const findings = this.compareOrders(path);
    const methods: PortedMember[] = [];
    for (const unit of this.units.get(path) ?? []) {
      const { member, functions } = unit;
      const result = this.compare(unit);
      findings.push(...result.findings);
      if (member.kind === "method" && !member.isAbstract) {
        methods.push({ javaPath: path, member: memberName(member), parameters: member.parameters, line: member.line, rust: functions.map((it) => `${it.file}:${it.line}`), state: result.state });
      }
    }
    return { findings: findings.filter((it) => !it.weak), weak: findings.filter((it) => it.weak), methods };
  }
}

/** `return x;`, `this.x = x;` for each parameter, or one call that hands everything over */
function isAccessor({ tokens }: JavaMember): boolean {
  const start = tokens.findIndex((it, i) => it.kind === "sign" && it.text === "{" && tokens[i - 1]?.text !== "=");
  const body = tokens.slice(start + 1, -1);
  const statements: string[] = [""];
  for (const it of body) {
    if (it.text === ";" && it.kind === "sign") statements.push("");
    else statements[statements.length - 1] += `${it.kind === "string" ? "\"" : ""}${it.text} `;
  }
  return statements.filter(Boolean).every((it) =>
    /^return (?:this \. )?\w+ $/.test(it) || /^(?:this \. )?\w+ = \w+ $/.test(it) || /^return this $/.test(it) || /^super \((?: \w+ ,?)* \) $/.test(it)) && statements.length > 0;
}

function factsOf(tokens: ReturnType<typeof readTokens>): RustFacts {
  const facts: RustFacts = { names: new Set(), texts: "", numbers: new Set(), functions: [] };
  const texts: string[] = [];
  for (const it of tokens) {
    if (it.kind === "name") facts.names.add(plainName(it.text));
    else if (it.kind === "string") texts.push(it.text);
    else if (it.kind === "number") facts.numbers.add(it.text);
  }
  facts.texts = texts.join("\0");
  return facts;
}

export const className = (javaPath: string) => basename(javaPath, ".java");
