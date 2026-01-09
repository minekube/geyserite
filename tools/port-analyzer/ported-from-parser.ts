/**
 * Shared "Ported from:" header parsing utilities
 * 
 * Parses Rust file headers to find Java file references like:
 * - Single-line: //! Ported from: org/foo/Bar.java
 * - Multi-line with bullets:
 *   //! Ported from:
 *   //! - org/foo/Bar.java
 *   //! - org/foo/Baz.java
 * - GitHub URLs: //! Ported from: https://github.com/.../Foo.java
 */

import { basename } from "path";

/**
 * Normalize a Java reference from a "Ported from:" header
 * Handles: paths, dots, GitHub URLs
 */
export function normalizeJavaRef(ref: string): string {
  let javaRef = ref.trim();
  
  // Extract from GitHub URLs
  const githubMatch = javaRef.match(/github\.com\/[^/]+\/[^/]+\/[^/]+\/[^/]+\/(.+\.java)/);
  if (githubMatch) {
    javaRef = githubMatch[1];
  }
  
  // Normalize: convert dots to slashes if needed
  if (javaRef.includes(".") && !javaRef.endsWith(".java")) {
    javaRef = javaRef.replace(/\./g, "/") + ".java";
  }
  
  // Ensure it ends with .java
  if (!javaRef.endsWith(".java")) {
    javaRef = javaRef + ".java";
  }
  
  return javaRef;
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
  
  for (const line of lines) {
    // Match single-line format with .java file
    const singleLineMatch = line.match(/[Pp]orted\s+from:\s*([^\s]+\.java)/);
    if (singleLineMatch) {
      refs.push(normalizeJavaRef(singleLineMatch[1]));
      inPortedFromBlock = false;
      continue;
    }
    
    // Match GitHub URL format on same line
    const githubMatch = line.match(/[Pp]orted\s+from:.*?(https?:\/\/[^\s]+\.java)/);
    if (githubMatch) {
      refs.push(normalizeJavaRef(githubMatch[1]));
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
      const bulletMatch = line.match(/\/\/[!*]?\s*[-*]\s*([^\s]+)/);
      if (bulletMatch) {
        refs.push(normalizeJavaRef(bulletMatch[1]));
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
