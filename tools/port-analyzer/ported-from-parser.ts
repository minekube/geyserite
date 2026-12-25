/**
 * Shared "Ported from:" header parsing utilities
 * 
 * Parses Rust file headers to find Java file references like:
 * - Single-line: //! Ported from: org/foo/Bar.java
 * - Multi-line with bullets:
 *   //! Ported from:
 *   //! - org/foo/Bar.java
 *   //! - org/foo/Baz.java
 * - Comma list:
 *   //! Ported from: org/foo/Bar.java,
 *   //!              org/foo/Baz.java
 * - GitHub URLs: //! Ported from: https://github.com/.../Foo.java
 */

import { basename } from "path";

/** The part of a path before the package. Packages can have a `java` directory, too. */
const SOURCE_ROOT = /^.*?\bsrc\/(?:main|test)\/java\//;

/**
 * Normalize a Java reference from a "Ported from:" header
 * Handles: paths, dots, GitHub URLs
 */
export function normalizeJavaRef(ref: string): string {
  let javaRef = ref.trim().replace(/^`+|`+$/g, "");
  
  // Extract from GitHub URLs
  const githubMatch = javaRef.match(/github\.com\/[^/]+\/[^/]+\/[^/]+\/[^/]+\/(.+\.java)/);
  if (githubMatch) {
    javaRef = githubMatch[1]!;
  }
  
  // The path starts at the package, not at the root of the repository
  javaRef = javaRef.replace(SOURCE_ROOT, "").replace(/\.java$/, "");

  // A class name with its package: org.geysermc.geyser.GeyserImpl
  if (!javaRef.includes("/")) javaRef = javaRef.replace(/\.(?=[a-zA-Z])/g, "/");

  // Outer.Inner is in the file of Outer
  const directory = javaRef.slice(0, javaRef.lastIndexOf("/") + 1);
  return `${directory}${javaRef.slice(directory.length).split(".")[0]}.java`;
}

/**
 * Extract all Java file references from "Ported from:" headers in file content
 * 
 * Scans entire file since Ported from headers can appear on individual structs/types,
 * not just at the module level.
 * 
 * @param content - The Rust file content to parse
 * @returns Array of normalized Java file paths
 */
export function extractPortedFromHeaders(content: string): string[] {
  const refs: string[] = [];
  const lines = content.split("\n");
  let inPortedFromBlock = false;
  let inCommaList = false;
  
  for (const line of lines) {
    if (inCommaList) {
      const next = line.match(/^\s*\/\/[!/]\s*([\w.$/-]+\.java)(,?)/);
      if (next) refs.push(normalizeJavaRef(next[1]!));
      inCommaList = next?.[2] === ",";
      if (next) continue;
    }

    // Match single-line format with .java file
    const singleLineMatch = line.match(/[Pp]orted\s+from:\s*([^\s]+\.java)/);
    if (singleLineMatch) {
      refs.push(normalizeJavaRef(singleLineMatch[1]!));
      inPortedFromBlock = false;
      inCommaList = line.trimEnd().endsWith(",");
      continue;
    }
    
    // Match GitHub URL format on same line
    const githubMatch = line.match(/[Pp]orted\s+from:.*?(https?:\/\/[^\s]+\.java)/);
    if (githubMatch) {
      refs.push(normalizeJavaRef(githubMatch[1]!));
      inPortedFromBlock = false;
      continue;
    }
    
    // Check if this starts a multi-line "Ported from:" block
    if (/[Pp]orted\s+from:\s*$/.test(line)) {
      inPortedFromBlock = true;
      continue;
    }
    
    // Match bullet list items after "Ported from:"
    // //! - org/foo/Bar.java
    // //! * org/foo/Baz.java
    if (inPortedFromBlock) {
      const bulletMatch = line.match(/\/\/[!*/]?\s*[-*]\s*`?([\w.$/-]+)/);
      // The list can go on with text
      if (bulletMatch && /\/[\w.]+$|\.java$|^\w+(?:\.\w+){3,}$/.test(bulletMatch[1]!)) {
        refs.push(normalizeJavaRef(bulletMatch[1]!));
      } else if (!line.trim().startsWith("//")) {
        // End of comment block
        inPortedFromBlock = false;
      }
    }
  }
  
  return refs;
}

/**
 * Build a Set of all Java refs (full paths + filenames) for quick lookup
 * Useful for checking if an external dep is ported
 */
export function buildJavaRefSet(refs: string[]): Set<string> {
  const refSet = new Set<string>();
  
  for (const ref of refs) {
    // Add full path
    refSet.add(ref);
    // Add without org/ prefix
    refSet.add(ref.replace(/^org\//, ""));
    // Add just filename
    refSet.add(basename(ref, ".java") + ".java");
    // Add just class name
    refSet.add(basename(ref, ".java"));
  }
  
  return refSet;
}

export interface UnknownJavaRef {
  file: string;
  javaPath: string;
  /** The file is only in the history of an upstream: it was removed or is newer than the pin */
  inHistory: boolean;
}

/** Cloudburst's math library generates its files, `Vector3_E_.template` is `Vector3f` and `Vector3d` */
function generatedFiles(path: string): string[] {
  const template = /src\/main\/template\/(float|integer|boolean)\/(.+)\.template$/.exec(path);
  if (!template) return [path];
  const suffixes = { float: ["f", "d"], integer: ["i", "l"], boolean: ["b"] }[template[1] as "float" | "integer" | "boolean"];
  return suffixes.map((it) => `src/main/java/${template[2]!.replace("_E_", it)}.java`);
}

/** The Java files of all upstream submodules, by their path from the package on */
export class JavaFiles {
  private readonly byName = new Map<string, Set<string>>();

  constructor(paths: Iterable<string>) {
    for (const path of [...paths].flatMap(generatedFiles)) {
      const javaPath = path.replace(SOURCE_ROOT, "");
      const name = basename(javaPath);
      if (!this.byName.has(name)) this.byName.set(name, new Set());
      this.byName.get(name)!.add(javaPath);
    }
  }

  /** The full path, also for a header that only has the end of it, if just one file fits */
  resolve(ref: string): string | null {
    const candidates = this.byName.get(basename(ref));
    if (candidates?.has(ref)) return ref;
    const ending = [...(candidates ?? [])].filter((it) => it.endsWith(`/${ref}`));
    return ending.length === 1 ? ending[0]! : null;
  }
}
