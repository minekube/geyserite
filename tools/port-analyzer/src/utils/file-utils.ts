/**
 * File system utilities for the port-analyzer
 */

import { readdir, readFile } from "fs/promises";
import { join, extname } from "path";

/**
 * Recursively walk a directory and yield files matching the extension
 */
export async function* walkDir(dir: string, ext = ".rs"): AsyncGenerator<string> {
  try {
    const entries = await readdir(dir, { withFileTypes: true });

    for (const entry of entries) {
      const fullPath = join(dir, entry.name);

      // Skip target directory and hidden directories
      if (entry.name === "target" || entry.name.startsWith(".")) {
        continue;
      }

      if (entry.isDirectory()) {
        yield* walkDir(fullPath, ext);
      } else if (entry.isFile() && extname(entry.name) === ext) {
        yield fullPath;
      }
    }
  } catch {
    // Directory doesn't exist, skip
  }
}

/**
 * Read a file and return its content
 */
export async function readFileContent(path: string): Promise<string> {
  return await readFile(path, "utf-8");
}

/**
 * Check if a file exists
 */
export async function fileExists(path: string): Promise<boolean> {
  try {
    await readFile(path);
    return true;
  } catch {
    return false;
  }
}

/**
 * Count lines in content, optionally filtering
 */
export function countLines(content: string, filter?: (line: string) => boolean): number {
  const lines = content.split("\n");
  if (filter) {
    return lines.filter(filter).length;
  }
  return lines.length;
}

/**
 * Check if content is inside a test module
 */
export function isInTestModule(content: string, lineIndex: number): boolean {
  const lines = content.split("\n");
  let testModuleDepth = 0;

  for (let i = 0; i <= lineIndex && i < lines.length; i++) {
    const line = lines[i];

    if (line.includes("#[cfg(test)]")) {
      testModuleDepth++;
    }

    // Simple brace tracking for test module scope
    if (testModuleDepth > 0 && line.match(/^}\s*$/)) {
      testModuleDepth--;
    }
  }

  return testModuleDepth > 0;
}

/**
 * Count tests in a Rust file
 */
export function countTests(content: string): number {
  const testMatches = content.match(/#\[test\]/g);
  return testMatches ? testMatches.length : 0;
}

/**
 * Split content into implementation and test sections
 */
export function splitImplAndTests(content: string): { impl: string; tests: string } {
  const lines = content.split("\n");
  const implLines: string[] = [];
  const testLines: string[] = [];

  let inTestModule = false;
  let braceDepth = 0;
  let testModuleStarted = false;

  for (const line of lines) {
    if (line.includes("#[cfg(test)]")) {
      inTestModule = true;
      testModuleStarted = false;
    }

    if (inTestModule) {
      testLines.push(line);

      // Track brace depth to know when test module ends
      if (line.includes("{")) {
        braceDepth += (line.match(/\{/g) || []).length;
        testModuleStarted = true;
      }
      if (line.includes("}")) {
        braceDepth -= (line.match(/\}/g) || []).length;
      }

      // End of test module
      if (testModuleStarted && braceDepth === 0) {
        inTestModule = false;
        testModuleStarted = false;
      }
    } else {
      implLines.push(line);
    }
  }

  return {
    impl: implLines.join("\n"),
    tests: testLines.join("\n"),
  };
}
