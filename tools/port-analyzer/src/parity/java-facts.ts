/**
 * What a member of a Java class mentions that its port has to mention as well
 */

import type { JavaMember } from "./java-members.js";
import type { Token } from "./tokens.js";

export const FACT_KINDS = [
  "constant", "text", "number", "packet", "name", "call",
  /** What Rust asks in another way, as `Java / Rust` */
  "condition",
  /** The method itself: no Rust function belongs to it */
  "method",
  /** Values of an enum that are in another order */
  "order",
] as const;
export type FactKind = (typeof FACT_KINDS)[number];

export interface JavaFact {
  kind: FactKind;
  value: string;
  /** What comes before the constant or call, as in `Permissions.SERVER_SETTINGS` */
  owner?: string;
}

export const CONSTANT = /^[A-Z][A-Z0-9]*(?:_[A-Z0-9]+)*$/;
/** Calls that only write a log or fail, their texts are not behavior */
const LOG = new Set(["debug", "info", "warning", "warn", "error", "severe", "fatal", "trace", "printStackTrace", "checkArgument", "checkNotNull", "requireNonNull"]);
/** Reads `-Dname=value` of the Java command line, which a program without Java doesn't have */
const PROPERTY = new Set(["System.getProperty", "Boolean.getBoolean", "Integer.getInteger", "Long.getLong"]);
/** The language has these, they aren't methods */
const KEYWORDS = new Set(["if", "for", "while", "switch", "catch", "return", "this", "super", "synchronized", "try", "assert", "do", "else", "throw", "new", "when", "yield"]);
/** What the languages of Geyser translate. Players or admins read it even if it goes to the log. */
const TRANSLATED = /^(?:geyser|floodgate)\.[\w.]+$/;
/** Numbers that are everywhere */
const COMMON_NUMBERS = new Set(["0", "1", "2"]);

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

/** The index after the statement, annotation or call at `i` whose content doesn't count, or `i` */
function skipUnimportant(tokens: Token[], i: number): number {
  const token = tokens[i]!;
  if (token.kind === "name" && token.text === "throw") {
    let end = i;
    while (end < tokens.length && !isSign(tokens[end], ";")) end = isSign(tokens[end], "(") ? skipBrackets(tokens, end) : end + 1;
    return end;
  }
  if (isSign(token, "@") && tokens[i + 1]?.kind === "name") {
    let end = i + 2;
    while (isSign(tokens[end], ".")) end += 2;
    return isSign(tokens[end], "(") ? skipBrackets(tokens, end) : end;
  }
  const isLog = token.kind === "name" && LOG.has(token.text) && isSign(tokens[i - 1], ".") && isSign(tokens[i + 1], "(");
  const isProperty = token.kind === "name" && isSign(tokens[i - 1], ".") && PROPERTY.has(`${tokens[i - 2]?.text}.${token.text}`);
  return isLog || isProperty ? skipBrackets(tokens, i + 1) : i;
}

export function readFacts(member: JavaMember): JavaFact[] {
  const facts = new Map<string, JavaFact>();
  const add = (kind: FactKind, value: string, owner?: string) => {
    const key = `${kind}:${value}`;
    if (!facts.has(key)) facts.set(key, owner ? { kind, value, owner } : { kind, value });
  };
  const { tokens } = member;
  const isUnnamed = member.kind === "initializer" || member.name === member.type.split(".").at(-1);
  if (!isUnnamed) add("name", member.name);

  for (let i = 0; i < tokens.length; i++) {
    const end = skipUnimportant(tokens, i);
    if (end > i) {
      for (const it of tokens.slice(i, end)) if (it.kind === "string" && TRANSLATED.test(it.text)) add("text", it.text);
      i = end - 1;
      continue;
    }
    const token = tokens[i]!;
    if (token.kind === "string") {
      if (token.text.trim().length > 1) add("text", token.text);
    } else if (token.kind === "number") {
      if (!COMMON_NUMBERS.has(token.text)) add("number", token.text);
    } else if (token.kind === "name" && token.text !== member.name) {
      const owner = isSign(tokens[i - 1], ".") && tokens[i - 2]?.kind === "name" ? tokens[i - 2]!.text : undefined;
      if (tokens[i - 1]?.text === "new" && /Packet$/.test(token.text)) add("packet", token.text);
      else if (token.text.length > 1 && CONSTANT.test(token.text)) add("constant", token.text, owner);
      else if (isSign(tokens[i + 1], "(") && tokens[i - 1]?.text !== "new" && /^[a-z]/.test(token.text) && !KEYWORDS.has(token.text)) add("call", token.text, owner);
    }
  }
  return [...facts.values()];
}
