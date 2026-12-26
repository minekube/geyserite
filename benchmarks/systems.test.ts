import { expect, test } from "bun:test"
import { commandOf, near, VARIANTS } from "./systems.ts"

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
  expect(near(tuned, [heap(55)])).toEqual([[[heap(55)], [heap(45)], [heap(65)]]])
  expect(near(tuned, [heap(85), none])).toEqual([[[heap(85), none], [heap(75), none]]])
  // Something that is not known from there changes nothing
  expect(near(tuned, [heap(52)])).toBe(tuned.limits)
  const geyserite = VARIANTS[0]!
  expect(near(geyserite, [])).toEqual([[[]]])
})
