import { expect, test } from "bun:test"
import { cpuByStep, hasSettled, linesOf, ready, refaults, samples, stayed, steps, stepsOf, warm } from "./measure.ts"
import { mixes, smallestLimit, summarize, whyTrial, type LimitRun, type Machine, type Results, type SceneRun, type StartRun, type System } from "./results.ts"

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
// Every second has 10 periods, `full` and `clients` of them are used up while they play
const watch = (kernel: number, full = 0, clients = 0) => ["time current inactive_file kernel refaults oom_kill cpu_us throttled_us periods full rss calculated clients_periods clients_full",
  ...Array.from({ length: 51 }, (_, second) => {
    const plays = second > 10 && second <= 30
    const played = Math.min(Math.max(second - 10, 0), 20)
    return [Date.UTC(2026, 0, 1, 0, 0, second), (plays ? 200_000 : 100_000) + 5000, 5000, kernel, second * 40, 0, played * 500_000, 0, second * 10, played * full, 90_000, 1000, second * 10, played * clients].join(" ")
  })].join("\n")

test("a step has the memory and the processor time of its seconds", () => {
  const [idle, playing, left] = stepsOf(samples(watch(0)), steps(harness), 10)
  expect(idle).toMatchObject({ phase: "idle", players: 0, container_mb: 103.4, kernel_mb: 1 })
  expect(playing).toMatchObject({ phase: "playing", players: 10, container_mb: 205.8, cpu_ms_per_player_second: 50 })
  expect(left).toMatchObject({ phase: "left", players: 10, container_mb: 103.4 })
})

test("who is held back is known, and the round trips of slow clients don't count", () => {
  const [, playing] = stepsOf(samples(watch(0, 5)), steps(harness), 10)
  expect(playing).toMatchObject({ held_back: 0.5, clients_held_back: 0, round_trip_ms: { median: 0.5 } })
  const [, slow] = stepsOf(samples(watch(0, 0, 1)), steps(harness), 10)
  expect(slow).toMatchObject({ held_back: 0, clients_held_back: 0.1 })
  expect(slow?.round_trip_ms).toBeUndefined()
})

test("a ViaProxy that is too slow spoils the round trips as slow clients do", () => {
  const [names, ...lines] = watch(0).split("\n")
  const log = [`${names} via_periods via_full`, ...lines.map((line, second) => `${line} ${second * 10} ${second * 2}`)].join("\n")
  const [, playing] = stepsOf(samples(log), steps(harness), 10)
  expect(playing).toMatchObject({ clients_held_back: 0.2 })
  expect(playing?.round_trip_ms).toBeUndefined()
})

test("every step of the warm-up is kept, and the last two say whether it was long enough", () => {
  const lines = [15, 20, 25, 30].map((second) => ({ time: Date.UTC(2026, 0, 1, 0, 0, second), players: 10 }))
  expect(cpuByStep(samples(watch(0)), lines, 10, 5)).toEqual([50, 50, 50, 50])
  expect(warm(lines)).toEqual([lines[3]!])
  expect(hasSettled([90, 60, 50, 49])).toBe(true)
  expect(hasSettled([90, 60, 50])).toBe(false)
  expect(hasSettled([50])).toBe(false)
})

test("a container with more and more players is a scene for each number", () => {
  const all = [0, 20, 20, 100, 100, 0].map((players, index) => ({ time: index, players }))
  expect(linesOf(all, 20).map(({ time }) => time)).toEqual([0, 1, 2])
  expect(linesOf(all, 100).map(({ time }) => time)).toEqual([3, 4, 5])
  expect(linesOf(all.slice(0, 3), 100)).toEqual([])
  const log = `${at(1)} all 20 are still there\n${at(2)} all 20 are still there\n${at(3)} Error: 3 of 100 players were sent away`
  expect(stayed(log, 20, 2)).toBe(true)
  expect(stayed(log, 20, 3)).toBe(false)
  expect(stayed(log, 100, 1)).toBe(false)
})

test("files that are read again show that the memory is too small", () => {
  expect(refaults(samples(watch(0)), Date.UTC(2026, 0, 1), Date.UTC(2026, 0, 1, 0, 0, 20))).toBe(40)
})

test("what the kernel counts is not added again", () => {
  expect(stepsOf(samples(watch(2000)), steps(harness), 10)[0]).toMatchObject({ container_mb: 102.4, kernel_mb: 2 })
})

test("a scene that lost players is not in the numbers", () => {
  const scene = (survived: boolean, container_mb: number): SceneRun => ({
    system: "java", round: 1, started: "", load: 1, kind: "scene", survived, peak_container_mb: container_mb, cpu_seconds: 9, throttled_seconds: 0, cpu_by_step: [5], settled: true,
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
  scene: { name: "ordinary", transport: "raknet", players: [10], worlds: 1, mobs: 1, moves_every: 3, chunks: "", view_distance: 8, after: [], warm_up_seconds: 60, seconds: 1, rest_seconds: 1, processors: 1, memory_mb }
})

test("a limit counts if nobody was lost with it in any round", () => {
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

const machine: Machine = { name: "m", processor: "p", architecture: "arm64", cores: 12, memory_gb: 48, system: "s", kernel: "k", docker: "d", kernel_memory_is_counted: false }
const system: System = { id: "geyserite", name: "Geyserite", version: "1", commit: "abc", image: "sha256:1", command: ["geyserite"], image_mb: 1, image_download_mb: 1, program_mb: 1 }
const played: SceneRun = {
  system: "geyserite", round: 1, started: "", load: 1, kind: "scene", scene: limit(2048, true).scene, survived: true, steps: [], cpu_by_step: [5, 5], settled: true,
  peak_container_mb: 1, cpu_seconds: 1, throttled_seconds: 0
}
const start = (start: "first" | "later"): StartRun => ({ system: "geyserite", round: 1, started: "", load: 1, kind: "start", transport: "raknet", start, processors: 1, memory_mb: 2048, ready_ms: 1, first_player_ms: 2 })
const three = <A>(it: A) => [it, it, it]
const whole: Pick<Results, "harness" | "machine" | "runs" | "systems"> = {
  harness: "abc", machine, systems: [system],
  runs: [...three(played), ...three(start("first")), ...three(start("later")), ...three({ ...limit(64, true), system: "geyserite" })]
}

test("numbers are only final with a known source, a quiet machine and three runs of everything", () => {
  expect(whyTrial(whole)).toEqual([])
  expect(whyTrial({ ...whole, harness: "abc + changes" })).toEqual(["the harness is abc + changes"])
  expect(whyTrial({ ...whole, harness: "" })).toEqual(["the harness is unknown"])
  const { commit: _, ...unknown } = system
  expect(whyTrial({ ...whole, systems: [unknown] })).toEqual(["the source of geyserite is unknown"])
  // Whoever stops before the starts has no numbers of them, but the others are complete
  expect(whyTrial({ ...whole, runs: whole.runs.filter(({ kind }) => kind !== "start") })).toEqual([])
  expect(whyTrial({ ...whole, runs: [{ ...whole.runs[0]!, load: 60 }, ...whole.runs.slice(1)] })).toEqual(["the machine was busy in 1 of 12 runs, with a load of up to 60"])
  for (let i = 0; i < whole.runs.length; i++) expect(whyTrial({ ...whole, runs: whole.runs.toSpliced(i, 1) }).length).toBe(1)
})

test("that all the memory isn't enough is a result too, and a file of the heavy scene needs neither starts nor limits", () => {
  const runs = whole.runs.filter(({ kind }) => kind !== "limit")
  expect(whyTrial({ ...whole, runs: [...runs, ...three({ ...limit(2048, false), system: "geyserite" })] })).toEqual([])
  expect(whyTrial({ ...whole, runs: [...runs, ...three({ ...limit(64, false), system: "geyserite" })] }).length).toBe(1)
  const heavy = whole.runs.flatMap((run) => run.kind !== "scene" ? [] : [{ ...run, scene: { ...run.scene, name: "heavy" as const } }])
  expect(whyTrial({ ...whole, runs: heavy })).toEqual([])
})

test("only runs of the same programs in the same scene on the same machine come into one file", () => {
  const { scene } = played
  const now = { harness: "abc", machine: { ...machine, kernel_memory_is_counted: true }, systems: [system], scenes: [scene, { ...scene, players: [100], after: [10], warm_up_seconds: 5 }], limit: { ...scene, memory_mb: 0 } }
  expect(mixes(whole, now)).toEqual([])
  // A file has the same in another order
  expect(mixes(whole, { ...now, limit: Object.fromEntries(Object.entries(now.limit).reverse()) as typeof now.limit })).toEqual([])
  expect(mixes(whole, { ...now, harness: "def" }).length).toBe(1)
  expect(mixes(whole, { ...now, machine: { ...machine, cores: 4 } }).length).toBe(1)
  expect(mixes(whole, { ...now, systems: [{ ...system, image: "sha256:2" }] }).length).toBe(1)
  expect(mixes(whole, { ...now, systems: [{ ...system, command: ["geyserite", "-v"] }] }).length).toBe(1)
  expect(mixes(whole, { ...now, scenes: [{ ...scene, mobs: 2 }] }).length).toBe(1)
  expect(mixes(whole, { ...now, scenes: [{ ...scene, after: [5] }] }).length).toBe(1)
  expect(mixes(whole, { ...now, scenes: [{ ...scene, players: [100], mobs: 2 }] }).length).toBe(1)
  expect(mixes(whole, { ...now, limit: { ...scene, seconds: 2 } }).length).toBe(1)
  expect(mixes({ ...whole, runs: [start("first")] }, { ...now, scenes: [{ ...scene, processors: 2 }] }).length).toBe(1)
})
