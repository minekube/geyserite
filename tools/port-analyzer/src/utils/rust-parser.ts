/**
 * Reads the structure of a Rust file: its comments and its functions, with the block each function
 * is in and whether it is test code
 */

export interface RustComment {
  /** Line the comment starts at, from 1 */
  line: number;
  type: "line" | "block" | "doc" | "doc-block";
  content: string;
}

/** What a function belongs to. `trait` is the default body of a trait method. */
export type FunctionOwner = "trait" | "trait-impl" | "impl" | "none";

export interface RustFunction {
  name: string;
  /** Line of the `fn`, from 1 */
  line: number;
  signature: string;
  /** The body without its comments */
  body: string;
  /** The comments right above the function and in its body */
  comments: string;
  owner: FunctionOwner;
  /** Has `#[cfg(...)]`, so it can be one of several with this name */
  isForSome: boolean;
  isTest: boolean;
}

interface Block {
  /** Everything since the end of the previous item, so with attributes */
  header: string;
  headerStart: number;
  open: number;
  close: number;
  parent: Block | null;
}

const TEST_ATTRIBUTE = /#\[\s*(?:cfg\s*\(\s*(?:all|any)?\s*\(?\s*test\b|(?:\w+::)*test\b)/;
/** Macros that declare the methods of a trait with their default bodies */
const TRAIT_MACRO = /\bentity_methods!\s*$/;

/** Replaces what is in comments and strings with spaces, so that only code is left. */
export function readTokens(source: string): { code: string; comments: (RustComment & { offset: number })[] } {
  const code = source.split("");
  const comments: (RustComment & { offset: number })[] = [];
  const blank = (from: number, to: number) => {
    for (let i = from; i < to; i++) if (code[i] !== "\n") code[i] = " ";
  };
  let line = 1;
  let lineAt = 0;
  const lineOf = (offset: number) => {
    for (; lineAt < offset; lineAt++) if (source[lineAt] === "\n") line++;
    return line;
  };

  for (let i = 0; i < source.length; ) {
    if (source.startsWith("//", i)) {
      const newline = source.indexOf("\n", i);
      const end = newline < 0 ? source.length : newline;
      const text = source.slice(i, end);
      const isDoc = /^\/\/(?:\/(?!\/)|!)/.test(text);
      const content = text.slice(isDoc ? 3 : 2).trim();
      if (content) comments.push({ offset: i, line: lineOf(i), type: isDoc ? "doc" : "line", content });
      blank(i, end);
      i = end;
    } else if (source.startsWith("/*", i)) {
      let end = i + 2;
      for (let depth = 1; depth > 0 && end < source.length; ) {
        if (source.startsWith("/*", end)) (depth++, (end += 2));
        else if (source.startsWith("*/", end)) (depth--, (end += 2));
        else end++;
      }
      const text = source.slice(i, end);
      const isDoc = /^\/\*(?:\*(?![*/])|!)/.test(text);
      const content = text
        .slice(isDoc ? 3 : 2, -2)
        .split("\n")
        .map((it) => it.trim().replace(/^\*\s?/, ""))
        .filter(Boolean)
        .join("\n");
      if (content) comments.push({ offset: i, line: lineOf(i), type: isDoc ? "doc-block" : "block", content });
      blank(i, end);
      i = end;
    } else {
      const rest = source.slice(i, i + 300);
      const raw = /^b?r(#*)"/.exec(rest);
      if (raw && !/\w/.test(source[i - 1] ?? "")) {
        const close = source.indexOf(`"${raw[1]}`, i + raw[0].length);
        const end = close < 0 ? source.length : close;
        blank(i + raw[0].length, end);
        i = end + 1 + raw[1]!.length;
      } else if (source[i] === '"') {
        let end = i + 1;
        while (end < source.length && source[end] !== '"') end += source[end] === "\\" ? 2 : 1;
        blank(i + 1, end);
        i = end + 1;
      } else if (source[i] === "'") {
        // A lifetime has no closing quote
        const char = /^'(?:\\(?:u\{[^}]*\}|x..|.)|[^\\'])'/u.exec(rest);
        if (char) blank(i + 1, i + char[0].length - 1);
        i += char?.[0].length ?? 1;
      } else i++;
    }
  }
  return { code: code.join(""), comments };
}

function readBlocks(code: string): { blocks: Block[]; testRanges: [number, number][] } {
  const blocks: Block[] = [];
  const testRanges: [number, number][] = [];
  let parent: Block | null = null;
  let itemStart = 0;
  for (let i = 0; i < code.length; i++) {
    if (code[i] === "{") {
      const block: Block = { header: code.slice(itemStart, i), headerStart: itemStart, open: i, close: code.length, parent };
      blocks.push(block);
      parent = block;
      itemStart = i + 1;
    } else if (code[i] === "}" || code[i] === ";") {
      const start = code[i] === "}" ? (parent?.headerStart ?? itemStart) : itemStart;
      const header = code[i] === "}" ? (parent?.header ?? "") : code.slice(itemStart, i);
      if (TEST_ATTRIBUTE.test(header)) testRanges.push([start, i]);
      if (code[i] === "}" && parent) {
        parent.close = i;
        parent = parent.parent;
      }
      itemStart = i + 1;
    }
  }
  return { blocks, testRanges };
}

function ownerOf(block: Block | null): FunctionOwner {
  if (!block) return "none";
  const header = block.header.replace(/#!?\[[^\]]*\]/g, "");
  if (TRAIT_MACRO.test(header) || /\btrait\s+\w+/.test(header)) return "trait";
  // `for<'a>` isn't the `for` of an implementation
  if (/\bimpl\b[\s\S]*\bfor\s+[^<\s]/.test(header)) return "trait-impl";
  return /\bimpl\b/.test(header) ? "impl" : "none";
}

export function readComments(source: string): RustComment[] {
  return readTokens(source).comments.map(({ line, type, content }) => ({ line, type, content }));
}

/** All functions that have a body */
export function readFunctions(source: string): RustFunction[] {
  const { code, comments } = readTokens(source);
  const { blocks, testRanges } = readBlocks(code);
  const functions: RustFunction[] = [];
  for (const block of blocks) {
    const match = /(?:^|[\s(])fn\s+(\w+)\s*[<(][\s\S]*$/.exec(block.header);
    if (!match) continue;
    const at = block.headerStart + match.index + match[0].indexOf("fn");
    functions.push({
      name: match[1]!,
      line: source.slice(0, at).split("\n").length,
      signature: code.slice(at, block.open).replace(/\s+/g, " ").trim(),
      body: withStrings(source, code, block.open + 1, block.close).trim(),
      comments: comments
        .filter((it) => it.offset >= block.headerStart && it.offset < block.close)
        .map((it) => it.content)
        .join("\n"),
      owner: ownerOf(block.parent),
      isForSome: /#\[cfg\(/.test(block.header),
      isTest: testRanges.some(([from, to]) => from <= at && at <= to),
    });
  }
  return functions;
}

/** How many lines with text belong to test code */
export function countTestLines(source: string): number {
  const { testRanges } = readBlocks(readTokens(source).code);
  // Ranges can be nested
  const lines = new Set<number>();
  for (const [from, to] of testRanges) {
    const first = source.slice(0, from).split("\n").length;
    source.slice(from, to + 1).split("\n").forEach((text, i) => text.trim() && lines.add(first + i));
  }
  return lines.size;
}

/** The macro calls outside of test code, with the text between their parentheses */
export function readMacroCalls(source: string): { macro: string; line: number; argument: string }[] {
  const { code } = readTokens(source);
  const { testRanges } = readBlocks(code);
  return [...code.matchAll(/\b(\w+)!\s*\(/g)]
    .filter(({ index }) => !testRanges.some(([from, to]) => from <= index && index <= to))
    .map((match) => {
      const start = match.index + match[0].length;
      let end = start;
      for (let depth = 1; end < code.length; end++) {
        if (code[end] === "(") depth++;
        if (code[end] === ")" && --depth === 0) break;
      }
      return {
        macro: match[1]!,
        line: source.slice(0, match.index).split("\n").length,
        argument: source.slice(start, end).trim(),
      };
    });
}

/** The code of a range with the content of its strings, but without comments */
function withStrings(source: string, code: string, from: number, to: number): string {
  let text = "";
  let inString = false;
  for (let i = from; i < to; i++) {
    text += inString ? source[i] : code[i];
    if (code[i] === '"') inString = !inString;
  }
  return text;
}

export interface ModuleFile {
  name: string;
  /** From `#[path = "..."]` */
  path?: string;
  isTest: boolean;
}

/** The modules that are in files of their own: `mod name;` */
export function readModuleFiles(source: string): ModuleFile[] {
  const { code } = readTokens(source);
  return [...code.matchAll(/((?:#\[[^\]]*\]\s*)*)(?:\bpub(?:\([^)]*\))?\s+)?\bmod\s+(?:r#)?(\w+)\s*;/g)].map((it) => ({
    name: it[2]!,
    path: /#\[\s*path\s*=\s*"([^"]+)"/.exec(source.slice(it.index, it.index + it[1]!.length))?.[1],
    isTest: TEST_ATTRIBUTE.test(it[1]!),
  }));
}

/** The names of the functions that are used as a value, like `Goat::set_horns` in a table */
export function readFunctionValues(source: string): string[] {
  const { code } = readTokens(source);
  return [...code.replace(/\buse\s[^;]*;/g, "").matchAll(/\b[A-Z]\w*::([a-z_]\w*)\b(?!\s*[(<:!])/g)].map((it) => it[1]!);
}
