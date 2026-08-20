/**
 * Configuration constants, patterns, and skip lists for the port-analyzer
 *
 * This file contains all the detection patterns with fixes for false positives.
 */

import type { ActionablePattern, MacroPattern, StubReturnPattern, UpstreamMapping } from "./types.js";

// =============================================================================
// Legacy Crate Patterns (Skip Stub Detection)
// =============================================================================

/**
 * Legacy crates being replaced - skip stub detection entirely.
 * These crates have many intentional stubs as they're being phased out.
 */
export const LEGACY_CRATE_PATTERNS: RegExp[] = [
  /crates\/bedrock\/addon\//,
  /crates\/bedrock\/server\//,
];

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
 * Exclusion patterns for "todo" category comments (TODO/FIXME/HACK)
 *
 * These are legitimate docs that happen to contain the word "TODO"/"HACK" without
 * documenting our own unresolved work:
 * - Citing an upstream (Java) codebase's own TODO comment as context, not ours to resolve
 * - Explaining an already-documented, intentional `todo!()`/`` `HACK` `` by referencing the
 *   literal macro/term next to "by design"/"matching upstream"/"intentionally" (that intent is
 *   already captured by MACRO_PATTERNS + INTENTIONAL_UNIMPLEMENTED_PATTERNS; this avoids
 *   double-flagging the same intentional line as a second, separate "TODO" actionable item)
 * - Narrating, in past tense, that a TODO *used to* exist and was already resolved elsewhere -
 *   this documents history for future readers, it doesn't describe outstanding work here
 */
export const TODO_COMMENT_EXCLUSIONS: RegExp[] = [
  /upstream'?s?\s+(?:own\s+)?todo/i,   // "(see upstream TODO)", "upstream's own TODO note"
  /java'?s?\s+(?:own\s+)?todo/i,       // "Java's TODO", "Java's own TODO comment"
  /`?todo!\(\)`?.*(?:by\s+design|matching\s+upstream|intentionally)/i,
  /(?:by\s+design|matching\s+upstream|intentionally).*`?todo!\(\)`?/i,
  /`?hack`?.*(?:matches?\s+java|by\s+design|intentionally)/i, // e.g. "Hack ... matches Java's X"
  /previously\s+(?:flagged|marked)\s+with\s+a\s+todo/i, // "This was previously flagged with a TODO citing..." - resolved, historical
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
 * - Added entity trait methods (can_be_leashed, is_living_entity, etc.)
 * - Added downcast methods (as_any, as_path_codec, etc.)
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

  // Entity trait methods - return values are entity-type-specific (added 2024)
  "can_be_leashed",       // Returns false for non-leashable entities
  "is_living_entity",     // Returns false for base Entity
  "is_tickable",          // Returns false for non-tickable entities
  "use_arm_swing_attack", // Returns false by default
  "is_enemy",             // Returns false for non-hostile mobs
  "can_climb",            // Returns false for most entities
  "should_lerp",          // Returns false for non-lerping entities
  "is_listed",            // Returns false for non-listed entities
  "requires_block_state", // Returns false by default

  // Health/equipment methods - return 0/false for non-living entities
  "health",
  "max_health",
  "set_max_health",
  "set_equipment_slot",
  "update_armor",
  "update_main_hand",
  "update_off_hand",

  // Downcast/type-check methods - return None/false by default
  "as_any",
  "as_any_mut",
  "as_path_codec",
  "downcast_mut",
  "downcast_ref",

  // Command source methods - console has no player/session
  "player_uuid",
  "connection",
  "is_console",
  "is_player_only",
  "is_bedrock_only",

  // Inventory methods
  "should_confirm_container_close",
  "should_reject_item_place",
  "requires_opening_delay",
  "grid_size",
  "java_id",
  "is_shaped",

  // Config/debug methods
  "is_debug",
  "is_active",

  // Serialization for signal-only packets
  "serialize",
  "deserialize",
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
 *
 * These patterns mark functions where simple returns (None, false, 0, etc.)
 * are the CORRECT implementation, not stubs.
 */
export const DEFAULT_DOC_PATTERNS: RegExp[] = [
  // Existing patterns
  /default/i,
  /returns\s+none\s+if/i,
  /returns\s+`none`\s+if/i,
  /may\s+return\s+none/i,
  /if\s+this\s+is\s+a/i,
  /if\s+this\s+is\s+an/i,
  /optional/i,
  /not\s+implemented/i,
  /not\s+supported/i,

  // Verified correct implementations (added after stub review 2024)
  /intentionally/i,                          // "intentionally returns false"
  /by\s+design/i,                            // "by design, this returns None"
  /correct(?:ly)?\s+returns?/i,              // "correctly returns false"
  /matches?\s+java/i,                        // "matches Java implementation"
  /same\s+as\s+java/i,                       // "same as Java"
  /ported\s+from.*returns/i,                 // "Ported from X, returns Y"
  /(?:non-?living|base)\s+entit/i,           // "non-living entities return 0"
  /cannot\s+be\s+leashed/i,                  // Entity-specific
  /can(?:not|'t)\s+be\s+leashed/i,           // "cannot be leashed"
  /compatibility\s+stub/i,                   // Architecture compatibility
  /replaced\s+by\s+rak-?rs/i,                // Netty→rak-rs migration
  /netty.*replaced/i,                        // "Netty-style handling replaced"
  /handled\s+(?:by|internally)/i,            // "handled by rak-rs internally"
  /api\s+compatibility/i,                    // "kept for API compatibility"
  /parameter.*(?:intentionally\s+)?unused/i, // "parameter intentionally unused"
  /parameters?\s+intentionally\s+unused/i,   // "parameters intentionally unused"
  /console\s+has\s+no/i,                     // "console has no connection"
  /no\s+(?:session|connection|player)/i,     // "no session for console"

  // Additional patterns for documented stubs (added 2026)
  /returns\s+none\s*[-–—:,]/i,               // "Returns None -", "Returns None:", etc.
  /returns\s+`?none`?\s+(?:due|because|since)/i, // "Returns None due to..."
  /deprecated/i,                             // "deprecated in Java Geyser"
  /doesn'?t\s+support/i,                     // "doesn't support components"
  /not\s+(?:yet\s+)?integrated/i,            // "not yet integrated"
  /integration.*pending/i,                   // "integration pending"
  /lifetime\s+constraints?/i,                // "lifetime constraints"
  /until.*(?:support|implemented)/i,         // "until custom item support is implemented"
];

/**
 * Comment patterns inside function body indicating intentional empty/simple implementation
 *
 * These mark functions where the simple body is the CORRECT implementation.
 */
export const INTENTIONAL_EMPTY_BODY_PATTERNS: RegExp[] = [
  // Signal-only packets (no data fields)
  /no\s+payload/i,
  /empty\s+packet/i,
  /no\s+data\s+to\s+(?:serialize|deserialize)/i,
  /signal[\s-]only\s+packet/i,
  /no\s+fields/i,

  // Architecture compatibility (Netty→rak-rs, etc.)
  /netty.*replaced/i,
  /replaced\s+by\s+rak-?rs/i,
  /compatibility\s+(?:stub|type|layer)/i,
  /api\s+compatibility/i,
  /structural\s+(?:parity|compatibility)/i,
  /handled\s+(?:by|internally|via)/i,

  // Correct simple returns
  /intentionally\s+(?:empty|unused|returns)/i,
  /(?:parameter|argument)s?\s+(?:intentionally\s+)?unused/i,
  /by\s+design/i,
  /correct\s+(?:implementation|behavior)/i,
  /matches?\s+java/i,

  // Entity/trait defaults
  /(?:non-?living|base)\s+entit/i,
  /(?:default|base)\s+(?:impl|implementation)/i,
  /override(?:s|n)?\s+when\s+needed/i,
  /subclass(?:es)?\s+override/i,
  /specific\s+(?:entity|impl)\s+override/i,

  // Console/logger patterns
  /console\s+(?:has\s+no|is\s+not)/i,
  /no\s+(?:player|session|connection)/i,
];

/**
 * Type names that legitimately return None/false/0 (Console/Dummy/Mock types)
 *
 * Functions implemented on these types are expected to have simple returns.
 */
export const LEGITIMATE_NONE_TYPE_PATTERNS: RegExp[] = [
  // Original patterns
  /console/i,
  /dummy/i,
  /mock/i,
  /stub/i,
  /empty/i,
  /noop/i,
  /null/i,

  // Entity types with correct simple returns (added after stub review 2024)
  /entity/i,              // Entity trait default impls return false/0
  /logger/i,              // Loggers have no player session
  /command.?source/i,     // CommandSource for console has no player
  /bootstrap/i,           // Bootstrap stubs

  // Network compatibility types (Netty→rak-rs migration)
  /channel/i,             // Netty Channel compatibility
  /handler/i,             // Netty Handler compatibility
  /bytebuf/i,             // Netty ByteBuf compatibility
  /allocator/i,           // Netty allocator compatibility
  /event.?loop/i,         // Netty EventLoop compatibility

  // Registry loaders (Rust doesn't have Java reflection)
  /loader/i,              // RegistryLoader that uses reflection in Java
  /uninitialized/i,       // UninitializedLoader returns None by design
];
