/**
 * Reads the members of the classes in a Java file: methods, fields and enum constants
 */

import { lineCounter, readTokens, type Token } from "./tokens.js";

export interface JavaMember {
  /** `Outer.Inner` */
  type: string;
  kind: "method" | "field" | "constant" | "initializer";
  name: string;
  line: number;
  /** How many parameters a method has */
  parameters: number;
  isStatic: boolean;
  isPrivate: boolean;
  isAbstract: boolean;
  annotations: string[];
  /** Of the whole member, with its header */
  tokens: Token[];
}

const TYPE_KEYWORDS = new Set(["class", "interface", "enum", "record"]);
const OPEN = "({[";
const CLOSE = ")}]";

const isSign = (token: Token | undefined, text: string) => token?.kind === "sign" && token.text === text;

/** The index after the bracket that closes the one at `open` */
function skipBrackets(tokens: Token[], open: number): number {
  let depth = 0;
  for (let i = open; i < tokens.length; i++) {
    if (tokens[i]!.kind !== "sign") continue;
    if (OPEN.includes(tokens[i]!.text)) depth++;
    else if (CLOSE.includes(tokens[i]!.text) && --depth === 0) return i + 1;
  }
  return tokens.length;
}

/** The index after the type arguments that start with `<` at `open` */
function skipTypeArguments(tokens: Token[], open: number): number {
  let depth = 0;
  for (let i = open; i < tokens.length; i++) {
    if (isSign(tokens[i], "<")) depth++;
    else if (isSign(tokens[i], ">") && --depth === 0) return i + 1;
  }
  return tokens.length;
}

function countParameters(tokens: Token[]): number {
  if (tokens.length === 0) return 0;
  let count = 1;
  for (let i = 0; i < tokens.length; i++) {
    if (isSign(tokens[i], "<")) i = skipTypeArguments(tokens, i) - 1;
    else if (isSign(tokens[i], "(")) i = skipBrackets(tokens, i) - 1;
    else if (isSign(tokens[i], ",")) count++;
  }
  return count;
}

export function readJavaMembers(source: string): JavaMember[] {
  const tokens = readTokens(source, "java");
  const members: JavaMember[] = [];
  const lineOf = lineCounter(source);

  const add = (type: string, kind: JavaMember["kind"], name: string, from: number, to: number, rest: Partial<JavaMember> = {}) => {
    const words = tokens.slice(from, to).filter((it) => it.kind === "name").slice(0, 8).map((it) => it.text);
    members.push({
      type, kind, name,
      line: 0,
      parameters: 0,
      isStatic: words.includes("static"),
      isPrivate: words.includes("private"),
      isAbstract: false,
      annotations: [],
      tokens: tokens.slice(from, to),
      ...rest,
    });
  };

  const readConstants = (type: string, start: number, end: number): number => {
    let i = start;
    while (i < end) {
      if (isSign(tokens[i], ";")) return i + 1;
      if (isSign(tokens[i], ",")) { i++; continue; }
      const from = i;
      while (isSign(tokens[i], "@")) {
        i += 2;
        if (isSign(tokens[i], "(")) i = skipBrackets(tokens, i);
      }
      const name = tokens[i];
      if (name?.kind !== "name") return i;
      i++;
      if (isSign(tokens[i], "(")) i = skipBrackets(tokens, i);
      if (isSign(tokens[i], "{")) i = skipBrackets(tokens, i);
      add(type, "constant", name.text, from, i, { isStatic: true });
    }
    return i;
  };

  const readBody = (type: string, start: number, end: number, isEnum: boolean) => {
    let i = isEnum ? readConstants(type, start, end) : start;
    while (i < end) {
      if (isSign(tokens[i], ";") || isSign(tokens[i], "}")) { i++; continue; }
      const from = i;
      const annotations: string[] = [];
      let typeAt = -1;
      let nameAt = -1;
      let parametersAt = -1;
      for (; i < end; i++) {
        const token = tokens[i]!;
        if (token.kind === "name") {
          // `record` and `enum` can also be names
          if (typeAt < 0 && TYPE_KEYWORDS.has(token.text) && tokens[i + 1]?.kind === "name" && !isSign(tokens[i - 1], ".")) typeAt = i + 1;
        } else if (isSign(token, "@") && tokens[i + 1]?.text !== "interface") {
          annotations.push(tokens[i + 1]?.text ?? "");
          i++;
          while (isSign(tokens[i + 1], ".")) i += 2;
          if (isSign(tokens[i + 1], "(")) i = skipBrackets(tokens, i + 1) - 1;
        } else if (isSign(token, "<")) i = skipTypeArguments(tokens, i) - 1;
        else if (isSign(token, "(")) {
          if (parametersAt < 0) (nameAt = i - 1, parametersAt = i);
          i = skipBrackets(tokens, i) - 1;
        } else if (isSign(token, "=") || isSign(token, ";") || isSign(token, "{")) break;
      }

      if (isSign(tokens[i], "{")) {
        const close = skipBrackets(tokens, i);
        if (typeAt >= 0) {
          const name = tokens[typeAt]!.text;
          readBody(type ? `${type}.${name}` : name, i + 1, close - 1, tokens[typeAt - 1]!.text === "enum");
        } else if (nameAt >= 0) {
          const parameters = countParameters(tokens.slice(parametersAt + 1, skipBrackets(tokens, parametersAt) - 1));
          add(type, "method", tokens[nameAt]!.text, from, close, { parameters, annotations });
        } else add(type, "initializer", "static", from, close, { isStatic: true });
        i = close;
        continue;
      }
      // A field, or a method without a body
      const assigned = isSign(tokens[i], "=") ? i : -1;
      while (i < end && !isSign(tokens[i], ";")) i = OPEN.includes(tokens[i]!.text) && tokens[i]!.kind === "sign" ? skipBrackets(tokens, i) : i + 1;
      if (assigned < 0 && nameAt >= 0) {
        const parameters = countParameters(tokens.slice(parametersAt + 1, skipBrackets(tokens, parametersAt) - 1));
        add(type, "method", tokens[nameAt]!.text, from, i, { parameters, annotations, isAbstract: true });
      } else {
        const name = tokens[(assigned < 0 ? i : assigned) - 1];
        if (name?.kind === "name") add(type, "field", name.text, from, i, { annotations });
      }
      i++;
    }
  };

  // The file is read like the body of a class, `package` and `import` are left out
  let start = 0;
  for (let i = 0; i < tokens.length && !isSign(tokens[i], "{"); i++) {
    if (isSign(tokens[i], ";")) start = i + 1;
  }
  readBody("", start, tokens.length, false);
  members.sort((a, b) => (a.tokens[0]?.offset ?? 0) - (b.tokens[0]?.offset ?? 0));
  for (const member of members) {
    // The name is the line to look at, not the annotations above it
    const name = member.tokens.find((it) => it.kind === "name" && it.text === member.name);
    member.line = lineOf((name ?? member.tokens[0])?.offset ?? 0);
  }
  return members;
}
