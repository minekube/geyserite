#!/usr/bin/env bun

import { readdir, readFile, writeFile, mkdir } from "fs/promises";
import { join, relative, extname, basename } from "path";
import { generateStatsSVG, SVG_FILENAME, uploadToGist } from "./generate-svg.ts";
import { extractPortedFromHeaders, buildJavaRefSet, normalizeJavaRef } from "./ported-from-parser.ts";

// =============================================================================
// Types
// =============================================================================

interface CommentEntry {
  file: string;
  line: number;
  type: "line" | "block" | "doc" | "doc-block";
  content: string;
}

interface ActionableComment extends CommentEntry {
  category: "todo" | "skip" | "placeholder" | "incomplete" | "underscore_arg";
  severity: "high" | "medium" | "low";
}

interface MacroCall {
  file: string;
  line: number;
  macro: "unimplemented" | "todo" | "panic";
  message: string;
}

interface MissingHeader {
  file: string;
  reason: string;
}

interface TranslatorStatus {
  javaName: string;
  javaPath: string;
  rustName: string | null;
  rustPath: string | null;
  ported: boolean;
}

interface JavaFileCoverage {
  javaFile: string;
  javaPath: string;
  rustFile: string | null;
  rustPath: string | null;
  ported: boolean;
}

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

interface StubFunction {
  file: string;
  line: number;
  name: string;
  signature: string;
  stubType: "empty" | "default_return" | "panic_unimplemented" | "single_line_trivial";
  returnExpr: string | null;
  severity: "high" | "medium" | "low";
}

interface StubStats {
  total: number;
  emptyBodies: number;
  defaultReturns: number;
  panicUnimplemented: number;
  singleLineTrivial: number;
  highSeverity: number;
  mediumSeverity: number;
  lowSeverity: number;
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
  let verbose = false;
  let checkMode = false;
  let uploadGist = false;
  
  for (let i = 0; i < args.length; i++) {
    const arg = args[i];
    
    if (arg === "--verbose" || arg === "-v") {
      verbose = true;
    } else if (arg === "--check" || arg === "-c") {
      checkMode = true;
    } else if (arg === "--upload-gist" || arg === "-u") {
      uploadGist = true;
    } else if (arg === "--target" || arg === "-t") {
      targetDir = args[++i];
    } else if (arg === "--output" || arg === "-o") {
      outputDir = args[++i];
    } else if (arg === "--help" || arg === "-h") {
      console.log(`
Usage: bun run extract.ts [options]

Options:
  -t, --target <dir>   Directory to analyze (default: ../../geyserite)
  -o, --output <dir>   Output directory (default: ./output, or /tmp/comment-extract-XXX if custom target)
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
    geyserPath: defaultGeyser,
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

// Entry points for standalone CLI (excluding GUI)
const STANDALONE_ENTRY_POINTS = [
  "bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java",
  "bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneLogger.java",
  "bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneDumpInfo.java",
];

// Patterns to EXCLUDE from dependency tracing (GUI, other platforms)
const EXCLUDED_IMPORT_PATTERNS = [
  /\.gui\./,                    // Standalone GUI
  /\.platform\.spigot\./,       // Spigot platform
  /\.platform\.bungeecord\./,   // BungeeCord platform
  /\.platform\.velocity\./,     // Velocity platform
  /\.platform\.viaproxy\./,     // ViaProxy platform
  /\.platform\.fabric\./,       // Fabric mod
  /\.platform\.neoforge\./,     // NeoForge mod
  /\.platform\.mod\./,          // Generic mod platform
];

// Patterns to EXCLUDE from ready-to-port list (out of scope for porting)
const EXCLUDED_FROM_READY_TO_PORT_PATTERNS = [
  // Platform-specific interfaces
  /\/GeyserLogger\.java$/,           // Logger interface implemented per platform, not standalone

  // Configurate-specific (Rust uses serde_yaml)
  /\/ConfigLoader\.java$/,            // Java configurate loader
  /\/ConfigMigrations\.java$/,        // Java configurate migration system
  /\/ConfigurationCommentMover\.java$/, // Java configurate comment preservation
  /\/ExcludePlatform\.java$/,         // Annotation processor for platform-specific config
  /\/GeyserPluginConfig\.java$/,      // Plugin platform config (not standalone)
  /\/GeyserRemoteConfig\.java$/,      // Remote config interface (Rust uses unified GeyserConfig)
  /\/LowercaseEnumSerializer\.java$/, // Java configurate serializer
  /\/PluginSpecific\.java$/,          // Annotation for plugin-specific config

  // Command framework (requires full command system)
  /\/command\/defaults\/\w+Command\.java$/, // Command implementations
  /\/command\/\w+Command\.java$/,    // Any command in command package
  /\/extension\/command\//,           // Extension command infrastructure
  /CommandManager\.java$/,            // Command manager infrastructure

  // Netty-specific infrastructure (Rust uses tokio + rak-rs)
  /\/netty\/handler\/Rak.*\.java$/,   // RakNet channel handlers (rak-rs handles internally)
  /\/netty\/Bootstraps\.java$/,       // Netty bootstrap configuration
  /\/netty\/.*ChannelWrapper.*\.java$/, // Netty channel wrappers
  /\/netty\/DefaultChannelPipelinePublic\.java$/, // Netty pipeline utility
  /\/netty\/GeyserInjector\.java$/,   // Plugin injector (plugin platforms only)
  /\/netty\/IoHandlerWrapper\.java$/, // Netty IO handler
  /\/netty\/LocalSession\.java$/,     // Local server session (plugin mode)
];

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
  
  let className = match[1].trim();
  
  // Handle static imports - get class part only
  const parts = className.split(".");
  const classNameParts: string[] = [];
  for (const part of parts) {
    classNameParts.push(part);
    if (part[0] === part[0]?.toUpperCase() && part[0] !== part[0]?.toLowerCase()) {
      const nextIdx = parts.indexOf(part) + 1;
      if (nextIdx < parts.length) {
        const nextPart = parts[nextIdx];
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
  
  let className = match[1].trim();
  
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
        const nextPart = parts[nextIdx];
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
// Patterns
// =============================================================================

// Patterns for actionable comments (from CLAUDE.md)
const ACTIONABLE_PATTERNS: {
  pattern: RegExp;
  category: ActionableComment["category"];
  severity: ActionableComment["severity"];
}[] = [
  // High severity - explicit incomplete markers
  { pattern: /\bTODO\b/i, category: "todo", severity: "high" },
  { pattern: /\bFIXME\b/i, category: "todo", severity: "high" },
  { pattern: /\bHACK\b/i, category: "todo", severity: "high" },
  { pattern: /in a full implementation/i, category: "placeholder", severity: "high" },
  { pattern: /for now,?\s+we/i, category: "placeholder", severity: "high" },
  { pattern: /implement this properly/i, category: "incomplete", severity: "high" },
  { pattern: /not yet implemented/i, category: "incomplete", severity: "high" },
  { pattern: /needs? implementation/i, category: "incomplete", severity: "high" },

  // Medium severity - skip/temporary markers
  { pattern: /skip\s+for\s+now/i, category: "skip", severity: "medium" },
  { pattern: /skipping/i, category: "skip", severity: "medium" },
  { pattern: /skipped/i, category: "skip", severity: "medium" },
  { pattern: /temporary/i, category: "placeholder", severity: "medium" },
  { pattern: /placeholder/i, category: "placeholder", severity: "medium" },
  { pattern: /stub/i, category: "placeholder", severity: "medium" },
  { pattern: /not\s+(?:fully\s+)?ported/i, category: "incomplete", severity: "medium" },
  { pattern: /partial(?:ly)?\s+(?:impl|port)/i, category: "incomplete", severity: "medium" },

  // Low severity - notes and warnings
  { pattern: /\bXXX\b/, category: "todo", severity: "low" },
  { pattern: /\bNOTE\b/, category: "todo", severity: "low" },
  { pattern: /\bWARN(?:ING)?\b/, category: "todo", severity: "low" },
];

// Patterns for unimplemented macros
const MACRO_PATTERNS = [
  { pattern: /\bunimplemented!\s*\(\s*(?:"([^"]*)")?\s*\)/, macro: "unimplemented" as const },
  { pattern: /\btodo!\s*\(\s*(?:"([^"]*)")?\s*\)/, macro: "todo" as const },
  { pattern: /\bpanic!\s*\(\s*"([^"]*(?:not implemented|unimplemented)[^"]*)"\s*\)/i, macro: "panic" as const },
];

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
// Comment Extraction
// =============================================================================

function extractComments(content: string, filePath: string): CommentEntry[] {
  const comments: CommentEntry[] = [];
  const lines = content.split("\n");

  let inBlockComment = false;
  let blockCommentStart = 0;
  let blockCommentContent: string[] = [];
  let blockCommentType: "block" | "doc-block" = "block";

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const lineNum = i + 1;

    if (inBlockComment) {
      const endIdx = line.indexOf("*/");
      if (endIdx !== -1) {
        blockCommentContent.push(line.substring(0, endIdx).trim());
        comments.push({
          file: filePath,
          line: blockCommentStart,
          type: blockCommentType,
          content: blockCommentContent.filter((l) => l.length > 0).join("\n"),
        });
        inBlockComment = false;
        blockCommentContent = [];

        const remaining = line.substring(endIdx + 2);
        if (remaining.trim()) {
          const moreComments = extractLineComments(remaining, filePath, lineNum);
          comments.push(...moreComments);
        }
      } else {
        let cleanedLine = line.trim();
        if (cleanedLine.startsWith("*")) {
          cleanedLine = cleanedLine.substring(1).trim();
        }
        blockCommentContent.push(cleanedLine);
      }
      continue;
    }

    // Check for doc block comments (/** ... */)
    const docBlockMatch = line.match(/\/\*\*(?!\*)/);
    if (docBlockMatch) {
      const startIdx = line.indexOf("/**");
      const endIdx = line.indexOf("*/", startIdx + 3);

      if (endIdx !== -1) {
        const commentContent = line.substring(startIdx + 3, endIdx).trim();
        if (commentContent) {
          comments.push({
            file: filePath,
            line: lineNum,
            type: "doc-block",
            content: commentContent,
          });
        }
      } else {
        inBlockComment = true;
        blockCommentStart = lineNum;
        blockCommentType = "doc-block";
        const afterStart = line.substring(startIdx + 3).trim();
        if (afterStart) {
          blockCommentContent.push(afterStart);
        }
      }
      continue;
    }

    // Check for regular block comments (/* ... */)
    const blockMatch = line.match(/\/\*(?!\*)/);
    if (blockMatch) {
      const startIdx = line.indexOf("/*");
      const endIdx = line.indexOf("*/", startIdx + 2);

      if (endIdx !== -1) {
        const commentContent = line.substring(startIdx + 2, endIdx).trim();
        if (commentContent) {
          comments.push({
            file: filePath,
            line: lineNum,
            type: "block",
            content: commentContent,
          });
        }
      } else {
        inBlockComment = true;
        blockCommentStart = lineNum;
        blockCommentType = "block";
        const afterStart = line.substring(startIdx + 2).trim();
        if (afterStart) {
          blockCommentContent.push(afterStart);
        }
      }
      continue;
    }

    comments.push(...extractLineComments(line, filePath, lineNum));
  }

  return comments;
}

function extractLineComments(
  line: string,
  filePath: string,
  lineNum: number
): CommentEntry[] {
  const comments: CommentEntry[] = [];

  // Check for doc comments (/// or //!)
  const docMatch = line.match(/^\s*(\/\/\/|\/\/!)\s*(.*)/);
  if (docMatch) {
    const content = docMatch[2].trim();
    if (content) {
      comments.push({
        file: filePath,
        line: lineNum,
        type: "doc",
        content,
      });
    }
    return comments;
  }

  // Check for regular line comments (//)
  let inString = false;
  let stringChar = "";
  let escaped = false;

  for (let i = 0; i < line.length - 1; i++) {
    const char = line[i];
    const nextChar = line[i + 1];

    if (escaped) {
      escaped = false;
      continue;
    }

    if (char === "\\") {
      escaped = true;
      continue;
    }

    if (!inString && (char === '"' || char === "'")) {
      inString = true;
      stringChar = char;
      continue;
    }

    if (inString && char === stringChar) {
      inString = false;
      continue;
    }

    if (!inString && char === "/" && nextChar === "/") {
      const content = line.substring(i + 2).trim();
      if (content) {
        comments.push({
          file: filePath,
          line: lineNum,
          type: "line",
          content,
        });
      }
      break;
    }
  }

  return comments;
}

function findUnderscoreArgs(
  content: string,
  filePath: string
): ActionableComment[] {
  const actionable: ActionableComment[] = [];
  const lines = content.split("\n");

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const lineNum = i + 1;

    // Look for function definitions with underscore-prefixed parameters
    const fnMatch = line.match(/fn\s+(\w+)/);
    if (fnMatch) {
      // Match underscore-prefixed params: must have word boundary before underscore
      // This prevents matching snake_case names like "java_id"
      const underscoreParams = line.match(/\b_(\w+)\s*:/g);
      if (underscoreParams) {
        for (const param of underscoreParams) {
          const paramName = param.replace(/\s*:$/, "").trim();
          actionable.push({
            file: filePath,
            line: lineNum,
            type: "line",
            content: `Unused parameter ${paramName} in function ${fnMatch[1]} - may indicate missing port`,
            category: "underscore_arg",
            severity: "medium",
          });
        }
      }
    }
  }

  return actionable;
}

function classifyComment(comment: CommentEntry): ActionableComment | null {
  for (const { pattern, category, severity } of ACTIONABLE_PATTERNS) {
    if (pattern.test(comment.content)) {
      return {
        ...comment,
        category,
        severity,
      };
    }
  }
  return null;
}

// =============================================================================
// NEW: Macro Detection (unimplemented!, todo!, panic!)
// =============================================================================

function findMacroCalls(content: string, filePath: string): MacroCall[] {
  const macroCalls: MacroCall[] = [];
  const lines = content.split("\n");

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const lineNum = i + 1;

    for (const { pattern, macro } of MACRO_PATTERNS) {
      const match = line.match(pattern);
      if (match) {
        macroCalls.push({
          file: filePath,
          line: lineNum,
          macro,
          message: match[1] || "(no message)",
        });
      }
    }
  }

  return macroCalls;
}

// =============================================================================
// NEW: Missing Header Detection
// =============================================================================

function checkForPortedHeader(content: string, filePath: string): MissingHeader | null {
  // Only check geyserite-core files (the main port)
  const relPath = relative(GEYSERITE_PATH, filePath);
  if (!relPath.startsWith("crates/geyserite-core/")) {
    return null;
  }

  // Skip mod.rs files - they're just module declarations
  if (basename(filePath) === "mod.rs" || basename(filePath) === "lib.rs") {
    return null;
  }

  // Check for "Ported from:" in the first 30 lines
  const lines = content.split("\n").slice(0, 30);
  const hasPortedFrom = lines.some((line) =>
    /ported\s+from:/i.test(line)
  );

  if (!hasPortedFrom) {
    return {
      file: filePath,
      reason: "Missing 'Ported from:' header - cannot trace back to Java source",
    };
  }

  return null;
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

async function compareTranslators(): Promise<TranslatorStatus[]> {
  const javaTranslators = await findJavaTranslators();
  const rustTranslators = await findRustTranslators();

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

async function extractPortedFromReferences(): Promise<Map<string, string>> {
  // Map of Java path -> Rust file that references it
  const references = new Map<string, string>();

  for await (const filePath of walkDir(GEYSERITE_PATH)) {
    try {
      const content = await readFile(filePath, "utf-8");
      const refs = extractPortedFromHeaders(content);
      
      for (const javaRef of refs) {
        references.set(javaRef, filePath);
      }
    } catch {
      // Skip files that can't be read
    }
  }

  return references;
}

async function compareJavaFileCoverage(reachableFiles: Set<string>): Promise<JavaFileCoverage[]> {
  const javaFiles = await findJavaGeyserFiles(reachableFiles);
  const portedRefs = await extractPortedFromReferences();

  const coverage: JavaFileCoverage[] = [];

  for (const [javaRelPath, javaFullPath] of javaFiles) {
    const javaFileName = basename(javaRelPath, ".java");

    // Normalize Java path by removing source root prefix (api/src/main/java/, core/src/main/java/, etc.)
    // This allows matching against "Ported from:" headers which use org/geysermc/... format
    const normalizedJavaPath = javaRelPath
      .replace(/^api\/src\/main\/java\//, "")
      .replace(/^core\/src\/main\/java\//, "")
      .replace(/^bootstrap\/standalone\/src\/main\/java\//, "");

    // Check if any Rust file references this Java file
    let rustPath: string | null = null;

    // Try exact path match (with normalized path)
    if (portedRefs.has(javaRelPath)) {
      rustPath = portedRefs.get(javaRelPath)!;
    } else if (portedRefs.has(normalizedJavaPath)) {
      rustPath = portedRefs.get(normalizedJavaPath)!;
    } else {
      // Try matching by filename in the reference
      for (const [ref, rPath] of portedRefs) {
        if (ref.endsWith(`/${javaFileName}.java`) || ref === `${javaFileName}.java`) {
          rustPath = rPath;
          break;
        }
      }
    }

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
          const importPath = match[1].replace(/\./g, "/");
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

    // Check if this file matches any exclusion pattern
    const isExcluded = EXCLUDED_FROM_READY_TO_PORT_PATTERNS.some(pattern => pattern.test(relPath));
    if (isExcluded) {
      dep.readyToPort = false; // Excluded from porting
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
// NEW: Stub/Empty Implementation Detection
// =============================================================================

// Patterns for detecting stub implementations
const STUB_RETURN_PATTERNS = [
  // High severity - clearly placeholder returns
  { pattern: /^\s*None\s*$/, severity: "high" as const, desc: "None" },
  { pattern: /^\s*Ok\s*\(\s*\(\s*\)\s*\)\s*$/, severity: "high" as const, desc: "Ok(())" },
  { pattern: /^\s*Ok\s*\(\s*\)\s*$/, severity: "high" as const, desc: "Ok()" },
  { pattern: /^\s*Default::default\s*\(\s*\)\s*$/, severity: "high" as const, desc: "Default::default()" },
  { pattern: /^\s*Vec::new\s*\(\s*\)\s*$/, severity: "high" as const, desc: "Vec::new()" },
  { pattern: /^\s*String::new\s*\(\s*\)\s*$/, severity: "high" as const, desc: "String::new()" },
  { pattern: /^\s*HashMap::new\s*\(\s*\)\s*$/, severity: "high" as const, desc: "HashMap::new()" },
  { pattern: /^\s*""\s*\.to_string\s*\(\s*\)\s*$/, severity: "high" as const, desc: '"".to_string()' },
  { pattern: /^\s*String::from\s*\(\s*""\s*\)\s*$/, severity: "high" as const, desc: 'String::from("")' },
  
  // Medium severity - might be intentional but suspicious
  { pattern: /^\s*0\s*$/, severity: "medium" as const, desc: "0" },
  { pattern: /^\s*0\.0\s*$/, severity: "medium" as const, desc: "0.0" },
  { pattern: /^\s*false\s*$/, severity: "medium" as const, desc: "false" },
  { pattern: /^\s*true\s*$/, severity: "low" as const, desc: "true" },
  { pattern: /^\s*-1\s*$/, severity: "medium" as const, desc: "-1" },
  { pattern: /^\s*1\s*$/, severity: "low" as const, desc: "1" },
  
  // Self returns in builders (often stubs)
  { pattern: /^\s*self\s*$/, severity: "low" as const, desc: "self" },
];

// Function names that are typically valid minimal implementations (not stubs)
const SKIP_FUNCTION_NAMES = new Set([
  // Serde Serializer trait methods - often intentionally minimal
  "serialize_element",
  "serialize_key", 
  "serialize_value",
  "serialize_field",
  "serialize_entry",
  "end",
  // Serde Deserializer trait methods
  "deserialize_element",
  "next_key",
  "next_value",
  "next_key_seed",
  "next_value_seed",
  "next_element",
  "next_element_seed",
  "size_hint",
  // Common factory patterns that intentionally return None/empty
  "empty",
  "none",
  "nil",
  // Common Rust trait methods that are often minimal
  "drop",
  "clone",
  "clone_from",
  "fmt",
  "hash",
  "eq",
  "ne",
  "partial_cmp",
  "cmp",
  "lt",
  "le",
  "gt",
  "ge",
  // Iterator trait
  "next",
  // AsRef/AsMut/Deref patterns
  "as_ref",
  "as_mut",
  "deref",
  "deref_mut",
  "borrow",
  "borrow_mut",
  // From/Into
  "from",
  "into",
  // Display
  "to_string",
]);

// File path patterns where minimal implementations are expected
const SKIP_FILE_PATTERNS = [
  /\/ser\.rs$/,           // Serializer implementations
  /\/de\.rs$/,            // Deserializer implementations
  /serializ/i,            // Serialization-related files
  /deserializ/i,          // Deserialization-related files
];

function findStubFunctions(content: string, filePath: string): StubFunction[] {
  const stubs: StubFunction[] = [];
  const lines = content.split("\n");
  
  // Check if this is a serialization file (more lenient with Ok(()) returns)
  const isSerdeFile = SKIP_FILE_PATTERNS.some(p => p.test(filePath));
  
  // Track if we're inside a #[cfg(test)] block
  let testModuleDepth = 0;
  
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    
    // Track entering/exiting #[cfg(test)] modules
    if (line.includes("#[cfg(test)]")) {
      // Next mod block is a test module
      testModuleDepth++;
    }
    
    // Simple brace tracking for test module scope (approximate)
    if (testModuleDepth > 0) {
      if (line.includes("mod ") && line.includes("{")) {
        // Inside test module, skip until end
      }
      // Check for end of test module (very simplified)
      if (line.match(/^}\s*$/) && testModuleDepth > 0) {
        testModuleDepth--;
      }
    }
    
    // Skip functions inside test modules
    if (testModuleDepth > 0) {
      i++;
      continue;
    }
    
    // Look for function definitions
    const fnMatch = line.match(/^\s*(pub\s+)?(async\s+)?fn\s+(\w+)\s*(?:<[^>]*>)?\s*\(/);
    if (fnMatch) {
      const fnName = fnMatch[3];
      const fnStartLine = i + 1;
      
      // Skip test functions and common non-stub patterns
      if (fnName.startsWith("test_") || fnName === "new" || fnName === "default") {
        i++;
        continue;
      }
      
      // Skip known trait method names that are typically valid minimal implementations
      if (SKIP_FUNCTION_NAMES.has(fnName)) {
        i++;
        continue;
      }
      
      // Check for doc comments indicating default/intentional behavior
      // Look at previous lines for doc comments
      let hasDefaultDocComment = false;
      for (let j = Math.max(0, i - 5); j < i; j++) {
        const prevLine = lines[j];
        if (prevLine.includes("///") || prevLine.includes("//!")) {
          const docLower = prevLine.toLowerCase();
          if (docLower.includes("default") || 
              docLower.includes("returns none if") ||
              docLower.includes("returns `none` if") ||
              docLower.includes("may return none") ||
              docLower.includes("if this is a") ||     // "Get X if this is a Y"
              docLower.includes("if this is an") ||    // "Get X if this is an Y"
              docLower.includes("optional") ||
              docLower.includes("not implemented") ||
              docLower.includes("not supported")) {
            hasDefaultDocComment = true;
            break;
          }
        }
      }
      
      if (hasDefaultDocComment) {
        i++;
        continue;
      }
      
      // Check if this function is inside an impl block for a specific type that 
      // legitimately returns None (e.g., ConsoleCommandSource returning None for connection)
      // Look backwards for impl block to see if it's a "Console" or "Dummy" type
      let isLegitimateNoneImpl = false;
      for (let j = i - 1; j >= Math.max(0, i - 30); j--) {
        const prevLine = lines[j];
        const implMatch = prevLine.match(/impl\s+\w+\s+for\s+(\w+)/);
        if (implMatch) {
          const typeName = implMatch[1].toLowerCase();
          // Console/Dummy/Mock/Stub/Empty types legitimately return None
          if (typeName.includes("console") || 
              typeName.includes("dummy") || 
              typeName.includes("mock") ||
              typeName.includes("stub") ||
              typeName.includes("empty") ||
              typeName.includes("noop") ||
              typeName.includes("null")) {
            isLegitimateNoneImpl = true;
          }
          break;
        }
        // Stop if we hit another fn definition
        if (prevLine.match(/^\s*(pub\s+)?(async\s+)?fn\s+\w+/)) {
          break;
        }
      }
      
      if (isLegitimateNoneImpl) {
        i++;
        continue;
      }
      
      // Find the line with the opening brace
      let braceLineIdx = i;
      let signature = line;
      
      // Collect full signature until we find the opening brace
      while (braceLineIdx < lines.length && !lines[braceLineIdx].includes("{")) {
        if (braceLineIdx > i) {
          signature += " " + lines[braceLineIdx].trim();
        }
        braceLineIdx++;
      }
      
      // Check if we found the brace
      if (braceLineIdx >= lines.length) {
        i++;
        continue;
      }
      
      // Add the brace line to signature if needed
      if (braceLineIdx > i) {
        signature += " " + lines[braceLineIdx].trim();
      }
      
      const braceLine = lines[braceLineIdx];
      const bracePos = braceLine.indexOf("{");
      if (bracePos === -1) {
        i++;
        continue;
      }
      
      // Extract body content
      let bodyContent = "";
      let braceCount = 1;
      
      // Get content after opening brace on same line
      const afterBrace = braceLine.substring(bracePos + 1);
      bodyContent = afterBrace;
      braceCount += (afterBrace.match(/\{/g) || []).length - (afterBrace.match(/\}/g) || []).length;
      
      let k = braceLineIdx + 1;
      while (k < lines.length && braceCount > 0) {
        const bodyLine = lines[k];
        braceCount += (bodyLine.match(/\{/g) || []).length - (bodyLine.match(/\}/g) || []).length;
        if (braceCount > 0) {
          bodyContent += "\n" + bodyLine;
        } else {
          // Add content before closing brace
          const closeBraceIdx = bodyLine.lastIndexOf("}");
          if (closeBraceIdx > 0) {
            bodyContent += "\n" + bodyLine.substring(0, closeBraceIdx);
          }
        }
        k++;
      }
      
      // Analyze the body
      const trimmedBody = bodyContent.trim();
      
      // Check for empty body
      if (trimmedBody === "" || trimmedBody === "()") {
        stubs.push({
          file: filePath,
          line: fnStartLine,
          name: fnName,
          signature: signature.substring(0, Math.min(signature.indexOf("{"), 100)).trim(),
          stubType: "empty",
          returnExpr: null,
          severity: "high",
        });
        i = k;
        continue;
      }
      
      // Check for single-line return of stub value
      const singleLineMatch = trimmedBody.match(/^(?:return\s+)?(.+?);?\s*$/s);
      if (singleLineMatch) {
        const returnExpr = singleLineMatch[1].trim();
        
        // In serde files, Ok(()) is often a valid implementation, skip it
        if (isSerdeFile && /^\s*Ok\s*\(\s*\(\s*\)\s*\)\s*$/.test(returnExpr)) {
          i = k;
          continue;
        }
        
        // Check against stub patterns
        for (const { pattern, severity, desc } of STUB_RETURN_PATTERNS) {
          if (pattern.test(returnExpr)) {
            stubs.push({
              file: filePath,
              line: fnStartLine,
              name: fnName,
              signature: signature.substring(0, Math.min(signature.indexOf("{"), 100)).trim(),
              stubType: "default_return",
              returnExpr: desc,
              severity,
            });
            break;
          }
        }
      }
      
      // Check for panic/unimplemented/todo in body
      if (/\b(panic!|unimplemented!|todo!)\s*\(/.test(trimmedBody)) {
        // Only flag if it's the main logic (not in error handling)
        const nonCommentBody = trimmedBody.replace(/\/\/.*$/gm, "").replace(/\/\*[\s\S]*?\*\//g, "");
        if (/^\s*(panic!|unimplemented!|todo!)\s*\(/.test(nonCommentBody)) {
          stubs.push({
            file: filePath,
            line: fnStartLine,
            name: fnName,
            signature: signature.substring(0, Math.min(signature.indexOf("{"), 100)).trim(),
            stubType: "panic_unimplemented",
            returnExpr: trimmedBody.match(/(panic!|unimplemented!|todo!)\s*\([^)]*\)/)?.[0] || null,
            severity: "high",
          });
        }
      }
      
      i = k;
    } else {
      i++;
    }
  }
  
  return stubs;
}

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
                          stub.stubType === "default_return" ? `RETURNS ${stub.returnExpr}` :
                          stub.stubType === "panic_unimplemented" ? "PANIC/TODO" : "TRIVIAL";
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
  stats: PortingStats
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

  // Scan all Rust files
  for await (const filePath of walkDir(GEYSERITE_PATH)) {
    stats.filesScanned++;

    if (VERBOSE) {
      console.log(`  Scanning: ${relative(GEYSERITE_PATH, filePath)}`);
    }

    try {
      const content = await readFile(filePath, "utf-8");

      // Count LOC (non-empty lines)
      const lines = content.split("\n");
      const fileLoc = lines.filter(l => l.trim().length > 0).length;
      stats.locTotal += fileLoc;
      
      // Determine if this is a test file or has test code
      const isTestFile = filePath.includes("/tests/") || filePath.endsWith("_test.rs");
      const testCount = (content.match(/#\[(tokio::)?test\]/g) || []).length;
      stats.tests += testCount;
      
      if (isTestFile) {
        // Entire file is test code
        stats.locTests += fileLoc;
      } else if (testCount > 0) {
        // Mixed file: estimate test LOC based on #[cfg(test)] blocks
        // Find lines inside #[cfg(test)] modules
        let inTestModule = false;
        let testModuleDepth = 0;
        let testLinesInFile = 0;
        for (const line of lines) {
          const trimmed = line.trim();
          if (trimmed.includes("#[cfg(test)]")) {
            inTestModule = true;
            testModuleDepth = 0;
          }
          if (inTestModule) {
            if (trimmed.length > 0) testLinesInFile++;
            testModuleDepth += (trimmed.match(/\{/g) || []).length;
            testModuleDepth -= (trimmed.match(/\}/g) || []).length;
            if (testModuleDepth < 0) {
              inTestModule = false;
              testModuleDepth = 0;
            }
          }
        }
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

      // Find underscore args
      const underscoreArgs = findUnderscoreArgs(content, filePath);
      actionableComments.push(...underscoreArgs);

      // Find macro calls
      const fileMacroCalls = findMacroCalls(content, filePath);
      macroCalls.push(...fileMacroCalls);

      // Check for missing headers
      const missingHeader = checkForPortedHeader(content, filePath);
      if (missingHeader) {
        missingHeaders.push(missingHeader);
      }

      // Find stub functions
      const fileStubs = findStubFunctions(content, filePath);
      stubFunctions.push(...fileStubs);
    } catch (err) {
      console.error(`  ⚠️  Error reading ${filePath}:`, err);
    }
  }

  stats.totalComments = allComments.length;

  // Calculate stub stats
  const stubStats: StubStats = {
    total: stubFunctions.length,
    emptyBodies: stubFunctions.filter((s) => s.stubType === "empty").length,
    defaultReturns: stubFunctions.filter((s) => s.stubType === "default_return").length,
    panicUnimplemented: stubFunctions.filter((s) => s.stubType === "panic_unimplemented").length,
    singleLineTrivial: stubFunctions.filter((s) => s.stubType === "single_line_trivial").length,
    highSeverity: stubFunctions.filter((s) => s.severity === "high").length,
    mediumSeverity: stubFunctions.filter((s) => s.severity === "medium").length,
    lowSeverity: stubFunctions.filter((s) => s.severity === "low").length,
  };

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

  // Get translator comparison
  console.log("📊 Comparing Java/Rust translators...");
  const translatorStatuses = await compareTranslators();

  // Get Java file coverage (filtered by standalone reachability)
  console.log("📂 Checking Java file coverage...");
  const javaFileCoverage = await compareJavaFileCoverage(standaloneReachable);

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
  const blockedFiles = dependencies.filter((d) => !d.readyToPort && !d.ported);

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
  const portingOutput = formatPortingReport(missingHeaders, macroCalls, translatorStatuses, javaFileCoverage, portingStats);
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
    },
    readyToPort: readyToPort.map((d) => ({
      javaFile: d.javaFile,
      javaPath: d.javaPath,
      priority: d.priority,
      importedBy: d.importedBy,
    })),
    blocked: blockedFiles.slice(0, 100).map((d) => ({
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
    
    // Check for actionable comments (TODOs, placeholders, etc.)
    if (actionableComments.length > 0) {
      issues.push(`❌ ${actionableComments.length} actionable comments (TODOs, placeholders, incomplete markers)`);
    }
    
    // Check for stub functions
    if (stubFunctions.length > 0) {
      issues.push(`❌ ${stubFunctions.length} stub functions (silent None/Default returns)`);
    }
    
    // Check for unimplemented/todo macros
    const blockingMacros = macroCalls.filter(m => m.macro === "todo" || m.macro === "unimplemented");
    if (blockingMacros.length > 0) {
      issues.push(`❌ ${blockingMacros.length} todo!/unimplemented! macros`);
    }
    
    // Check for files ready to port (work remaining)
    if (readyToPort.length > 0) {
      issues.push(`❌ ${readyToPort.length} Java files ready to port (dependencies met)`);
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
