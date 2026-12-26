/**
 * The syntax tree of a Rust file. The parser only sees tokens in a macro, so the ones that contain
 * usual code are turned into code first, without moving anything to another line.
 */

import { Language, Parser, type Node } from "web-tree-sitter";
import { readTokens } from "../utils/rust-parser.js";

export type { Node };

/** From where to where in the source something is there */
export interface Life {
  from: number;
  to: number;
}

/** Macros whose arguments aren't expressions */
const NOT_CODE =
  /^(?:macro_rules|include_str|include_bytes|env|concat|stringify|quote|thread_local|cfg|inherit|json|nbt|compound|packet)$/;

export async function createRustParser(): Promise<(source: string) => Node> {
  await Parser.init();
  const parser = new Parser();
  parser.setLanguage(await Language.load(Bun.resolveSync("tree-sitter-rust/tree-sitter-rust.wasm", import.meta.dir)));
  return (source) => {
    const tree = parser.parse(expandMacros(readTokens(source).code));
    if (!tree) throw new Error("the parser was stopped");
    return tree.rootNode;
  };
}

export function childrenOf(node: Node | null | undefined): Node[] {
  return (node?.namedChildren ?? []).filter((it) => it !== null);
}

export function lastChildOf(node: Node): Node | undefined {
  return childrenOf(node).at(-1);
}

export function descendantsOf(node: Node, type: string): Node[] {
  return node.descendantsOfType(type).filter((it) => it !== null);
}

/** What is between the brackets of a call */
export function argumentsOf(call: Node): Node[] {
  return childrenOf(call.childForFieldName("arguments"));
}

/** What a call calls, without generic arguments */
export function calledBy(call: Node): Node {
  const called = call.childForFieldName("function")!;
  return called.type === "generic_function" ? called.childForFieldName("function")! : called;
}

/** `receiver.name(...)` */
export function readMethodCall(call: Node): { receiver: Node; name: string } | null {
  const called = calledBy(call);
  if (called.type !== "field_expression") return null;
  return { receiver: called.childForFieldName("value")!, name: called.childForFieldName("field")!.text };
}

/** The name of what is called, without its path. Nothing if it's a value, such as a closure in a field. */
export function calledName(call: Node): string {
  const called = calledBy(call);
  if (called.type === "field_expression") return called.childForFieldName("field")!.text;
  return /identifier$/.test(called.type) ? lastName(called.text) : "";
}

export function lastName(path: string): string {
  return path.replace(/::<.*$/s, "").replace(/^.*::/s, "");
}

/** @param code Rust without comments and without what is in its strings */
export function expandMacros(code: string): string {
  const plain = replaceBlocks(code, "entity_methods!", (body) => `trait EntityClass {${expandEntityMethods(body)}}`)
    // An escaped character is several spaces by now
    .replace(/'( {2,})'/g, (_, spaces: string) => `' '${spaces.slice(1)}`)
    .replace(/\b(?:tokio::)?select!/g, "select!")
    // How `tracing` writes a value: `%address` or `error = ?error`
    .replace(/([(,=]\s*)[%?](?=[\w&*])/g, "$1")
    .replace(/\b([a-z_]+)!(\s*)([([])/g, (all, name: string, space: string, open: string) => {
      if (NOT_CODE.test(name)) return all;
      return open === "(" ? `${name} ${space}(` : `${space}[`;
    });
  return replaceBlocks(expandMatches(plain), "select!", (body) => `match () {${expandSelect(body)}}`);
}

/** Replaces `name { body }`, and what is in it afterwards */
function replaceBlocks(code: string, name: string, replace: (body: string) => string): string {
  let result = code;
  for (let start = result.indexOf(name); start >= 0; start = result.indexOf(name, start + 1)) {
    const open = start + name.length + /^\s*/.exec(result.slice(start + name.length))![0].length;
    if (result[open] !== "{") continue;
    const close = findEnd(result, open + 1, () => false);
    result = result.slice(0, start) + replace(result.slice(open + 1, close)) + result.slice(close + 1);
  }
  return result;
}

/** The first place that isn't in brackets where `isEnd` is true, or the closing bracket around it all */
function findEnd(code: string, from: number, isEnd: (at: number) => boolean): number {
  let depth = 0;
  for (let at = from; at < code.length; at++) {
    if (depth === 0 && isEnd(at)) return at;
    if ("([{".includes(code[at]!)) depth++;
    if (")]}".includes(code[at]!) && depth-- === 0) return at;
  }
  return code.length;
}

/** The macro of `entity/class` that declares a trait, whose methods have no `&self` there */
function expandEntityMethods(body: string): string {
  return body.replace(/\bfn (\w+)\((_?cx)\b/g, "fn $1(&self, $2: Cx");
}

/** `matches!(value, pattern if condition)` calls nothing in its pattern */
function expandMatches(code: string): string {
  const parts: string[] = [];
  let done = 0;
  for (const call of code.matchAll(/\bmatches \(/g)) {
    const comma = findEnd(code, call.index + call[0].length, (at) => code[at] === ",");
    if (code[comma] !== "," || comma < done) continue;
    const condition = findEnd(code, comma + 1, (at) => code.startsWith(" if ", at));
    const end = findEnd(code, comma + 1, () => false);
    parts.push(code.slice(done, comma), code.slice(comma, condition).replace(/[^\n]/g, " "));
    if (condition < end) parts.push(",  ", code.slice(condition + 3, end));
    done = end;
  }
  return parts.join("") + code.slice(done);
}

/** An arm `pattern = future, if condition => handler` gets a guard that waits for its future */
function expandSelect(body: string): string {
  let result = "";
  let at = 0;
  const copy = (pattern: RegExp) => {
    const found = pattern.exec(body.slice(at))?.[0] ?? "";
    result += found.replace(/[^\n]/g, " ");
    at += found.length;
  };
  for (;;) {
    copy(/^[\s,]*(?:biased\s*;)?\s*/);
    if (at >= body.length) return result;
    const arrow = findEnd(body, at, (it) => body.startsWith("=>", it));
    const head = body.slice(at, arrow);
    if (head.trim() === "else") result += "_ ";
    else {
      const equals = findEnd(head, 0, (it) => /^=[^=>]/.test(head.slice(it, it + 2)));
      const comma = findEnd(head, equals, (it) => /^,\s*if\b/.test(head.slice(it, it + 20)));
      const condition = head.slice(comma).replace(/^,\s*if\b/, "").trim() || "true";
      result += `_ if { let ${head.slice(0, equals)}${head.slice(equals, comma)}; ${condition} } `;
    }
    at = arrow + 2;
    const space = /^\s*/.exec(body.slice(at))![0].length;
    const end = body[at + space] === "{"
      ? findEnd(body, at + space + 1, () => false) + 1
      : findEnd(body, at, (it) => body[it] === ",");
    result += `=>${body.slice(at, end)},`;
    at = end;
  }
}
