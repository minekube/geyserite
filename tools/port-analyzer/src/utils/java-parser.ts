/**
 * Java code parsing utilities for the port-analyzer
 */

import { UPSTREAM_MAPPINGS, EXCLUDED_IMPORT_PATTERNS } from "../config.js";
import type { ExternalDep } from "../types.js";

/**
 * Extract import statements from Java source content
 *
 * @param content - Java source file content
 * @returns Array of fully qualified class names
 */
export function extractJavaImports(content: string): string[] {
  const imports: string[] = [];
  const importRegex = /^import\s+(static\s+)?([a-zA-Z_][a-zA-Z0-9_.]*(?:\.\*)?);\s*$/gm;

  let match;
  while ((match = importRegex.exec(content)) !== null) {
    const importPath = match[2];

    // Skip excluded platform patterns
    const isExcluded = EXCLUDED_IMPORT_PATTERNS.some((p) => p.test(importPath));
    if (isExcluded) {
      continue;
    }

    imports.push(importPath);
  }

  return imports;
}

/**
 * Convert a Java import to a file path within Geyser
 *
 * @param importPath - Fully qualified class name (e.g., "org.geysermc.geyser.session.GeyserSession")
 * @returns File path relative to Geyser root (e.g., "core/src/main/java/org/geysermc/geyser/session/GeyserSession.java")
 */
export function javaImportToGeyserPath(importPath: string): string | null {
  // Only handle Geyser imports
  if (!importPath.startsWith("org.geysermc.geyser")) {
    return null;
  }

  // Handle wildcard imports
  if (importPath.endsWith(".*")) {
    return null; // Can't resolve wildcards to specific files
  }

  // Convert dots to slashes and add .java extension
  const relativePath = importPath.replace(/\./g, "/") + ".java";

  // Determine which source root (core, api, bootstrap, etc.)
  if (importPath.startsWith("org.geysermc.geyser.api")) {
    return `api/src/main/java/${relativePath}`;
  } else if (importPath.includes(".platform.standalone")) {
    return `bootstrap/standalone/src/main/java/${relativePath}`;
  } else {
    return `core/src/main/java/${relativePath}`;
  }
}

/**
 * Check if an import is for an external upstream dependency
 */
export function isExternalImport(importPath: string): boolean {
  return UPSTREAM_MAPPINGS.some((m) => importPath.startsWith(m.packagePrefix));
}

/**
 * Convert an external import to an ExternalDep object
 *
 * @param importPath - Fully qualified class name
 * @returns ExternalDep info or null if not an external import
 */
export function externalImportToUpstreamPath(importPath: string): ExternalDep | null {
  for (const mapping of UPSTREAM_MAPPINGS) {
    if (importPath.startsWith(mapping.packagePrefix)) {
      // Handle wildcard imports
      if (importPath.endsWith(".*")) {
        return null;
      }

      // Convert package to path
      const relativePath = importPath.replace(/\./g, "/") + ".java";
      const fullPath = mapping.srcPath
        ? `${mapping.srcPath}/${relativePath}`
        : relativePath;

      return {
        javaPath: fullPath,
        upstream: mapping.upstream,
        rustCrate: mapping.rustCrate,
        ported: false, // Will be determined later
      };
    }
  }

  return null;
}

/**
 * Extract the class name from a fully qualified import
 */
export function getClassName(importPath: string): string {
  const parts = importPath.split(".");
  return parts[parts.length - 1];
}

/**
 * Extract the package name from a fully qualified import
 */
export function getPackageName(importPath: string): string {
  const lastDot = importPath.lastIndexOf(".");
  return lastDot > 0 ? importPath.substring(0, lastDot) : "";
}

/**
 * Check if a Java file path is in the standalone bootstrap
 */
export function isStandaloneFile(javaPath: string): boolean {
  return javaPath.includes("bootstrap/standalone/");
}

/**
 * Check if a Java file path is in the core module
 */
export function isCoreFile(javaPath: string): boolean {
  return javaPath.includes("core/src/main/java/");
}

/**
 * Check if a Java file path is in the API module
 */
export function isApiFile(javaPath: string): boolean {
  return javaPath.includes("api/src/main/java/");
}

/**
 * Normalize a Java path for comparison
 * Removes leading core/api/bootstrap prefixes
 */
export function normalizeJavaPath(javaPath: string): string {
  return javaPath
    .replace(/^core\/src\/main\/java\//, "")
    .replace(/^api\/src\/main\/java\//, "")
    .replace(/^bootstrap\/standalone\/src\/main\/java\//, "");
}
