/**
 * Translator comparison between Java and Rust
 */

import { join, basename } from "path";
import type { TranslatorStatus } from "../types.js";
import { walkDir } from "../utils/file-utils.js";

// Common acronyms that should stay uppercase when converting snake_case to PascalCase
const ACRONYMS = new Set([
  "db",
  "id",
  "uuid",
  "http",
  "https",
  "url",
  "api",
  "nbt",
  "pos",
  "xp",
]);

/**
 * Convert snake_case to PascalCase
 */
export function snakeToPascal(str: string): string {
  return str
    .split("_")
    .map((word) => {
      const lower = word.toLowerCase();
      // Handle known acronyms - keep them uppercase
      if (ACRONYMS.has(lower)) {
        return word.toUpperCase();
      }
      return word.charAt(0).toUpperCase() + word.slice(1);
    })
    .join("");
}

/**
 * Convert PascalCase to snake_case
 */
export function pascalToSnake(str: string): string {
  return str
    .replace(/([A-Z])/g, "_$1")
    .toLowerCase()
    .replace(/^_/, "");
}

/**
 * Find all Java translators in Geyser
 */
export async function findJavaTranslators(
  geyserPath: string
): Promise<Map<string, string>> {
  const translators = new Map<string, string>();

  const javaDirs = [
    join(
      geyserPath,
      "core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock"
    ),
    join(
      geyserPath,
      "core/src/main/java/org/geysermc/geyser/translator/protocol/java"
    ),
  ];

  for (const dir of javaDirs) {
    for await (const filePath of walkDir(dir, ".java")) {
      const name = basename(filePath, ".java");
      // Only include actual translator classes
      if (name.includes("Translator") && !name.includes("$")) {
        translators.set(name, filePath);
      }
    }
  }

  return translators;
}

/**
 * Find all Rust translators in Geyserite
 */
export async function findRustTranslators(
  geyseritePath: string
): Promise<Map<string, string>> {
  const translators = new Map<string, string>();

  const rustDirs = [
    {
      path: join(
        geyseritePath,
        "crates/geyserite-core/src/translator/protocol/bedrock"
      ),
      type: "bedrock",
    },
    {
      path: join(
        geyseritePath,
        "crates/geyserite-core/src/translator/protocol/java"
      ),
      type: "java",
    },
  ];

  for (const { path: dir, type } of rustDirs) {
    for await (const filePath of walkDir(dir, ".rs")) {
      const name = basename(filePath, ".rs");
      // Skip mod.rs
      if (name === "mod") continue;

      // Convert snake_case to PascalCase
      const pascalName = snakeToPascal(name);

      // Store with the full Java-style name for matching
      const prefix = type === "java" ? "Java" : "Bedrock";
      const fullName = `${prefix}${pascalName}Translator`;

      translators.set(fullName, filePath);
      // Also store variations for matching
      translators.set(`${pascalName}Translator`, filePath);
      translators.set(pascalName, filePath);
      translators.set(name, filePath);
    }
  }

  return translators;
}

/**
 * Compare Java and Rust translators
 */
export async function compareTranslators(
  geyserPath: string,
  geyseritePath: string
): Promise<TranslatorStatus[]> {
  const javaTranslators = await findJavaTranslators(geyserPath);
  const rustTranslators = await findRustTranslators(geyseritePath);

  const statuses: TranslatorStatus[] = [];

  for (const [javaName, javaPath] of javaTranslators) {
    let rustPath: string | null = null;
    let rustName: string | null = null;

    // Try exact match first
    if (rustTranslators.has(javaName)) {
      rustPath = rustTranslators.get(javaName)!;
      rustName = basename(rustPath, ".rs");
    } else {
      // Extract core name by removing Java/Bedrock prefix and Translator suffix
      const coreName = javaName
        .replace(/^(Java|Bedrock)/, "")
        .replace(/Translator$/, "");

      // Try snake_case version
      const snakeName = pascalToSnake(coreName);
      if (rustTranslators.has(snakeName)) {
        rustPath = rustTranslators.get(snakeName)!;
        rustName = snakeName;
      } else if (rustTranslators.has(coreName)) {
        rustPath = rustTranslators.get(coreName)!;
        rustName = coreName;
      }
    }

    statuses.push({
      javaName,
      javaPath,
      rustName,
      rustPath,
      ported: rustPath !== null,
    });
  }

  return statuses;
}

/**
 * Calculate translator statistics
 */
export function calculateTranslatorStats(statuses: TranslatorStatus[]): {
  total: number;
  ported: number;
  missing: number;
} {
  const ported = statuses.filter((s) => s.ported).length;
  return {
    total: statuses.length,
    ported,
    missing: statuses.length - ported,
  };
}
