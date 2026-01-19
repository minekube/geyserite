/**
 * Type definitions for the port-analyzer
 */

// =============================================================================
// Comment Types
// =============================================================================

export interface CommentEntry {
  file: string;
  line: number;
  type: "line" | "block" | "doc" | "doc-block";
  content: string;
}

export interface ActionableComment extends CommentEntry {
  category: "todo" | "skip" | "placeholder" | "incomplete" | "underscore_arg";
  severity: "high" | "medium" | "low";
}

// =============================================================================
// Macro Types
// =============================================================================

export interface MacroCall {
  file: string;
  line: number;
  macro: "unimplemented" | "todo" | "panic";
  message: string;
}

// =============================================================================
// Header Types
// =============================================================================

export interface MissingHeader {
  file: string;
  reason: string;
}

// =============================================================================
// Translator Types
// =============================================================================

export interface TranslatorStatus {
  javaName: string;
  javaPath: string;
  rustName: string | null;
  rustPath: string | null;
  ported: boolean;
}

// =============================================================================
// Java Coverage Types
// =============================================================================

export interface JavaFileCoverage {
  javaFile: string;
  javaPath: string;
  rustFile: string | null;
  rustPath: string | null;
  ported: boolean;
}

// =============================================================================
// Dependency Types
// =============================================================================

export interface ExternalDep {
  javaPath: string;      // Full path within the upstream submodule
  upstream: string;      // Which upstream (e.g., "CloudburstMC/Protocol")
  rustCrate: string;     // Target Rust crate (e.g., "bedrock-protocol-rs")
  ported: boolean;       // Whether this specific file is ported
}

export interface JavaDependency {
  javaFile: string;
  javaPath: string;
  ported: boolean;
  imports: string[];              // Internal Geyser files this depends on
  externalImports: ExternalDep[]; // External upstream files this depends on
  importedBy: string[];           // Files that depend on this
  unportedDeps: string[];         // Unported internal dependencies blocking this
  unportedExternalDeps: ExternalDep[]; // Unported external dependencies blocking this
  readyToPort: boolean;           // True if ALL dependencies (internal + external) are ported
  priority: number;               // Higher = more files depend on this
}

// =============================================================================
// Stub Types
// =============================================================================

export interface StubFunction {
  file: string;
  line: number;
  name: string;
  signature: string;
  stubType: "empty" | "default_return" | "panic_unimplemented" | "single_line_trivial";
  returnExpr: string | null;
  severity: "high" | "medium" | "low";
}

// =============================================================================
// Statistics Types
// =============================================================================

export interface ExtractionStats {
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

export interface ActionableStats {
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

export interface PortingStats {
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

export interface StubStats {
  total: number;
  emptyBodies: number;
  defaultReturns: number;
  panicUnimplemented: number;
  singleLineTrivial: number;
  highSeverity: number;
  mediumSeverity: number;
  lowSeverity: number;
}

export interface DependencyStats {
  totalFiles: number;
  ported: number;
  readyToPort: number;
  blocked: number;
}

// =============================================================================
// Pattern Types
// =============================================================================

export interface ActionablePattern {
  pattern: RegExp;
  category: ActionableComment["category"];
  severity: ActionableComment["severity"];
}

export interface MacroPattern {
  pattern: RegExp;
  macro: MacroCall["macro"];
}

export interface StubReturnPattern {
  pattern: RegExp;
  severity: "high" | "medium" | "low";
  desc: string;
}

// =============================================================================
// Upstream Mapping Types
// =============================================================================

export interface UpstreamMapping {
  packagePrefix: string;
  upstream: string;
  submodulePath: string;
  srcPath: string;
  rustCrate: string;
  rustSrcPath: string;
}

// =============================================================================
// CLI Config Types
// =============================================================================

export interface CliConfig {
  targetDir: string;
  outputDir: string;
  geyserPath: string;
  verbose: boolean;
  isCustomTarget: boolean;
  checkMode: boolean;
  uploadGist: boolean;
}

// =============================================================================
// Function Body Extraction Types
// =============================================================================

export interface FunctionBodyResult {
  body: string;
  endLine: number;
}
