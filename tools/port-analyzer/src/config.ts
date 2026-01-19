/**
 * Configuration constants, patterns, and skip lists for the port-analyzer
 *
 * This file contains all the detection patterns with fixes for false positives.
 */

import type { ActionablePattern, MacroPattern, StubReturnPattern, UpstreamMapping } from "./types.js";

// =============================================================================
// Actionable Comment Patterns
// =============================================================================

/**
 * Patterns for detecting actionable comments
 *
 * FIXES APPLIED:
 * - "skip" patterns are more specific to avoid matching architectural docs
 * - Added SKIP_COMMENT_EXCLUSIONS for function names and doc descriptions
 */
export const ACTIONABLE_PATTERNS: ActionablePattern[] = [
  // High severity - explicit incomplete markers
  { pattern: /\bTODO\b/i, category: "todo", severity: "high" },
  { pattern: /\bFIXME\b/i, category: "todo", severity: "high" },
  { pattern: /\bHACK\b/i, category: "todo", severity: "high" },
  { pattern: /in a full implementation/i, category: "placeholder", severity: "high" },
  { pattern: /for now,?\s+we/i, category: "placeholder", severity: "high" },
  { pattern: /implement this properly/i, category: "incomplete", severity: "high" },
  { pattern: /not yet implemented/i, category: "incomplete", severity: "high" },
  { pattern: /needs? implementation/i, category: "incomplete", severity: "high" },

  // Medium severity - skip/temporary markers (MORE SPECIFIC patterns)
  { pattern: /skip\s+for\s+now/i, category: "skip", severity: "medium" },
  { pattern: /skipping\s+(?:this|the)\s+(?:for\s+now|implementation)/i, category: "skip", severity: "medium" },
  { pattern: /\bskipped\s+(?:for|because|due|until)/i, category: "skip", severity: "medium" },
  { pattern: /temporary/i, category: "placeholder", severity: "medium" },
  { pattern: /placeholder/i, category: "placeholder", severity: "medium" },
  // Only match "stub" when it's about incomplete implementation, not type names
  { pattern: /\bstub\s+(?:impl|implementation|for|function)/i, category: "placeholder", severity: "medium" },
  { pattern: /not\s+(?:fully\s+)?ported/i, category: "incomplete", severity: "medium" },
  { pattern: /partial(?:ly)?\s+(?:impl|port)/i, category: "incomplete", severity: "medium" },

  // Low severity - notes and warnings
  { pattern: /\bXXX\b/, category: "todo", severity: "low" },
  { pattern: /\bNOTE\b/, category: "todo", severity: "low" },
  { pattern: /\bWARN(?:ING)?\b/, category: "todo", severity: "low" },
];

/**
 * Exclusion patterns for "skip" category comments
 * These are legitimate docs about skip behavior, not actionable items
 */
export const SKIP_COMMENT_EXCLUSIONS: RegExp[] = [
  /skip_(?:clientbound|serverbound|packet|field)\s*\(/i,  // Function names
  /fn\s+skip_/i,                                           // Function definitions
  /ordering\s+when\s+skipping/i,                           // Doc about skip functionality
  /should\s+be\s+skipped/i,                                // API docs about skip behavior
  /whether.*(?:to\s+)?skip/i,                              // Doc describing skip field
  /if\s+(?:the\s+)?(?:field|data|bytes?)\s+(?:should\s+be\s+)?skipped/i,
  /skip(?:s|ped)?\s+(?:the\s+)?(?:packet|field|data|bytes)/i, // "skips the packet data"
  /Use\s+this\s+to.*skip/i,                                // Usage docs
];

// =============================================================================
// Macro Patterns
// =============================================================================

export const MACRO_PATTERNS: MacroPattern[] = [
  { pattern: /\bunimplemented!\s*\(\s*(?:"([^"]*)")?\s*\)/, macro: "unimplemented" },
  { pattern: /\btodo!\s*\(\s*(?:"([^"]*)")?\s*\)/, macro: "todo" },
  { pattern: /\bpanic!\s*\(\s*"([^"]*(?:not implemented|unimplemented)[^"]*)"\s*\)/i, macro: "panic" },
];

/**
 * Messages in unimplemented!/todo! that indicate intentional non-implementation
 * These should be LOW severity, not HIGH
 */
export const INTENTIONAL_UNIMPLEMENTED_PATTERNS: RegExp[] = [
  /not\s+needed/i,
  /intentionally/i,
  /not\s+required/i,
  /deliberately/i,
  /by\s+design/i,
  /never\s+called/i,
  /should\s+not\s+be\s+called/i,
  /for\s+(?:client|server)\s+only/i,
  /serialize\s+not\s+needed/i,
];

// =============================================================================
// Stub Return Patterns
// =============================================================================

export const STUB_RETURN_PATTERNS: StubReturnPattern[] = [
  // High severity - clearly placeholder returns
  { pattern: /^\s*None\s*$/, severity: "high", desc: "None" },
  { pattern: /^\s*Ok\s*\(\s*\(\s*\)\s*\)\s*$/, severity: "high", desc: "Ok(())" },
  { pattern: /^\s*Ok\s*\(\s*\)\s*$/, severity: "high", desc: "Ok()" },
  { pattern: /^\s*Default::default\s*\(\s*\)\s*$/, severity: "high", desc: "Default::default()" },
  { pattern: /^\s*Vec::new\s*\(\s*\)\s*$/, severity: "high", desc: "Vec::new()" },
  { pattern: /^\s*String::new\s*\(\s*\)\s*$/, severity: "high", desc: "String::new()" },
  { pattern: /^\s*HashMap::new\s*\(\s*\)\s*$/, severity: "high", desc: "HashMap::new()" },
  { pattern: /^\s*""\s*\.to_string\s*\(\s*\)\s*$/, severity: "high", desc: '"".to_string()' },
  { pattern: /^\s*String::from\s*\(\s*""\s*\)\s*$/, severity: "high", desc: 'String::from("")' },

  // Medium severity - might be intentional but suspicious
  { pattern: /^\s*0\s*$/, severity: "medium", desc: "0" },
  { pattern: /^\s*0\.0\s*$/, severity: "medium", desc: "0.0" },
  { pattern: /^\s*false\s*$/, severity: "medium", desc: "false" },
  { pattern: /^\s*true\s*$/, severity: "low", desc: "true" },
  { pattern: /^\s*-1\s*$/, severity: "medium", desc: "-1" },
  { pattern: /^\s*1\s*$/, severity: "low", desc: "1" },

  // Self returns in builders (often stubs)
  { pattern: /^\s*self\s*$/, severity: "low", desc: "self" },
];

// =============================================================================
// Skip Function Names
// =============================================================================

/**
 * Function names that are typically valid minimal implementations (not stubs)
 *
 * FIXES APPLIED:
 * - Added is_human_readable for serde Deserializer
 */
export const SKIP_FUNCTION_NAMES = new Set([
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
  "is_human_readable",  // FIX: Always returns false for binary formats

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

// =============================================================================
// Skip File Patterns
// =============================================================================

/**
 * File path patterns where minimal implementations are expected
 */
export const SKIP_FILE_PATTERNS: RegExp[] = [
  /\/ser\.rs$/,           // Serializer implementations
  /\/de\.rs$/,            // Deserializer implementations
  /serializ/i,            // Serialization-related files
  /deserializ/i,          // Deserialization-related files
];

// =============================================================================
// Standalone Entry Points & Exclusions
// =============================================================================

/**
 * Entry points for standalone CLI (excluding GUI)
 */
export const STANDALONE_ENTRY_POINTS = [
  "bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneBootstrap.java",
  "bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneLogger.java",
  "bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneDumpInfo.java",
];

/**
 * Patterns to EXCLUDE from dependency tracing (GUI, other platforms)
 */
export const EXCLUDED_IMPORT_PATTERNS: RegExp[] = [
  /\.gui\./,                    // Standalone GUI
  /\.platform\.spigot\./,       // Spigot platform
  /\.platform\.bungeecord\./,   // BungeeCord platform
  /\.platform\.velocity\./,     // Velocity platform
  /\.platform\.viaproxy\./,     // ViaProxy platform
  /\.platform\.fabric\./,       // Fabric mod
  /\.platform\.neoforge\./,     // NeoForge mod
  /\.platform\.mod\./,          // Generic mod platform
];

/**
 * Patterns to EXCLUDE from ready-to-port list (out of scope for porting)
 */
export const EXCLUDED_FROM_READY_TO_PORT_PATTERNS: RegExp[] = [
  // Platform-specific interfaces
  /\/GeyserLogger\.java$/,

  // Configurate-specific (Rust uses serde_yaml)
  /\/ConfigLoader\.java$/,
  /\/ConfigMigrations\.java$/,
  /\/ConfigurationCommentMover\.java$/,
  /\/ExcludePlatform\.java$/,
  /\/GeyserPluginConfig\.java$/,
  /\/GeyserRemoteConfig\.java$/,
  /\/LowercaseEnumSerializer\.java$/,
  /\/PluginSpecific\.java$/,

  // Command framework
  /\/command\/defaults\/\w+Command\.java$/,
  /\/command\/\w+Command\.java$/,
  /\/extension\/command\//,
  /CommandManager\.java$/,

  // Netty-specific infrastructure (Rust uses tokio + rak-rs)
  /\/netty\/handler\/Rak.*\.java$/,
  /\/netty\/Bootstraps\.java$/,
  /\/netty\/.*ChannelWrapper.*\.java$/,
  /\/netty\/DefaultChannelPipelinePublic\.java$/,
  /\/netty\/GeyserInjector\.java$/,
  /\/netty\/IoHandlerWrapper\.java$/,
  /\/netty\/LocalSession\.java$/,
];

// =============================================================================
// External Upstream Mappings
// =============================================================================

/**
 * Maps Java package prefixes to upstream submodules and Rust crates
 */
export const UPSTREAM_MAPPINGS: UpstreamMapping[] = [
  {
    packagePrefix: "org.cloudburstmc.protocol",
    upstream: "CloudburstMC/Protocol",
    submodulePath: "upstream/CloudburstMC/Protocol",
    srcPath: "bedrock-codec/src/main/java",
    rustCrate: "bedrock-protocol-rs",
    rustSrcPath: "crates/bedrock-protocol-rs/src",
  },
  {
    packagePrefix: "org.cloudburstmc.nbt",
    upstream: "CloudburstMC/Protocol",
    submodulePath: "upstream/CloudburstMC/Protocol",
    srcPath: "bedrock-codec/src/main/java",
    rustCrate: "bedrock/nbtx",
    rustSrcPath: "crates/bedrock/nbtx/src",
  },
  {
    packagePrefix: "org.cloudburstmc.math",
    upstream: "CloudburstMC/math",
    submodulePath: "upstream/CloudburstMC/math",
    srcPath: "api/src/main/java",
    rustCrate: "geyserite-core (math utils)",
    rustSrcPath: "crates/geyserite-core/src/util/math",
  },
  {
    packagePrefix: "org.geysermc.mcprotocollib",
    upstream: "GeyserMC/MCProtocolLib",
    submodulePath: "upstream/GeyserMC/MCProtocolLib",
    srcPath: "protocol/src/main/java",
    rustCrate: "geyserite-protocol-java",
    rustSrcPath: "crates/geyserite-protocol-java/src",
  },
  {
    packagePrefix: "net.raphimc.minecraftauth",
    upstream: "RaphiMC/MinecraftAuth",
    submodulePath: "upstream/RaphiMC/MinecraftAuth",
    srcPath: "src/main/java",
    rustCrate: "geyserite-core (auth)",
    rustSrcPath: "crates/geyserite-core/src/auth",
  },
  {
    packagePrefix: "net.kyori.adventure",
    upstream: "adventure",
    submodulePath: "",  // Not a submodule
    srcPath: "",
    rustCrate: "geyserite-core (text)",
    rustSrcPath: "crates/geyserite-core/src/text",
  },
  {
    packagePrefix: "com.google.gson",
    upstream: "gson",
    submodulePath: "",
    srcPath: "",
    rustCrate: "serde_json",
    rustSrcPath: "",
  },
];

// =============================================================================
// Doc Comment Patterns for Default Behavior
// =============================================================================

/**
 * Doc comment patterns indicating intentional None/default behavior
 */
export const DEFAULT_DOC_PATTERNS: RegExp[] = [
  /default/i,
  /returns\s+none\s+if/i,
  /returns\s+`none`\s+if/i,
  /may\s+return\s+none/i,
  /if\s+this\s+is\s+a/i,
  /if\s+this\s+is\s+an/i,
  /optional/i,
  /not\s+implemented/i,
  /not\s+supported/i,
];

/**
 * Comment patterns inside function body indicating intentional empty packet
 * These are packets that have no fields to serialize by design
 */
export const INTENTIONAL_EMPTY_BODY_PATTERNS: RegExp[] = [
  /no\s+payload/i,
  /empty\s+packet/i,
  /no\s+data\s+to\s+(?:serialize|deserialize)/i,
  /signal[\s-]only\s+packet/i,
  /no\s+fields/i,
];

/**
 * Type names that legitimately return None (Console/Dummy/Mock types)
 */
export const LEGITIMATE_NONE_TYPE_PATTERNS: RegExp[] = [
  /console/i,
  /dummy/i,
  /mock/i,
  /stub/i,
  /empty/i,
  /noop/i,
  /null/i,
];
