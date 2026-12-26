/**
 * Checks that every file with behavior says which Java files it is ported from
 *
 * A file without a Java counterpart has to say so and why: `//! No Java counterpart: <reason>`.
 * Files and crates that only exist for tests don't have behavior that could be ported.
 */

import { basename, dirname, join, relative } from "path";
import type { MissingHeader } from "../types.js";
import { type ModuleFile, readFunctions, readModuleFiles } from "../utils/rust-parser.js";

const JAVA_ORIGIN = /ported\s+from:/i;
/** Copies of Rust libraries. They have no Java source that a stub could be compared with. */
export const RUST_FORKS = ["crates/bedrock/nbtx/", "crates/rak-rs/", "crates/sctp-proto/"];
/** Tools of this repository: they capture and compare packets, play the client in tests, or write codecs */
const OWN_TOOLS = ["crates/geyserite-debug/", "crates/geyserite-test-harness/", "crates/bedrock-protocol-macros/"];
const RUST_ONLY = /^\s*\/\/!\s*No Java counterpart:\s*(\S.*)$/;

/** Why a file has no Java counterpart, if it says so */
export function findRustOnlyReason(content: string): string | null {
  const lines = content.split("\n");
  const at = lines.findIndex((line) => RUST_ONLY.test(line));
  if (at < 0) return null;
  let reason = RUST_ONLY.exec(lines[at]!)![1]!.trim();
  // The reason goes on until the paragraph ends
  for (const line of lines.slice(at + 1)) {
    const next = /^\s*\/\/!\s*(\S.*)$/.exec(line);
    if (!next) break;
    reason += ` ${next[1]!.trim()}`;
  }
  return reason;
}

const isModuleRoot = (file: string) =>
  ["mod.rs", "lib.rs", "main.rs", "build.rs"].includes(basename(file)) || /\/(?:bin|tests|benches|examples)\/[^/]+$/.test(file);

/** The path of a declared module without the ending: the module is `path.rs` or `path/mod.rs` */
function modulePath(declaredIn: string, { name, path }: ModuleFile): string {
  if (path) return join(dirname(declaredIn), path).replace(/\.rs$/, "").replace(/\/mod$/, "");
  return join(isModuleRoot(declaredIn) ? dirname(declaredIn) : declaredIn.slice(0, -".rs".length), name);
}

/** The files that are only compiled for tests: `#[cfg(test)] mod x;`, tests, benches, examples and build.rs */
export function findTestFiles(sources: Map<string, string>): Set<string> {
  const tests = new Set<string>();
  const roots: string[] = [];
  for (const [file, content] of sources) {
    roots.push(...readModuleFiles(content).filter((it) => it.isTest).map((it) => modulePath(file, it)));
  }
  for (const file of sources.keys()) {
    const inTestModule = roots.some((root) => file === `${root}.rs` || file.startsWith(`${root}/`));
    if (inTestModule || /\/(?:tests|benches|examples)\/|\/build\.rs$/.test(file)) tests.add(file);
  }
  return tests;
}

/** The files in `src` that no module declares, so the compiler never sees them */
export function findOrphanFiles(sources: Map<string, string>): string[] {
  const compiled = new Set<string>();
  const queue = [...sources.keys()].filter((it) => /\/src\/(?:lib|main)\.rs$|\/src\/bin\/[^/]+\.rs$/.test(it));
  for (let file = queue.pop(); file; file = queue.pop()) {
    if (compiled.has(file)) continue;
    compiled.add(file);
    const content = sources.get(file)!;
    const modules = readModuleFiles(content).map((it) => modulePath(file, it));
    const included = [...content.matchAll(/\binclude!\(\s*"([^"]+\.rs)"/g)].map((it) => join(dirname(file), it[1]!));
    const candidates = [...modules.flatMap((it) => [`${it}.rs`, `${it}/mod.rs`]), ...included];
    queue.push(...candidates.filter((it) => sources.has(it)));
  }
  return [...sources.keys()].filter((it) => it.includes("/src/") && !compiled.has(it));
}

export function checkForPortedHeader(
  content: string,
  filePath: string,
  geyseritePath: string
): MissingHeader | null {
  const file = relative(geyseritePath, filePath);
  if ([...RUST_FORKS, ...OWN_TOOLS].some((it) => file.startsWith(it))) return null;
  // Files with many small classes name the origin at each of them
  if (JAVA_ORIGIN.test(content) || findRustOnlyReason(content)) return null;
  // Most of these only list their modules
  if (["mod.rs", "lib.rs"].includes(basename(file)) && readFunctions(content).every((it) => it.isTest)) return null;
  return { file: filePath, reason: "Neither 'Ported from:' nor 'No Java counterpart:' in the file" };
}
