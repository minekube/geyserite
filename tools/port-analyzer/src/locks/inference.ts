/** The types of variables and expressions in a function, as far as it takes to know which lock or method is meant */

import { getOrInsert, headOf, splitTypes, type Fn, type Program } from "./program.js";
import { argumentsOf, calledBy, childrenOf, lastChildOf, lastName, readMethodCall, type Life, type Node } from "./syntax.js";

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
/** Methods of the standard library and others. A value of unknown type isn't one of ours because it has them. */
export const COMMON_METHODS = new Set(
  `abs action add all and_then any append apply as_bytes as_index as_millis as_slice as_str body build bytes ceil chars
   checked_add chunks clear clone close cloned cmp collect concat contains contains_key context copied cos count data decode
   dedup default deserialize drain drop elapsed encode end entry eq error exists exp extend extend_from_slice file_name
   fill filter filter_map find find_map finish first flat_map flatten floor flush fmt fold for_each freeze from get
   get_mut get_or_insert_with handle hash id index init insert into is_closed is_empty is_none_or is_some_and iter iter_mut
   join key keys kind last len level lines load lock log map map_err map_or map_or_else mask matches max message metadata
   min mode name new next notify nth ok_or_else or_insert or_insert_with parse partition path poll pop position pow
   properties property push put_slice put_u8 read read_to_end recv remove replace reserve reset resize retain rev round
   run saturating_sub seek send serialize set set_position shutdown sin size skip_while sort sort_by source split sqrt
   start state status step_by store success sum swap take take_while target text then then_some to_lowercase to_string
   to_vec translate trim truncate update url value values wait windows with with_context write write_all zip`.split(/\s+/),
);

/** The parameters of a closure in the signature of who gets it */
const CLOSURE_TYPE = /Fn(?:Once|Mut)?\(([^)]*)\)/;
/** In a tuple, where nothing can't be */
const UNKNOWN = "_";
const MAX_DEPTH = 40;

/** What a guard gives access to, or the type itself */
export function withoutGuards(program: Program, type: string): string {
  let result = type;
  while (result.startsWith("Guard<")) result = program.argumentsOf(result)[0] ?? "";
  return result;
}

/** A variable, and where in the source it has this type */
interface Variable {
  type: string;
  from: number;
  to: number;
}

export class Scope {
  /** The variables with each name, where a later one hides those before it */
  private readonly variables = new Map<string, Variable[]>();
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
      this.declare(name, program.plainType(generics.get(plain) ?? plain), { from: fn.node.startIndex, to: fn.node.endIndex });
    }
    if (fn.body) this.readVariables(fn.body);
    this.known = new Map();
  }

  /** Whether a name is that of a variable where it stands */
  isVariable(name: Node): boolean {
    return this.findVariable(name) !== undefined;
  }

  private findVariable({ text, startIndex }: Node): Variable | undefined {
    return this.variables.get(text)?.findLast(({ from, to }) => from <= startIndex && startIndex < to);
  }

  private declare(name: string, type: string, { from, to }: Life): void {
    getOrInsert(this.variables, name, () => []).push({ type, from, to });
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
        return this.findVariable(node)?.type ?? program.plainType(program.findStatic(node.text, this.fn.file) ?? "");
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
        return this.elementOf(type);
      }
      case "call_expression":
        return this.typeOfCall(node, typeOf);
      case "tuple_expression":
        return `(${childrenOf(node).map((it) => typeOf(it) || UNKNOWN).join(", ")})`;
      case "block":
      case "unsafe_block":
      case "async_block": {
        const last = lastChildOf(node);
        return last?.type.endsWith("statement") ? "" : typeOf(last);
      }
      default:
        return "";
    }
  }

  /** The type of the values in an array, a slice or a collection */
  private elementOf(type: string): string {
    if (type.startsWith("[")) return this.program.plainType(type.slice(1, -1).split(";")[0]!);
    return this.program.argumentsOf(type).at(-1) ?? "";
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
    if (!type && !COMMON_METHODS.has(name)) {
      // Whatever it is, all of ours that have the method give back the same
      const all = program.withName(name).filter((it) => it.parameters.has("self"));
      const returned = new Set(all.map((it) => program.plainType(it.returns.replace(/\bSelf\b/g, it.owner!))));
      return returned.size === 1 ? [...returned][0]! : "";
    }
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
      const life = { from: node.endIndex, to: blockAround(node).endIndex };
      this.bind(pattern, type && !type.includes("_") ? this.program.plainType(type) : this.typeOf(value), life);
      return;
    }
    if (node.type === "let_condition") {
      const around = blockAround(node);
      // Not in the `else` of an `if let`
      const { endIndex } = around.childForFieldName("consequence") ?? around;
      this.bind(pattern, this.typeOf(value), { from: node.endIndex, to: endIndex });
    }
    if (node.type === "for_expression") {
      const type = withoutGuards(this.program, this.typeOf(value));
      this.bind(pattern, this.elementOf(type), lifeIn(node.childForFieldName("body")!));
    }
    if (node.type === "match_expression") {
      const type = this.typeOf(value);
      for (const arm of childrenOf(node.childForFieldName("body"))) {
        if (arm.type === "match_arm") this.bind(arm.childForFieldName("pattern"), type, lifeIn(arm));
      }
    }
    if (node.type === "closure_expression") {
      // Those without a type are known by the method that gets the closure
      for (const it of childrenOf(node.childForFieldName("parameters"))) {
        if (it.type !== "parameter") continue;
        this.bind(it.childForFieldName("pattern"), this.program.plainType(it.childForFieldName("type")!.text), lifeIn(node));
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
    let methods = this.program.findMethods(receiver, method.name);
    // The name is enough if everybody who has such a method gives its closure the same
    if (!receiver && !COMMON_METHODS.has(method.name)) methods = this.program.withName(method.name).filter((it) => it.owner);
    const all = new Set(methods.map((it) => CLOSURE_TYPE.exec(signatureOf(it))?.[1]));
    const expected = receiver || all.size === 1 ? [...all][0] : undefined;
    const types = expected !== undefined
      ? splitTypes(expected).map((it) => this.program.plainType(it))
      : COLLECTION.test(receiver) ? this.program.argumentsOf(receiver).slice(-1) : [];
    for (const closure of closures) {
      childrenOf(closure.childForFieldName("parameters")).forEach((it, index) => {
        if (it.type !== "parameter") this.bind(it, types[index] ?? "", lifeIn(closure));
      });
    }
  }

  private bind(pattern: Node | null | undefined, type: string, life: Life): void {
    const { program } = this;
    switch (pattern?.type) {
      case "identifier":
        this.declare(pattern.text, type, life);
        break;
      case "mut_pattern":
      case "ref_pattern":
      case "reference_pattern":
        this.bind(lastChildOf(pattern), type, life);
        break;
      case "match_pattern":
      case "captured_pattern":
        this.bind(childrenOf(pattern)[0], type, life);
        break;
      case "tuple_struct_pattern": {
        const name = lastName(pattern.childForFieldName("type")!.text);
        const values = childrenOf(pattern).slice(1);
        const matched = withoutGuards(program, type);
        const types = name === "Some" || name === "Ok"
          // The option of a `Weak` that is upgraded has the type of its value here
          ? [COLLECTION.test(matched) ? (program.argumentsOf(matched)[0] ?? "") : matched]
          : program.findVariant(name).map((it) => program.plainType(it));
        values.forEach((it, index) => this.bind(it, types[index] ?? "", life));
        break;
      }
      case "tuple_pattern": {
        const types = type.startsWith("(") ? splitTypes(type.slice(1, -1)) : [];
        childrenOf(pattern).forEach((it, index) => this.bind(it, types[index] === UNKNOWN ? "" : program.plainType(types[index] ?? ""), life));
        break;
      }
      case "struct_pattern": {
        const owner = this.ownerInPath(pattern.childForFieldName("type")!.text);
        for (const it of pattern.descendantsOfType("shorthand_field_identifier")) {
          if (it) this.declare(it.text, program.findField(owner, it.text)?.type ?? "", life);
        }
        break;
      }
    }
  }
}

/** What a function declares before its body */
function signatureOf(fn: Fn | undefined): string {
  return fn?.node.text.replace(/\{.*$/s, "") ?? "";
}

function lifeIn({ startIndex, endIndex }: Node): Life {
  return { from: startIndex, to: endIndex };
}

/** Where the variables of a `let` can be used: in its block, or in the `if`, loop or arm whose condition it is */
function blockAround(variable: Node): Node {
  let node = variable.parent!;
  while (!/^(?:block|(?:if|while)_expression|match_arm)$/.test(node.type)) node = node.parent!;
  // An arm of `select!` has its variables in a block of its condition
  return node.type === "block" && node.parent?.type === "match_pattern" ? node.parent.parent! : node;
}
