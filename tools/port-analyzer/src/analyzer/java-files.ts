/**
 * Finds the Java files of Geyser that belong to Standalone
 *
 * Every file counts unless `OUT_OF_SCOPE` leaves it out for a reason. Following imports is not
 * enough: Java needs none for classes of the same package, and Geyser finds many by annotation.
 */

import { join } from "path";
import { OUT_OF_SCOPE } from "../config.js";

export interface JavaFilesInScope {
  /** Path from the root of the repository -> full path */
  files: Map<string, string>;
  /** Reason -> how many files it leaves out */
  leftOut: Map<string, number>;
}

export async function findJavaFiles(geyserPath: string): Promise<JavaFilesInScope> {
  const files = new Map<string, string>();
  const leftOut = new Map<string, number>();
  for (const path of (await Array.fromAsync(new Bun.Glob("**/src/main/{java,java-templates}/**/*.java").scan(geyserPath))).sort()) {
    const reason = OUT_OF_SCOPE.find(({ pattern }) => pattern.test(path))?.reason;
    if (reason) leftOut.set(reason, (leftOut.get(reason) ?? 0) + 1);
    else files.set(path, join(geyserPath, path));
  }
  if (files.size === 0) throw new Error(`No Java files of Geyser in ${geyserPath}, is the submodule there?`);
  return { files, leftOut };
}
