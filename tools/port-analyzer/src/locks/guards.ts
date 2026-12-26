/** Which locks a function takes, and from where to where in the source it keeps them, in the rules of edition 2021 */

import { LOCK_METHODS, type Scope } from "./inference.js";
import { headOf, type Program } from "./program.js";
import { argumentsOf, calledBy, calledName, childrenOf, descendantsOf, lastChildOf, lastName, readMethodCall, type Life, type Node } from "./syntax.js";

export interface Lock {
  /** The type and its field, such as `GeyserSession.upstream`. All values of the type share it. */
  name: string;
  kind: "read" | "write" | "mutex" | "reentrant";
  /** Not for a `try_`, which gives up instead */
  waits: boolean;
}

/** The lock that a call takes itself, or `unknown` if it can't be told whether that is one */
export function readLock(call: Node, scope: Scope, program: Program): Lock | "unknown" | null {
  const method = readMethodCall(call);
  if (!method) return readHelper(call, scope, program);
  if (!LOCK_METHODS.test(method.name)) return null;
  // `read` and `write` of a socket or a file have a buffer
  if (argumentsOf(call).length > (method.name === "try_lock_for" ? 1 : 0)) return null;
  const type = headOf(scope.typeOf(method.receiver));
  if (type && !/^(?:RwLock|Mutex|ReentrantMutex)$/.test(type)) return null;
  const name = nameLock(method.receiver, type !== "", scope, program);
  if (!name) return "unknown";
  const kind = type === "ReentrantMutex" ? "reentrant"
    : method.name.includes("read") ? "read"
    : method.name.includes("write") ? "write"
    : "mutex";
  return { name, kind, waits: !method.name.startsWith("try") };
}

/** `lock(&self.state)`, a function of ours that locks what it is given */
function readHelper(call: Node, scope: Scope, program: Program): Lock | null {
  const [lock, ...others] = argumentsOf(call);
  const called = calledBy(call);
  if (!lock || others.length > 0 || called.type !== "identifier" || scope.isVariable(called)) return null;
  const helper = program.findFree(called.text, scope.fn.file)[0];
  if (!helper || !/Guard\b/.test(helper.returns)) return null;
  const name = nameLock(lock, true, scope, program);
  return name ? { name, kind: "mutex", waits: true } : null;
}

/** @param isKnown whether the type of the receiver says that it is a lock */
function nameLock(receiver: Node, isKnown: boolean, scope: Scope, program: Program): string | null {
  let node = receiver;
  while (/^(?:reference|parenthesized|unary)_expression$/.test(node.type)) node = lastChildOf(node)!;
  // All locks of a list share its name
  if (node.type === "index_expression") node = childrenOf(node)[0]!;
  if (node.type === "field_expression") {
    const field = node.childForFieldName("field")!.text;
    return `${program.findField(scope.typeOf(node.childForFieldName("value")), field)?.owner ?? "?"}.${field}`;
  }
  if (node.type === "identifier" || node.type === "scoped_identifier") {
    const name = lastName(node.text);
    if (!scope.isVariable(node) && program.findStatic(name, scope.fn.file) !== undefined) return `static ${name}`;
    return isKnown ? `${scope.fn.file}: ${name}` : null;
  }
  if (node.type === "call_expression") {
    const method = readMethodCall(node);
    const name = calledName(node);
    const accessor = (method ? program.findMethods(scope.typeOf(method.receiver), name) : program.withName(name))[0];
    const field = /^\{\s*(?:&\s*)?self\.(\w+)\s*\}$/.exec(accessor?.body?.text ?? "")?.[1];
    if (accessor) return field ? `${accessor.owner}.${field}` : `${accessor.id}()`;
    return isKnown ? `?.${name}()` : null;
  }
  return isKnown ? `?.${node.text.slice(0, 40)}` : null;
}

/** How long the guard lives that a call gives back */
export function readLife(call: Node, body: Node): Life {
  const from = call.endIndex;
  const variable = findVariable(call);
  if (variable) return { from, to: findDrop(variable) ?? variable.parent!.endIndex };
  // A temporary value lives until the end of its statement
  let node = call;
  for (let parent = call.parent; parent && parent.id !== body.id; node = parent, parent = parent.parent) {
    if (/^(?:expression_statement|let_declaration|function_item|static_item|const_item)$/.test(parent.type)) {
      return { from, to: parent.endIndex };
    }
    if (dropsTemporaries(parent, node)) break;
  }
  return { from, to: node.endIndex };
}

/** The `let` that keeps the guard */
function findVariable(call: Node): Node | null {
  let node = call;
  let parent = call.parent!;
  while (handsOn(parent, node)) {
    node = parent;
    parent = parent.parent!;
  }
  // `let value = &lock.read().field;` keeps it too
  let isKept = parent.type === "let_declaration";
  while (/^(?:reference|unary|field)_expression$/.test(parent.type)) {
    isKept ||= parent.type === "reference_expression";
    parent = parent.parent!;
  }
  if (parent.type !== "let_declaration" || !isKept) return null;
  return parent.childForFieldName("pattern")!.text === "_" ? null : parent;
}

/** If the value of `parent` is still the guard that `node` gives */
function handsOn(parent: Node, node: Node): boolean {
  if (/^(?:parenthesized|try|await)_expression$/.test(parent.type)) return true;
  if (parent.type === "arguments") {
    return /Guard(?:::<[^(]*>)?::(?:try_|filter_)?map$/.test(parent.parent!.childForFieldName("function")!.text);
  }
  const unwraps = (it: Node) => /^(?:unwrap|expect|unwrap_or_else)$/.test(it.childForFieldName("field")!.text);
  if (parent.type === "field_expression") return unwraps(parent);
  return parent.type === "call_expression" && (node.type === "arguments" || (node.type === "field_expression" && unwraps(node)));
}

/** Where a `drop` in the same block ends the life of a variable. One in a branch doesn't end it for the others. */
function findDrop(variable: Node): number | undefined {
  const name = variable.childForFieldName("pattern")!.text.replace(/^mut /, "");
  const block = variable.parent!;
  return descendantsOf(block, "call_expression").find((it) =>
    it.startIndex > variable.endIndex && calledName(it) === "drop" && it.childForFieldName("arguments")!.text === `(${name})`
      && it.parent!.type === "expression_statement" && it.parent!.parent!.id === block.id
  )?.startIndex;
}

/** If the temporary values in `node` don't live longer than it does, although `parent` isn't a statement */
function dropsTemporaries(parent: Node, node: Node): boolean {
  switch (parent.type) {
    case "closure_expression":
    case "async_block":
      return true;
    case "if_expression":
    case "while_expression":
      // Those of an `if let` live until the end of the whole `if`, with its `else`
      return node.id === parent.childForFieldName("condition")?.id && !/^let_c/.test(node.type);
    case "let_chain":
      return node.type !== "let_condition";
    case "match_arm":
      return node.id === parent.childForFieldName("value")?.id;
    case "match_pattern":
      return node.type !== "let_condition" && node.id !== childrenOf(parent)[0]?.id;
    case "binary_expression":
      return /^(?:&&|\|\|)$/.test(parent.childForFieldName("operator")!.text)
        && node.id === parent.childForFieldName("right")!.id;
    case "block":
      return /^(?:loop|while|for)_expression$/.test(parent.parent!.type);
    default:
      return false;
  }
}
