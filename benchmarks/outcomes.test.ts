import { expect, test } from "bun:test"
import { KNOWN } from "./known.ts"
import { judge, merged, outcomes, summarize, type SceneResults } from "./outcomes.ts"

const log = `Paper and the proxy run after 9.1 s
ok      join::raknet (1.2 s)
FAILED  world::chest (30.4 s)
          Steve waits until the chest is open, but not after 10 s
            Caused by: something
          proxy: [09:00:00 ERROR] A line of the log
ok      talk::chat (0.5 s)
The log of the proxy is in /build/target/tmp/proxy.log
1 failed, 60 s`

test("the lines of the scenarios are their outcomes", () => {
  expect(outcomes(log)).toEqual([
    { name: "join::raknet", passed: true, attempts: 1, problems: [] },
    { name: "world::chest", passed: false, attempts: 1, problems: [
      "Steve waits until the chest is open, but not after 10 s\nCaused by: something", "proxy: [09:00:00 ERROR] A line of the log"
    ] },
    { name: "talk::chat", passed: true, attempts: 1, problems: [] }
  ])
})

test("a scenario that is left out for the original has not passed", () => {
  expect(outcomes("ok      a::b (1.0 s)\n        the original does not show it\nok      a::c (0.0 s)\nok      a::d (1.0 s)").map(({ passed }) => passed)).toEqual([true, false, true])
})

test("a scenario that passed once has passed, and what went wrong before is kept", () => {
  const [first] = outcomes("FAILED  a::b (1.0 s)\n          no")
  const [again] = outcomes("FAILED  a::b (2.0 s)\n          still no")
  const [then] = outcomes("ok      a::b (3.0 s)")
  expect(merged([first!], [again!])).toEqual([{ name: "a::b", passed: false, attempts: 2, problems: ["still no"] }])
  const passed = merged(merged([first!], [again!]), [then!])
  expect(passed).toEqual([{ name: "a::b", passed: true, attempts: 3, problems: ["still no"] }])
  expect(merged(passed, [first!])).toEqual(passed)
})

test("a failure that nobody has looked at counts, and the results stay a trial", () => {
  const system = summarize({ id: "none", name: "None", version: "1", minecraft: "26.4.1" }, outcomes(log))
  expect(system).toMatchObject({ passed: 2, fair: { total: 3, passed: 2 }, passed_later: [], failed: [{ name: "world::chest", verdict: "unknown", why: "Steve waits until the chest is open, but not after 10 s" }] })
  const results: SceneResults = {
    schema: 1, status: "final", complete: true, date: "", command: "", machine: { processor: "", architecture: "", docker: "" }, harness: "", minecraft: "",
    attempts: 3, total: 3, systems: [system], controls: [], notes: []
  }
  expect(judge(results).status).toBe("trial")
  // Only a control, which nobody compares
  expect(judge({ ...results, systems: [{ ...system, failed: [] }], controls: [system] })).toMatchObject({ status: "final", systems: [{ passed: 3 }] })
  expect(judge({ ...results, complete: false, systems: [] }).status).toBe("trial")
})

test("nothing excuses a failure of Geyserite, and every verdict says why", () => {
  for (const { scenes, systems, verdict, why } of KNOWN) {
    expect(scenes.length * systems.length).toBeGreaterThan(0)
    expect(why.length).toBeGreaterThan(20)
    if (systems.includes("geyserite")) expect(verdict).toBe("proxy")
  }
})
