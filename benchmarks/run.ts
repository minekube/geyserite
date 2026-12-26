#!/usr/bin/env bun
// Measures the original Geyser and Geyserite. README.md says how, `bun run.ts --help` with which options.
import { Console, Effect, Schedule } from "effect"
import { existsSync } from "node:fs"
import { cpus, platform, release, totalmem } from "node:os"
import { parseArgs } from "node:util"
import { join, resolve } from "node:path"
import { alone, isWanted } from "./alone.ts"
import { docker } from "./docker.ts"
import { folder, read, rounded, smallestLimit, summarize, write, type LimitRun, type Machine, type Results, type Run, type Scene, type Summary, type Transport } from "./results.ts"
import { playScene, playStart, type Play } from "./scene.ts"
import { DEFAULT, describe, prepareGeyserite, prepareHarness, prepareJava, VARIANTS, type Variant } from "./systems.ts"
import { prepareWorld, WORLD } from "./world.ts"

const USAGE = `bun run.ts [scene] [start] [limits]     without a name all of them

  --geyserite <it>       an image or a Linux binary of Geyserite, instead of building this checkout
  --commit <hash>        what it was built from
  --harness <image>      an image of images/harness.Dockerfile, instead of building this checkout
  --harness-commit <hash>
  --systems <a,b>        ${VARIANTS.map(({ id }) => id).join(", ")}
  --transports <a,b>     raknet, nethernet (default: raknet)
  --players <a,b>        10,50,100
  --rounds <n>           3, every round has another order
  --seconds <n>          30, how long everybody walks in each step
  --mobs <n>             40, around each player. Each moves 20 times a second, as often as three on a real server
  --memory <MB>          2048, the limit for scenes and starts
  --cpus <n>             2
  --final                these numbers may be published. Without it they are a trial.
  --note <text>          belongs next to the numbers, can be used more than once
  --out <file>           results/<date>-<machine>.json. An existing file gets the new runs too.
  --chunks <folder>      the region files (.mca) of an overworld, instead of generating one with a fixed seed
  --chunks-name <text>   what they are
  --not-with <pattern>   waits before each run until no container with such a name is up
  --stops-for <pattern>  stops a run if such a container appears in the middle of it, and repeats it later
  --yields-to <file>     the same if somebody touched this file in the last 30 seconds, as they wait for this one
  --hold <file>          waits before each run while this file exists`

const { values: options, positionals } = parseArgs({
  args: Bun.argv.slice(2),
  allowPositionals: true,
  options: {
    help: { type: "boolean" }, geyserite: { type: "string" }, commit: { type: "string" }, harness: { type: "string" }, "harness-commit": { type: "string" },
    systems: { type: "string", default: DEFAULT.join(",") }, transports: { type: "string", default: "raknet" },
    players: { type: "string", default: "10,50,100" }, rounds: { type: "string", default: "3" }, seconds: { type: "string", default: "30" },
    mobs: { type: "string", default: "40" }, memory: { type: "string", default: "2048" }, cpus: { type: "string", default: "2" }, final: { type: "boolean", default: false },
    note: { type: "string", multiple: true, default: [] }, out: { type: "string" }, chunks: { type: "string" }, "chunks-name": { type: "string" }, hold: { type: "string" }, "stops-for": { type: "string" }, "yields-to": { type: "string" }, "not-with": { type: "string" }
  }
})
const PARTS = ["scene", "start", "limits"]
if (options.help || positionals.some((part) => !PARTS.includes(part))) {
  console.log(USAGE)
  process.exit(options.help ? 0 : 1)
}
const parts = positionals.length ? positionals : PARTS
const rounds = Number(options.rounds)
const players = options.players.split(",").map(Number)
const transports = options.transports.split(",") as Array<Transport>
const variants = options.systems.split(",").map((id) => {
  const variant = VARIANTS.find((variant) => variant.id === id)
  if (!variant) throw new Error(`There is no system ${id}`)
  return variant
})

/** In MB. Finer steps would be within what differs from run to run. */
const LIMITS = [32, 40, 48, 56, 64, 72, 80, 88, 96, 112, 128, 144, 160, 176, 192, 224, 256, 288, 320, 352, 384, 448, 512, 576, 640, 768, 896, 1024, 1280, 1536, 2048]

/** Pages of 4 kB in a second that a proxy may read again with a limit that is enough, 1 MB */
const REFAULTS = 250
/** A limit is too small if the median of the round trips is longer than this. The 20 ms are for what differs anyway. */
const slowest = (usual: number) => usual * 2 + 20

/** So many players are in the same world, however many there are */
const GROUP = 5

const scene = (transport: Transport, change: Partial<Scene> = {}): Scene => ({
  chunks: options.chunks ? options["chunks-name"] ?? "unknown" : WORLD,
  transport, players, worlds: Math.ceil(Math.max(...change.players ?? players) / GROUP), mobs: Number(options.mobs), view_distance: 8, seconds: Number(options.seconds), rest_seconds: 30,
  processors: Number(options.cpus), memory_mb: Number(options.memory), ...change
})

const machine = Effect.gen(function*() {
  const info = JSON.parse(yield* docker("info", "--format", "{{json .}}"))
  const processor = cpus()[0]?.model ?? "unknown"
  const found: Machine = {
    name: platform() === "darwin" ? processor.toLowerCase().replaceAll(" ", "-") : `linux-${info.Architecture}`,
    processor,
    cores: cpus().length,
    memory_gb: Math.round(totalmem() / 2 ** 30),
    system: `${platform()} ${release()}`,
    kernel: `${info.KernelVersion}, ${info.NCPU} cores, ${rounded(info.MemTotal / 2 ** 30)} GB`,
    docker: `${info.ServerVersion}, ${info.OperatingSystem}`,
    kernel_memory_is_counted: false
  }
  return found
})

const runs = (pattern: string | undefined) =>
  pattern ? docker("ps", "-q", "--filter", `name=${pattern}`).pipe(Effect.map((ids) => ids.trim() !== "")) : Effect.succeed(false)
const mustStop = Effect.gen(function*() {
  return (options["yields-to"] !== undefined && isWanted(options["yields-to"])) || (yield* runs(options["stops-for"]))
})
const seemsQuiet = Effect.gen(function*() {
  const others = (yield* mustStop) || (yield* runs(options["not-with"]))
  const held = options.hold !== undefined && existsSync(options.hold)
  return !others && !held
})
/** Looks twice, as somebody who has just stopped waiting needs a moment until their first container is there. */
const isQuiet = !options["not-with"] && !options["stops-for"] && !options["yields-to"] ? seemsQuiet : Effect.gen(function*() {
  if (!(yield* seemsQuiet)) return false
  yield* Effect.sleep("6 seconds")
  return yield* seemsQuiet
})
const untilQuiet = isQuiet.pipe(Effect.repeat({ until: (quiet) => quiet, schedule: Schedule.spaced("2 seconds") }))
const undisturbed = <A, E>(run: Effect.Effect<A, E>) =>
  alone(run, { mayStart: isQuiet, mustStop, onStop: Console.log("  stopped, as somebody else measures. It is repeated.") })

const volume = (name: string) =>
  Effect.acquireRelease(
    docker("volume", "create", `geybench-${name}`).pipe(Effect.as(`geybench-${name}`)),
    (id) => Effect.ignore(docker("volume", "rm", "-f", id))
  )

const main = Effect.scoped(Effect.gen(function*() {
  const others = yield* docker("ps", "-a", "--filter", "name=geybench-", "--format", "{{.Names}}")
  if (others.trim()) return yield* Effect.fail(new Error(`Another benchmark runs, or was interrupted. Remove its containers first:\n${others}`))

  yield* untilQuiet
  yield* Console.log("Preparing the images")
  const chunks = options.chunks ? resolve(options.chunks) : yield* prepareWorld
  yield* prepareHarness(options.harness)
  if (variants.some(({ id }) => id === "geyserite")) yield* prepareGeyserite(options.geyserite)
  if (variants.some(({ id }) => id !== "geyserite")) yield* prepareJava(variants.find(({ id }) => id === "java-tuned"))
  const here = yield* machine
  const file = options.out ?? join(folder, `${new Date().toLocaleDateString("sv")}-${here.name}.json`)
  const known: Results | undefined = (yield* Effect.promise(() => Bun.file(file).exists())) ? yield* read(file) : undefined
  const systems = yield* Effect.forEach(variants, (variant) => describe(variant, options.commit, known?.systems ?? []), { concurrency: "unbounded" })
  for (const system of systems) {
    const before = known?.systems.find(({ id }) => id === system.id)
    if (before && before.program_mb !== system.program_mb) {
      return yield* Effect.fail(new Error(`${file} has numbers of another ${system.id}. Choose another file with --out.`))
    }
  }
  let results: Results = {
    schema: 1,
    status: options.final ? "final" : "trial",
    date: known?.date ?? new Date().toISOString(),
    machine: known?.machine ?? here,
    harness: options["harness-commit"] ?? known?.harness ?? "this checkout",
    systems: [...(known?.systems.filter(({ id }) => !systems.some((system) => system.id === id)) ?? []), ...systems],
    summary: [],
    runs: known?.runs ?? [],
    notes: [...new Set([...(known?.notes ?? []), ...variants.flatMap(({ note }) => note ?? []), ...options.note])]
  }
  const keep = (run: Run) => {
    results = { ...results, runs: [...results.runs, run] }
    return write(file, results)
  }

  const folders = new Map<string, string>()
  const inRounds = <E>(name: string, counts: ReadonlyArray<number>, each: (variant: Variant, transport: Transport, round: number, count: number) => Effect.Effect<unknown, E>) =>
    Effect.gen(function*() {
      for (let round = 1; round <= rounds; round++) {
        for (const transport of transports) {
          for (const count of counts) {
            for (let i = 0; i < variants.length; i++) {
              const variant = variants[(i + round - 1) % variants.length]!
              yield* untilQuiet
              yield* Console.log(`${new Date().toLocaleTimeString("sv")} ${name} ${round}/${rounds}: ${variant.name}, ${count} players, ${transport}`)
              yield* each(variant, transport, round, count)
            }
          }
        }
      }
    })
  const options_ = (variant: Variant, scene: Scene, flags: ReadonlyArray<string> = []): Play => ({
    variant, scene, flags, volume: folders.get(variant.id)!, walks: true, warmsUp: true, cold: true, chunks
  })
  const onePlayer = (transport: Transport) => scene(transport, { players: [1], worlds: 1, seconds: 1, rest_seconds: 0 })

  // All other runs are those of a proxy that has run before. The downloads go on while the first player is there.
  for (const variant of variants) {
    folders.set(variant.id, yield* volume(variant.id))
    yield* untilQuiet
    const { problem } = yield* undisturbed(playStart({ ...options_(variant, { ...onePlayer("raknet"), seconds: 40 }), warmsUp: false, cold: false }, "first", 0))
    if (problem) return yield* Effect.fail(new Error(`${variant.name} doesn't work: ${problem}`))
  }

  if (parts.includes("start")) {
    yield* inRounds("start", [1], (variant, transport, round) =>
      Effect.scoped(Effect.gen(function*() {
        for (const start of ["first", "later"] as const) {
          // The later start has the files of the first one in memory, as after a restart
          const play = { ...options_(variant, onePlayer(transport)), warmsUp: false, cold: false }
          const { run, problem } = yield* undisturbed(Effect.scoped(Effect.gen(function*() {
            return yield* playStart(start === "first" ? { ...play, volume: yield* volume("empty") } : play, start, round)
          })))
          if (!run) { yield* Console.log(`  ${start}: ${problem}`); continue }
          yield* Console.log(`  ${start}: answers after ${run.ready_ms} ms, the first player plays after ${run.first_player_ms} ms`)
          yield* keep(run)
        }
      })))
  }

  if (parts.includes("scene")) {
    // Each number of players for itself, so that a proxy that loses some of 100 keeps its numbers with 10
    yield* inRounds("scene", players, (variant, transport, round, count) =>
      Effect.gen(function*() {
        const { run, counted, log } = yield* undisturbed(playScene(options_(variant, scene(transport, { players: [count] })), round))
        results = { ...results, machine: { ...results.machine, kernel_memory_is_counted: counted } }
        for (const { phase, players, container_mb, cpu_ms_per_player_second: cpu, round_trip_ms: trip, join_ms: join } of run.steps) {
          yield* Console.log(`  ${phase} ${players}: ${container_mb} MB${cpu === undefined ? "" : `, ${cpu} ms per player and second`}${trip ? `, trip ${trip.median}/${trip.p99} ms` : ""}${join ? `, join ${join.median} ms` : ""}`)
        }
        if (run.problem) yield* Console.log(`  ${run.problem}\n${log}`)
        yield* keep(run)
      }))
  }

  if (parts.includes("limits")) {
    const needed = (metric: Summary["metric"], variant: Variant, transport: Transport, count: number) =>
      summarize([], results.runs).find((it) => it.metric === metric && it.system === variant.id && it.transport === transport && it.players === count)?.median
    const survives = Effect.fn("survives")(function*(variant: Variant, transport: Transport, count: number, memory_mb: number, flags: ReadonlyArray<string>, round: number) {
      yield* untilQuiet
      const small = scene(transport, { players: [count], seconds: 20, rest_seconds: 2, memory_mb })
      const { run, refaults } = yield* undisturbed(playScene(options_(variant, small, flags), round))
      const { system, started, load } = run
      const trip = run.steps.find(({ phase }) => phase === "playing")?.round_trip_ms
      const usual = needed("round_trip_median", variant, transport, count)
      const problem = run.problem ?? (refaults > REFAULTS ? `It reads ${refaults} pages of its files again in a second`
        : trip && usual !== undefined && trip.median > slowest(usual) ? `The round trip takes ${trip.median} ms, ${usual} ms with enough memory`
        : undefined)
      const survived = problem === undefined
      const limit: LimitRun = { system, round, started, load, kind: "limit", scene: small, survived, ...(problem ? { problem } : {}), refaults_per_second: refaults, ...(trip ? { round_trip_ms: trip } : {}), flags }
      yield* Console.log(`  ${count} players in ${memory_mb} MB ${flags.join(" ")}: ${survived ? `enough, trip ${trip?.median} ms, ${refaults} pages again` : problem}`)
      yield* keep(limit)
      return survived
    })
    for (const transport of transports) {
      for (const count of players) {
        for (const variant of variants.filter(({ limits }) => limits.length)) {
          yield* Console.log(`${new Date().toLocaleTimeString("sv")} limit for ${count} players: ${variant.name}, ${transport}`)
          // Between the largest one that was too small and the smallest one that was enough, twice as far with every try
          let small = -1, enough = LIMITS.length, step = 1
          let next = Math.min(LIMITS.length - 1, Math.max(0, LIMITS.findIndex((limit) => limit >= (needed("memory_playing", variant, transport, count) ?? 256))))
          while (enough - small > 1) {
            let survived = false
            for (const flags of variant.limits) {
              survived = yield* survives(variant, transport, count, LIMITS[next]!, flags, 1)
              if (survived) break
            }
            if (survived) enough = next
            else small = next
            next = small < 0 ? Math.max(0, enough - step) : enough === LIMITS.length ? Math.min(LIMITS.length - 1, small + step) : (small + enough) >> 1
            step *= 2
          }
          // The smallest one has to be enough in every round, or the next one is tried
          for (let index = enough; index < LIMITS.length; index++) {
            const tries = () => results.runs.filter((run): run is LimitRun =>
              run.kind === "limit" && run.system === variant.id && run.scene.transport === transport && run.scene.players[0] === count)
            const flags = tries().findLast((run) => run.survived)?.flags ?? variant.limits[0]!
            for (let round = 2; round <= rounds; round++) {
              if (!(yield* survives(variant, transport, count, LIMITS[index]!, flags, round))) break
            }
            const found = smallestLimit(tries())
            if (found && found.runs >= rounds) break
          }
        }
      }
    }
  }
  yield* Console.log(file)
}))

// Ctrl+C takes the containers away too
const stopped = new AbortController()
for (const signal of ["SIGINT", "SIGTERM"] as const) process.on(signal, () => stopped.abort())

Effect.runPromise(main, { signal: stopped.signal }).catch((error) => {
  console.error(error)
  process.exit(1)
})
