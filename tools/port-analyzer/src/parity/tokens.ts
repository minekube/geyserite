/**
 * Splits Java and Rust source into tokens. Comments are left out, so nothing a comment says counts.
 */

export type TokenKind = "name" | "string" | "number" | "sign";

export interface Token {
  kind: TokenKind;
  /** The value of a string or number, else the text */
  text: string;
  offset: number;
}

const SPACE = /\s+/y;
const LINE_COMMENT = /\/\/[^\n]*/y;
const NAME = /[A-Za-z_$][\w$]*/y;
const NUMBER = /(?:0[xX][\da-fA-F_]+(?:\.[\da-fA-F_]*)?(?:[pP][+-]?\d+)?|0b[01_]+|0o[0-7_]+|\d[\d_]*(?:\.\d[\d_]*|\.(?![.\w]))?(?:[eE][+-]?\d+)?|\.\d[\d_]*(?:[eE][+-]?\d+)?)(?:_?(?:[iu](?:8|16|32|64|128|size)|f32|f64)|[lLfFdD])?/y;
const STRING = /"(?:[^"\\]|\\[\s\S])*"/y;
const TEXT_BLOCK = /"""([\s\S]*?)(?<!\\)"""/y;
const RAW_STRING = /b?r(#*)"([\s\S]*?)"\1/y;
const CHAR = /b?'(?:\\(?:u\{[^}]*\}|u[\da-fA-F]{4}|x..|.)|[^\\'])'/uy;
const LIFETIME = /'[A-Za-z_]\w*/y;

/** `self.0`, which isn't the number 0 */
const TUPLE_FIELD = /\.(\d+)/y;

const ESCAPES: Record<string, string> = { n: "\n", t: "\t", r: "\r", b: "\b", f: "\f", "0": "\0" };

function unescape(text: string): string {
  if (!text.includes("\\")) return text;
  return text.replace(/\\(?:u\{([^}]*)\}|u+([\da-fA-F]{4})|x([\da-fA-F]{2})|(\r?\n\s*)|(.))/g, (_, braces, four, two, newline, char) => {
    const code = braces ?? four ?? two;
    if (code) return String.fromCodePoint(Number.parseInt(code, 16));
    return newline ? "" : (ESCAPES[char] ?? char);
  });
}

/** Java leaves out what all lines of a text block start with, the first line break, and spaces at the end of a line */
function dropIndent(text: string): string {
  const lines = text.split("\n").slice(1);
  const indents = lines.filter((it, i) => it.trim() || i === lines.length - 1).map((it) => /^\s*/.exec(it)![0].length);
  const indent = Math.min(...indents);
  return lines.map((it) => it.slice(indent).trimEnd()).join("\n");
}

/** `0xFFL`, `255`, `255.0f` and `255_u8` are the same number */
export function numberValue(literal: string): string {
  let text = literal.replace(/_/g, "").toLowerCase();
  const isHex = text.startsWith("0x");
  text = text.replace(/(?:[iu](?:8|16|32|64|128|size)|f32|f64)$/, (it) => (isHex && it.startsWith("f") ? it : ""));
  if (!isHex) text = text.replace(/[lfd]$/, "");
  else text = text.replace(/l$/, "");
  if (isHex && text.includes("p")) return text;
  if (/^0[xbo]/.test(text) && text.length > 15) return BigInt(text).toString();
  const value = Number(text);
  return Number.isNaN(value) ? text : String(value);
}

function commentEnd(source: string, start: number, nested: boolean): number {
  let at = start + 2;
  for (let depth = 1; depth > 0 && at < source.length; at++) {
    if (source[at] === "*" && source[at + 1] === "/") (depth--, at++);
    else if (nested && source[at] === "/" && source[at + 1] === "*") (depth++, at++);
  }
  return at;
}

export function readTokens(source: string, language: "java" | "rust"): Token[] {
  const tokens: Token[] = [];
  const isRust = language === "rust";
  let at = 0;
  const match = (pattern: RegExp) => {
    pattern.lastIndex = at;
    return pattern.exec(source);
  };
  const add = (kind: TokenKind, text: string, length: number) => {
    tokens.push({ kind, text, offset: at });
    at += length;
  };

  while (at < source.length) {
    const char = source[at]!;
    let found: RegExpExecArray | null;
    if ((found = match(SPACE))) at += found[0].length;
    else if (char === "/" && source[at + 1] === "/") at += match(LINE_COMMENT)![0].length;
    else if (char === "/" && source[at + 1] === "*") at = commentEnd(source, at, isRust);
    else if (isRust && (char === "r" || char === "b") && (found = match(RAW_STRING))) add("string", found[2]!, found[0].length);
    else if (isRust && char === "b" && source[at + 1] === '"') at++;
    else if ((char === "'" || (isRust && char === "b" && source[at + 1] === "'")) && (found = match(CHAR))) {
      add("string", unescape(found[0].slice(found[0].indexOf("'") + 1, -1)), found[0].length);
    } else if (char === "'" && (found = match(LIFETIME))) at += found[0].length;
    else if (isRust && char === "." && source[at - 1] !== "." && (found = match(TUPLE_FIELD))) {
      add("sign", ".", 1);
      add("name", found[1]!, found[1]!.length);
    } else if ((found = match(NAME))) add("name", found[0], found[0].length);
    else if ((found = match(NUMBER))) add("number", numberValue(found[0]), found[0].length);
    else if (!isRust && (found = match(TEXT_BLOCK))) add("string", unescape(dropIndent(found[1]!)), found[0].length);
    else if (char === '"' && (found = match(STRING))) add("string", unescape(found[0].slice(1, -1)), found[0].length);
    else add("sign", char, 1);
  }
  return joinTexts(tokens, isRust);
}

/** `"a" + "b"` in Java and `concat!("a", "b")` in Rust are one text, wherever the line ends */
function joinTexts(tokens: Token[], isRust: boolean): Token[] {
  const joined: Token[] = [];
  let isConcat = false;
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i]!;
    const last = joined.at(-1);
    if (isRust && token.kind === "name") isConcat = token.text === "concat" && tokens[i + 1]?.text === "!";
    const isJoint = token.kind === "sign" && token.text === (isRust ? "," : "+") && (!isRust || isConcat);
    const next = tokens[i + 1];
    if (isJoint && last?.kind === "string" && next?.kind === "string") {
      joined[joined.length - 1] = { ...last, text: last.text + next.text };
      i++;
    } else joined.push(token);
  }
  return joined;
}

/** The line of each offset, from 1. The offsets have to be asked for in ascending order. */
export function lineCounter(source: string): (offset: number) => number {
  let line = 1;
  let at = 0;
  return (offset) => {
    for (;;) {
      const next = source.indexOf("\n", at);
      if (next < 0 || next >= offset) return line;
      line++;
      at = next + 1;
    }
  };
}
