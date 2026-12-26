/**
 * Compares the order of the values of an enum with the lists of the port that have the same names. Java often
 * sends the ordinal of a value or walks through `values()`, so another order can be another behavior.
 */

import { plainName } from "./rust-facts.js";
import type { Token } from "./tokens.js";

/** A list with fewer common names says nothing about the order */
const ENOUGH = { names: 3, share: 0.6 };

const isSign = (token: Token | undefined, text: string) => token?.kind === "sign" && token.text === text;

/** What names an element: the text it starts with, or the end of the path that it starts with */
function nameOf(element: Token[]): string | null {
  let i = 0;
  while (isSign(element[i], "#") || isSign(element[i], "&") || isSign(element[i], "(")) {
    if (!isSign(element[i], "#")) { i++; continue; }
    for (let depth = 0; i < element.length; i++) if (isSign(element[i], "[")) depth++; else if (isSign(element[i], "]") && --depth === 0) break;
    i++;
  }
  if (element[i]?.kind === "string") return element[i]!.text.replace(/^minecraft:/, "");
  if (element[i]?.kind !== "name") return null;
  while (isSign(element[i + 1], ":") && isSign(element[i + 2], ":") && element[i + 3]?.kind === "name") i += 3;
  return element[i]!.text;
}

/** The names in `enum X { A, B(i32) }`, `["a", "b"]` and `[X::A, X::B]` */
export function readNameLists(tokens: Token[]): string[][] {
  const lists: string[][] = [];
  const open: { isList: boolean; start: number; names: (string | null)[] }[] = [];
  const end = (i: number) => {
    const list = open.at(-1);
    if (list && i > list.start) list.names.push(nameOf(tokens.slice(list.start, i)));
    if (list) list.start = i + 1;
  };
  tokens.forEach((token, i) => {
    if (token.kind !== "sign") return;
    if ("({[".includes(token.text)) {
      open.push({ isList: token.text === "[" || (token.text === "{" && tokens[i - 2]?.text === "enum"), start: i + 1, names: [] });
    } else if (")}]".includes(token.text)) {
      end(i);
      const list = open.pop();
      if (list?.isList && list.names.length >= ENOUGH.names) lists.push(list.names.flatMap((it) => (it === null ? [] : [plainName(it)])));
    } else if (token.text === ",") end(i);
  });
  return lists;
}

/** The first two values that stand the other way round in a list, `same` if it has their order, null if it isn't about them */
export function findOtherOrder(values: string[], names: string[]): string | null {
  const places = values.map((it) => ({ name: it, at: names.indexOf(plainName(it)) })).filter((it) => it.at >= 0);
  if (places.length < Math.max(ENOUGH.names, values.length * ENOUGH.share)) return null;
  const wrong = places.findIndex((it, i) => i > 0 && it.at < places[i - 1]!.at);
  return wrong < 0 ? "same" : `${places[wrong - 1]!.name} before ${places[wrong]!.name}`;
}

/** What stands at another place in a list than before, for lists that still have the same names */
export function findReordered(before: string[][], after: string[][]): string[] {
  const [had, has] = [before, after].map((lists) => new Set(lists.map((it) => it.join())));
  return before.filter((it) => !has!.has(it.join())).flatMap((old) => {
    const names = old.toSorted().join();
    const now = after.find((it) => !had!.has(it.join()) && it.toSorted().join() === names);
    return now ? [`${now.find((it, i) => it !== old[i])} is at another place in its list`] : [];
  });
}
