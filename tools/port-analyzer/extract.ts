#!/usr/bin/env bun

import { readdir, readFile, writeFile, mkdir } from "fs/promises";
import { join, relative, resolve, extname, basename } from "path";
import { generateStatsSVG, SVG_FILENAME, uploadToGist } from "./generate-svg.ts";
import { extractPortedFromHeaders, buildJavaRefSet, JavaFiles, type UnknownJavaRef } from "./ported-from-parser.ts";

import { classifyComment, extractComments } from "./src/scanner/comment-scanner.js";
import { findMacroCalls } from "./src/scanner/macro-scanner.js";
import { findUnderscoreArgs } from "./src/scanner/underscore-scanner.js";
import { findStubFunctions, calculateStubStats } from "./src/scanner/stub-scanner.js";
import { findRustOnlyReason, checkForPortedHeader, findOrphanFiles, findTestFiles, RUST_FORKS } from "./src/analyzer/header-checker.js";
import { countTestLines, readFunctionValues } from "./src/utils/rust-parser.js";
import { EXCLUDED_IMPORT_PATTERNS, NOT_PORTED, STANDALONE_ENTRY_POINTS } from "./src/config.js";
import type {
  ActionableComment, CommentEntry, JavaFileCoverage, MacroCall, MissingHeader, StubFunction, StubStats, TranslatorStatus,
} from "./src/types.js";

// =============================================================================
// Types
// =============================================================================

// External dependency info for a single upstream import
interface ExternalDep {
  javaPath: string;      // Full path within the upstream submodule
  upstream: string;      // Which upstream (e.g., "CloudburstMC/Protocol")
  rustCrate: string;     // Target Rust crate (e.g., "bedrock-protocol-rs")
  ported: boolean;       // Whether this specific file is ported
}

interface JavaDependency {
  javaFile: string;
  javaPath: string;
  ported: boolean;
  imports: string[];           // Internal Geyser files this depends on
  externalImports: ExternalDep[]; // External upstream files this depends on
  importedBy: string[];        // Files that depend on this
  unportedDeps: string[];      // Unported internal dependencies blocking this
  unportedExternalDeps: ExternalDep[]; // Unported external dependencies blocking this
  notPortedReason: string | null; // Why the file stays without a port
  readyToPort: boolean;        // True if ALL dependencies (internal + external) are ported
  priority: number;            // Higher = more files depend on this
}

interface ExtractionStats {
  filesScanned: number;
  filesWithComments: number;
  totalComments: number;
  lineComments: number;
  blockComments: number;
  docComments: number;
  locTotal: number;
  locImpl: number;    // Implementation LOC (excludes test code)
  locTests: number;   // Test LOC only
  tests: number;
}

interface ActionableStats {
  total: number;
  todos: number;
  skips: number;
  placeholders: number;
  incomplete: number;
  underscoreArgs: number;
  highSeverity: number;
  mediumSeverity: number;
  lowSeverity: number;
}

interface PortingStats {
  missingHeaders: number;
  macroCallsTotal: number;
  unimplementedMacros: number;
  todoMacros: number;
  panicMacros: number;
  javaTranslators: number;
  portedTranslators: number;
  missingTranslators: number;
  javaFilesTotal: number;
  javaFilesPorted: number;
  javaFilesMissing: number;
}

// =============================================================================
// CLI Arguments
// =============================================================================

function parseArgs(): {
  targetDir: string;
  outputDir: string;
  geyserPath: string;
  verbose: boolean;
  isCustomTarget: boolean;
  checkMode: boolean;
  uploadGist: boolean;
} {
  const args = process.argv.slice(2);
  
  let targetDir: string | null = null;
  let outputDir: string | null = null;
  let geyserDir: string | null = null;
  let verbose = false;
  let checkMode = false;
  let uploadGist = false;
  
  for (let i = 0; i < args.length; i++) {
    const arg = args[i]!;
    
    if (arg === "--verbose" || arg === "-v") {
      verbose = true;
    } else if (arg === "--check" || arg === "-c") {
      checkMode = true;
    } else if (arg === "--upload-gist" || arg === "-u") {
      uploadGist = true;
    } else if (arg === "--target" || arg === "-t") {
      targetDir = args[++i] ?? null;
    } else if (arg === "--output" || arg === "-o") {
      outputDir = args[++i] ?? null;
    } else if (arg === "--geyser" || arg === "-g") {
      geyserDir = args[++i] ?? null;
    } else if (arg === "--help" || arg === "-h") {
      console.log(`
Usage: bun run extract.ts [options]

Options:
  -t, --target <dir>   Directory to analyze (default: ../../geyserite)
  -o, --output <dir>   Output directory (default: ./output, or /tmp/comment-extract-XXX if custom target)
  -g, --geyser <dir>   Geyser sources to compare with (default: the upstream submodule), such as an extracted
                       newer revision during a sync
  -c, --check          Check mode: exit with code 1 if incomplete work remains (for CI)
  -u, --upload-gist    Upload SVG progress badge to GitHub Gist (requires gh CLI)
  -v, --verbose        Show each file being scanned
  -h, --help           Show this help

Examples:
  bun run extract.ts                              # Analyze geyserite, output to ./output
  bun run extract.ts --check                      # CI mode: fail if port incomplete
  bun run extract.ts --upload-gist                # Generate reports and upload SVG to gist
  bun run extract.ts -t ../other-project          # Analyze other project, output to /tmp/...
  bun run extract.ts -t ../project -o ./my-output # Custom target and output
`);
      process.exit(0);
    } else if (!arg.startsWith("-") && !targetDir) {
      // Positional argument as target
      targetDir = arg;
    }
  }
  
  const isCustomTarget = targetDir !== null;
  
  // Default paths (relative to tools/port-analyzer inside geyserite)
  const defaultTarget = join(import.meta.dir, "../..");  // geyserite root
  const defaultGeyser = join(import.meta.dir, "../../upstream/GeyserMC/Geyser");  // upstream submodule
  const defaultOutput = join(import.meta.dir, "output");
  
  // Resolve target
  const resolvedTarget = targetDir 
    ? (targetDir.startsWith("/") ? targetDir : join(process.cwd(), targetDir))
    : defaultTarget;
  
  // Resolve output - use temp dir if custom target without explicit output
  let resolvedOutput: string;
  if (outputDir) {
    resolvedOutput = outputDir.startsWith("/") ? outputDir : join(process.cwd(), outputDir);
  } else if (isCustomTarget) {
    // Generate unique temp directory
    const timestamp = Date.now();
    const random = Math.random().toString(36).substring(2, 8);
    resolvedOutput = `/tmp/comment-extract-${timestamp}-${random}`;
  } else {
    resolvedOutput = defaultOutput;
  }
  
  return {
    targetDir: resolvedTarget,
    outputDir: resolvedOutput,
    geyserPath: geyserDir ? resolve(geyserDir) : defaultGeyser,
    verbose,
    isCustomTarget,
    checkMode,
    uploadGist,
  };
}

const CONFIG = parseArgs();

// =============================================================================
// Paths (from CLI or defaults)
// =============================================================================

const GEYSERITE_PATH = CONFIG.targetDir;
const GEYSER_PATH = CONFIG.geyserPath;
const OUTPUT_DIR = CONFIG.outputDir;

const VERBOSE = CONFIG.verbose;

// =============================================================================
// Standalone Dependency Tracer
// =============================================================================
// Only analyze Java files reachable from the standalone CLI entry point
// This excludes platform-specific code (Spigot, BungeeCord, Velocity, etc.)
// and GUI code (standalone GUI is not ported, only CLI)

// =============================================================================
// External Upstream Dependencies
// =============================================================================
// Map external package prefixes to their upstream submodule paths and Rust crate locations

interface UpstreamMapping {
  packagePrefix: string;           // Java package prefix (e.g., "org.cloudburstmc.protocol")
  submodulePath: string;           // Path in upstream/ directory
  sourceRoots: string[];           // Java source roots within the submodule
  rustCratePath: string;           // Corresponding Rust crate path
  rustSourceRoot: string;          // Rust source root within the crate
}

const UPSTREAM_MAPPINGS: UpstreamMapping[] = [
  {
    packagePrefix: "org.cloudburstmc.protocol",
    submodulePath: "upstream/CloudburstMC/Protocol",
    sourceRoots: [
      "bedrock-codec/src/main/java",
      "bedrock-connection/src/main/java",
      "common/src/main/java",
    ],
    rustCratePath: "crates/bedrock-protocol-rs",
    rustSourceRoot: "src",
  },
  {
    packagePrefix: "org.cloudburstmc.math",
    submodulePath: "upstream/CloudburstMC/math",
    sourceRoots: [
      "api/src/main/java",
      "immutable/src/main/java",
    ],
    rustCratePath: "crates/bedrock-protocol-rs",
    rustSourceRoot: "src/types",
  },
  {
    packagePrefix: "org.cloudburstmc.nbt",
    submodulePath: "upstream/CloudburstMC/Protocol", // NBT in common
    sourceRoots: ["common/src/main/java"],
    rustCratePath: "crates/bedrock/nbtx",
    rustSourceRoot: "src",
  },
  {
    packagePrefix: "org.geysermc.mcprotocollib",
    submodulePath: "upstream/GeyserMC/MCProtocolLib",
    sourceRoots: ["protocol/src/main/java"],
    rustCratePath: "crates/geyserite-protocol-java",
    rustSourceRoot: "src",
  },
  {
    packagePrefix: "net.raphimc.minecraftauth",
    submodulePath: "upstream/RaphiMC/MinecraftAuth",
    sourceRoots: ["src/main/java"],
    rustCratePath: "crates/geyserite-core",
    rustSourceRoot: "src/auth",
  },
  {
    packagePrefix: "net.kyori.adventure",
    submodulePath: "upstream/KyoriPowered/adventure",
    sourceRoots: [
      "api/src/main/java",
      "key/src/main/java",
      "text-serializer-gson/src/main/java",
      "text-serializer-legacy/src/main/java",
      "text-serializer-plain/src/main/java",
      "text-serializer-json/src/main/java",
      "nbt/src/main/java",
    ],
    rustCratePath: "crates/geyserite-core",
    rustSourceRoot: "src/text",
  },
  {
    packagePrefix: "com.nukkitx.network.raknet",
    submodulePath: "upstream/CloudburstMC/Network",
    sourceRoots: [
      "raknet/src/main/java",
      "common/src/main/java",
    ],
    rustCratePath: "crates/bedrock-protocol-rs",
    rustSourceRoot: "src/network",
  },
];

// Convert external import to upstream file path (returns null if not an upstream we track)
function externalImportToUpstreamPath(importStr: string): { javaPath: string; mapping: UpstreamMapping } | null {
  const match = importStr.match(/^import\s+(?:static\s+)?([^;]+);/);
  if (!match) return null;
  
  let className = match[1]!.trim();
  
  // Handle static imports - get class part only
  const parts = className.split(".");
  const classNameParts: string[] = [];
  for (const part of parts) {
    classNameParts.push(part);
    if (part[0] === part[0]?.toUpperCase() && part[0] !== part[0]?.toLowerCase()) {
      const nextIdx = parts.indexOf(part) + 1;
      if (nextIdx < parts.length) {
        const nextPart = parts[nextIdx]!;
        if (nextPart[0] === nextPart[0]?.toLowerCase()) {
          break;
        }
      }
    }
  }
  className = classNameParts.join(".");
  
  // Check if this matches any upstream mapping
  for (const mapping of UPSTREAM_MAPPINGS) {
    if (className.startsWith(mapping.packagePrefix)) {
      const filePath = className.replace(/\./g, "/") + ".java";
      return { javaPath: filePath, mapping };
    }
  }
  
  return null;
}

// Convert import statement to file path
function importToFilePath(importStr: string): string | null {
  // Match: import org.geysermc.geyser.something.Class;
  // or: import static org.geysermc.geyser.something.Class.method;
  const match = importStr.match(/^import\s+(?:static\s+)?([^;]+);/);
  if (!match) return null;
  
  let className = match[1]!.trim();
  
  // For static imports, get the class part (before the last dot if it's a method)
  // e.g., org.geysermc.geyser.Foo.BAR -> org.geysermc.geyser.Foo
  // But we need to be careful - could be Foo.BAR (constant) or Foo.bar (method)
  // The class name starts with uppercase, so we find the last uppercase segment
  const parts = className.split(".");
  const classNameParts: string[] = [];
  for (const part of parts) {
    classNameParts.push(part);
    // If this part starts with uppercase and next part also starts with uppercase,
    // the next part is likely an inner class or constant
    if (part[0] === part[0]?.toUpperCase() && part[0] !== part[0]?.toLowerCase()) {
      // Check if next part is likely a method/constant (lowercase start) - stop here
      const nextIdx = parts.indexOf(part) + 1;
      if (nextIdx < parts.length) {
        const nextPart = parts[nextIdx]!;
        if (nextPart[0] === nextPart[0]?.toLowerCase()) {
          break; // Stop - we've found the class
        }
      }
    }
  }
  className = classNameParts.join(".");
  
  // Convert to file path
  const filePath = className.replace(/\./g, "/") + ".java";
  return filePath;
}

// Result of extracting imports - separates internal Geyser imports from external upstream imports
interface ExtractedImports {
  internal: string[];  // org.geysermc.geyser imports (within Geyser repo)
  external: { javaPath: string; mapping: UpstreamMapping }[];  // imports to tracked upstreams
}

// Extract imports from Java file content for dependency tracing
function extractJavaImportsFromContent(content: string): ExtractedImports {
  const result: ExtractedImports = { internal: [], external: [] };
  const lines = content.split("\n");
  
  for (const line of lines) {
    const trimmed = line.trim();
    
    if (trimmed.startsWith("import ")) {
      // Check if this import should be excluded (platform-specific, GUI, etc.)
      const shouldExclude = EXCLUDED_IMPORT_PATTERNS.some(p => p.test(trimmed));
      if (shouldExclude) continue;
      
      // Check for internal Geyser imports (org.geysermc.geyser.*)
      if (trimmed.includes("org.geysermc.geyser")) {
        const filePath = importToFilePath(trimmed);
        if (filePath) {
          result.internal.push(filePath);
        }
      }
      // Check for external upstream imports
      else {
        const external = externalImportToUpstreamPath(trimmed);
        if (external) {
          result.external.push(external);
        }
      }
    }
    
    // Stop scanning after class declaration (imports are at the top)
    if (trimmed.startsWith("public class ") || 
        trimmed.startsWith("public interface ") ||
        trimmed.startsWith("public enum ") ||
        trimmed.startsWith("public record ") ||
        trimmed.startsWith("class ") ||
        trimmed.startsWith("interface ") ||
        trimmed.startsWith("enum ") ||
        trimmed.startsWith("record ")) {
      break;
    }
  }
  
  return result;
}

// Resolve import path to actual file in Geyser repo
async function resolveImportPath(importPath: string, geyserPath: string): Promise<string | null> {
  // Try different source roots
  const sourceRoots = [
    "core/src/main/java",
    "api/src/main/java", 
    "bootstrap/standalone/src/main/java",
  ];
  
  for (const root of sourceRoots) {
    const fullPath = join(geyserPath, root, importPath);
    try {
      await readFile(fullPath);
      return join(root, importPath);
    } catch {
      // File doesn't exist in this root - try next
    }
  }
  
  // External dependency (org.geysermc.api, org.geysermc.cumulus, etc.) - skip
  return null;
}

// Build dependency graph starting from entry points
async function buildStandaloneDependencyGraph(geyserPath: string): Promise<Set<string>> {
  const reachable = new Set<string>();
  const visited = new Set<string>();
  const queue: string[] = [...STANDALONE_ENTRY_POINTS];
  
  console.log("📊 Building standalone dependency graph...");
  
  let processedCount = 0;
  
  while (queue.length > 0) {
    const currentPath = queue.shift()!;
    
    if (visited.has(currentPath)) continue;
    visited.add(currentPath);
    
    const fullPath = join(geyserPath, currentPath);
    
    try {
      const content = await readFile(fullPath, "utf-8");
      reachable.add(currentPath);
      processedCount++;
      
      if (VERBOSE) {
        console.log(`   Processing: ${currentPath}`);
      }
      
      // Extract imports and queue internal ones (external upstream deps don't affect reachability)
      const imports = extractJavaImportsFromContent(content);
      
      for (const importPath of imports.internal) {
        // Try to resolve the import to an actual file
        const resolved = await resolveImportPath(importPath, geyserPath);
        if (resolved && !visited.has(resolved)) {
          queue.push(resolved);
        }
      }
      
      // Progress indicator for large graphs
      if (processedCount % 100 === 0) {
        console.log(`   Processed ${processedCount} files, ${queue.length} in queue...`);
      }
    } catch (err) {
      // File doesn't exist or can't be read - skip
      if (VERBOSE) {
        console.log(`   Skip (not found): ${currentPath}`);
      }
    }
  }
  
  console.log(`   Found ${reachable.size} reachable Java files from standalone entry`);
  
  return reachable;
}

// Build the standalone dependency graph
async function getStandaloneReachableFiles(geyserPath: string): Promise<Set<string>> {
  return await buildStandaloneDependencyGraph(geyserPath);
}

// Check if a Java file path is reachable from standalone entry
function isReachableFromStandalone(filePath: string, reachableFiles: Set<string>): boolean {
  // Normalize path for comparison
  const normalized = filePath.replace(/\\/g, "/");
  
  // Check if any reachable file matches
  for (const reachable of reachableFiles) {
    if (normalized.endsWith(reachable) || normalized.includes(reachable)) {
      return true;
    }
  }
  
  return false;
}

// =============================================================================
// Directory Walking
// =============================================================================

async function* walkDir(dir: string, ext = ".rs"): AsyncGenerator<string> {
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

// =============================================================================
// NEW: Translator Porting Progress
// =============================================================================

async function findJavaTranslators(): Promise<Map<string, string>> {
  const translators = new Map<string, string>();

  // Java Geyser translator paths
  const javaDirs = [
    join(GEYSER_PATH, "core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock"),
    join(GEYSER_PATH, "core/src/main/java/org/geysermc/geyser/translator/protocol/java"),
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

async function findRustTranslators(): Promise<Map<string, string>> {
  const translators = new Map<string, string>();

  // Rust geyserite translator paths - track which type (bedrock/java) each file is in
  const rustDirs = [
    { path: join(GEYSERITE_PATH, "crates/geyserite-core/src/translator/protocol/bedrock"), type: "bedrock" },
    { path: join(GEYSERITE_PATH, "crates/geyserite-core/src/translator/protocol/java"), type: "java" },
  ];

  for (const { path: dir, type } of rustDirs) {
    for await (const filePath of walkDir(dir, ".rs")) {
      const name = basename(filePath, ".rs");
      // Skip mod.rs
      if (name === "mod") continue;

      // Convert snake_case to PascalCase
      const pascalName = snakeToPascal(name);
      
      // Store with the full Java-style name for matching
      // Java names are like: JavaAnimateTranslator, BedrockAnimateTranslator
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

// Common acronyms that should stay uppercase when converting snake_case to PascalCase
const ACRONYMS = new Set(['db', 'id', 'uuid', 'http', 'https', 'url', 'api', 'nbt', 'pos', 'xp']);

function snakeToPascal(str: string): string {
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

function pascalToSnake(str: string): string {
  return str
    .replace(/([A-Z])/g, "_$1")
    .toLowerCase()
    .replace(/^_/, "");
}

async function compareTranslators(portedRefs: Map<string, string>): Promise<TranslatorStatus[]> {
  const javaTranslators = await findJavaTranslators();
  const rustTranslators = await findRustTranslators();
  // Fallback for translators consolidated inline into a shared dispatcher (e.g. a login-state
  // handler or the main packet-handler match) instead of getting their own dedicated
  // `struct FooTranslator` file - the exact-name/fuzzy-name matching above can't see those, but
  // they still carry a real "Ported from: <path>.java" citation wherever they were wired in.
  // Reuses the same content-based reference map Java File Coverage already builds.

  const statuses: TranslatorStatus[] = [];

  for (const [javaName, javaPath] of javaTranslators) {
    // Try to find matching Rust file
    let rustPath: string | null = null;
    let rustName: string | null = null;

    // Try exact match first (JavaAnimateTranslator -> JavaAnimateTranslator)
    if (rustTranslators.has(javaName)) {
      rustPath = rustTranslators.get(javaName)!;
      rustName = basename(rustPath, ".rs");
    } else {
      // Extract the core name by removing Java/Bedrock prefix and Translator suffix
      // e.g., "JavaAnimateTranslator" -> "Animate"
      // e.g., "BedrockCommandRequestTranslator" -> "CommandRequest"
      const coreName = javaName
        .replace(/^(Java|Bedrock)/, "")
        .replace(/Translator$/, "");

      // Try snake_case version of core name
      const snakeName = pascalToSnake(coreName);
      if (rustTranslators.has(snakeName)) {
        rustPath = rustTranslators.get(snakeName)!;
        rustName = snakeName;
      } else if (rustTranslators.has(coreName)) {
        rustPath = rustTranslators.get(coreName)!;
        rustName = coreName;
      }
    }

    // Fall back to a content-based "Ported from: <...>/<JavaName>.java" citation anywhere in
    // the Rust tree, for translators consolidated into a shared dispatcher rather than given
    // their own file.
    if (rustPath === null) {
      for (const [ref, rPath] of portedRefs) {
        if (ref.endsWith(`/${javaName}.java`) || ref === `${javaName}.java`) {
          rustPath = rPath;
          rustName = basename(rPath, ".rs");
          break;
        }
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

  // Sort: unported first, then alphabetically
  statuses.sort((a, b) => {
    if (a.ported !== b.ported) return a.ported ? 1 : -1;
    return a.javaName.localeCompare(b.javaName);
  });

  return statuses;
}

// =============================================================================
// NEW: Java File Coverage (checks if Java files have Rust ports with "Ported from:")
// =============================================================================

async function findJavaGeyserFiles(reachableFiles: Set<string>): Promise<Map<string, string>> {
  const files = new Map<string, string>();

  // Scan all Java source directories
  const sourceRoots = [
    { dir: join(GEYSER_PATH, "core/src/main/java"), base: "core/src/main/java" },
    { dir: join(GEYSER_PATH, "api/src/main/java"), base: "api/src/main/java" },
    { dir: join(GEYSER_PATH, "bootstrap/standalone/src/main/java"), base: "bootstrap/standalone/src/main/java" },
  ];

  for (const { dir, base } of sourceRoots) {
    try {
      for await (const filePath of walkDir(dir, ".java")) {
        const name = basename(filePath, ".java");
        // Skip inner classes
        if (name.includes("$")) continue;
        
        // Create a normalized path key for matching
        const relPath = join(base, relative(dir, filePath));
        
        // Only include if reachable from standalone entry
        if (!isReachableFromStandalone(relPath, reachableFiles)) {
          continue;
        }
        
        files.set(relPath, filePath);
      }
    } catch {
      // Directory might not exist
    }
  }

  return files;
}

interface JavaReferences {
  /** Java path from the package on -> Rust file that references it */
  ported: Map<string, string>;
  unknown: UnknownJavaRef[];
}

/** Reads the "Ported from:" references. The compiler has to see a file for its references to count. */
async function readJavaReferences(sources: Map<string, string>, ignored: Set<string>): Promise<JavaReferences> {
  const upstream = join(GEYSERITE_PATH, "upstream");
  const files = async (dir: string) => Array.fromAsync(new Bun.Glob("**/*.{java,template}").scan(dir));
  // Of Geyser, only the revision to compare with counts
  const libraries = (await files(upstream)).filter((it) => !it.startsWith("GeyserMC/Geyser/"));
  const java = new JavaFiles([...libraries, ...(await files(GEYSER_PATH))]);
  const ported = new Map<string, string>();
  const missing: { file: string; javaPath: string }[] = [];
  for (const [file, content] of sources) {
    if (ignored.has(file)) continue;
    for (const ref of new Set(extractPortedFromHeaders(content))) {
      const javaPath = java.resolve(ref);
      if (javaPath) ported.set(javaPath, file);
      else missing.push({ file: relative(GEYSERITE_PATH, file), javaPath: ref });
    }
  }
  const history = new JavaFiles(missing.length > 0 ? await listJavaHistory(upstream) : []);
  return { ported, unknown: missing.map((it) => ({ ...it, inHistory: history.resolve(it.javaPath) !== null })) };
}

/** Every Java file that a fetched commit of the submodules has or had */
async function listJavaHistory(upstream: string): Promise<string[]> {
  const repositories = await Array.fromAsync(new Bun.Glob("*/*/.git").scan({ cwd: upstream, dot: true, onlyFiles: false }));
  const logs = repositories.map(async (it) => {
    const cwd = join(upstream, it, "..");
    return (await Bun.$`git log --all --format= --name-only -- '*.java'`.cwd(cwd).nothrow().quiet().text()).split("\n");
  });
  return (await Promise.all(logs)).flat().filter(Boolean);
}

async function compareJavaFileCoverage(
  reachableFiles: Set<string>,
  portedRefs: Map<string, string>
): Promise<JavaFileCoverage[]> {
  const javaFiles = await findJavaGeyserFiles(reachableFiles);

  const coverage: JavaFileCoverage[] = [];

  for (const [javaRelPath, javaFullPath] of javaFiles) {
    const javaFileName = basename(javaRelPath, ".java");

    // Normalize Java path by removing source root prefix (api/src/main/java/, core/src/main/java/, etc.)
    // This allows matching against "Ported from:" headers which use org/geysermc/... format
    const normalizedJavaPath = javaRelPath
      .replace(/^api\/src\/main\/java\//, "")
      .replace(/^core\/src\/main\/java\//, "")
      .replace(/^bootstrap\/standalone\/src\/main\/java\//, "");

    const rustPath = portedRefs.get(normalizedJavaPath) ?? null;

    coverage.push({
      javaFile: javaFileName,
      javaPath: javaRelPath,
      rustFile: rustPath ? basename(rustPath, ".rs") : null,
      rustPath: rustPath ? relative(GEYSERITE_PATH, rustPath) : null,
      ported: rustPath !== null,
    });
  }

  // Sort: unported first, then alphabetically
  coverage.sort((a, b) => {
    if (a.ported !== b.ported) return a.ported ? 1 : -1;
    return a.javaFile.localeCompare(b.javaFile);
  });

  return coverage;
}

// =============================================================================
// NEW: Java Dependency Analysis
// =============================================================================

// Result of extracting imports from a Java file
interface JavaImportsResult {
  internal: string[];  // Internal Geyser imports
  external: { javaPath: string; mapping: UpstreamMapping }[];  // External upstream imports
}

async function extractJavaImports(javaPath: string): Promise<JavaImportsResult> {
  try {
    const content = await readFile(javaPath, "utf-8");
    const result: JavaImportsResult = { internal: [], external: [] };
    
    const lines = content.split("\n");
    
    for (const line of lines) {
      const trimmed = line.trim();
      
      if (!trimmed.startsWith("import ")) continue;
      
      // Stop at class declaration
      if (/^(public\s+)?(class|interface|enum|record)\s/.test(trimmed)) break;
      
      // Check if excluded (platform-specific, GUI, etc.)
      if (EXCLUDED_IMPORT_PATTERNS.some(p => p.test(trimmed))) continue;
      
      // Internal Geyser imports
      if (trimmed.includes("org.geysermc.geyser")) {
        const importRegex = /^import\s+(?:static\s+)?org\.geysermc\.geyser\.([^;]+);/;
        const match = trimmed.match(importRegex);
        if (match) {
          const importPath = match[1]!.replace(/\./g, "/");
          result.internal.push(`org/geysermc/geyser/${importPath}.java`);
        }
      }
      // External upstream imports
      else {
        const external = externalImportToUpstreamPath(trimmed);
        if (external) {
          result.external.push(external);
        }
      }
    }
    
    return result;
  } catch {
    return { internal: [], external: [] };
  }
}

// Build a cache of all "Ported from:" references in external crates
// Uses the same state-machine parsing as internal refs for consistency
async function buildExternalPortedRefsCache(): Promise<Set<string>> {
  const allRefs: string[] = [];
  
  // Scan each external crate for "Ported from:" headers
  for (const mapping of UPSTREAM_MAPPINGS) {
    const cratePath = join(GEYSERITE_PATH, mapping.rustCratePath);
    
    // Walk all .rs files in this crate
    for await (const filePath of walkDir(cratePath)) {
      if (!filePath.endsWith(".rs")) continue;
      
      try {
        const content = await readFile(filePath, "utf-8");
        const refs = extractPortedFromHeaders(content);
        allRefs.push(...refs);
      } catch {
        // Skip files that can't be read
      }
    }
  }
  
  // Build a set with all variants for fuzzy matching
  return buildJavaRefSet(allRefs);
}

// Global cache for external ported refs (built once per run)
let externalPortedRefsCache: Set<string> | null = null;

// Check if an external upstream Java file has been ported to Rust
async function isExternalDepPorted(
  javaPath: string,
  mapping: UpstreamMapping,
  portedExternalRefs: Map<string, boolean>
): Promise<boolean> {
  // Cache check
  const cacheKey = `${mapping.submodulePath}:${javaPath}`;
  if (portedExternalRefs.has(cacheKey)) {
    return portedExternalRefs.get(cacheKey)!;
  }
  
  // Build the global cache if not already built
  if (!externalPortedRefsCache) {
    externalPortedRefsCache = await buildExternalPortedRefsCache();
  }
  
  // Check if this Java file is referenced in any "Ported from:" header
  const className = basename(javaPath, ".java");
  
  // Try multiple matching strategies:
  // 1. Exact path match (org/cloudburstmc/protocol/Foo.java)
  // 2. Partial path match (protocol/Foo.java)
  // 3. Just filename match (Foo.java)
  const ported =
    externalPortedRefsCache.has(javaPath) ||
    externalPortedRefsCache.has(javaPath.replace(/^org\//, "")) ||
    externalPortedRefsCache.has(className + ".java") ||
    externalPortedRefsCache.has(className);
  
  // Fallback: also check if a snake_case .rs file exists (for files without headers)
  let fallbackPorted = false;
  if (!ported) {
    const rustFileName = className
      .replace(/([a-z])([A-Z])/g, "$1_$2")
      .toLowerCase() + ".rs";
    const rustCratePath = join(GEYSERITE_PATH, mapping.rustCratePath, mapping.rustSourceRoot);
    
    try {
      const findResult = await import("node:child_process").then(cp =>
        new Promise<string>((resolve) => {
          const proc = cp.exec(
            `find "${rustCratePath}" -name "${rustFileName}" -type f 2>/dev/null | head -1`
          );
          let output = "";
          proc.stdout?.on("data", (data) => (output += data));
          proc.on("close", () => resolve(output.trim()));
        })
      );
      fallbackPorted = findResult.length > 0;
    } catch {
      // Ignore
    }
  }
  
  const result = ported || fallbackPorted;
  portedExternalRefs.set(cacheKey, result);
  return result;
}

async function analyzeDependencies(
  javaFiles: Map<string, string>,
  portedFiles: Set<string>
): Promise<JavaDependency[]> {
  const dependencies: Map<string, JavaDependency> = new Map();
  const portedExternalRefs = new Map<string, boolean>(); // Cache for external porting checks
  
  console.log("📦 Analyzing dependencies (including external upstreams)...");
  
  // Initialize all files
  for (const [relPath, fullPath] of javaFiles) {
    const fileName = basename(relPath, ".java");
    dependencies.set(relPath, {
      javaFile: fileName,
      javaPath: relPath,
      ported: portedFiles.has(relPath) || portedFiles.has(fileName),
      imports: [],
      externalImports: [],
      importedBy: [],
      unportedDeps: [],
      unportedExternalDeps: [],
      notPortedReason: null,
      readyToPort: false,
      priority: 0,
    });
  }
  
  // Extract imports for each file (internal + external)
  let processedCount = 0;
  for (const [relPath, fullPath] of javaFiles) {
    const imports = await extractJavaImports(fullPath);
    const dep = dependencies.get(relPath)!;
    
    // Process internal imports
    for (const imp of imports.internal) {
      // Try to match the import against javaFiles keys
      // imports are in format: org/geysermc/geyser/...
      // javaFiles keys are in format: core/src/main/java/org/geysermc/geyser/... or api/src/main/java/org/geysermc/geyser/...

      let matchedKey: string | null = null;

      // Try exact match first
      if (javaFiles.has(imp) && imp !== relPath) {
        matchedKey = imp;
      } else {
        // Try prefixing with each source root
        const prefixes = [
          "core/src/main/java/",
          "api/src/main/java/",
          "bootstrap/standalone/src/main/java/"
        ];

        for (const prefix of prefixes) {
          const prefixedPath = prefix + imp;
          if (javaFiles.has(prefixedPath) && prefixedPath !== relPath) {
            matchedKey = prefixedPath;
            break;
          }
        }
      }

      if (matchedKey) {
        dep.imports.push(matchedKey);

        // Update the importedBy for the target file
        const targetDep = dependencies.get(matchedKey);
        if (targetDep) {
          targetDep.importedBy.push(relPath);
        }
      }
    }
    
    // Process external imports
    for (const ext of imports.external) {
      const ported = await isExternalDepPorted(ext.javaPath, ext.mapping, portedExternalRefs);
      const upstreamName = ext.mapping.submodulePath.replace("upstream/", "");
      
      dep.externalImports.push({
        javaPath: ext.javaPath,
        upstream: upstreamName,
        rustCrate: ext.mapping.rustCratePath.replace("crates/", ""),
        ported,
      });
    }
    
    processedCount++;
    if (processedCount % 100 === 0) {
      console.log(`   Processed ${processedCount}/${javaFiles.size} files...`);
    }
  }
  
  // Calculate unported dependencies and readyToPort status
  for (const [relPath, dep] of dependencies) {
    if (dep.ported) {
      dep.readyToPort = false; // Already ported
      continue;
    }

    dep.notPortedReason = NOT_PORTED.find(({ pattern }) => pattern.test(relPath))?.reason ?? null;
    if (dep.notPortedReason) {
      dep.readyToPort = false;
      continue;
    }

    // Find unported internal dependencies
    dep.unportedDeps = dep.imports.filter((imp) => {
      const impDep = dependencies.get(imp);
      return impDep && !impDep.ported;
    });

    // Find unported external dependencies
    dep.unportedExternalDeps = dep.externalImports.filter(ext => !ext.ported);

    // Ready to port if no unported dependencies (internal OR external)
    dep.readyToPort = dep.unportedDeps.length === 0 && dep.unportedExternalDeps.length === 0;
  }
  
  // Calculate priority (how many files depend on this, directly or indirectly)
  for (const [relPath, dep] of dependencies) {
    dep.priority = dep.importedBy.length;
  }
  
  // Convert to array and sort
  const result = [...dependencies.values()];
  
  // Sort by: readyToPort first, then by priority (descending), then alphabetically
  result.sort((a, b) => {
    // Ported files last
    if (a.ported !== b.ported) return a.ported ? 1 : -1;
    // Ready to port files first among unported
    if (a.readyToPort !== b.readyToPort) return a.readyToPort ? -1 : 1;
    // Higher priority first
    if (a.priority !== b.priority) return b.priority - a.priority;
    // Fewer total unported deps first
    const aUnported = a.unportedDeps.length + a.unportedExternalDeps.length;
    const bUnported = b.unportedDeps.length + b.unportedExternalDeps.length;
    if (aUnported !== bUnported) {
      return aUnported - bUnported;
    }
    return a.javaFile.localeCompare(b.javaFile);
  });
  
  // Summary stats
  const filesWithExternalDeps = result.filter(d => d.externalImports.length > 0).length;
  const uniqueExternalDeps = new Set(result.flatMap(d => d.externalImports.map(e => e.javaPath))).size;
  const unportedExternalDeps = new Set(result.flatMap(d => d.unportedExternalDeps.map(e => e.javaPath))).size;
  
  console.log(`   Found ${filesWithExternalDeps} files with external upstream dependencies`);
  console.log(`   ${uniqueExternalDeps} unique external classes, ${unportedExternalDeps} not yet ported`);
  
  // Show top blocking external deps
  if (unportedExternalDeps > 0) {
    const blockingCounts = new Map<string, { upstream: string; rustCrate: string; count: number }>();
    for (const dep of result) {
      for (const ext of dep.unportedExternalDeps) {
        const existing = blockingCounts.get(ext.javaPath);
        if (existing) {
          existing.count++;
        } else {
          blockingCounts.set(ext.javaPath, {
            upstream: ext.upstream,
            rustCrate: ext.rustCrate,
            count: 1,
          });
        }
      }
    }
    
    const topBlockers = [...blockingCounts.entries()]
      .sort((a, b) => b[1].count - a[1].count)
      .slice(0, 5);
    
    if (topBlockers.length > 0) {
      console.log(`\n   🚧 Top blocking external deps (port these to unblock more work):`);
      for (const [javaPath, info] of topBlockers) {
        const className = basename(javaPath, ".java");
        console.log(`      • ${className} (${info.upstream}) → ${info.rustCrate} — blocks ${info.count} files`);
      }
    }
  }
  
  return result;
}

// =============================================================================
// Stub Report
// =============================================================================

function formatStubsReport(stubs: StubFunction[], stats: StubStats): string {
  const lines: string[] = [];
  
  lines.push("=".repeat(80));
  lines.push("STUB/EMPTY IMPLEMENTATION REPORT");
  lines.push("=".repeat(80));
  lines.push(`Generated: ${new Date().toISOString()}`);
  lines.push("");
  lines.push("Functions that appear complete but have placeholder implementations.");
  lines.push("These need real logic to be ported correctly.");
  lines.push("");
  lines.push("STATISTICS:");
  lines.push("-".repeat(40));
  lines.push(`Total stub functions:     ${stats.total}`);
  lines.push(`  - Empty bodies:         ${stats.emptyBodies}`);
  lines.push(`  - Default returns:      ${stats.defaultReturns}`);
  lines.push(`  - panic!/todo!:         ${stats.panicUnimplemented}`);
  lines.push("");
  lines.push("BY SEVERITY:");
  lines.push("-".repeat(40));
  lines.push(`  🔴 High:                ${stats.highSeverity}`);
  lines.push(`  🟡 Medium:              ${stats.mediumSeverity}`);
  lines.push(`  🟢 Low:                 ${stats.lowSeverity}`);
  lines.push("");
  
  // Group by severity
  const bySeverity = {
    high: stubs.filter((s) => s.severity === "high"),
    medium: stubs.filter((s) => s.severity === "medium"),
    low: stubs.filter((s) => s.severity === "low"),
  };
  
  for (const [severity, items] of Object.entries(bySeverity)) {
    if (items.length === 0) continue;
    
    const icon = severity === "high" ? "🔴" : severity === "medium" ? "🟡" : "🟢";
    const label = severity.toUpperCase();
    
    lines.push("=".repeat(80));
    lines.push(`${icon} ${label} SEVERITY (${items.length} stubs)`);
    lines.push("=".repeat(80));
    lines.push("");
    
    // Group by file
    const byFile = new Map<string, StubFunction[]>();
    for (const item of items) {
      const existing = byFile.get(item.file) || [];
      existing.push(item);
      byFile.set(item.file, existing);
    }
    
    const sortedFiles = [...byFile.keys()].sort();
    
    for (const file of sortedFiles) {
      const fileStubs = byFile.get(file)!;
      const relPath = relative(GEYSERITE_PATH, file);
      
      lines.push(`📁 ${relPath}`);
      for (const stub of fileStubs) {
        const typeLabel = stub.stubType === "empty" ? "EMPTY" :
                          stub.stubType === "default_return" ? `RETURNS ${stub.returnExpr}` : "PANIC/TODO";
        lines.push(`   L${stub.line.toString().padStart(4)} fn ${stub.name}() → ${typeLabel}`);
      }
      lines.push("");
    }
  }
  
  return lines.join("\n");
}

// =============================================================================
// Output Formatters
// =============================================================================

function formatOutput(
  comments: CommentEntry[],
  stats: ExtractionStats
): string {
  const lines: string[] = [];

  lines.push("=".repeat(80));
  lines.push("GEYSERITE COMMENT EXTRACTION REPORT");
  lines.push("=".repeat(80));
  lines.push(`Generated: ${new Date().toISOString()}`);
  lines.push("");
  lines.push("STATISTICS:");
  lines.push("-".repeat(40));
  lines.push(`Files scanned:        ${stats.filesScanned}`);
  lines.push(`Files with comments:  ${stats.filesWithComments}`);
  lines.push(`Total comments:       ${stats.totalComments}`);
  lines.push(`  - Line comments:    ${stats.lineComments}`);
  lines.push(`  - Block comments:   ${stats.blockComments}`);
  lines.push(`  - Doc comments:     ${stats.docComments}`);
  lines.push("");
  lines.push("=".repeat(80));
  lines.push("COMMENTS BY FILE");
  lines.push("=".repeat(80));
  lines.push("");

  // Group comments by file
  const byFile = new Map<string, CommentEntry[]>();
  for (const comment of comments) {
    const existing = byFile.get(comment.file) || [];
    existing.push(comment);
    byFile.set(comment.file, existing);
  }

  const sortedFiles = [...byFile.keys()].sort();

  for (const file of sortedFiles) {
    const fileComments = byFile.get(file)!;
    const relPath = relative(GEYSERITE_PATH, file);

    lines.push("-".repeat(80));
    lines.push(`FILE: ${relPath}`);
    lines.push(`      (${fileComments.length} comments)`);
    lines.push("-".repeat(80));
    lines.push("");

    for (const comment of fileComments) {
      const typeLabel = getTypeLabel(comment.type);
      const prefix = `  [L${comment.line.toString().padStart(4)}] ${typeLabel}:`;

      if (comment.content.includes("\n")) {
        lines.push(prefix);
        for (const contentLine of comment.content.split("\n")) {
          lines.push(`    ${contentLine}`);
        }
      } else {
        lines.push(`${prefix} ${comment.content}`);
      }
    }
    lines.push("");
  }

  return lines.join("\n");
}

function formatActionableOutput(
  actionable: ActionableComment[],
  stats: ActionableStats
): string {
  const lines: string[] = [];

  lines.push("=".repeat(80));
  lines.push("GEYSERITE ACTIONABLE COMMENTS REPORT");
  lines.push("=".repeat(80));
  lines.push(`Generated: ${new Date().toISOString()}`);
  lines.push("");
  lines.push("These are comments that indicate incomplete or placeholder code.");
  lines.push("Based on CLAUDE.md guidelines, these should be addressed.");
  lines.push("");
  lines.push("STATISTICS:");
  lines.push("-".repeat(40));
  lines.push(`Total actionable:     ${stats.total}`);
  lines.push(`  - TODOs/FIXMEs:     ${stats.todos}`);
  lines.push(`  - Skips:            ${stats.skips}`);
  lines.push(`  - Placeholders:     ${stats.placeholders}`);
  lines.push(`  - Incomplete:       ${stats.incomplete}`);
  lines.push(`  - Unused args (_):  ${stats.underscoreArgs}`);
  lines.push("");
  lines.push("BY SEVERITY:");
  lines.push("-".repeat(40));
  lines.push(`  🔴 High:            ${stats.highSeverity}`);
  lines.push(`  🟡 Medium:          ${stats.mediumSeverity}`);
  lines.push(`  🟢 Low:             ${stats.lowSeverity}`);
  lines.push("");

  // Group by severity, then by file
  const bySeverity = {
    high: actionable.filter((a) => a.severity === "high"),
    medium: actionable.filter((a) => a.severity === "medium"),
    low: actionable.filter((a) => a.severity === "low"),
  };

  for (const [severity, items] of Object.entries(bySeverity)) {
    if (items.length === 0) continue;

    const icon = severity === "high" ? "🔴" : severity === "medium" ? "🟡" : "🟢";
    const label = severity.toUpperCase();

    lines.push("=".repeat(80));
    lines.push(`${icon} ${label} SEVERITY (${items.length} items)`);
    lines.push("=".repeat(80));
    lines.push("");

    // Group by file within severity
    const byFile = new Map<string, ActionableComment[]>();
    for (const item of items) {
      const existing = byFile.get(item.file) || [];
      existing.push(item);
      byFile.set(item.file, existing);
    }

    const sortedFiles = [...byFile.keys()].sort();

    for (const file of sortedFiles) {
      const fileItems = byFile.get(file)!;
      const relPath = relative(GEYSERITE_PATH, file);

      lines.push(`📁 ${relPath}`);

      for (const item of fileItems) {
        const categoryLabel = getCategoryLabel(item.category);
        lines.push(`   L${item.line.toString().padStart(4)} [${categoryLabel}] ${item.content}`);
      }
      lines.push("");
    }
  }

  return lines.join("\n");
}

function formatPortingReport(
  missingHeaders: MissingHeader[],
  macroCalls: MacroCall[],
  translatorStatuses: TranslatorStatus[],
  javaFileCoverage: JavaFileCoverage[],
  stats: PortingStats,
  rustOnlyFiles: { file: string; reason: string }[],
  notPorted: JavaDependency[],
  unknownJavaRefs: UnknownJavaRef[],
  orphanFiles: string[]
): string {
  const lines: string[] = [];

  lines.push("=".repeat(80));
  lines.push("GEYSERITE PORTING PROGRESS REPORT");
  lines.push("=".repeat(80));
  lines.push(`Generated: ${new Date().toISOString()}`);
  lines.push("");

  // Summary
  lines.push("SUMMARY:");
  lines.push("-".repeat(40));
  lines.push(`Files missing headers:    ${stats.missingHeaders}`);
  lines.push(`Unimplemented macros:     ${stats.macroCallsTotal}`);
  lines.push(`  - unimplemented!():     ${stats.unimplementedMacros}`);
  lines.push(`  - todo!():              ${stats.todoMacros}`);
  lines.push(`  - panic!("not impl"):   ${stats.panicMacros}`);
  lines.push("");
  lines.push(`Translator Progress:`);
  lines.push(`  - Java translators:     ${stats.javaTranslators}`);
  lines.push(`  - Ported to Rust:       ${stats.portedTranslators} (${Math.round(stats.portedTranslators / stats.javaTranslators * 100)}%)`);
  lines.push(`  - Missing:              ${stats.missingTranslators}`);
  lines.push("");
  lines.push(`Java File Coverage (files with "Ported from:" references):`);
  lines.push(`  - Java Geyser files:    ${stats.javaFilesTotal}`);
  lines.push(`  - With Rust port ref:   ${stats.javaFilesPorted} (${stats.javaFilesTotal > 0 ? Math.round(stats.javaFilesPorted / stats.javaFilesTotal * 100) : 0}%)`);
  lines.push(`  - No Rust port found:   ${stats.javaFilesMissing}`);
  lines.push("");

  // Missing Headers Section
  if (missingHeaders.length > 0) {
    lines.push("=".repeat(80));
    lines.push(`📋 FILES MISSING "Ported from:" HEADERS (${missingHeaders.length})`);
    lines.push("=".repeat(80));
    lines.push("");
    lines.push("Per CLAUDE.md, every ported file should have a header like:");
    lines.push('  //! Ported from: org/geysermc/geyser/path/to/File.java');
    lines.push("");

    for (const item of missingHeaders) {
      const relPath = relative(GEYSERITE_PATH, item.file);
      lines.push(`  ❌ ${relPath}`);
    }
    lines.push("");
  }

  if (rustOnlyFiles.length > 0) {
    lines.push("=".repeat(80));
    lines.push(`🦀 FILES WITHOUT A JAVA COUNTERPART (${rustOnlyFiles.length})`);
    lines.push("=".repeat(80));
    lines.push("");
    for (const { file, reason } of rustOnlyFiles) lines.push(`  ${file}: ${reason}`);
    lines.push("");
  }

  if (notPorted.length > 0) {
    lines.push("=".repeat(80));
    lines.push(`⚪ JAVA FILES THAT STAY WITHOUT A PORT (${notPorted.length})`);
    lines.push("=".repeat(80));
    lines.push("");
    for (const { javaPath, notPortedReason } of notPorted) lines.push(`  ${javaPath}: ${notPortedReason}`);
    lines.push("");
  }

  const references = [
    { title: "❓ HEADERS THAT NAME A JAVA FILE NO UPSTREAM HAS", items: unknownJavaRefs.filter((it) => !it.inHistory) },
    { title: "🕓 HEADERS THAT NAME A JAVA FILE THE PIN DOESN'T HAVE", items: unknownJavaRefs.filter((it) => it.inHistory) },
  ];
  for (const { title, items } of references) {
    if (items.length === 0) continue;
    lines.push("=".repeat(80));
    lines.push(`${title} (${items.length})`);
    lines.push("=".repeat(80));
    lines.push("");
    for (const { file, javaPath } of items) lines.push(`  ${file}: ${javaPath}`);
    lines.push("");
  }

  if (orphanFiles.length > 0) {
    lines.push("=".repeat(80));
    lines.push(`👻 FILES THAT ARE NEVER COMPILED (${orphanFiles.length})`);
    lines.push("=".repeat(80));
    lines.push("");
    lines.push("No module declares them, so what they claim to port doesn't exist.");
    lines.push("");
    for (const file of orphanFiles) lines.push(`  ${relative(GEYSERITE_PATH, file)}`);
    lines.push("");
  }

  // Unimplemented Macros Section
  if (macroCalls.length > 0) {
    lines.push("=".repeat(80));
    lines.push(`🚧 UNIMPLEMENTED MACROS (${macroCalls.length})`);
    lines.push("=".repeat(80));
    lines.push("");
    lines.push("Code-level markers indicating incomplete implementation:");
    lines.push("");

    // Group by file
    const byFile = new Map<string, MacroCall[]>();
    for (const call of macroCalls) {
      const existing = byFile.get(call.file) || [];
      existing.push(call);
      byFile.set(call.file, existing);
    }

    const sortedFiles = [...byFile.keys()].sort();

    for (const file of sortedFiles) {
      const fileCalls = byFile.get(file)!;
      const relPath = relative(GEYSERITE_PATH, file);

      lines.push(`📁 ${relPath}`);
      for (const call of fileCalls) {
        const macroLabel = call.macro.padEnd(13);
        lines.push(`   L${call.line.toString().padStart(4)} ${macroLabel} ${call.message}`);
      }
      lines.push("");
    }
  }

  // Translator Progress Section
  lines.push("=".repeat(80));
  lines.push(`📊 TRANSLATOR PORTING STATUS`);
  lines.push("=".repeat(80));
  lines.push("");

  const missing = translatorStatuses.filter((t) => !t.ported);
  const ported = translatorStatuses.filter((t) => t.ported);

  if (missing.length > 0) {
    lines.push(`❌ MISSING TRANSLATORS (${missing.length}):`);
    lines.push("-".repeat(40));
    for (const t of missing) {
      const javaRelPath = relative(GEYSER_PATH, t.javaPath);
      lines.push(`  ${t.javaName}`);
      lines.push(`    Java: ${javaRelPath}`);
    }
    lines.push("");
  }

  if (ported.length > 0) {
    lines.push(`✅ PORTED TRANSLATORS (${ported.length}):`);
    lines.push("-".repeat(40));
    for (const t of ported) {
      lines.push(`  ${t.javaName} → ${t.rustName}`);
    }
    lines.push("");
  }

  // Java File Coverage Section
  const missingJavaFiles = javaFileCoverage.filter((f) => !f.ported);
  const portedJavaFiles = javaFileCoverage.filter((f) => f.ported);

  lines.push("=".repeat(80));
  lines.push(`📂 JAVA FILE COVERAGE`);
  lines.push("=".repeat(80));
  lines.push("");
  lines.push("Java Geyser files and whether a Rust file references them with 'Ported from:'");
  lines.push("");

  if (missingJavaFiles.length > 0) {
    // Group missing files by directory for readability
    const byDir = new Map<string, JavaFileCoverage[]>();
    for (const f of missingJavaFiles) {
      const dir = f.javaPath.split("/").slice(0, -1).join("/");
      const existing = byDir.get(dir) || [];
      existing.push(f);
      byDir.set(dir, existing);
    }

    lines.push(`❌ JAVA FILES WITHOUT RUST PORT REFERENCE (${missingJavaFiles.length}):`);
    lines.push("-".repeat(40));
    
    const sortedDirs = [...byDir.keys()].sort();
    for (const dir of sortedDirs) {
      const dirFiles = byDir.get(dir)!;
      lines.push(`  📁 ${dir}/`);
      for (const f of dirFiles) {
        lines.push(`     - ${f.javaFile}.java`);
      }
    }
    lines.push("");
  }

  if (portedJavaFiles.length > 0) {
    lines.push(`✅ JAVA FILES WITH RUST PORT REFERENCE (${portedJavaFiles.length}):`);
    lines.push("-".repeat(40));
    for (const f of portedJavaFiles) {
      lines.push(`  ${f.javaFile}.java → ${f.rustPath}`);
    }
    lines.push("");
  }

  return lines.join("\n");
}

function getTypeLabel(type: CommentEntry["type"]): string {
  switch (type) {
    case "line":
      return "LINE ";
    case "block":
      return "BLOCK";
    case "doc":
      return "DOC  ";
    case "doc-block":
      return "DOC-B";
  }
}

function getCategoryLabel(category: ActionableComment["category"]): string {
  switch (category) {
    case "todo":
      return "TODO      ";
    case "skip":
      return "SKIP      ";
    case "placeholder":
      return "PLACEHOLDER";
    case "incomplete":
      return "INCOMPLETE";
    case "underscore_arg":
      return "UNUSED_ARG";
  }
}

// =============================================================================
// Main
// =============================================================================

async function main() {
  // Show configuration
  if (CONFIG.isCustomTarget) {
    console.log(`📁 Target: ${GEYSERITE_PATH}`);
    console.log(`📂 Output: ${OUTPUT_DIR}`);
    console.log("");
  }
  console.log("🔍 Scanning directory...\n");

  const allComments: CommentEntry[] = [];
  const actionableComments: ActionableComment[] = [];
  const macroCalls: MacroCall[] = [];
  const missingHeaders: MissingHeader[] = [];
  const stubFunctions: StubFunction[] = [];
  const rustOnlyFiles: { file: string; reason: string }[] = [];

  const stats: ExtractionStats = {
    filesScanned: 0,
    filesWithComments: 0,
    totalComments: 0,
    lineComments: 0,
    blockComments: 0,
    docComments: 0,
    locTotal: 0,
    locImpl: 0,
    locTests: 0,
    tests: 0,
  };

  const actionableStats: ActionableStats = {
    total: 0,
    todos: 0,
    skips: 0,
    placeholders: 0,
    incomplete: 0,
    underscoreArgs: 0,
    highSeverity: 0,
    mediumSeverity: 0,
    lowSeverity: 0,
  };

  const sources = new Map<string, string>();
  for await (const filePath of walkDir(GEYSERITE_PATH)) {
    sources.set(filePath, await readFile(filePath, "utf-8"));
  }
  const testFiles = findTestFiles(sources);
  const orphanFiles = findOrphanFiles(sources);
  const functionValues = new Set([...sources.values()].flatMap(readFunctionValues));

  for (const [filePath, content] of sources) {
    stats.filesScanned++;

    if (VERBOSE) {
      console.log(`  Scanning: ${relative(GEYSERITE_PATH, filePath)}`);
    }

    try {
      // Count LOC (non-empty lines)
      const lines = content.split("\n");
      const fileLoc = lines.filter(l => l.trim().length > 0).length;
      stats.locTotal += fileLoc;
      
      // Determine if this is a test file or has test code
      const isTestFile = testFiles.has(filePath);
      const testCount = (content.match(/#\[(tokio::)?test\]/g) || []).length;
      stats.tests += testCount;
      
      if (isTestFile) {
        // Entire file is test code
        stats.locTests += fileLoc;
      } else if (testCount > 0) {
        const testLinesInFile = countTestLines(content);
        stats.locTests += testLinesInFile;
        stats.locImpl += fileLoc - testLinesInFile;
      } else {
        // Pure implementation file
        stats.locImpl += fileLoc;
      }

      // Extract comments
      const comments = extractComments(content, filePath);
      if (comments.length > 0) {
        stats.filesWithComments++;
        allComments.push(...comments);

        for (const comment of comments) {
          if (comment.type === "line") stats.lineComments++;
          else if (comment.type === "block") stats.blockComments++;
          else stats.docComments++;

          const actionable = classifyComment(comment);
          if (actionable) {
            actionableComments.push(actionable);
          }
        }
      }

      // Test code doesn't port anything
      if (isTestFile) continue;

      // Find macro calls
      const fileMacroCalls = findMacroCalls(content, filePath);
      macroCalls.push(...fileMacroCalls);

      if (RUST_FORKS.some((it) => relative(GEYSERITE_PATH, filePath).startsWith(it))) continue;

      // Find underscore args
      const underscoreArgs = findUnderscoreArgs(content, filePath, functionValues);
      actionableComments.push(...underscoreArgs);

      // Check for missing headers
      const missingHeader = checkForPortedHeader(content, filePath, GEYSERITE_PATH);
      if (missingHeader) {
        missingHeaders.push(missingHeader);
      }
      const rustOnlyReason = findRustOnlyReason(content);
      if (rustOnlyReason) {
        rustOnlyFiles.push({ file: relative(GEYSERITE_PATH, filePath), reason: rustOnlyReason });
      }

      // Find stub functions
      const fileStubs = findStubFunctions(content, filePath);
      stubFunctions.push(...fileStubs);
    } catch (err) {
      console.error(`  ⚠️  Error reading ${filePath}:`, err);
    }
  }

  stats.totalComments = allComments.length;

  const stubStats = calculateStubStats(stubFunctions);

  // Calculate actionable stats
  for (const item of actionableComments) {
    actionableStats.total++;
    switch (item.category) {
      case "todo": actionableStats.todos++; break;
      case "skip": actionableStats.skips++; break;
      case "placeholder": actionableStats.placeholders++; break;
      case "incomplete": actionableStats.incomplete++; break;
      case "underscore_arg": actionableStats.underscoreArgs++; break;
    }
    switch (item.severity) {
      case "high": actionableStats.highSeverity++; break;
      case "medium": actionableStats.mediumSeverity++; break;
      case "low": actionableStats.lowSeverity++; break;
    }
  }

  // Build standalone dependency graph (cached)
  const standaloneReachable = await getStandaloneReachableFiles(GEYSER_PATH);

  const references = await readJavaReferences(sources, new Set(orphanFiles));

  // Get translator comparison
  console.log("📊 Comparing Java/Rust translators...");
  const translatorStatuses = await compareTranslators(references.ported);

  // Get Java file coverage (filtered by standalone reachability)
  console.log("📂 Checking Java file coverage...");
  const javaFileCoverage = await compareJavaFileCoverage(standaloneReachable, references.ported);

  // Analyze dependencies
  console.log("🔗 Analyzing Java dependencies...");
  const javaFiles = await findJavaGeyserFiles(standaloneReachable);
  const portedFileSet = new Set(
    javaFileCoverage.filter((f) => f.ported).map((f) => f.javaPath)
  );
  // Also add just the filename for matching
  for (const f of javaFileCoverage.filter((f) => f.ported)) {
    portedFileSet.add(f.javaFile);
  }
  const dependencies = await analyzeDependencies(javaFiles, portedFileSet);

  const readyToPort = dependencies.filter((d) => d.readyToPort && !d.ported);
  const notPorted = dependencies.filter((d) => d.notPortedReason);
  const blockedFiles = dependencies.filter((d) => !d.readyToPort && !d.ported && !d.notPortedReason);

  const portingStats: PortingStats = {
    missingHeaders: missingHeaders.length,
    macroCallsTotal: macroCalls.length,
    unimplementedMacros: macroCalls.filter((m) => m.macro === "unimplemented").length,
    todoMacros: macroCalls.filter((m) => m.macro === "todo").length,
    panicMacros: macroCalls.filter((m) => m.macro === "panic").length,
    javaTranslators: translatorStatuses.length,
    portedTranslators: translatorStatuses.filter((t) => t.ported).length,
    missingTranslators: translatorStatuses.filter((t) => !t.ported).length,
    javaFilesTotal: javaFileCoverage.length,
    javaFilesPorted: javaFileCoverage.filter((f) => f.ported).length,
    javaFilesMissing: javaFileCoverage.filter((f) => !f.ported).length,
  };

  const wrongRefs = references.unknown.filter((it) => !it.inHistory).length;

  // Print summary
  console.log(`\n✅ Scanned ${stats.filesScanned} files`);
  console.log(`📝 Found ${stats.totalComments} comments in ${stats.filesWithComments} files`);
  console.log(`⚠️  Found ${actionableStats.total} actionable items:`);
  console.log(`   🔴 High: ${actionableStats.highSeverity}  🟡 Medium: ${actionableStats.mediumSeverity}  🟢 Low: ${actionableStats.lowSeverity}`);
  console.log(`   TODOs: ${actionableStats.todos}  Placeholders: ${actionableStats.placeholders}  Skips: ${actionableStats.skips}  Incomplete: ${actionableStats.incomplete}  Unused args: ${actionableStats.underscoreArgs}`);
  console.log(`\n🚧 Porting status:`);
  console.log(`   Missing headers: ${portingStats.missingHeaders}`);
  console.log(`   Unimplemented macros: ${portingStats.macroCallsTotal}`);
  console.log(`   Translators: ${portingStats.portedTranslators}/${portingStats.javaTranslators} ported (${portingStats.missingTranslators} missing)`);
  console.log(`   Java files: ${portingStats.javaFilesPorted}/${portingStats.javaFilesTotal} have Rust port refs (${portingStats.javaFilesMissing} missing)`);
  console.log(`   Rust Codebase: ${stats.locImpl} impl LOC + ${stats.locTests} test LOC = ${stats.locTotal} total, ${stats.tests} tests`);
  console.log(`   🟢 Ready to port: ${readyToPort.length} files (all deps satisfied)`);
  console.log(`   🔴 Blocked: ${blockedFiles.length} files (waiting on deps)`);
  console.log(`   ⚪ Not ported for a known reason: ${notPorted.length} files`);
  console.log(`   Headers that name a Java file no upstream has: ${wrongRefs}`);
  console.log(`   Files that are never compiled: ${orphanFiles.length}`);
  console.log(`\n🔍 Stub functions: ${stubStats.total} (empty: ${stubStats.emptyBodies}, default returns: ${stubStats.defaultReturns}, panic/todo: ${stubStats.panicUnimplemented})\n`);

  // Create output directory
  await mkdir(OUTPUT_DIR, { recursive: true });

  // Generate actionable comments output
  const actionableOutput = formatActionableOutput(actionableComments, actionableStats);
  const actionablePath = join(OUTPUT_DIR, "actionable.txt");
  await writeFile(actionablePath, actionableOutput, "utf-8");
  console.log(`💾 Actionable comments: ${actionablePath}`);

  // Generate actionable JSON
  const actionableJson = {
    generated: new Date().toISOString(),
    stats: actionableStats,
    items: actionableComments.map((c) => ({
      ...c,
      file: relative(GEYSERITE_PATH, c.file),
    })),
  };
  const actionableJsonPath = join(OUTPUT_DIR, "actionable.json");
  await writeFile(actionableJsonPath, JSON.stringify(actionableJson, null, 2), "utf-8");
  console.log(`💾 Actionable JSON: ${actionableJsonPath}`);

  // Generate porting report
  const portingOutput = formatPortingReport(missingHeaders, macroCalls, translatorStatuses, javaFileCoverage, portingStats, rustOnlyFiles, notPorted, references.unknown, orphanFiles);
  const portingPath = join(OUTPUT_DIR, "porting.txt");
  await writeFile(portingPath, portingOutput, "utf-8");
  console.log(`💾 Porting report: ${portingPath}`);

  // Generate porting JSON
  const portingJson = {
    generated: new Date().toISOString(),
    stats: portingStats,
    missingHeaders: missingHeaders.map((h) => ({
      ...h,
      file: relative(GEYSERITE_PATH, h.file),
    })),
    rustOnlyFiles,
    unknownJavaRefs: references.unknown,
    orphanFiles: orphanFiles.map((it) => relative(GEYSERITE_PATH, it)),
    macroCalls: macroCalls.map((m) => ({
      ...m,
      file: relative(GEYSERITE_PATH, m.file),
    })),
    translators: translatorStatuses.map((t) => ({
      ...t,
      javaPath: relative(GEYSER_PATH, t.javaPath),
      rustPath: t.rustPath ? relative(GEYSERITE_PATH, t.rustPath) : null,
    })),
    javaFileCoverage: javaFileCoverage.map((f) => ({
      ...f,
    })),
  };
  const portingJsonPath = join(OUTPUT_DIR, "porting.json");
  await writeFile(portingJsonPath, JSON.stringify(portingJson, null, 2), "utf-8");
  console.log(`💾 Porting JSON: ${portingJsonPath}`);

  // Generate dependencies JSON (separate file for detailed dependency analysis)
  const depsJson = {
    generated: new Date().toISOString(),
    stats: {
      totalFiles: dependencies.length,
      ported: dependencies.filter((d) => d.ported).length,
      readyToPort: readyToPort.length,
      blocked: blockedFiles.length,
      notPorted: notPorted.length,
    },
    notPorted: notPorted.map(({ javaPath, notPortedReason }) => ({ javaPath, reason: notPortedReason })),
    readyToPort: readyToPort.map((d) => ({
      javaFile: d.javaFile,
      javaPath: d.javaPath,
      priority: d.priority,
      importedBy: d.importedBy,
    })),
    blocked: blockedFiles.map((d) => ({
      javaFile: d.javaFile,
      javaPath: d.javaPath,
      unportedDeps: d.unportedDeps,
      priority: d.priority,
    })),
    allDependencies: dependencies.map((d) => ({
      ...d,
    })),
  };
  const depsJsonPath = join(OUTPUT_DIR, "dependencies.json");
  await writeFile(depsJsonPath, JSON.stringify(depsJson, null, 2), "utf-8");
  console.log(`💾 Dependencies JSON: ${depsJsonPath}`);

  // Generate stubs report
  const stubsOutput = formatStubsReport(stubFunctions, stubStats);
  const stubsPath = join(OUTPUT_DIR, "stubs.txt");
  await writeFile(stubsPath, stubsOutput, "utf-8");
  console.log(`💾 Stubs report: ${stubsPath}`);

  // Generate stubs JSON
  const stubsJson = {
    generated: new Date().toISOString(),
    stats: stubStats,
    stubs: stubFunctions.map((s) => ({
      ...s,
      file: relative(GEYSERITE_PATH, s.file),
    })),
  };
  const stubsJsonPath = join(OUTPUT_DIR, "stubs.json");
  await writeFile(stubsJsonPath, JSON.stringify(stubsJson, null, 2), "utf-8");
  console.log(`💾 Stubs JSON: ${stubsJsonPath}`);

  // Generate SVG progress badge
  const svg = generateStatsSVG({
    ...portingStats,
    stubs: stubStats.total,
    filesToPort: portingStats.javaFilesMissing,
    actionableItems: actionableStats.total,
    rustLoc: stats.locImpl,    // Implementation LOC only (excludes tests)
    rustTests: stats.tests,
    javaLoc: 116483, // Java Geyser core/src/main LOC (implementation only)
    javaTests: 40    // Java Geyser core tests
  });
  const svgPath = join(OUTPUT_DIR, SVG_FILENAME);
  await writeFile(svgPath, svg, "utf-8");
  console.log(`💾 SVG Progress: ${svgPath}`);

  // Upload to Gist if requested
  if (CONFIG.uploadGist) {
    await uploadToGist(svgPath, SVG_FILENAME);
  }

  // Check mode: validate port completeness and exit with error if incomplete
  if (CONFIG.checkMode) {
    console.log("\n🔍 CHECK MODE: Validating port completeness...\n");
    
    const issues: string[] = [];
    
    // LOW findings have a known reason or are notes, like the LOW stubs below
    const openComments = actionableComments.filter((it) => it.severity !== "low");
    if (openComments.length > 0) {
      issues.push(`❌ ${openComments.length} actionable comments (TODOs, placeholders, incomplete markers)`);
    }
    
    // Check for HIGH severity stub functions only (LOW/MEDIUM are informational)
    const highSeverityStubs = stubFunctions.filter(s => s.severity === "high");
    if (highSeverityStubs.length > 0) {
      issues.push(`❌ ${highSeverityStubs.length} HIGH severity stub functions (silent None/Default returns)`);
    }
    
    // Check for unimplemented/todo macros WITHOUT messages (only those block CI)
    // Macros WITH messages are informational (like HIGH→LOW severity for stubs)
    const blockingMacros = macroCalls.filter(m =>
      (m.macro === "todo" || m.macro === "unimplemented") &&
      m.message === "(no message)"
    );
    if (blockingMacros.length > 0) {
      issues.push(`❌ ${blockingMacros.length} todo!/unimplemented! macros without explanatory messages`);
    }
    
    // Check for files ready to port (work remaining)
    const open = readyToPort.length + blockedFiles.length;
    if (open > 0) {
      issues.push(`❌ ${open} Java files without a port (${readyToPort.length} have all dependencies)`);
    }
    
    if (wrongRefs > 0) {
      issues.push(`❌ ${wrongRefs} headers name a Java file that no upstream has`);
    }

    if (orphanFiles.length > 0) {
      issues.push(`❌ ${orphanFiles.length} files that are never compiled`);
    }

    // Check for missing ported file headers
    if (missingHeaders.length > 0) {
      issues.push(`❌ ${missingHeaders.length} Rust files missing "Ported from:" headers`);
    }
    
    if (issues.length > 0) {
      console.log("PORT INCOMPLETE:\n");
      issues.forEach(issue => console.log(`  ${issue}`));
      console.log("\nRun without --check to see full reports.");
      process.exit(1);
    } else {
      console.log("✅ PORT COMPLETE: No issues found!");
      process.exit(0);
    }
  }
}

main().catch(console.error);
