// One proxy in its container, the simulated players in another one, and a third that watches
import { Effect, Schedule } from "effect"
import { loadavg } from "node:os"
import { CLIENTS, container, docker, DockerError, inspect, network, NO_SKINS, PROXY } from "./docker.ts"
import { cpuByStep, hasSettled, linesOf, ready, refaults, samples, stayed, steps, stepsOf, warm } from "./measure.ts"
import type { Scene, SceneRun, StartRun } from "./results.ts"
import { commandOf, images, needsVia, type Variant } from "./systems.ts"
import { configFor, translator } from "./via.ts"

const PATIENCE = "40 minutes"
/** In seconds. The harness waits so long after each step begins, before it measures */
export const SETTLE = 5
/** Pages of 4 kB in a second, about 400 MB. A proxy that reads so much gets nothing done and wears out the disk. */
const THRASHING = 100_000

export interface Play {
  readonly variant: Variant
  readonly flags: ReadonlyArray<string>
  /** The folder of the proxy, which stays for the next time */
  readonly volume: string
  /** With more and more players in the same container. The rest of them is the same. */
  readonly scenes: readonly [Scene, ...Array<Scene>]
  readonly walks: boolean
  /** What it reads from the disk counts for it, and not for a container that ran before. See images/cold.sh. */
  readonly cold: boolean
  /** The folder with the region files of the world */
  readonly chunks: string
}

/** So many steps with as many players, and the last one counts */
const stepsWith = (scene: Scene) => 1 + scene.warm_up_seconds / (SETTLE + scene.seconds)

/** How many processors the players have, and ViaProxy as many, if nothing else is said */
const CLIENTS_PROCESSORS = 4

/** In MB. More than this would make a limit look better than it is. */
const STILL_CACHED = 2

const forget = Effect.fn("forget")(function*({ variant, volume }: Play) {
  const cold = yield* container("cold", [
    "--network", "none", "--mount", `type=image,source=${variant.image},target=/image`, "-v", `${volume}:/folder:ro,nocopy`,
    "-v", `${images}cold.sh:/cold.sh:ro`, "--entrypoint", "bash"
  ], "geybench-harness", ["/cold.sh"])
  const said = yield* docker("start", "--attach", cold)
  const left = Number(said.match(/^cached [\d.]+ ([\d.]+)$/m)?.[1] ?? NaN)
  if (!(left <= STILL_CACHED)) return yield* new DockerError({ command: "cold.sh", output: `the files of ${variant.image} stay in the page cache: ${said}` })
})

/** Everything that was written, nothing is judged yet */
const play = (options: Play) =>
  Effect.scoped(Effect.gen(function*() {
    const { scenes, variant } = options
    const [scene] = scenes
    if (options.cold) yield* Effect.scoped(forget(options))
    const name = yield* network
    const net = ["--network", name]
    const processors = scene.clients_processors ?? CLIENTS_PROCESSORS
    const memory = `${scene.memory_mb * 1e6}b`
    const proxy = yield* container("proxy", [
      ...net, ...NO_SKINS, "--ip", PROXY, "--memory", memory, "--memory-swap", memory, "--cpus", `${scene.processors}`,
      ...variant.environment.flatMap((it) => ["-e", it]), "-v", `${options.volume}:/data`, "-w", "/data"
    ], variant.image, commandOf(variant, options.flags))
    yield* docker("cp", yield* configFor(needsVia(variant)), `${proxy}:/data/config.yml`)
    const clients = yield* container("clients", [
      ...net, "--ip", CLIENTS, "--memory", "4g", "--memory-swap", "4g", "--cpus", `${processors}`,
      "--init", "-v", `${images}play.sh:/play.sh:ro`, "-v", `${options.chunks}:/chunks:ro`, "--entrypoint", "bash"
    ], "geybench-harness", [
      "/play.sh", PROXY, "--players", scenes.flatMap((scene) => Array(stepsWith(scene)).fill(scene.players[0])).join(","), "--worlds", `${scenes.at(-1)!.worlds}`, "--mobs", `${scene.mobs}`, "--moves-every", `${scene.moves_every}`,
      "--seconds", `${scene.seconds}`, "--rest", `${scene.rest_seconds}`, "--transport", scene.transport, "--walk", options.walks ? "yes" : "no", "--chunks", "/chunks"
    ])
    // Ready before the clock of the proxy starts, too
    const via = needsVia(variant) ? yield* translator(name, processors) : undefined
    let load = loadavg()[0]!
    yield* Effect.forkScoped(Effect.repeat(Effect.sync(() => { load = Math.max(load, loadavg()[0]!) }), Schedule.spaced("5 seconds")))
    yield* docker("start", clients)
    // The world of the clients is in memory before the clock of the proxy starts
    const isLoaded = docker("logs", clients).pipe(Effect.map((log) => /^loaded$/m.test(log)))
    const loaded = isLoaded.pipe(Effect.repeat({ until: (it) => it, schedule: Schedule.spaced("200 millis") }))
    const gone = docker("wait", clients).pipe(
      Effect.andThen(docker("logs", clients)), Effect.flatMap((output) => Effect.fail(new DockerError({ command: "the clients do not start", output })))
    )
    const late = Effect.sleep("5 minutes").pipe(Effect.andThen(Effect.fail(new DockerError({ command: "the clients do not load their world", output: "" }))))
    yield* Effect.raceAllFirst([loaded, gone, late])
    yield* docker("start", proxy)
    const watch = yield* container("watch", [
      "--cgroupns", "host", "-v", "/sys/fs/cgroup:/cg:ro", "--pid", `container:${proxy}`, "--network", `container:${proxy}`,
      "--cap-add", "SYS_PTRACE", "-v", `${images}watch.sh:/watch.sh:ro`, "--entrypoint", "bash"
    ], "geybench-harness", ["/watch.sh", (yield* inspect(proxy)).Id, (yield* inspect(clients)).Id, ...(via ? [(yield* inspect(via)).Id] : [])])
    // It can't start anymore if the proxy has ended by now
    yield* Effect.ignore(docker("start", watch))
    const thrashes = docker("logs", watch).pipe(
      Effect.map((log) => refaults(samples(log).slice(-5), 0, Infinity) > THRASHING),
      Effect.repeat({ until: (it) => it, schedule: Schedule.spaced("3 seconds") })
    )
    const why = yield* Effect.raceAllFirst([
      docker("wait", clients).pipe(Effect.as("left")),
      // The clients need a moment to see that the proxy is gone. Before the first ping they would wait forever.
      docker("wait", proxy).pipe(Effect.andThen(Effect.sleep("5 seconds")), Effect.as("ended")),
      thrashes.pipe(Effect.as("thrashes")),
      Effect.sleep(PATIENCE).pipe(Effect.as("late"))
    ])
    const { State: state } = yield* inspect(proxy)
    const { State: played } = yield* inspect(clients)
    const log = yield* docker("logs", "--timestamps", clients)
    const survived = played.Status === "exited" && played.ExitCode === 0 && state.Running
    const said = log.trim().split("\n").at(-1)?.replace(/^\S+ /, "")
    return {
      load,
      started: Date.parse(state.StartedAt),
      ready: ready(log),
      log,
      lines: steps(log),
      samples: samples(yield* docker("logs", watch)),
      survived,
      problem: survived ? undefined
        : state.OOMKilled ? "The system ended it, as it needed more memory"
        : !state.Running ? `It ended with code ${state.ExitCode}`
        : why === "thrashes" ? "It reads its files again and again, as the memory is too small"
        : why === "late" ? "It took too long"
        : said ?? "unknown",
      proxyLog: survived ? "" : `The players:\n${log.trim().split("\n").slice(-6).join("\n")}\nThe proxy:\n${yield* docker("logs", "--tail", "30", proxy)}`
    }
  }))

const common = (options: Play, round: number, result: { load: number; started: number }) => ({
  system: options.variant.id,
  round,
  started: new Date(result.started).toISOString(),
  load: Math.round(result.load)
})

/** A run for each number of players */
export const playScenes = Effect.fn("playScenes")(function*(options: Play, round: number) {
  const { lines, log, problem, proxyLog, samples, started, survived, ...result } = yield* play(options)
  let failed = false
  const runs = options.scenes.map((scene, index): SceneRun => {
    const count = scene.players[0]!
    const own = linesOf(lines, count)
    const isLast = index === options.scenes.length - 1
    const kept = !failed && (isLast ? survived : stayed(log, count, stepsWith(scene)))
    const why = kept ? undefined : failed ? "It failed with fewer players before" : problem ?? "unknown"
    if (!kept) failed = true
    // Everything until the next players come
    const end = own.findLast(({ players }) => players > 0)?.time
    const until = samples.filter(({ time }) => isLast || end === undefined || time <= end)
    const cpu_by_step = cpuByStep(samples, own, count, scene.seconds)
    return {
      ...common(options, round, { ...result, started }),
      kind: "scene",
      scene,
      survived: kept,
      ...(why ? { problem: why } : {}),
      steps: stepsOf(samples, warm(own), scene.seconds),
      cpu_by_step,
      settled: hasSettled(cpu_by_step),
      peak_container_mb: Math.round(until.reduce((most, { container }) => Math.max(most, container), 0) * 10) / 10,
      cpu_seconds: Math.round((until.at(-1)?.cpu ?? 0) / 1e4) / 100,
      throttled_seconds: Math.round((until.at(-1)?.throttled ?? 0) / 1e4) / 100
    }
  })
  return { runs, counted: samples.some(({ counted }) => counted), log: proxyLog, lines, samples }
})

/** One number of players with little memory, and how much of its files the proxy reads again while it counts */
export const playLimit = Effect.fn("playLimit")(function*(options: Omit<Play, "scenes"> & { readonly scene: Scene }, round: number) {
  const { lines, runs, samples } = yield* playScenes({ ...options, scenes: [options.scene] }, round)
  const end = lines.findLast(({ players }) => players > 0)?.time
  return { runs, refaults: end ? Math.round(refaults(samples, end - options.scene.seconds * 1000, end)) : 0 }
})

/**
 * The clock of all containers is the same, so their times can be compared with that of the start. The first player begins
 * to join in the moment in which the harness writes its first line.
 */
export const playStart = Effect.fn("playStart")(function*(options: Play, start: StartRun["start"], round: number) {
  const result = yield* play(options)
  const join = result.lines.find(({ join }) => join)?.join
  const [begins] = result.lines
  if (!result.ready || !join || !begins) return { runs: [], problem: `${result.problem}\n${result.proxyLog}` }
  const ready_ms = Math.round(result.ready - result.started)
  const run: StartRun = {
    ...common(options, round, result),
    kind: "start",
    transport: options.scenes[0].transport,
    start,
    processors: options.scenes[0].processors,
    memory_mb: options.scenes[0].memory_mb,
    ready_ms,
    first_player_ms: Math.round(begins.time + join.max - result.started)
  }
  return { runs: [run] }
})
