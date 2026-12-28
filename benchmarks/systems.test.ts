import { expect, test } from "bun:test"
import { Effect } from "effect"
import { smallest } from "./search.ts"
import { commandOf, DEFAULT, failsToo, MINECRAFT, near, needsVia, VARIANTS } from "./systems.ts"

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
  const serial = ["without -XX:+UseG1GC", "-XX:+UseSerialGC"]
  const with_ = (shares: ReadonlyArray<number>, ...more: ReadonlyArray<string>) => shares.map((share) => [heap(share), ...more])
  expect(near(tuned, [heap(55)])).toEqual([with_([55, 65, 45]), with_([55, 65, 45], ...serial), with_([55, 65, 45], none), with_([55, 65, 45], ...serial, none)])
  expect(near(tuned, [heap(85), ...serial, none])).toEqual([with_([85, 75], ...serial, none), with_([85, 75]), with_([85, 75], ...serial), with_([85, 75], none)])
  // Something that is not known from there changes nothing
  expect(near(tuned, [heap(52)])).toBe(tuned.limits)
  const geyserite = VARIANTS[0]!
  expect(near(geyserite, [])).toEqual([[[]]])
})

test("a heap that was too large rules out larger ones, and one that was too small smaller ones", () => {
  const heap = (share: number) => [`-XX:MaxRAMPercentage=${share}`]
  expect([35, 55, 75].filter((share) => failsToo(heap(55), true, heap(share)))).toEqual([75])
  expect([35, 55, 75].filter((share) => failsToo(heap(55), false, heap(share)))).toEqual([35])
  // Without a share, nothing is known about others
  expect(failsToo([], true, heap(75)) || failsToo(heap(55), true, [])).toBe(false)
})

test("a search with a collector starts only that one", () => {
  for (const flags of tuned.limits.flat()) expect(commandOf(tuned, flags).filter((flag) => /Use\w+GC$/.test(flag)).length).toBe(1)
})

test("a lucky run in the earlier search doesn't cost Java a larger limit", () => {
  // In steps of 32 MB: 45 % without the cache is enough from the 10th on, 55 % with it from the 11th
  const enough = (limit: number, flags: ReadonlyArray<string>) => {
    const all = flags.join(" ")
    return all.includes("=45") && all.includes("without -XX:AOTCache") && !all.includes("Serial") ? limit >= 10 : limit >= 11 && all.includes("=55")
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
  expect(near(of("geyserlite-tuned"), [share(55)])).toEqual([[[share(55)], [share(65)], [share(45)]]])
})
