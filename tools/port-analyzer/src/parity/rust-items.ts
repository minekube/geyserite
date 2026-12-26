/**
 * Reads the functions and constants of a Rust file, with their code and the Java methods they say they are from
 */

import { lineCounter, readTokens, type Token } from "./tokens.js";
import { withoutTests } from "./rust-facts.js";

export interface RustItem {
  kind: "function" | "constant";
  name: string;
  /** The type of the `impl` or the trait around it, or the module */
  owner: string | null;
  /** The trait it implements */
  trait: string | null;
  file: string;
  line: number;
  /** Everything after the name */
  tokens: Token[];
  /** `Class.method` of the comments above it */
  origins: string[];
}

const ORIGIN = /Ported from:((?:[^\n]*`[A-Za-z_][\w.$#]*(?:\([^)`]*\))?`,?[^\n`]*(?:\n\s*\/\/[/!]?)?)+)/g;

const isSign = (token: Token | undefined, text: string) => token?.kind === "sign" && token.text === text;

/** The index after the bracket that closes the one at `open` */
export function skipBrackets(tokens: Token[], open: number): number {
  let depth = 0;
  for (let i = open; i < tokens.length; i++) {
    if (tokens[i]!.kind !== "sign") continue;
    if ("({[".includes(tokens[i]!.text)) depth++;
    else if (")}]".includes(tokens[i]!.text) && --depth === 0) return i + 1;
  }
  return tokens.length;
}

/** The type and the trait of `impl<T> Trait for path::Type<T> where ... {` */
function readHeader(tokens: Token[]): { owner: string | null; trait: string | null } {
  const names: (string | null)[] = [null, null];
  let part = 0;
  let depth = 0;
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i]!;
    if (isSign(token, "<")) depth++;
    else if (isSign(token, ">") && !isSign(tokens[i - 1], "-")) depth--;
    else if (token.kind === "name" && depth === 0) {
      if (token.text === "for") part = 1;
      else if (token.text === "where") break;
      else if (!["dyn", "mut", "const", "unsafe"].includes(token.text)) names[part] = token.text;
    }
  }
  return part === 1 ? { trait: names[0]!, owner: names[1]! } : { trait: null, owner: names[0]! };
}

export function readRustItems(file: string, source: string): RustItem[] {
  const tokens = withoutTests(readTokens(source, "rust"));
  const items: (RustItem & { offset: number; end: number })[] = [];
  const read = (from: number, to: number, owner: string | null, trait: string | null) => {
    for (let i = from; i < to; i++) {
      const token = tokens[i]!;
      if (token.kind !== "name") continue;
      const next = tokens[i + 1];
      const isBlock = token.text === "impl" || token.text === "trait" || token.text === "mod";
      if (isBlock) {
        let open = i + 1;
        while (open < to && !isSign(tokens[open], "{") && !isSign(tokens[open], ";")) open = isSign(tokens[open], "(") || isSign(tokens[open], "[") ? skipBrackets(tokens, open) : open + 1;
        // `impl` is also part of a type, like in `fn a() -> impl Fn()`, but never here at the level of items
        if (!isSign(tokens[open], "{")) { i = open; continue; }
        const end = skipBrackets(tokens, open);
        const header = token.text === "impl" ? readHeader(tokens.slice(i + 1, open)) : { owner: token.text === "mod" ? owner : next!.text, trait: null };
        read(open + 1, end - 1, header.owner, header.trait);
        i = end - 1;
      } else if (token.text === "fn" && next?.kind === "name") {
        let end = i + 2;
        while (end < to && !isSign(tokens[end], "{") && !isSign(tokens[end], ";")) end = isSign(tokens[end], "(") || isSign(tokens[end], "[") ? skipBrackets(tokens, end) : end + 1;
        end = isSign(tokens[end], "{") ? skipBrackets(tokens, end) : end + 1;
        items.push({ kind: "function", name: next.text, owner, trait, file, line: 0, tokens: tokens.slice(i + 2, end), origins: [], offset: token.offset, end: tokens[end - 1]?.offset ?? source.length });
        i = end - 1;
      } else if ((token.text === "const" || token.text === "static") && next?.kind === "name" && (isSign(tokens[i + 2], ":") || next.text === "mut")) {
        let end = i + 2;
        while (end < to && !isSign(tokens[end], ";")) end = "({[".includes(tokens[end]!.text) && tokens[end]!.kind === "sign" ? skipBrackets(tokens, end) : end + 1;
        items.push({ kind: "constant", name: next.text, owner, trait, file, line: 0, tokens: tokens.slice(i + 2, end), origins: [], offset: token.offset, end: tokens[end]?.offset ?? source.length });
        i = end;
      } else if (["struct", "enum", "union"].includes(token.text) && next?.kind === "name") {
        // Their fields are no items
        while (i < to && !isSign(tokens[i], "{") && !isSign(tokens[i], ";")) i = isSign(tokens[i], "(") ? skipBrackets(tokens, i) : i + 1;
        if (isSign(tokens[i], "{")) i = skipBrackets(tokens, i) - 1;
      }
    }
  };
  read(0, tokens.length, null, null);
  items.sort((a, b) => a.offset - b.offset);
  const lineOf = lineCounter(source);
  for (const it of items) it.line = lineOf(it.offset);
  for (const match of source.matchAll(ORIGIN)) {
    // Above the item, or inside of it
    const item = items.find((it) => it.offset <= match.index && match.index < it.end) ?? items.find((it) => it.offset > match.index);
    item?.origins.push(...[...match[1]!.matchAll(/`([A-Za-z_][\w.$#]*)(?:\([^)`]*\))?`/g)].map((it) => it[1]!));
  }
  return items.map(({ offset: _offset, end: _end, ...item }) => item);
}
