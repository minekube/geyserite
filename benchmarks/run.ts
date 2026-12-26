#!/usr/bin/env bun
// Measures the original Geyser and Geyserite. README.md says how, `bun run.ts --help` with which options.
import { Console, Effect, Schedule } from "effect"
import { existsSync } from "node:fs"
import { cpus, platform, release, totalmem } from "node:os"
import { parseArgs } from "node:util"
import { join, resolve } from "node:path"
import { alone, isWanted } from "./alone.ts"
import { docker } from "./docker.ts"
import { folder, mixes, read, rounded, SceneName, summarize, whyTrial, write, type LimitRun, type Machine, type Results, type Run, type Scene, type System, type Transport } from "./results.ts"
import { playScene, playStart, SETTLE, type Play } from "./scene.ts"
import { smallest } from "./search.ts"
import { checkout, DEFAULT, describe, prepareGeyserite, prepareHarness, prepareJava, TRIES, VARIANTS, type Variant } from "./systems.ts"
import { prepareWorld, WORLD } from "./world.ts"

const USAGE = `bun run.ts [scene] [start] [limits]     without a name all of them

  --geyserite <it>       an image or a Linux binary of Geyserite, instead of building this checkout
  --commit <hash>        what it was built from
  --harness <image>      an image of images/harness.Dockerfile, instead of building this checkout
  --harness-commit <hash>
  --systems <a,b>        ${DEFAULT.join(", ")}, or "tries" for all candidates of java-tuned:
                         ${TRIES.join(", ")}
  --scenes <a,b>         ordinary, heavy (default: both, each has its own file)
  --transports <a,b>     raknet, nethernet (default: raknet)
  --players <a,b>        10,50,100
  --rounds <n>           3, every round has another order
  --warm-up <minutes>    6, everybody walks so long before the numbers of a scene count
  --seconds <n>          55, how long they count
  --mobs <n>             40, around each player. Each moves every third tick in the ordinary scene, every tick in the heavy one
  --memory <MB>          2048, the limit for scenes and starts
  --cpus <n>             4
  --final                these numbers are meant to be published. They stay a trial if something speaks against it.
  --note <text>          belongs next to the numbers, can be used more than once
  --out <file>           results/<date>-<machine>.json, with -heavy for that scene. An existing file gets the new runs too.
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
    players: { type: "string", default: "10,50,100" }, rounds: { type: "string", default: "3" }, seconds: { type: "string", default: "55" },
    scenes: { type: "string", default: SceneName.literals.join(",") }, "warm-up": { type: "string", default: "6" },
    mobs: { type: "string", default: "40" }, memory: { type: "string", default: "2048" }, cpus: { type: "string", default: "4" }, final: { type: "boolean", default: false },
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
const names = options.scenes.split(",").map((name) => {
  const found = SceneName.literals.find((it) => it === name)
  if (!found) throw new Error(`There is no scene ${name}`)
  return found
})
if (options.out && names.length > 1) throw new Error("--out is one file, and each scene has its own. Choose one with --scenes.")
const variants = (options.systems === "tries" ? TRIES : options.systems.split(",")).map((id) => {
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
const whyTooSmall = (refaults: number, trip: number | undefined, usual: number | undefined) =>
  refaults > REFAULTS ? `It reads ${refaults} pages of its files again in a second`
    : trip === undefined ? "The round trip is unknown, as the clients were too slow"
    : usual !== undefined && trip > slowest(usual) ? `The round trip takes ${trip} ms, ${usual} ms with enough memory`
    : undefined

/** So many players are in the same world, however many there are */
const GROUP = 5

/** In how many ticks a mob moves once. Three is what the server of Mojang does with most of them. */
const MOVES_EVERY = { ordinary: 3, heavy: 1 }

/** Whole steps of the harness, at least as long as asked for */
const warmUp = (minutes: number, seconds: number) => Math.ceil(minutes * 60 / (SETTLE + seconds)) * (SETTLE + seconds)

const scene = (name: Scene["name"], transport: Transport, change: Partial<Scene> = {}): Scene => ({
  chunks: options.chunks ? options["chunks-name"] ?? "unknown" : WORLD,
  name, transport, players, worlds: Math.ceil(Math.max(...change.players ?? players) / GROUP), mobs: Number(options.mobs), moves_every: MOVES_EVERY[name], view_distance: 8,
  warm_up_seconds: warmUp(Number(options["warm-up"]), Number(options.seconds)), seconds: Number(options.seconds), rest_seconds: 30,
  processors: Number(options.cpus), memory_mb: Number(options.memory), ...change
})

/** Short, as many are needed */
const limitScene = (name: Scene["name"], transport: Transport, count: number, memory_mb: number) =>
  scene(name, transport, { players: [count], warm_up_seconds: 20 + SETTLE, seconds: 20, rest_seconds: 2, memory_mb })

class Book {
  constructor(readonly file: string, public results: Results) {}
  keep(run: Run) {
    this.results = { ...this.results, runs: [...this.results.runs, run] }
    return write(this.file, this.results)
  }
}

const machine = Effect.gen(function*() {
  const info = JSON.parse(yield* docker("info", "--format", "{{json .}}"))
  const processor = cpus()[0]?.model ?? "unknown"
  const found: Machine = {
    name: platform() === "darwin" ? processor.toLowerCase().replaceAll(" ", "-") : `linux-${info.Architecture}`,
    processor,
    architecture: info.Architecture,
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
  const systems: Array<System> = []
  const commit = options.commit ?? (options.geyserite ? undefined : yield* checkout)
  for (const variant of variants) systems.push(yield* describe(variant, commit, systems))
  const harness = options["harness-commit"] ?? (options.harness ? "" : yield* checkout)

  // The Java variants are the same program and differ in flags, so they share the folder with what it has downloaded.
  // All other runs are those of a proxy that has run before. The downloads go on while the first player is there.
  const folders = new Map<string, string>()
  const playOf = (variant: Variant, scene: Scene, flags: ReadonlyArray<string> = []): Play => ({
    variant, scene, flags, volume: folders.get(variant.program)!, walks: true, cold: true, chunks
  })
  const onePlayer = (transport: Transport, seconds: number) => scene("ordinary", transport, { players: [1], worlds: 1, warm_up_seconds: 0, seconds, rest_seconds: 0 })
  for (const variant of variants) {
    if (folders.has(variant.program)) continue
    folders.set(variant.program, yield* volume(variant.id))
    yield* untilQuiet
    const { problem } = yield* undisturbed(playStart({ ...playOf(variant, onePlayer("raknet", 40)), cold: false }, "first", 0))
    if (problem) return yield* Effect.fail(new Error(`${variant.name} doesn't work: ${problem}`))
  }

  const now = () => new Date().toLocaleTimeString("sv")
  const inRounds = <E>(name: string, counts: ReadonlyArray<number>, each: (variant: Variant, transport: Transport, round: number, count: number) => Effect.Effect<unknown, E>) =>
    Effect.gen(function*() {
      for (let round = 1; round <= rounds; round++) {
        for (const transport of transports) {
          for (const count of counts) {
            for (let i = 0; i < variants.length; i++) {
              const variant = variants[(i + round - 1) % variants.length]!
              yield* untilQuiet
              yield* Console.log(`${now()} ${name} ${round}/${rounds}: ${variant.name}, ${count} players, ${transport}`)
              yield* each(variant, transport, round, count)
            }
          }
        }
      }
    })

  /** Every run is in the file at once, so an interruption costs only the one that goes on */
  const open = Effect.fn("open")(function*(name: Scene["name"]) {
    const file = options.out ?? join(folder, `${new Date().toLocaleDateString("sv")}-${here.name}${name === "heavy" ? "-heavy" : ""}.json`)
    const known: Results | undefined = (yield* Effect.promise(() => Bun.file(file).exists())) ? yield* read(file) : undefined
    if (known) {
      const reasons = mixes(known, { harness, machine: here, systems, scenes: [scene(name, "raknet"), limitScene(name, "raknet", 1, 0)] })
      if (reasons.length) return yield* Effect.fail(new Error(`${file} has numbers that can't be compared with these. Choose another file with --out.\n${reasons.join("\n")}`))
    }
    const notes = [...known?.notes ?? [], ...variants.flatMap(({ notes }) => notes), ...options.note]
    const start: Results = {
      schema: 1,
      status: options.final ? "final" : "trial",
      date: known?.date ?? new Date().toISOString(),
      machine: known?.machine ?? here,
      harness,
      systems: [...(known?.systems.filter(({ id }) => !systems.some((system) => system.id === id)) ?? []), ...systems],
      summary: [],
      runs: known?.runs ?? [],
      notes: [...new Set(notes)]
    }
    return new Book(file, start)
  })

  const starts = (book: Book) =>
    inRounds("start", [1], (variant, transport, round) =>
      Effect.gen(function*() {
        for (const start of ["first", "later"] as const) {
          // The later start has the files of the first one in memory, as after a restart
          const play = { ...playOf(variant, onePlayer(transport, 1)), cold: false }
          const { run, problem } = yield* undisturbed(Effect.scoped(Effect.gen(function*() {
            return yield* playStart(start === "first" ? { ...play, volume: yield* volume("empty") } : play, start, round)
          })))
          if (!run) { yield* Console.log(`  ${start}: ${problem}`); continue }
          yield* Console.log(`  ${start}: answers after ${run.ready_ms} ms, the first player plays after ${run.first_player_ms} ms`)
          yield* book.keep(run)
        }
      }))

  // Each number of players for itself, so that a proxy that loses some of 100 keeps its numbers with 10
  const scenes = (book: Book, name: Scene["name"]) =>
    inRounds(name, players, (variant, transport, round, count) =>
      Effect.gen(function*() {
        const { run, counted, log } = yield* undisturbed(playScene(playOf(variant, scene(name, transport, { players: [count] })), round))
        book.results = { ...book.results, machine: { ...book.results.machine, kernel_memory_is_counted: counted } }
        for (const { phase, players, container_mb, cpu_ms_per_player_second: cpu, held_back, round_trip_ms: trip, join_ms: join } of run.steps) {
          yield* Console.log(`  ${phase} ${players}: ${container_mb} MB${cpu === undefined ? "" : `, ${cpu} ms per player and second`}${held_back ? `, held back ${rounded(held_back * 100)} %` : ""}${trip ? `, trip ${trip.median}/${trip.p99} ms` : ""}${join ? `, join ${join.median} ms` : ""}`)
        }
        yield* Console.log(`  ${run.settled ? "settled" : "not settled"}: ${run.minutes.join(", ")} ms`)
        if (run.problem) yield* Console.log(`  ${run.problem}\n${log}`)
        yield* book.keep(run)
      }))

  const limits = (book: Book, name: Scene["name"]) =>
    Effect.gen(function*() {
      for (const transport of transports) {
        for (const count of players) {
          for (const variant of variants.filter(({ limits }) => limits.length)) {
            yield* Console.log(`${now()} limit for ${count} players: ${variant.name}, ${transport}, ${name}`)
            const attempt = Effect.fn("attempt")(function*(memory_mb: number, flags: ReadonlyArray<string>, round: number, usual: number | undefined) {
              yield* untilQuiet
              const { run, refaults } = yield* undisturbed(playScene(playOf(variant, limitScene(name, transport, count, memory_mb), flags), round))
              const trip = run.steps.find(({ phase }) => phase === "playing")?.round_trip_ms
              const problem = run.problem ?? whyTooSmall(refaults, trip?.median, usual)
              const limit: LimitRun = {
                system: run.system, round, started: run.started, load: run.load, kind: "limit", scene: run.scene, survived: problem === undefined,
                ...(problem ? { problem } : {}), refaults_per_second: refaults, ...(trip ? { round_trip_ms: trip } : {}), flags
              }
              yield* Console.log(`  ${memory_mb} MB ${flags.join(" ")}: ${problem ?? `enough, trip ${trip?.median} ms, ${refaults} pages again`}`)
              yield* book.keep(limit)
              return limit
            })
            // How fast it is with enough memory in a run that is as short
            let usual: number | undefined
            for (let round = 1; round <= rounds && usual === undefined; round++) {
              const run = yield* attempt(Number(options.memory), [], round, undefined)
              if (run.survived) usual = run.round_trip_ms?.median
            }
            if (usual === undefined) {
              yield* Console.log("  not even all the memory is enough")
              continue
            }
            const memory = summarize([], book.results.runs).find((it) =>
              it.metric === "memory_playing" && it.system === variant.id && it.transport === transport && it.players === count)?.median ?? 256
            const found = yield* smallest({
              limits: LIMITS.length,
              guess: LIMITS.findIndex((limit) => limit >= memory),
              rounds,
              groups: variant.limits,
              survives: (limit, flags, round) => attempt(LIMITS[limit]!, flags, round, usual).pipe(Effect.map(({ survived }) => survived))
            })
            yield* Console.log(found ? `  the smallest one is ${LIMITS[found.limit]} MB ${found.flags.join(" ")}` : "  none is enough")
          }
        }
      }
    })

  // Both before anything runs, as an old file that doesn't fit should be known now
  const books = yield* Effect.forEach(names, (name) => Effect.map(open(name), (book) => ({ name, book })))
  for (const { book, name } of books) {
    // Nobody else plays during a start, so it is the same in both scenes
    if (parts.includes("start") && name === names[0]) yield* starts(book)
    if (parts.includes("scene")) yield* scenes(book, name)
    if (parts.includes("limits")) yield* limits(book, name)
    const reasons = whyTrial(book.results)
    yield* Console.log(`${book.file}${reasons.length ? `\nNot to be published, as\n${reasons.map((it) => `- ${it}`).join("\n")}` : ""}`)
  }
}))

// Ctrl+C takes the containers away too
const stopped = new AbortController()
for (const signal of ["SIGINT", "SIGTERM"] as const) process.on(signal, () => stopped.abort())

Effect.runPromise(main, { signal: stopped.signal }).catch((error) => {
  console.error(error)
  process.exit(1)
})
