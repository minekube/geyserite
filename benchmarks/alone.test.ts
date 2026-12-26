import { expect, test } from "bun:test"
import { Effect } from "effect"
import { mkdtempSync, rmSync, utimesSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { alone, isWanted } from "./alone.ts"

test("somebody waits as long as they touch the file", () => {
  const folder = mkdtempSync(join(tmpdir(), "geybench-"))
  const file = join(folder, "wanted")
  try {
    expect(isWanted(file)).toBe(false)
    writeFileSync(file, "")
    expect(isWanted(file)).toBe(true)
    const before = Date.now() / 1000 - 31
    utimesSync(file, before, before)
    expect(isWanted(file)).toBe(false)
  } finally {
    rmSync(folder, { recursive: true })
  }
})

test("a run that was disturbed is cleaned up and repeated", async () => {
  const log: Array<string> = []
  let runs = 0
  let disturbed = false
  const run = Effect.scoped(Effect.gen(function*() {
    yield* Effect.acquireRelease(Effect.sync(() => log.push("start")), () => Effect.sync(() => log.push("removed")))
    disturbed = ++runs === 1
    yield* Effect.sleep(50)
    return runs
  }))
  const result = await Effect.runPromise(alone(run, {
    mayStart: Effect.sync(() => !disturbed),
    mustStop: Effect.sync(() => disturbed),
    onStop: Effect.sync(() => { log.push("stopped"); disturbed = false }),
    every: 5
  }))
  expect(result).toBe(2)
  expect(log).toEqual(["start", "removed", "stopped", "start", "removed"])
})
