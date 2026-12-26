import { expect, test } from "bun:test"
import { ready, refaults, samples, steps, stepsOf, warm } from "./measure.ts"
import { smallestLimit, summarize, type LimitRun, type SceneRun } from "./results.ts"

const at = (second: number) => new Date(Date.UTC(2026, 0, 1, 0, 0, second)).toISOString().replace("Z", "000000Z")
const harness = `${at(0)} ready ${Date.UTC(2026, 0, 1)}
${at(0)}    time players    rss   anon   file   most  group   peak    cpu  join: 50 %, slowest | trip: 50 %, 99 %, slowest
${at(10)} 00:00:10       0                                         -
${at(30)} 00:00:30      10                                         -      -  243.5 ms, 1954.4 ms | 0.5 ms, 5.3 ms, 17.5 ms
${at(50)} 00:00:50       0                                         -`

test("the lines of the harness are its steps", () => {
  expect(ready(harness)).toBe(Date.UTC(2026, 0, 1))
  expect(steps(harness)).toEqual([
    { time: Date.UTC(2026, 0, 1, 0, 0, 10), players: 0 },
    { time: Date.UTC(2026, 0, 1, 0, 0, 30), players: 10, join: { median: 243.5, max: 1954.4 }, trip: { median: 0.5, p99: 5.3, max: 17.5 } },
    { time: Date.UTC(2026, 0, 1, 0, 0, 50), players: 0 }
  ])
})

test("the first of two equal steps is the warm-up", () => {
  const twice = `${harness.split("\n").slice(0, 4).join("\n")}
${at(40)} 00:00:40      10                                         -      -  none | 0.4 ms, 2.0 ms, 3.0 ms`
  expect(warm(steps(twice))).toEqual([
    { time: Date.UTC(2026, 0, 1, 0, 0, 10), players: 0 },
    { time: Date.UTC(2026, 0, 1, 0, 0, 40), players: 10, join: { median: 243.5, max: 1954.4 }, trip: { median: 0.4, p99: 2, max: 3 } }
  ])
})

// 100 MB while nobody plays, 200 while ten do, who need half a processor
const watch = (kernel: number) => ["time current inactive_file kernel refaults oom_kill cpu_us throttled_us rss calculated",
  ...Array.from({ length: 51 }, (_, second) => {
    const plays = second > 10 && second <= 30
    return [Date.UTC(2026, 0, 1, 0, 0, second), (plays ? 200_000 : 100_000) + 5000, 5000, kernel, second * 40, 0, Math.min(Math.max(second - 10, 0), 20) * 500_000, 0, 90_000, 1000].join(" ")
  })].join("\n")

test("a step has the memory and the processor time of its seconds", () => {
  const [idle, playing, left] = stepsOf(samples(watch(0)), steps(harness), 10)
  expect(idle).toMatchObject({ phase: "idle", players: 0, container_mb: 103.4, kernel_mb: 1 })
  expect(playing).toMatchObject({ phase: "playing", players: 10, container_mb: 205.8, cpu_ms_per_player_second: 50 })
  expect(left).toMatchObject({ phase: "left", players: 10, container_mb: 103.4 })
})

test("files that are read again show that the memory is too small", () => {
  expect(refaults(samples(watch(0)), Date.UTC(2026, 0, 1), Date.UTC(2026, 0, 1, 0, 0, 20))).toBe(40)
})

test("what the kernel counts is not added again", () => {
  expect(stepsOf(samples(watch(2000)), steps(harness), 10)[0]).toMatchObject({ container_mb: 102.4, kernel_mb: 2 })
})

test("a scene that lost players is not in the numbers", () => {
  const scene = (survived: boolean, container_mb: number): SceneRun => ({
    system: "java", round: 1, started: "", load: 1, kind: "scene", survived, peak_container_mb: container_mb, cpu_seconds: 9, throttled_seconds: 0,
    scene: limit(2048, true).scene,
    steps: [{ phase: "playing", players: 10, container_mb, rss_mb: 1, kernel_mb: 1, cpu_ms_per_player_second: 5, round_trip_ms: { median: 1, p99: 2, max: 3 }, join_ms: { median: 4, max: 5 } }]
  })
  expect(summarize([], [scene(false, 100)])).toEqual([])
  const summary = summarize([], [scene(true, 300), scene(false, 100), scene(true, 200)])
  expect(summary.every(({ runs }) => runs === 2)).toBe(true)
  expect(summary.find(({ metric }) => metric === "memory_playing")).toMatchObject({ median: 250, min: 200, max: 300 })
})

const limit = (memory_mb: number, survived: boolean, ...flags: Array<string>): LimitRun => ({
  system: "java", round: 1, started: "", load: 1, kind: "limit", survived, flags, refaults_per_second: 0,
  scene: { transport: "raknet", players: [10], worlds: 1, mobs: 1, chunks: "", view_distance: 8, seconds: 1, rest_seconds: 1, processors: 1, memory_mb }
})

test("a limit counts if nobody was lost with it or with a larger one", () => {
  expect(smallestLimit([limit(64, false), limit(96, true), limit(80, true), limit(80, false), limit(96, true)])).toMatchObject({ memory_mb: 96, runs: 2 })
  expect(smallestLimit([limit(64, false)])).toBeUndefined()
})

test("the flags that need the least count, and the failures of others don't matter", () => {
  const tries = [limit(320, false, "a"), limit(320, true, "b"), limit(384, true, "a")]
  expect(smallestLimit(tries)).toMatchObject({ memory_mb: 320, flags: ["b"] })
  expect(summarize([], tries)).toEqual([
    { metric: "smallest_limit", unit: "MB", system: "java", transport: "raknet", players: 10, median: 320, min: 320, max: 320, runs: 1 }
  ])
})
