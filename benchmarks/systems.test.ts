import { expect, test } from "bun:test"
import { Effect } from "effect"
import { smallest } from "./search.ts"
import { commandOf, DEFAULT, MINECRAFT, near, needsVia, VARIANTS } from "./systems.ts"

const tuned = VARIANTS.find(({ id }) => id === "java-tuned")!

test("more flags come before the program, and one of the variant can be taken away", () => {
  const usual = commandOf(tuned)
  const more = commandOf(tuned, ["-XX:MaxRAMPercentage=75", "without -XX:AOTCache"])
  expect(usual.some((flag) => flag.startsWith("-XX:AOTCache="))).toBe(true)
  expect(more.some((flag) => flag.includes("AOT") || flag.startsWith("without"))).toBe(false)
  expect(more.filter((flag) => flag.startsWith("-XX:MaxRAMPercentage=")).at(-1)).toBe("-XX:MaxRAMPercentage=75")
  expect(more.indexOf("-XX:MaxRAMPercentage=75")).toBeLessThan(more.indexOf("-jar"))
})

test("a second search tries what was best before and what is next to it", () => {
  const heap = (share: number) => `-XX:MaxRAMPercentage=${share}`
  const none = "without -XX:AOTCache"
  expect(near(tuned, [heap(55)])).toEqual([[[heap(55)], [heap(45)], [heap(65)]], [[heap(55), none], [heap(45), none], [heap(65), none]]])
  expect(near(tuned, [heap(85), none])).toEqual([[[heap(85), none], [heap(75), none]], [[heap(85)], [heap(75)]]])
  // Something that is not known from there changes nothing
  expect(near(tuned, [heap(52)])).toBe(tuned.limits)
  const geyserite = VARIANTS[0]!
  expect(near(geyserite, [])).toEqual([[[]]])
})

test("a lucky run in the earlier search doesn't cost Java a larger limit", () => {
  // In steps of 32 MB: 45 % without the cache is enough from the 10th on, 55 % with it from the 11th
  const enough = (limit: number, flags: ReadonlyArray<string>) => {
    const all = flags.join(" ")
    return all.includes("=45") && all.includes("without") ? limit >= 10 : limit >= 11 && all.includes("=55")
  }
  const found = Effect.runSync(smallest({
    limits: 31, guess: 10, rounds: 3, groups: near(tuned, ["-XX:MaxRAMPercentage=55"]), survives: (limit, flags) => Effect.succeed(enough(limit, flags))
  }))
  expect(found).toEqual({ limit: 10, flags: ["-XX:MaxRAMPercentage=45", "without -XX:AOTCache"] })
})

test("every release says where it is from, with a checksum, and only those of another Java version need ViaProxy", () => {
  for (const variant of VARIANTS) {
    if (variant.id === "geyserite") continue
    expect(variant.release?.source).toMatch(/^\S+[ @]sha256:[0-9a-f]{64}$/)
    expect(needsVia(variant)).toBe(variant.id.includes("geyserlite"))
    expect(variant.release?.minecraft === MINECRAFT).toBe(!variant.id.includes("geyserlite"))
  }
  expect(DEFAULT.every((id) => VARIANTS.some((variant) => variant.id === id))).toBe(true)
})

test("geyserlite as released has no flags for its heap, and the search for the tuned one tries shares as for Java", () => {
  const of = (id: string) => VARIANTS.find((variant) => variant.id === id)!
  expect(commandOf(of("geyserlite")).some((flag) => flag.startsWith("-X"))).toBe(false)
  const share = (share: number) => `-XX:MaximumHeapSizePercent=${share}`
  expect(commandOf(of("geyserlite-tuned"), [share(35)]).filter((flag) => flag.startsWith("-X"))).toEqual(["-Xmx0", share(50), share(35)])
  expect(near(of("geyserlite-tuned"), [share(55)])).toEqual([[[share(55)], [share(45)], [share(65)]]])
})
