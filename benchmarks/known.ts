// Why scenarios fail with a proxy, as somebody has found out by looking at it. The scenarios were written for Geyserite, so a
// failure of another proxy is not its fault before that. outcomes.ts explains the verdicts.
import type { Verdict } from "./outcomes.ts"

interface Known {
  readonly scenes: ReadonlyArray<string>
  readonly systems: ReadonlyArray<string>
  /** What the scenario says. With another problem, somebody has to look again. */
  readonly problem: RegExp
  readonly verdict: Exclude<Verdict, "unknown">
  /** One sentence for a reader of the README */
  readonly why: string
}

/** The same code in both versions of it */
const GEYSER = ["java", "geyserlite", "java-of-geyserlite"]
/** Through ViaProxy, as they speak Java 26.3 */
const OLDER = ["geyserlite", "java-of-geyserlite"]

export const KNOWN: ReadonlyArray<Known> = [
  {
    scenes: ["entities::first_painting"], systems: GEYSER, problem: /the original does not show it/, verdict: "proxy",
    // Played without the exception for the original, it waits 10 seconds for the painting. PaintingEntity spawns when it hears of the kind
    why: "The painting Alban is missing. It is the default of Java, so Paper doesn't name it, and Geyser waits for the name."
  },
  {
    scenes: ["blocks::block_entities"], systems: GEYSER, problem: /^jigsaw\{[^\n]*target_pool:""[^\n]*$/, verdict: "proxy",
    // JigsawBlockBlockEntityTranslator reads `target_pool`, which the server calls `pool`
    why: "The window of a jigsaw block shows no pool, whatever it is on the server."
  },
  {
    scenes: ["texts::book"], systems: GEYSER, problem: /^text:"(abcde fgh ){25}123456" is not in minecraft:written_book/, verdict: "proxy",
    // WrittenBookItem.boundedPageText cuts at 256 after the reset of the color was put in front
    why: "When a player fills a page of a book to its limit of 256 characters and signs it, the last two are not shown anymore."
  },
  {
    scenes: ["texts::long_pages"], systems: GEYSER, problem: /^the client knows minecraft:writable_book/, verdict: "too_strict",
    why: "Of a page with 300 characters the client gets 254, where the scene wants the 256 that fit. Nobody can read the rest either way."
  },
  {
    scenes: ["items::lodestone_compass"], systems: GEYSER, problem: /^Steve waits until they hear about the lodestone/, verdict: "too_strict",
    // The answer NOT_FOUND has no tag, which the encoder can't write. LodestoneCache gives such a compass the number 0
    why: "The scene asks where a compass without a lodestone points to, and gets no answer. Nobody has checked if the real game ever asks that."
  },
  {
    scenes: ["items::craft_without_a_table"], systems: GEYSER, problem: /^the server says 0 are in \(CraftingInput, 31\)/, verdict: "too_strict",
    // ClickPlan.simulateAction copies the item after it took the last one from the cursor
    why: "The scene puts four items into the crafting grid with one request, and the answer lacks the last. Nobody has checked if the real game ever does it with one."
  },
  {
    scenes: ["adventures::dragon"], systems: GEYSER, problem: /^the dragon has no head/, verdict: "proxy",
    why: "Once the ender dragon was out of sight, the parts of it that players hit do not appear again."
  },
  {
    scenes: ["events::every_event"], systems: ["java"], problem: /^proxy: \S+ ERROR\] Could not translate packet ClientboundExplodePacket$/, verdict: "too_strict",
    why: "It notes an error for explosions without a sound of their own, which a player does not notice."
  },
  {
    scenes: ["events::every_event"], systems: OLDER, problem: /^[^\n]*\nline 199: creeper [^\n]*\n\+ level event 2014 \d+\n\+ sound intentionally_empty$/, verdict: "java_version",
    why: "ViaProxy translates the explosion of a creeper in Java 26.4 with a few more effects."
  },
  {
    scenes: ["talk::dialogs", "forms::statistics", "forms::advancements", "forms::settings", "forms::gamerules", "forms::floodgate", "configuration::code_of_conduct"],
    systems: ["geyserlite"],
    problem: /^(the form has no buttons|the form does not say what to accept|they see the forms \[|the granted advancements are not there, but \[""\]|the settings are \[Null|[^\n]*the rule lacks: \{"content":\[\{\},|[^\n]*Error thrown in Steve's event loop!": they see the forms \[\])/, verdict: "proxy",
    why: "Forms arrive without their buttons, texts and inputs, as the program lacks what Java needs to read and write them (reflection of GraalVM)."
  },
  {
    scenes: ["catalog::creative_menu"], systems: ["java"], problem: /^1 are wrong\nminecraft:hopper_minecart is \{, id: "minecraft:furnace_minecart"/, verdict: "proxy",
    why: "Whoever takes a hopper minecart from the creative menu gets one with a furnace."
  },
  {
    scenes: ["catalog::creative_menu"], systems: OLDER, problem: /^\d+ are wrong\nminecraft:packed_ice_bricks can not be taken from the menu/, verdict: "java_version",
    why: "The creative menu shows the new items of Java 26.4, but nobody can take them, as this version does not know them."
  },
  {
    scenes: ["catalog::components"], systems: OLDER, problem: /^(the server corrects (beehive|tropical_fish_bucket)\[[^\n]*\] after a move in survival\n?)+$/, verdict: "java_version",
    why: "The server corrects a few items after a move, as ViaProxy translates their data."
  },
  {
    scenes: ["versions::play_with_each"], systems: OLDER, problem: /there is minecraft:quartz_bricks/, verdict: "java_version",
    why: "It does not know the bricks of snow of Java 26.4, and ViaProxy shows another block instead."
  },
  {
    scenes: ["blocks::every_block", "blocks::every_block_alone"], systems: OLDER, problem: /blocks (in the chunk|that changed alone) are wrong/, verdict: "java_version",
    why: "The new blocks of Java 26.4 look like older ones that ViaProxy chose."
  },
  {
    scenes: ["catalog::every_item"], systems: OLDER, problem: /^the server corrects these after a move in survival: (minecraft:(brittle_ice|icicle|ice_ball|ice_crystal|chiseled_soulshale|\w*(calcite|packed_ice|snow_brick)\w*)(, |$))+$/, verdict: "java_version",
    why: "The server corrects new items of Java 26.4 after a move, as ViaProxy made older ones of them."
  },
  {
    scenes: ["adventures::end_portal"], systems: OLDER, problem: /^Hero\d+ waits until they (are at home for the first time|have nothing from before),/, verdict: "our_fault",
    // Played alone, it passes. blocks.rs has cleaned up after a failure since then
    why: "blocks::every_block had left its blocks where this scene lets the player come home. Without them, it passes."
  },
  {
    scenes: ["looks::every_entity"], systems: OLDER, problem: /line \d+: frostbite/, verdict: "java_version",
    why: "The new mobs and projectiles of Java 26.4 look like older ones that ViaProxy chose."
  }
]
