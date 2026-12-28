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
    why: "A painting of the first kind is not shown, as Paper leaves out what is the default."
  },
  {
    scenes: ["blocks::block_entities"], systems: GEYSER, problem: /^jigsaw\{[^\n]*target_pool:""\}$/, verdict: "proxy",
    why: "The client does not learn the pool of a jigsaw block, so an operator who saves the block empties it."
  },
  {
    scenes: ["texts::book"], systems: GEYSER, problem: /^text:"(abcde fgh ){25}123456" is not in minecraft:written_book/, verdict: "proxy",
    why: "The last two characters of a full page of a book are not shown."
  },
  {
    scenes: ["texts::long_pages"], systems: GEYSER, problem: /^the client knows minecraft:writable_book/, verdict: "proxy",
    why: "The last two characters that would fit on a page of a book are not shown."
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
    scenes: ["catalog::every_item"], systems: OLDER, problem: /corrects these after a move in survival: minecraft:chiseled_packed_ice, minecraft:chiseled_soulshale$/, verdict: "java_version",
    why: "The server corrects new items of Java 26.4 after a move, as ViaProxy made older ones of them."
  },
  {
    scenes: ["looks::every_entity"], systems: OLDER, problem: /line \d+: frostbite/, verdict: "java_version",
    why: "The new mobs and projectiles of Java 26.4 look like older ones that ViaProxy chose."
  }
]
