/**
 * What code asks in its conditions, in a form in which Java and Rust can be compared
 *
 * `if (x.getAge() < 3) return;` and `if x.age >= 3 { ... }` ask the same: the code goes on if `age<3` is false.
 * A comparison is written with the smaller side first, so `a > b` is `b<a`, and `a >= b` is `a<b` that is false.
 */

import { plainName } from "./rust-facts.js";
import type { Token } from "./tokens.js";

type Form = "then" | "else" | "value" | "leaves";

export interface Condition {
  /** `age<3`, `type=BOAT`, `vehicle=null`, or the name of something that is true or false */
  asks: string;
  /** What it has to be for the code in the condition, or behind a `return`. Null where that isn't clear. */
  needs: boolean | null;
  /**
   * `then`: the code runs or not. The others have something to do in both cases, so they can be turned around
   * without a change of what they do, and say nothing.
   */
  form: Form | null;
  /** The names or numbers on both sides */
  sides: [string, string] | null;
}

const isSign = (token: Token | undefined, text: string) => token?.kind === "sign" && token.text === text;
const LEAVES = new Set(["return", "continue", "break", "throw", "bail", "panic"]);
/** Words that say nothing about what is asked */
const WRAPPERS = new Set(["get", "load", "read", "lock", "write", "borrow", "clone", "cloned", "copied", "as_ref", "asref", "as_deref", "value", "unwrap", "expect", "as_str", "to_string", "into", "iter", "intvalue", "floatvalue", "self", "this"]);

function closing(tokens: Token[], open: number): number {
  let depth = 0;
  for (let i = open; i < tokens.length; i++) {
    if (tokens[i]!.kind !== "sign") continue;
    if ("({[".includes(tokens[i]!.text)) depth++;
    else if (")}]".includes(tokens[i]!.text) && --depth === 0) return i;
  }
  return tokens.length - 1;
}

function opening(tokens: Token[], close: number): number {
  let depth = 0;
  for (let i = close; i >= 0; i--) {
    if (tokens[i]!.kind !== "sign") continue;
    if (")}]".includes(tokens[i]!.text)) depth++;
    else if ("({[".includes(tokens[i]!.text) && --depth === 0) return i;
  }
  return 0;
}

const nameOf = (token: Token) => (token.kind === "name" ? plainName(token.text).replace(/^(?:get|is|has)(?=\w{3})/, "") : token.kind === "string" ? `"${token.text}"` : token.text);

/** What an expression is about: its last name that isn't only a way to get a value, or its number */
function subject(tokens: Token[]): string | null {
  let last: string | null = null;
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i]!;
    if (isSign(token, "(") || isSign(token, "[")) {
      const end = closing(tokens, i);
      // A cast or brackets around everything
      if (last === null) last = subject(tokens.slice(i + 1, end));
      i = end;
    } else if (token.kind === "sign") {
      if (!".:!&*-".includes(token.text) || (token.text === "*" && last !== null)) return null;
      if (token.text === "-" && tokens.length === 2 && tokens[1]!.kind === "number") return `-${tokens[1]!.text}`;
      if (token.text === "-") return null;
    } else if (token.kind === "name" && token.text === "as") {
      break;
    } else if (!(token.kind === "name" && WRAPPERS.has(token.text.toLowerCase()) && last !== null)) last = nameOf(token);
  }
  return last;
}

/** Splits at the operator with the weakest binding */
function split(tokens: Token[], first: string): Token[][] {
  const parts: Token[][] = [];
  let start = 0;
  for (let i = 0; i < tokens.length; i++) {
    if (tokens[i]!.kind !== "sign") continue;
    if ("({[".includes(tokens[i]!.text)) i = closing(tokens, i);
    else if (isSign(tokens[i], first) && isSign(tokens[i + 1], first)) {
      parts.push(tokens.slice(start, i));
      start = i + 2;
      i++;
    }
  }
  return [...parts, tokens.slice(start)];
}

const NUMBER = /^-?\d+$/;

/** The comparison in an expression that has no `&&` or `||` */
export function readComparison(tokens: Token[], needs: boolean | null): Condition | null {
  const flip = (it: boolean) => (needs === null ? null : needs === it);
  for (let i = 1; i < tokens.length; i++) {
    const token = tokens[i]!;
    if (token.kind !== "sign") continue;
    if ("([{".includes(token.text)) { i = closing(tokens, i); continue; }
    const isEqual = (token.text === "=" || token.text === "!") && isSign(tokens[i + 1], "=");
    const isOrder = token.text === "<" || token.text === ">";
    if (!isEqual && !isOrder) continue;
    const isType = isOrder && tokens[i - 1]?.kind === "name" && /^[A-Z]\w*[a-z]/.test(tokens[i - 1]!.text);
    if (isType) return null;
    if (isOrder && (isSign(tokens[i - 1], ":") || isSign(tokens[i - 1], "-") || isSign(tokens[i - 1], "=") || isSign(tokens[i + 1], token.text))) return null;
    const withEqual = isSign(tokens[i + 1], "=");
    const [left, right] = [subject(tokens.slice(0, i)), subject(tokens.slice(i + (withEqual ? 2 : 1)))];
    if (left === null || right === null) return null;
    if (isEqual) {
      const wanted = flip(token.text === "=");
      if (right === "true" || right === "false") return { asks: left, needs: wanted === null ? null : wanted === (right === "true"), form: null, sides: null };
      const [a, b] = right === "null" || /^["\d-]/.test(right) ? [left, right] : [left, right].sort() as [string, string];
      return { asks: `${a}=${b}`, needs: wanted, form: null, sides: [a, b] };
    }
    // `a > b` is `b < a`, `a >= b` is `a < b` that is false
    let [small, large, isTrue] = token.text === "<" ? (withEqual ? [right, left, false] as const : [left, right, true] as const) : (withEqual ? [left, right, false] as const : [right, left, true] as const);
    // For whole numbers `3 < x` is `x < 4` that is false
    if (NUMBER.test(small) && !NUMBER.test(large)) [small, large, isTrue] = [large, String(Number(small) + 1), !isTrue];
    return { asks: `${small}<${large}`, needs: flip(isTrue), form: null, sides: [small, large] };
  }
  return null;
}

function readExpression(tokens: Token[], needs: boolean | null, found: Condition[]): void {
  while (tokens.length > 1 && isSign(tokens[0], "(") && closing(tokens, 0) === tokens.length - 1) tokens = tokens.slice(1, -1);
  for (const operator of ["|", "&"]) {
    const parts = split(tokens, operator);
    if (parts.length > 1) return parts.forEach((it) => readExpression(it, needs, found));
  }
  if (tokens.length === 0) return;
  if (isSign(tokens[0], "!") && !isSign(tokens[1], "=")) return readExpression(tokens.slice(1), needs === null ? null : !needs, found);
  const comparison = readComparison(tokens, needs);
  if (comparison) return void found.push(comparison);
  // `if let Some(x) = y`
  if (tokens[0]!.text === "let") {
    const assign = tokens.findIndex((it, i) => isSign(it, "=") && !isSign(tokens[i + 1], "="));
    const value = subject(tokens.slice(assign + 1));
    if (tokens[1]?.text === "Some" && value) found.push({ asks: `${value}=null`, needs: needs === null ? null : !needs, form: null, sides: [value, "null"] });
    return;
  }
  const last = tokens.findLastIndex((it, i) => it.kind === "name" && isSign(tokens[i + 1], "(") && closing(tokens, i + 1) === tokens.length - 1);
  if (last > 1 && isSign(tokens[last - 1], ".")) {
    const [method, on] = [tokens[last]!.text, subject(tokens.slice(0, last - 1))];
    if ((method === "is_none" || method === "is_some") && on) return void found.push({ asks: `${on}=null`, needs: needs === null ? null : needs === (method === "is_none"), form: null, sides: [on, "null"] });
    if (method === "equals") {
      const other = subject(tokens.slice(last + 2, -1));
      if (on && other) {
        const [a, b] = /^["\d-]/.test(other) ? [on, other] : [on, other].sort() as [string, string];
        return void found.push({ asks: `${a}=${b}`, needs, form: null, sides: [a, b] });
      }
    }
  }
  if (tokens.some((it) => it.kind === "sign" && "<>=?|".includes(it.text)) || tokens.some((it) => it.text === "instanceof" || it.text === "let")) return;
  const name = subject(tokens);
  if (name && !/^["\d-]/.test(name) && name !== "true" && name !== "false") found.push({ asks: name, needs, form: null, sides: null });
}

/** What `if` leads to. `isGuard`: the block only leaves the code around it, so the rest runs if the condition is false. */
function readBlock(tokens: Token[], body: number, hasBraces: boolean): { form: Form; isGuard: boolean } {
  let end = body;
  let last = body;
  if (hasBraces) {
    end = closing(tokens, body - 1);
    for (let i = body; i < end; i++) {
      if (tokens[i]!.kind === "sign" && "({[".includes(tokens[i]!.text)) i = closing(tokens, i);
      if ((isSign(tokens[i], ";") || isSign(tokens[i], "}")) && i + 1 < end) last = i + 1;
    }
  } else while (end < tokens.length && !isSign(tokens[end], ";")) end = tokens[end]!.kind === "sign" && "({[".includes(tokens[end]!.text) ? closing(tokens, end) + 1 : end + 1;
  if (tokens[end + 1]?.text === "else") return { form: "else", isGuard: false };
  if (tokens[last]?.kind !== "name" || !LEAVES.has(tokens[last]!.text)) return { form: "then", isGuard: false };
  if (last !== body) return { form: "leaves", isGuard: false };
  const hasValue = ["return", "break"].includes(tokens[body]!.text) && !isSign(tokens[body + 1], ";") && body + 1 < end;
  return hasValue ? { form: "value", isGuard: false } : { form: "then", isGuard: true };
}

export function readConditions(tokens: Token[]): Condition[] {
  const found: Condition[] = [];
  const inConditions = new Set<number>();
  const mark = (from: number, to: number) => { for (let i = from; i < to; i++) inConditions.add(i); };
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i]!;
    if (token.kind !== "name") continue;
    if (token.text === "if" || token.text === "while") {
      let start = i + 1;
      let end: number;
      let body: number;
      if (isSign(tokens[start], "(") && isJavaCondition(tokens, start)) {
        end = closing(tokens, start);
        start++;
        body = isSign(tokens[end + 1], "{") ? end + 2 : end + 1;
      } else {
        end = start;
        // The body of Rust starts at the first brace that isn't in brackets, a guard of `match` ends with `=>`
        while (end < tokens.length && !isSign(tokens[end], "{") && !(isSign(tokens[end], "=") && isSign(tokens[end + 1], ">"))) end = isSign(tokens[end], "(") || isSign(tokens[end], "[") ? closing(tokens, end) + 1 : end + 1;
        body = end + 1;
      }
      const { form, isGuard } = token.text === "if" ? readBlock(tokens, body, isSign(tokens[body - 1], "{")) : { form: "then" as const, isGuard: false };
      const own: Condition[] = [];
      readExpression(tokens.slice(start, end), !isGuard, own);
      found.push(...own.map((it) => ({ ...it, form })));
      mark(start, end);
    } else if (token.text === "let" && !inConditions.has(i) && tokens[i + 1]?.text === "Some") {
      // `let Some(x) = y else { return }`
      let end = i + 1;
      while (end < tokens.length && !isSign(tokens[end], ";") && tokens[end]!.text !== "else") end = "([{".includes(tokens[end]!.text) && tokens[end]!.kind === "sign" ? closing(tokens, end) + 1 : end + 1;
      if (tokens[end]?.text !== "else") continue;
      // The block runs if there is no value, like the one of `if (x == null)`
      const { form, isGuard } = readBlock(tokens, end + 2, true);
      const own: Condition[] = [];
      readExpression(tokens.slice(i, end), isGuard, own);
      found.push(...own.map((it) => ({ ...it, form })));
    }
  }
  // Comparisons elsewhere, like in `return a < b`. Nothing says what they lead to.
  let start = 0;
  for (let i = 0; i <= tokens.length; i++) {
    const token = tokens[i];
    const isEnd = !token || (token.kind === "sign" && (";,(){}?:|&".includes(token.text) || (token.text === "=" && !isSign(tokens[i + 1], "=") && !(tokens[i - 1]?.kind === "sign" && "=!<>".includes(tokens[i - 1]!.text))))) || token.text === "return";
    if (!isEnd) continue;
    // Brackets of a call belong to the expression
    if (token && isSign(token, "(") && tokens[i - 1]?.kind === "name" && !["if", "while", "return"].includes(tokens[i - 1]!.text)) {
      const end = closing(tokens, i);
      if (tokens.slice(i, end).length < 60) {
        const after = tokens[end + 1];
        if (after?.kind === "sign" && (".<>".includes(after.text) || (("=!".includes(after.text)) && isSign(tokens[end + 2], "=")))) { i = end; continue; }
      }
    }
    if (!inConditions.has(start) && !inConditions.has(start + 1) && i - start > 2) {
      const comparison = readComparison(tokens.slice(start, i), null);
      if (comparison) found.push(comparison);
    }
    start = i + 1;
  }
  return found;
}

/** Java has brackets around all of a condition, Rust can have some around its first part */
function isJavaCondition(tokens: Token[], open: number): boolean {
  const next = tokens[closing(tokens, open) + 1];
  return !next || next.kind !== "sign" || !"&|=<>.!+-*/%?)".includes(next.text) ? !(next && isSign(next, "=")) : false;
}

export interface ConditionMismatch {
  /** What Java asks */
  java: string;
  /** What Rust asks instead */
  rust: string;
}

const show = ({ asks, needs }: Condition) => (needs === false ? `not ${asks}` : asks);

/**
 * Where Rust asks the same thing in another way. That it doesn't ask at all is no proof of anything: it can have
 * a `match` or a type for it.
 */
export function compareConditions(java: Condition[], rust: Condition[]): ConditionMismatch[] {
  const group = (it: Condition[]) => Map.groupBy(it, ({ asks }) => asks);
  const [theirs, ours] = [group(java), group(rust)];
  const found: ConditionMismatch[] = [];
  for (const [asks, all] of theirs) {
    const own = ours.get(asks);
    if (own) {
      const [first, other] = [all[0]!, own[0]!];
      const isOne = (them: Condition[]) => them.every((it) => it.needs === them[0]!.needs && it.form === them[0]!.form);
      if (isOne(all) && isOne(own) && first.form === "then" && other.form === "then" && first.needs !== other.needs) found.push({ java: show(first), rust: show(other) });
      continue;
    }
    const { sides } = all[0]!;
    if (!sides || !asks.includes("<")) continue;
    const [small, large] = sides;
    const reversed = `${large}<${small}`;
    if (ours.has(reversed) && !theirs.has(reversed)) found.push({ java: show(all[0]!), rust: show(ours.get(reversed)![0]!) });
    else if (NUMBER.test(large) || /^\d/.test(large)) {
      const other = [...ours].find(([it, [first]]) => !theirs.has(it) && first!.sides?.[0] === small && it.includes("<") && /^-?\d/.test(first!.sides[1]));
      if (other) found.push({ java: show(all[0]!), rust: show(other[1][0]!) });
    }
  }
  return found;
}
