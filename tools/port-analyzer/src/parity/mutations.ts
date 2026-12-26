/**
 * Puts mistakes into a copy of our Rust code, to measure which share of them the comparison finds
 */

import { type RustItem, readRustItems, skipBrackets } from "./rust-items.js";
import type { Token } from "./tokens.js";

export const MISTAKES = {
  number: "another number",
  text: "another text",
  value: "another value of an enum",
  limit: "< instead of <= or the other way round",
  negation: "a condition turned around",
  branch: "an if without else is gone",
  arm: "an arm of a match is gone",
  statement: "a call is gone",
  tableNumber: "another number in a constant or table",
  tableText: "another text in a constant or table",
  tableOrder: "two neighbors in a table have changed places",
} as const;
export type Mistake = keyof typeof MISTAKES;

export interface Mutation {
  file: string;
  mistake: Mistake;
  line: number;
  before: string;
  after: string;
  source: string;
  /** The function that has the mistake */
  item: RustItem;
}

/** The same numbers in every run, so that results can be compared */
export function randomNumbers(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let it = Math.imul(state ^ (state >>> 15), state | 1);
    it ^= it + Math.imul(it ^ (it >>> 7), it | 61);
    return ((it ^ (it >>> 14)) >>> 0) / 4294967296;
  };
}

/** The other mistakes are made in functions */
const IN_TABLES = new Set<Mistake>(["tableNumber", "tableText", "tableOrder"]);

const isSign = (token: Token | undefined, text: string) => token?.kind === "sign" && token.text === text;

interface Edit { from: number; to: number; text: string }

/** Where the last token of a piece ends */
function endOf(source: string, token: Token): number {
  if (token.kind === "sign") return token.offset + token.text.length;
  const pattern = token.kind === "string" ? /b?r?(#*)"(?:[^"\\]|\\[\s\S])*"\1|b?'(?:\\.|[^\\'])+'/y : token.kind === "number" ? /[\d_]+(?:\.\d[\d_]*)?\w*/y : /\w+/y;
  pattern.lastIndex = token.offset;
  return token.offset + (pattern.exec(source)?.[0].length ?? 1);
}

function findEdits(source: string, { tokens }: RustItem, mistake: Mistake, variants: Map<string, string[]>): Edit[] {
  const edits: Edit[] = [];
  const remove = (from: number, to: number) => edits.push({ from: tokens[from]!.offset, to: endOf(source, tokens[to - 1]!), text: "" });
  tokens.forEach((token, i) => {
    const next = tokens[i + 1];
    const end = () => endOf(source, token);
    switch (mistake) {
      case "number":
      case "tableNumber":
        if (token.kind === "number" && /^\d+(?:\.\d+)?$/.test(token.text) && !isSign(tokens[i - 1], ".")) {
          const literal = source.slice(token.offset, end());
          edits.push({ from: token.offset, to: end(), text: /^0[xb]/.test(literal) ? literal.replace(/[\da-f](?=\w*$)/i, (it) => (it === "1" ? "0" : "1")) : literal.replace(/^\d[\d_]*/, (it) => String(Number(it.replace(/_/g, "")) + 1)) });
        }
        break;
      case "text":
      case "tableText":
        if (token.kind === "string" && source[token.offset] === '"' && /^[\w.:]{3,}$/.test(token.text)) edits.push({ from: token.offset, to: end(), text: `"${token.text.slice(0, 1)}x${token.text.slice(2)}y"` });
        break;
      case "value": {
        const owner = isSign(tokens[i - 1], ":") && isSign(tokens[i - 2], ":") ? tokens[i - 3] : undefined;
        const others = owner && token.kind === "name" && /^[A-Z]/.test(token.text) && !isSign(next, ":") ? variants.get(owner.text)?.filter((it) => it !== token.text) : undefined;
        if (others?.length) edits.push({ from: token.offset, to: end(), text: others[token.offset % others.length]! });
        break;
      }
      case "tableOrder": {
        const [comma, other] = [tokens[i + 1], tokens[i + 2]];
        const isWhole = (isSign(tokens[i - 1], ",") || isSign(tokens[i - 1], "[")) && (isSign(tokens[i + 3], ",") || isSign(tokens[i + 3], "]"));
        if (!isWhole || !isSign(comma, ",") || token.kind !== other?.kind || !["string", "name"].includes(token.kind) || token.text === other.text) break;
        const [first, between, second] = [source.slice(token.offset, end()), source.slice(end(), other.offset), source.slice(other.offset, endOf(source, other))];
        edits.push({ from: token.offset, to: endOf(source, other), text: `${second}${between}${first}` });
        break;
      }
      case "limit":
        if ((isSign(token, "<") || isSign(token, ">")) && source[token.offset - 1] === " " && !isSign(next, token.text) && !isSign(tokens[i - 1], "=") && !isSign(tokens[i - 1], "-")) {
          if (isSign(next, "=")) edits.push({ from: next!.offset, to: next!.offset + 1, text: "" });
          else if (source[token.offset + 1] === " ") edits.push({ from: token.offset + 1, to: token.offset + 1, text: "=" });
        }
        break;
      case "negation":
      case "branch": {
        if (token.kind !== "name" || token.text !== "if" || tokens[i - 1]?.text === "else") break;
        let open = i + 1;
        while (open < tokens.length && !isSign(tokens[open], "{") && !isSign(tokens[open], "=")) open = isSign(tokens[open], "(") || isSign(tokens[open], "[") ? skipBrackets(tokens, open) : open + 1;
        if (mistake === "negation") {
          if (next?.text !== "let" && isSign(tokens[open], "{")) edits.push({ from: next!.offset, to: tokens[open]!.offset, text: `!(${source.slice(next!.offset, tokens[open]!.offset).trim()}) ` });
          break;
        }
        while (open < tokens.length && !isSign(tokens[open], "{")) open = isSign(tokens[open], "(") || isSign(tokens[open], "[") ? skipBrackets(tokens, open) : open + 1;
        const close = skipBrackets(tokens, open);
        // Its value isn't used if it is a statement
        const isStatement = isSign(tokens[i - 1], ";") || isSign(tokens[i - 1], "}") || isSign(tokens[i - 1], "{");
        if (isStatement && tokens[close]?.text !== "else") remove(i, close);
        break;
      }
      case "arm": {
        if (!isSign(token, "=") || !isSign(next, ">")) break;
        let start = i;
        while (start > 0 && !isSign(tokens[start - 1], ",") && !isSign(tokens[start - 1], "{") && !isSign(tokens[start - 1], "}")) start--;
        let stop = i + 2;
        if (isSign(tokens[stop], "{")) stop = skipBrackets(tokens, stop);
        else while (stop < tokens.length && !isSign(tokens[stop], ",") && !isSign(tokens[stop], "}")) stop = "({[".includes(tokens[stop]!.text) && tokens[stop]!.kind === "sign" ? skipBrackets(tokens, stop) : stop + 1;
        if (isSign(tokens[stop], ",")) stop++;
        if (tokens[start]?.text !== "_" && start < i) remove(start, stop);
        break;
      }
      case "statement": {
        const isStart = isSign(tokens[i - 1], ";") || isSign(tokens[i - 1], "}") || isSign(tokens[i - 1], "{");
        if (!isStart || token.kind !== "name" || ["let", "if", "for", "while", "loop", "match", "return", "use", "drop", "break", "continue"].includes(token.text)) break;
        let stop = i;
        let calls = 0;
        while (stop < tokens.length && !isSign(tokens[stop], ";") && !isSign(tokens[stop], "}") && !isSign(tokens[stop], ",")) {
          if (isSign(tokens[stop], "(")) calls++;
          stop = "({[".includes(tokens[stop]!.text) && tokens[stop]!.kind === "sign" ? skipBrackets(tokens, stop) : stop + 1;
        }
        if (calls > 0 && isSign(tokens[stop], ";") && !["debug", "trace", "info", "warn", "error"].includes(token.text)) remove(i, stop + 1);
        break;
      }
    }
  });
  return edits;
}

/** One mistake in each file that has a place for it */
export function makeMistakes(rust: Map<string, string>, mistake: Mistake, seed: number): Mutation[] {
  const random = randomNumbers(seed);
  const variants = new Map<string, string[]>();
  for (const source of rust.values()) {
    for (const [, type, variant] of source.matchAll(/\b([A-Z]\w+)::([A-Z]\w+)\b/g)) {
      const known = variants.get(type!) ?? [];
      if (!known.includes(variant!)) variants.set(type!, [...known, variant!]);
    }
  }
  const mutations: Mutation[] = [];
  for (const [file, source] of rust) {
    const places = readRustItems(file, source).filter((it) => (it.kind === "constant") === IN_TABLES.has(mistake)).flatMap((item) => findEdits(source, item, mistake, variants).map((edit) => ({ item, edit })));
    const place = places[Math.floor(random() * places.length)];
    if (!place) continue;
    const { from, to, text } = place.edit;
    mutations.push({
      file, mistake, item: place.item, line: source.slice(0, from).split("\n").length, before: source.slice(from, to), after: text,
      source: source.slice(0, from) + text + source.slice(to),
    });
  }
  return mutations;
}
