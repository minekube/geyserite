/** The types of variables and expressions in a function, as far as it takes to know which lock or method is meant */

import { headOf, splitTypes, type Fn, type Program } from "./program.js";
import { argumentsOf, calledBy, childrenOf, lastChildOf, lastName, readMethodCall, type Node } from "./syntax.js";

const LOCK_TYPE = /^(?:RwLock|Mutex|ReentrantMutex)$/;
/** Methods that take a lock. Null is for `try_`, which doesn't wait. */
export const LOCK_METHODS = /^(?:try_)?(?:read|write|lock)$|^(?:upgradable_read|try_lock_for)$/;

const COLLECTION = /^(?:Option|Result|Vec|VecDeque|HashMap|HashSet|BTreeMap)</;
/** Methods whose value has the type of the receiver, or is a collection of the same */
const SAME_TYPE = new Set(
  `clone as_ref as_mut deref deref_mut borrow borrow_mut to_owned cloned copied as_deref as_deref_mut iter iter_mut
   into_iter take ok filter rev or_default upgrade into_inner by_ref skip chain peekable or_else or`.split(/\s+/),
);
/** Methods that take the value out of an option or a collection */
const FIRST_ARGUMENT = new Set(
  "unwrap expect unwrap_or_default unwrap_or_else unwrap_or next ok_or pop pop_front".split(" "),
);
/** Methods that look for a value in a collection */
const LAST_ARGUMENT = new Set(
  `get get_mut first last values remove find back front back_mut front_mut values_mut drain into_values
   pop_first`.split(/\s+/),
);
const MAX_DEPTH = 40;

/** What a guard gives access to, or the type itself */
export function withoutGuards(program: Program, type: string): string {
  let result = type;
  while (result.startsWith("Guard<")) result = program.argumentsOf(result)[0] ?? "";
  return result;
}

export class Scope {
  /** All variables of a function in one map, as the same name seldom has two types in one */
  private readonly variables = new Map<string, string>();
  /** The types of expressions, once all variables are known */
  private known: Map<number, string> | undefined;

  constructor(
    private readonly program: Program,
    readonly fn: Fn,
  ) {
    const bounds = fn.node.childForFieldName("type_parameters")?.text ?? "";
    const generics = new Map([...bounds.matchAll(/(\w+)\s*:\s*([\w:]+)/g)].map((it) => [it[1]!, it[2]!]));
    for (const [name, type] of fn.parameters) {
      const plain = program.plainType(this.withOwner(type));
      this.variables.set(name, program.plainType(generics.get(plain) ?? plain));
    }
    if (fn.body) this.readVariables(fn.body);
    this.known = new Map();
  }

  hasVariable(name: string): boolean {
    return this.variables.has(name);
  }

  withOwner(type: string): string {
    return type.replace(/\bSelf\b/g, this.fn.owner ?? "");
  }

  /** The plain type of an expression, or nothing if it can't be known */
  typeOf(node: Node | null | undefined, depth = 0): string {
    if (!node || depth > MAX_DEPTH) return "";
    const known = this.known?.get(node.id);
    if (known !== undefined) return known;
    const type = this.inferType(node, depth);
    this.known?.set(node.id, type);
    return type;
  }

  private inferType(node: Node, depth: number): string {
    const { program } = this;
    const typeOf = (it: Node | null | undefined) => this.typeOf(it, depth + 1);
    switch (node.type) {
      case "self":
        return this.fn.owner ?? "";
      case "identifier":
        return this.variables.get(node.text) ?? program.plainType(program.findStatic(node.text, this.fn.file) ?? "");
      case "scoped_identifier":
        return program.plainType(program.findStatic(lastName(node.text), this.fn.file) ?? "");
      case "reference_expression":
      case "parenthesized_expression":
      case "await_expression":
        return typeOf(node.childForFieldName("value") ?? lastChildOf(node));
      case "unary_expression": {
        const type = typeOf(lastChildOf(node));
        return type.startsWith("Guard<") ? (program.argumentsOf(type)[0] ?? "") : type;
      }
      case "try_expression": {
        const type = typeOf(lastChildOf(node));
        return /^(?:Option|Result)</.test(type) ? (program.argumentsOf(type)[0] ?? "") : type;
      }
      case "field_expression":
        return program.findField(typeOf(node.childForFieldName("value")), node.childForFieldName("field")!.text)?.type ?? "";
      case "struct_expression":
        return program.plainType(this.withOwner(node.childForFieldName("name")!.text));
      case "index_expression": {
        const type = typeOf(childrenOf(node)[0]);
        return elementOf(type) ?? program.argumentsOf(type).at(-1) ?? "";
      }
      case "call_expression":
        return this.typeOfCall(node, typeOf);
      case "block":
      case "unsafe_block": {
        const last = lastChildOf(node);
        return last?.type.endsWith("statement") ? "" : typeOf(last);
      }
      default:
        return "";
    }
  }

  private typeOfCall(call: Node, typeOf: (node: Node | undefined) => string): string {
    const { program } = this;
    const method = readMethodCall(call);
    if (method) return this.typeOfMethodCall(method.name, typeOf(method.receiver));

    const called = calledBy(call);
    if (called.type === "identifier") {
      if (called.text === "Some" || called.text === "Ok") return `Option<${typeOf(argumentsOf(call)[0])}>`;
      const free = program.findFree(called.text, this.fn.file)[0];
      return free ? program.plainType(free.returns) : "";
    }
    if (called.type !== "scoped_identifier") return "";
    const name = called.childForFieldName("name")!.text;
    const owner = this.ownerInPath(called.childForFieldName("path")?.text ?? "");
    if (/^(?:Arc|Box|Rc)$/.test(owner) && /^(?:clone|new|downgrade)$/.test(name)) return typeOf(argumentsOf(call)[0]);
    const found = program.findMethods(owner, name)[0];
    if (found) return program.plainType(found.returns.replace(/\bSelf\b/g, owner));
    const free = program.withName(name).filter((it) => !it.owner);
    return free.length === 1 ? program.plainType(free[0]!.returns) : "";
  }

  private typeOfMethodCall(name: string, receiver: string): string {
    const { program } = this;
    if (LOCK_TYPE.test(headOf(receiver)) && LOCK_METHODS.test(name)) {
      const guard = `Guard<${program.argumentsOf(receiver)[0] ?? ""}>`;
      return name.startsWith("try") ? `Option<${guard}>` : guard;
    }
    const type = withoutGuards(program, receiver);
    if (type !== receiver && (name === "clone" || name === "as_ref")) return type;
    const found = program.findMethods(type, name)[0];
    if (found) return program.plainType(found.returns.replace(/\bSelf\b/g, headOf(type)));
    if (SAME_TYPE.has(name)) return type;
    if (FIRST_ARGUMENT.has(name)) return COLLECTION.test(type) ? (program.argumentsOf(type)[0] ?? "") : type;
    const last = program.argumentsOf(type).at(-1);
    return LAST_ARGUMENT.has(name) && last ? `Option<${last}>` : "";
  }

  /** The type in the path of a call, such as `Self` or `crate::session::GeyserSession` */
  ownerInPath(path: string): string {
    return headOf(this.program.plainType(this.withOwner(path).replace(/.*::(?=[A-Z])/s, "")));
  }

  private readVariables(node: Node): void {
    // The value of a variable can have variables of its own
    if (node.type === "let_declaration") this.readVariablesIn(node);
    const value = node.childForFieldName("value");
    const pattern = node.childForFieldName("pattern");
    if (node.type === "let_declaration") {
      const type = node.childForFieldName("type")?.text;
      this.bind(pattern, type && !type.includes("_") ? this.program.plainType(type) : this.typeOf(value));
      return;
    }
    if (node.type === "let_condition") this.bind(pattern, this.typeOf(value));
    if (node.type === "for_expression") {
      const type = withoutGuards(this.program, this.typeOf(value));
      this.bind(pattern, elementOf(type) ?? this.program.argumentsOf(type).at(-1) ?? "");
    }
    if (node.type === "match_expression") {
      const type = this.typeOf(value);
      for (const arm of childrenOf(node.childForFieldName("body"))) {
        if (arm.type === "match_arm") this.bind(arm.childForFieldName("pattern"), type);
      }
    }
    if (node.type === "call_expression") this.readClosureParameters(node);
    this.readVariablesIn(node);
  }

  private readVariablesIn(node: Node): void {
    for (const it of childrenOf(node)) {
      if (it.type !== "function_item" && it.type !== "impl_item") this.readVariables(it);
    }
  }

  private readClosureParameters(call: Node): void {
    const method = readMethodCall(call);
    const closures = argumentsOf(call).filter((it) => it.type === "closure_expression");
    if (!method || closures.length === 0) return;
    const receiver = withoutGuards(this.program, this.typeOf(method.receiver));
    const signature = this.program.findMethods(receiver, method.name)[0]?.node.text.replace(/\{.*$/s, "") ?? "";
    const expected = /Fn(?:Once|Mut)?\(([^)]*)\)/.exec(signature)?.[1];
    const types = expected !== undefined
      ? splitTypes(expected).map((it) => this.program.plainType(it))
      : COLLECTION.test(receiver) ? this.program.argumentsOf(receiver).slice(-1) : [];
    for (const closure of closures) {
      childrenOf(closure.childForFieldName("parameters")).forEach((it, index) => {
        if (it.type !== "parameter") this.bind(it, types[index] ?? "");
        else this.bind(it.childForFieldName("pattern"), this.program.plainType(it.childForFieldName("type")!.text));
      });
    }
  }

  private bind(pattern: Node | null | undefined, type: string): void {
    const { program } = this;
    switch (pattern?.type) {
      case "identifier":
        if (type || !this.variables.get(pattern.text)) this.variables.set(pattern.text, type);
        break;
      case "mut_pattern":
      case "ref_pattern":
      case "reference_pattern":
        this.bind(lastChildOf(pattern), type);
        break;
      case "match_pattern":
      case "captured_pattern":
        this.bind(childrenOf(pattern)[0], type);
        break;
      case "tuple_struct_pattern": {
        const name = lastName(pattern.childForFieldName("type")!.text);
        const values = childrenOf(pattern).slice(1);
        const matched = withoutGuards(program, type);
        const types = name === "Some" || name === "Ok"
          // The option of a `Weak` that is upgraded has the type of its value here
          ? [COLLECTION.test(matched) ? (program.argumentsOf(matched)[0] ?? "") : matched]
          : program.findVariant(name).map((it) => program.plainType(it));
        values.forEach((it, index) => this.bind(it, types[index] ?? ""));
        break;
      }
      case "tuple_pattern": {
        const types = type.startsWith("(") ? splitTypes(type.slice(1, -1)) : [];
        childrenOf(pattern).forEach((it, index) => this.bind(it, program.plainType(types[index] ?? "")));
        break;
      }
      case "struct_pattern": {
        const owner = this.ownerInPath(pattern.childForFieldName("type")!.text);
        for (const it of pattern.descendantsOfType("shorthand_field_identifier")) {
          if (it) this.variables.set(it.text, program.findField(owner, it.text)?.type ?? "");
        }
        break;
      }
    }
  }
}

/** The type in an array or a slice */
function elementOf(type: string): string | undefined {
  return type.startsWith("[") ? type.slice(1, -1).split(";")[0]!.trim() : undefined;
}
