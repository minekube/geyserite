/**
 * Compares tables: enum values with their arguments, constants, and the lines of a static block
 *
 * In a table every value belongs to a name. That the file has a number somewhere says nothing, it has to stand
 * next to the name.
 */

import type { JavaMember } from "./java-members.js";
import { plainName } from "./rust-facts.js";
import type { Token } from "./tokens.js";

const isSign = (token: Token | undefined, text: string) => token?.kind === "sign" && token.text === text;
const isOpen = (token: Token) => token.kind === "sign" && "({[".includes(token.text);
const isClose = (token: Token) => token.kind === "sign" && ")}]".includes(token.text);

/** Longer pieces are no row any more */
const LONGEST = 400;

/** The lines `NAME = value;` of a static block, as if each was a field */
export function readAssignments(member: JavaMember): JavaMember[] {
  if (member.kind !== "initializer") return [];
  const rows: JavaMember[] = [];
  const { tokens } = member;
  let start = tokens.findIndex((it) => isSign(it, "{")) + 1;
  let depth = 0;
  for (let i = start; i < tokens.length; i++) {
    const token = tokens[i]!;
    if (isOpen(token)) depth++;
    else if (isClose(token)) depth--;
    if (depth === 0 && (isSign(token, ";") || isClose(token))) {
      const row = tokens.slice(start, i);
      if (row[0]?.kind === "name" && isSign(row[1], "=") && !isSign(row[2], "=")) rows.push({ ...member, kind: "field", name: row[0].text, tokens: row });
      start = i + 1;
    }
  }
  return rows;
}

/** Where the element around `[from, to)` starts and ends, up to a comma, a semicolon or the bracket around it */
function widen(tokens: Token[], from: number, to: number): [number, number] {
  for (let depth = 0; from > 0; from--) {
    const it = tokens[from - 1]!;
    if (isClose(it)) depth++;
    else if (isOpen(it)) { if (depth-- === 0) break; }
    else if (depth === 0 && (isSign(it, ",") || isSign(it, ";"))) break;
  }
  for (let depth = 0; to < tokens.length; to++) {
    const it = tokens[to]!;
    if (isOpen(it)) depth++;
    else if (isClose(it)) { if (depth-- === 0) break; }
    else if (depth === 0 && (isSign(it, ",") || isSign(it, ";"))) break;
  }
  return [from, to];
}

/** The bracket around `[from, to)` with everything in it */
function enclose(tokens: Token[], from: number, to: number): [number, number] {
  for (let depth = 0; from > 0; from--) {
    if (isClose(tokens[from - 1]!)) depth++;
    else if (isOpen(tokens[from - 1]!) && depth-- === 0) break;
  }
  for (let depth = 0; to < tokens.length; to++) {
    if (isOpen(tokens[to]!)) depth++;
    else if (isClose(tokens[to]!) && depth-- === 0) break;
  }
  return [Math.max(0, from - 1), Math.min(tokens.length, to + 1)];
}

/** The tokens of a file, with the places of each name */
export class RowIndex {
  private readonly places = new Map<string, number[]>();

  constructor(private readonly tokens: Token[]) {
    tokens.forEach((token, i) => {
      if (token.kind !== "name" && token.kind !== "string") return;
      const name = plainName(token.text.replace(/^minecraft:/, ""));
      const places = this.places.get(name);
      if (places) places.push(i);
      else this.places.set(name, [i]);
    });
  }

  has(name: string): boolean {
    return this.places.has(plainName(name));
  }

  /** The pieces of code around a name: its element, the bracket around that, and the element of the bracket */
  *rowsOf(name: string): Generator<Token[]> {
    const places = this.places.get(plainName(name)) ?? [];
    let pieces = places.map((it) => widen(this.tokens, it, it + 1));
    for (const step of [null, enclose, widen]) {
      if (step) pieces = pieces.map(([from, to]) => step(this.tokens, from, to)).filter(([from, to]) => to - from <= LONGEST);
      for (const [from, to] of pieces) yield this.tokens.slice(from, to);
    }
  }
}
