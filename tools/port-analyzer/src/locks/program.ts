/** What the Rust files declare: their types, their functions and which type has which method */

import { childrenOf, descendantsOf, type Node } from "./syntax.js";

export interface RustFile {
  /** From the directory of the crates */
  path: string;
  root: Node;
}

export interface Fn {
  name: string;
  /** The type or trait that has the method */
  owner: string | null;
  trait: string | null;
  file: string;
  node: Node;
  /** Null for a method of a trait that every type has to write itself */
  body: Node | null;
  parameters: Map<string, string>;
  returns: string;
  /** Such as `GeyserSession::disconnect` */
  id: string;
}

/** What leads to a value of its last argument */
const POINTER = /^(Arc|Rc|Box|LazyLock|Lazy|OnceLock|OnceCell|Pin|Weak|Interned|Cow|RefCell|Shared)<(.*)>$/;
const TEST_ATTRIBUTE = /cfg\(test\)|cfg\((?:all|any)\(test|(?:^|\W)test\]|::test/;
const MAX_DEREFS = 5;

export class Program {
  readonly functions: Fn[] = [];
  private readonly byName = new Map<string, Fn[]>();
  private readonly byOwner = new Map<string, Map<string, Fn[]>>();
  private readonly fields = new Map<string, Map<string, string>>();
  private readonly variants = new Map<string, string[]>();
  private readonly statics = new Map<string, Map<string, string>>();
  private readonly targets = new Map<string, string>();
  private readonly aliases = new Map<string, string>();
  private readonly traits = new Set<string>();
  private readonly implementations = new Map<string, Set<string>>();
  private readonly plainTypes = new Map<string, string>();

  constructor(files: RustFile[]) {
    for (const { path, root } of files) this.declare(root, path, null, null);
    this.plainTypes.clear();
  }

  /** The type without references, paths, lifetimes and pointers */
  plainType(type: string): string {
    const known = this.plainTypes.get(type);
    if (known !== undefined) return known;
    let plain = type.replace(/\s+/g, " ").trim();
    for (let before = ""; plain !== before; ) {
      before = plain;
      plain = plain
        .replace(/^&\s*(?:'\w+\s*)?(?:mut\s+)?/, "")
        .replace(/^(?:dyn|impl|mut)\s+/, "")
        .replace(/^\((.*)\)$/, (all, inner: string) => (splitTypes(inner).length === 1 ? inner : all))
        .replace(/^(?:[a-zA-Z_]\w*::)+(?=[A-Z])/, "")
        .replace(/\s*\+\s*(?:Send|Sync|'\w+|Unpin)\b/g, "")
        .trim();
      const pointer = POINTER.exec(plain);
      if (pointer && !this.fields.has(pointer[1]!)) {
        plain = splitTypes(pointer[2]!).filter((it) => !/^'\w+$/.test(it)).at(-1) ?? "";
      }
    }
    // Before the alias, as one can have the name of what it stands for
    this.plainTypes.set(type, plain);
    // A type of ours can have the name of an alias in another file
    const alias = this.fields.has(plain) ? undefined : this.aliases.get(plain);
    if (alias) plain = this.plainType(alias);
    this.plainTypes.set(type, plain);
    return plain;
  }

  /** The generic arguments of a plain type, plain too */
  argumentsOf(type: string): string[] {
    const open = type.indexOf("<");
    if (open < 0) return [];
    return splitTypes(type.slice(open + 1, type.lastIndexOf(">")))
      .filter((it) => !it.startsWith("'"))
      .map((it) => this.plainType(it));
  }

  /** Everything that `value.name()` can mean for a value of the type. A trait has all its implementations. */
  findMethods(type: string, name: string, depth = 0): Fn[] {
    const owner = headOf(type);
    // A tuple has no name, for example
    if (!owner || depth >= MAX_DEREFS) return [];
    const own = this.byOwner.get(owner)?.get(name) ?? [];
    const found = own.filter((it) => it.body);
    if (this.traits.has(owner)) {
      for (const it of this.implementations.get(owner) ?? []) {
        found.push(...(this.byOwner.get(it)?.get(name) ?? []).filter((method) => method.trait === owner));
      }
    }
    if (found.length > 0) return found;
    for (const [trait, types] of this.implementations) {
      if (!types.has(owner)) continue;
      const defaults = (this.byOwner.get(trait)?.get(name) ?? []).filter((it) => it.body);
      if (defaults.length > 0) return defaults;
    }
    const target = this.targets.get(owner);
    return target ? this.findMethods(this.plainType(target), name, depth + 1) : own;
  }

  findField(type: string, name: string, depth = 0): { owner: string; type: string } | null {
    if (!type || depth >= MAX_DEREFS) return null;
    const owner = headOf(type);
    const field = this.fields.get(owner)?.get(name);
    if (field) return { owner, type: this.plainType(field) };
    const target = owner === "Guard" ? this.argumentsOf(type)[0] : this.targets.get(owner);
    return target ? this.findField(this.plainType(target), name, depth + 1) : null;
  }

  /** The types in a variant of an enum */
  findVariant(name: string): string[] {
    return this.variants.get(name) ?? [];
  }

  /** The type of a static or a constant */
  findStatic(name: string, file: string): string | undefined {
    const statics = this.statics.get(name);
    return statics?.get(file) ?? statics?.values().next().value;
  }

  withName(name: string): Fn[] {
    return this.byName.get(name) ?? [];
  }

  /** The functions without an owner that a call without a path can mean */
  findFree(name: string, file: string): Fn[] {
    const free = this.withName(name).filter((it) => !it.owner);
    const local = free.filter((it) => it.file === file);
    if (local.length > 0) return local;
    return free.length === 1 ? free : [];
  }

  private declare(parent: Node, file: string, owner: string | null, trait: string | null): void {
    for (const node of childrenOf(parent)) {
      if (isTest(node)) continue;
      const name = node.childForFieldName("name")?.text ?? "";
      const body = node.childForFieldName("body");
      switch (node.type) {
        case "mod_item":
          if (body) this.declare(body, file, null, null);
          break;
        case "struct_item":
        case "enum_item":
          this.declareFields(name, body);
          break;
        case "type_item":
          if (!owner) this.aliases.set(name, node.childForFieldName("type")!.text);
          break;
        case "static_item":
        case "const_item":
          this.declareStatic(node, file);
          break;
        case "trait_item":
          this.traits.add(name);
          this.declare(body!, file, name, name);
          break;
        case "impl_item":
          if (body) this.declareImplementation(node, body, file);
          break;
        case "function_item":
        case "function_signature_item":
          this.declareFunction(node, file, owner, trait);
          break;
      }
    }
  }

  private declareStatic(node: Node, file: string): void {
    const type = node.childForFieldName("type")?.text ?? "";
    getOrInsert(this.statics, node.childForFieldName("name")!.text, () => new Map()).set(file, type);
  }

  private declareFields(owner: string, body: Node | null): void {
    const fields = getOrInsert(this.fields, owner, () => new Map());
    if (body?.type === "field_declaration_list") {
      for (const field of childrenOf(body)) {
        if (field.type !== "field_declaration" || isTest(field)) continue;
        fields.set(field.childForFieldName("name")!.text, field.childForFieldName("type")!.text);
      }
    } else if (body?.type === "ordered_field_declaration_list") {
      typesIn(body).forEach((type, index) => fields.set(String(index), type));
    } else if (body?.type === "enum_variant_list") {
      for (const variant of childrenOf(body)) {
        const values = variant.childForFieldName("body");
        if (values?.type !== "ordered_field_declaration_list") continue;
        this.variants.set(variant.childForFieldName("name")!.text, typesIn(values));
      }
    }
  }

  private declareImplementation(node: Node, body: Node, file: string): void {
    const owner = headOf(this.plainType(node.childForFieldName("type")!.text));
    const implemented = node.childForFieldName("trait");
    const trait = implemented && headOf(this.plainType(implemented.text));
    if (trait) getOrInsert(this.implementations, trait, () => new Set()).add(owner);
    if (trait === "Deref") {
      const target = childrenOf(body).find((it) => it.type === "type_item");
      if (target) this.targets.set(owner, target.childForFieldName("type")!.text);
    }
    this.declare(body, file, owner, trait);
  }

  private declareFunction(node: Node, file: string, owner: string | null, trait: string | null): void {
    const name = node.childForFieldName("name")!.text;
    const parameters = new Map<string, string>();
    for (const it of childrenOf(node.childForFieldName("parameters"))) {
      if (it.type === "self_parameter") parameters.set("self", owner ?? "");
      const pattern = it.childForFieldName("pattern");
      if (pattern?.type !== "identifier" && pattern?.type !== "mut_pattern") continue;
      parameters.set(pattern.text.replace(/^mut /, ""), it.childForFieldName("type")!.text);
    }
    const body = node.childForFieldName("body");
    const returns = node.childForFieldName("return_type")?.text ?? "()";
    const id = owner ? `${owner}::${name}` : name;
    const fn: Fn = { name, owner, trait, file, node, body, parameters, returns, id };
    this.functions.push(fn);
    getOrInsert(this.byName, name, () => []).push(fn);
    getOrInsert(getOrInsert(this.byOwner, owner ?? "", () => new Map<string, Fn[]>()), name, () => []).push(fn);
    if (body) for (const it of descendantsOf(body, "static_item")) this.declareStatic(it, file);
  }
}

/** The name of a plain type without its arguments */
export function headOf(type: string): string {
  return /^\w+/.exec(type)?.[0] ?? "";
}

/** Splits at the commas that aren't in brackets */
export function splitTypes(text: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let from = 0;
  for (let at = 0; at <= text.length; at++) {
    const char = text[at];
    if (at === text.length || (char === "," && depth === 0)) {
      parts.push(text.slice(from, at).trim());
      from = at + 1;
    } else if ("<([".includes(char!)) depth++;
    else if (">)]".includes(char!) && text[at - 1] !== "-") depth--;
  }
  return parts.filter(Boolean);
}

export function getOrInsert<K, V>(map: Map<K, V>, key: K, create: () => V): V {
  const known = map.get(key);
  if (known !== undefined) return known;
  const created = create();
  map.set(key, created);
  return created;
}

function typesIn(list: Node): string[] {
  return childrenOf(list).filter((it) => it.type !== "visibility_modifier" && it.type !== "attribute_item").map((it) => it.text);
}

export function isTest(node: Node): boolean {
  for (let it = node.previousNamedSibling; it?.type === "attribute_item"; it = it.previousNamedSibling) {
    if (TEST_ATTRIBUTE.test(it.text) && !it.text.includes("not(test)")) return true;
  }
  return false;
}
