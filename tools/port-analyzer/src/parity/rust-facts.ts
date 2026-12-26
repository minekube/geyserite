/**
 * What the code of a Rust file mentions: names, texts and numbers. Tests and comments don't count.
 */

import { lineCounter, readTokens, type Token } from "./tokens.js";

export interface RustFacts {
  /** Every name, without `_` and in lower case, as Rust and Java write the same name differently */
  names: Set<string>;
  /** All texts, one after the other */
  texts: string;
  numbers: Set<string>;
  functions: { name: string; line: number }[];
}

export const plainName = (name: string) => name.replace(/_/g, "").toLowerCase();

const isSign = (token: Token | undefined, text: string) => token?.kind === "sign" && token.text === text;

function skipBrackets(tokens: Token[], open: number): number {
  let depth = 0;
  for (let i = open; i < tokens.length; i++) {
    if (tokens[i]!.kind !== "sign") continue;
    if ("({[".includes(tokens[i]!.text)) depth++;
    else if (")}]".includes(tokens[i]!.text) && --depth === 0) return i + 1;
  }
  return tokens.length;
}

/** A test with this name compares a table in the binary with what the functions around it make of the mappings */
export const MAKES_TABLE = /_table_fits$/;

/**
 * Leaves out the items with `#[test]` or `#[cfg(test)]`. What makes the tables in the binary is only compiled for tests, but it is the port of
 * the Java code that reads the mappings, so that test and its module stay, without the other tests in it.
 */
export function withoutTests(tokens: Token[]): Token[] {
  const kept: Token[] = [];
  for (let i = 0; i < tokens.length; ) {
    if (!isSign(tokens[i], "#") || !isSign(tokens[i + 1], "[")) {
      kept.push(tokens[i++]!);
      continue;
    }
    const end = skipBrackets(tokens, i + 1);
    const attribute = tokens.slice(i + 2, end - 1);
    const isTest = attribute.some((it) => it.kind === "name" && it.text === "test") && !attribute.some((it) => it.text === "not");
    if (!isTest) {
      kept.push(...tokens.slice(i, end));
      i = end;
      continue;
    }
    i = end;
    while (isSign(tokens[i], "#")) i = skipBrackets(tokens, i + 1);
    if (tokens[i]?.text === "mod" && isSign(tokens[i + 2], "{")) {
      const content = tokens.slice(i + 3, skipBrackets(tokens, i + 2) - 1);
      if (content.some((it) => it.kind === "name" && MAKES_TABLE.test(it.text))) kept.push(...withoutTests(content));
    }
    if (tokens[i]?.text === "fn" && MAKES_TABLE.test(tokens[i + 1]?.text ?? "")) continue;
    // To the end of the item. A field or an argument ends with a comma or its bracket.
    while (i < tokens.length && !isSign(tokens[i], ";") && !isSign(tokens[i], ",") && !isSign(tokens[i], "}")) {
      if (isSign(tokens[i], "{")) { i = skipBrackets(tokens, i); break; }
      i = isSign(tokens[i], "(") || isSign(tokens[i], "[") ? skipBrackets(tokens, i) : i + 1;
    }
    if (isSign(tokens[i], ";") || isSign(tokens[i], ",")) i++;
  }
  return kept;
}

export function readRustFacts(source: string): RustFacts {
  const facts: RustFacts = { names: new Set(), texts: "", numbers: new Set(), functions: [] };
  const lineOf = lineCounter(source);
  const texts: string[] = [];
  const tokens = withoutTests(readTokens(source, "rust"));
  tokens.forEach((token, i) => {
    if (token.kind === "name") {
      facts.names.add(plainName(token.text));
      if (tokens[i - 1]?.kind === "name" && tokens[i - 1]!.text === "fn") facts.functions.push({ name: token.text, line: lineOf(token.offset) });
    } else if (token.kind === "string") texts.push(token.text);
    else if (token.kind === "number") facts.numbers.add(token.text);
  });
  facts.texts = texts.join("\0");
  return facts;
}
