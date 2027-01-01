/**
 * Configuration constants, patterns, and skip lists for the port-analyzer
 *
 * This file contains all the detection patterns with fixes for false positives.
 */

import type { ActionablePattern, StubReturnPattern, UpstreamMapping } from "./types.js";

// =============================================================================
// Actionable Comment Patterns
// =============================================================================

/** What a comment says when something is missing */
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
  // Only code that has to go, not things that exist for a short time in the game or the network
  { pattern: /\btemporary\s+(?:code|fix|hack|implementation|solution|value|workaround)|^temporar(?:y|ily)\b/i, category: "placeholder", severity: "medium" },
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

/** A TODO of the Java source, which isn't ours to resolve */
export const JAVA_TODO = /\b(?:java|upstream)(?:'s)?\s+(?:own\s+)?(?:todo|fixme|hack)\b/gi;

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

];

/** A function that only panics */
export const PANIC_BODY = /^(?:panic|unimplemented|todo)!\s*\([\s\S]*\)$/;

/** A function that somebody still has to write, whatever its comments say */
export const UNFINISHED_BODY = /^(?:unimplemented|todo)!/;

/** Released libraries of others that lie here with small changes. What is open in them is for their authors. */
export const LIBRARIES_OF_OTHERS = ["crates/sctp-proto", "crates/str0m-rust-crypto"];

/** Comments that say what Java does there, or why there is nothing of Java. "The Java inventory" says neither. */
export const EXPLAINED_BY_JAVA =
  /\bJava\b(?!\s+(?:block|chunk|client|edition|entity|id|inventory|item|packet|player|protocol|server|slot|version|window)s?\b)/;

// =============================================================================
// Scope
// =============================================================================

/** The Java files that don't belong to Standalone at all. Everything else has to be accounted for. */
export const OUT_OF_SCOPE: { pattern: RegExp; reason: string }[] = [
  { pattern: /^bootstrap\/(?!standalone\/)/, reason: "integrate Geyser into another platform" },
  {
    pattern: /^bootstrap\/standalone\/.*\/gui\/(?:ANSIColor|ColorPane|GeyserStandaloneGUI|GraphPanel)\.java$/,
    reason: "are the window of Standalone, which Java leaves out with --nogui. Geyserite runs on servers without a screen",
  },
  { pattern: /^ap\//, reason: "list annotated classes while Java compiles" },
  { pattern: /\/package-info\.java$/, reason: "only document a package" },
];

/**
 * Imports that don't count as a dependency (GUI, other platforms)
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
 * Java files that stay without a port, and why. The reports list them with the reason.
 */
export const NOT_PORTED: { pattern: RegExp; reason: string }[] = [
  {
    pattern: /\/(?:GeyserPluginConfig|InternalPlatformType|CommandSourceConverter|(?:Ex|In)cludePlatform|PluginSpecific)\.java$/,
    reason: "only for other platforms than Standalone",
  },
  { pattern: /\/GeyserMain\.java$/, reason: "says how to install the plugin if somebody runs its jar" },
  {
    pattern: /\/network\/java\/(?:LocalSession|GeyserInjector|DefaultChannelPipelinePublic|\w*Wrapper|LocalChannelWithRemoteAddress)\.java$/,
    reason: "connects to a Java server in the same process, which only plugins and mods have",
  },
  {
    pattern: /\/AnnotationUtils\.java$/,
    reason: "finds classes by their annotation, a match in Rust, and refuses predicates of others, which the types in Rust rule out",
  },
  {
    pattern: /\/(?:PacketRegistryPopulator|translator\/level\/block\/entity\/BlockEntity)\.java$/,
    reason: "finds classes by their annotation, the dispatch in Rust is a match",
  },
  {
    pattern: /\/(?:ProviderRegistryLoader|ProviderSupplier)\.java$/,
    reason: "gives the API its implementations, geyserite-api has them itself",
  },
  { pattern: /\/GeyserCoreProvided\.java$/, reason: "marks the predicates that Geyser takes, it can't get others in Rust because of their types" },
  {
    pattern: /\/geyser\/registry\/(?:(?!PacketTranslator)\w*Registry|loader\/(?:RegistryLoaders?|(?:Annotated|Effect|MultiResource|Nbt)RegistryLoader))\.java$/,
    reason: "generic holder or loader, every registry in Rust loads its own resource into the type it needs",
  },
  {
    pattern: /\/(?:PredicateCreator|PredicateReader|EntityRemapper|EnumMapDispatchHasher)\.java$/,
    reason: "type of a function that is picked at runtime, a match in Rust",
  },
  {
    pattern: /\/(?:KeyProducer|Topping|ExtensionEventSubscriber|inventory\/holder\/InventoryHolder)\.java$/,
    reason: "interface with one implementation, which is ported",
  },
  { pattern: /\/StoredItemMappings\.java$/, reason: "holds items to find them faster, Rust finds them by identifier" },
  { pattern: /\/EnvironmentUtils\.java$/, reason: "asks if a test runs, which is cfg(test) in Rust" },
  { pattern: /\/GeyserBedrockPeer\.java$/, reason: "adds the address behind a proxy to the peer, the listener in Rust hands it over with the connection" },
  { pattern: /\/(?:ArmorMaterial|FloodgateInfoHolder|DummyLegacyHoverEventSerializer)\.java$/, reason: "nothing in Geyser uses it" },
  { pattern: /\/util\/TypeAdapter\.java$/, reason: "reads and writes the values of game rules, a match on their type in Rust, see level/game_rule_handler.rs" },
  { pattern: /\/LinkedPlayer\.java$/, reason: "only Floodgate links players, Geyser always sends that there is none" },
  { pattern: /\/ConfigSpecificData\.java$/, reason: "Geyser never asks which options a news item is about" },
  { pattern: /\/UntypedEntityType\.java$/, reason: "gives the parts of the ender dragon no Java type, they have the type of the dragon in Rust, and nothing asks them for it" },
  { pattern: /\/level\/block\/Blocks\.java$/, reason: "generated from the data of Minecraft, Rust reads the blocks from the mappings" },
  { pattern: /\/GeyserExtension(?:ClassLoader|Container)\.java$/, reason: "loads extensions from jars, the ones in Rust are compiled into the program" },
  { pattern: /\/(?:Geyser)?ExtensionLogger\.java$/, reason: "extensions in Rust log with tracing, which says where a line is from" },
];

/** Java files that headers may name although no submodule has them */
export const LIBRARIES_WITHOUT_SUBMODULE = [
  /^org\/geysermc\/api\//, // base-api, once a part of Geyser
  /^org\/cloudburstmc\/nbt\/(?:NbtMap|NbtMapBuilder)\.java$/,
  // Extensions under the MIT licence, whose features are in `extras`. NOTICE names them
  /^dev\/letsgoaway\/geyserextras\/core\//,
  /^org\/geysermc\/extension\/thirdpartycosmetics\//,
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
    rustCrate: "geyserite-minecraft-auth",
    rustSrcPath: "crates/geyserite-minecraft-auth/src",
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
