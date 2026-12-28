#!/usr/bin/env bun
// Measures the original Geyser, geyserlite and Geyserite. README.md says how, `bun run.ts --help` with which options.
import { Console, Effect, Schedule } from "effect"
import { existsSync } from "node:fs"
import { cpus, loadavg, platform, release, totalmem } from "node:os"
import { parseArgs } from "node:util"
import { basename, join, resolve } from "node:path"
import { alone, isWanted } from "./alone.ts"
import { docker, machineName } from "./docker.ts"
import { folder, isBusy, mixes, read, rounded, SceneName, smallestLimit, whyTrial, write, type LimitRun, type Machine, type Results, type Run, type Scene, type System, type Transport } from "./results.ts"
import { playLimit, playScenes, playStart, SETTLE, type Play } from "./scene.ts"
import { smallest } from "./search.ts"
import { checkout, DEFAULT, describe, failsToo, prepareGeyserite, prepareHarness, prepareReleases, near, needsVia, TRIES, VARIANTS, type Variant } from "./systems.ts"
import { prepareWorld, WORLD } from "./world.ts"

const USAGE = `bun run.ts [scene] [start] [limits]     without a name all of them

  --geyserite <it>       an image or a Linux binary of Geyserite, instead of building this checkout
  --commit <hash>        what it was built from
  --harness <image>      an image of images/harness.Dockerfile, instead of building this checkout
  --harness-commit <hash>
  --systems <a,b>        ${DEFAULT.join(", ")} (default: all, in the heavy scene without java), or "tries" for all candidates of java-tuned:
                         ${TRIES.join(", ")}
  --scenes <a,b>         ordinary, heavy (default: both, each has its own file). Starts and limits are only in the first one.
  --transports <a,b>     raknet, nethernet (default: raknet)
  --players <a,b>        20,100 one after the other in the same container, in the heavy scene 100
  --rounds <n>           3, every round has another order. In the heavy scene 1.
  --warm-up <minutes>    5, everybody walks so long before the numbers of a scene count
  --seconds <n>          30, how long they count
  --limits-from <file>   starts the search for the smallest limits with those of an earlier file, and with the size of the heap
                         that was best there and the next ones to it, instead of all
  --mobs <n>             40, around each player. Each moves every third tick in the ordinary scene, every tick in the heavy one
  --memory <MB>          2048, the limit for scenes and starts
  --cpus <n>             4
  --client-cpus <n>      4, for the players, and as many for ViaProxy. With less it is a trial.
  --machine <text>       what the machine is, if its processor doesn't say enough
  --jobs <n>             2, how many processors the builds use
  --quick                a trial of a few minutes: the scene and the starts with 5 players, once, without the untuned ones
  --final                these numbers are meant to be published. They stay a trial if something speaks against it.
                         Waits for a quiet machine, and repeats a run in which it was busy, three times at most
  --note <text>          belongs next to the numbers, can be used more than once
  --out <file>           results/<date>-<machine>.json, with -heavy for that scene. An existing file is continued:
                         only what it doesn't have yet is measured. After midnight, name it here.
  --chunks <folder>      the region files (.mca) of an overworld, instead of generating one with a fixed seed
  --chunks-name <text>   what they are
  --not-with <pattern>   waits before each run until no container with such a name is up
  --stops-for <pattern>  stops a run if such a container appears in the middle of it, and repeats it later
  --yields-to <file>     the same if somebody touched this file in the last 30 seconds, as they wait for this one
  --hold <file>          waits before each run while this file exists`

const { values: given, positionals } = parseArgs({
  args: Bun.argv.slice(2),
  allowPositionals: true,
  options: {
    help: { type: "boolean" }, quick: { type: "boolean", default: false }, "client-cpus": { type: "string", default: "4" }, jobs: { type: "string", default: "2" }, machine: { type: "string" }, geyserite: { type: "string" }, commit: { type: "string" }, harness: { type: "string" }, "harness-commit": { type: "string" },
    systems: { type: "string" }, transports: { type: "string", default: "raknet" },
    players: { type: "string" }, rounds: { type: "string" }, seconds: { type: "string" }, "limits-from": { type: "string" },
    scenes: { type: "string" }, "warm-up": { type: "string" },
    mobs: { type: "string", default: "40" }, memory: { type: "string", default: "2048" }, cpus: { type: "string", default: "4" }, final: { type: "boolean", default: false },
    note: { type: "string", multiple: true, default: [] }, out: { type: "string" }, chunks: { type: "string" }, "chunks-name": { type: "string" }, hold: { type: "string" }, "stops-for": { type: "string" }, "yields-to": { type: "string" }, "not-with": { type: "string" }
  }
})
const PARTS = ["scene", "start", "limits"]
const DEFAULTS = given.quick
  ? { systems: "geyserite,java-tuned,geyserlite", players: "5", rounds: "1", seconds: "15", "warm-up": "0.5", scenes: "ordinary" }
  : { systems: undefined, players: undefined, rounds: undefined, seconds: "30", "warm-up": "5", scenes: SceneName.literals.join(",") }
const options = {
  ...given,
  systems: given.systems ?? DEFAULTS.systems, players: given.players ?? DEFAULTS.players, rounds: given.rounds ?? DEFAULTS.rounds,
  seconds: given.seconds ?? DEFAULTS.seconds, "warm-up": given["warm-up"] ?? DEFAULTS["warm-up"], scenes: given.scenes ?? DEFAULTS.scenes
}
if (options.help || positionals.some((part) => !PARTS.includes(part))) {
  console.log(USAGE)
  process.exit(options.help ? 0 : 1)
}
const parts = positionals.length ? positionals : given.quick ? ["scene", "start"] : PARTS
const roundsOf = (name: Scene["name"]) => Number(options.rounds ?? { ordinary: 3, heavy: 1 }[name])
const playersOf = (name: Scene["name"]) => (options.players ?? { ordinary: "20,100", heavy: "100" }[name]).split(",").map(Number).sort((a, b) => a - b)
const transports = options.transports.split(",") as Array<Transport>
const names = options.scenes.split(",").map((name) => {
  const found = SceneName.literals.find((it) => it === name)
  if (!found) throw new Error(`There is no scene ${name}`)
  return found
})
if (options.out && names.length > 1) throw new Error("--out is one file, and each scene has its own. Choose one with --scenes.")
const variants = (options.systems === "tries" ? TRIES : options.systems?.split(",") ?? DEFAULT).map((id) => {
  const variant = VARIANTS.find((variant) => variant.id === id)
  if (!variant) throw new Error(`There is no system ${id}`)
  return variant
})

/** The heavy scene is only an extra, so it is without the documented command to save time */
const variantsOf = (name: Scene["name"]) => variants.filter(({ id }) => options.systems || name !== "heavy" || id !== "java")

/** In MB. Finer steps would be within what differs from run to run. */
const LIMITS = [32, 40, 48, 56, 64, 72, 80, 88, 96, 112, 128, 144, 160, 176, 192, 224, 256, 288, 320, 352, 384, 448, 512, 576, 640, 704, 768, 832, 896, 960, 1024, 1152, 1280, 1408, 1536, 1792, 2048]

/** Pages of 4 kB in a second that a proxy may read again with a limit that is enough, 1 MB */
const REFAULTS = 250
/** A limit is too small if the median of the round trips is longer than this. The 20 ms are for what differs anyway. */
const slowest = (usual: number) => usual * 2 + 20
/** Too much of the container was heap. Otherwise the proxy was too slow or gave up, as its heap was too small. */
const hadTooMuchHeap = (problem: string) => /needed more memory|reads (its files|\d+ pages of its files) again/.test(problem)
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

const scene = (name: Scene["name"], transport: Transport, count: number, change: Partial<Scene> = {}): Scene => ({
  chunks: options.chunks ? options["chunks-name"] ?? "unknown" : WORLD,
  name, transport, players: [count], worlds: Math.ceil(count / GROUP), mobs: Number(options.mobs), moves_every: MOVES_EVERY[name], view_distance: 8,
  warm_up_seconds: warmUp(Number(options["warm-up"]), Number(options.seconds)), seconds: Number(options.seconds), rest_seconds: options.quick ? 5 : 15, after: [],
  processors: Number(options.cpus), memory_mb: Number(options.memory),
  ...(options["client-cpus"] === "4" ? {} : { clients_processors: Number(options["client-cpus"]) }), ...change
})

/** The first one has the whole warm-up. Then the JVM has compiled what it needs, so the others have a single step of it. */
const scenesOf = (name: Scene["name"], transport: Transport) =>
  playersOf(name).map((count, index, all) =>
    scene(name, transport, count, index ? { after: all.slice(0, index), warm_up_seconds: SETTLE + Number(options.seconds) } : {})) as [Scene, ...Array<Scene>]

/** Short, as many are needed */
const limitScene = (name: Scene["name"], transport: Transport, count: number, memory_mb: number) =>
  scene(name, transport, count, { warm_up_seconds: 20 + SETTLE, seconds: 20, rest_seconds: 2, memory_mb })

class Book {
  constructor(readonly file: string, public results: Results) {}
  keep(...runs: ReadonlyArray<Run>) {
    this.results = { ...this.results, runs: [...this.results.runs, ...runs] }
    return write(this.file, this.results)
  }
}

const machine = Effect.gen(function*() {
  const info = JSON.parse(yield* docker("info", "--format", "{{json .}}"))
  if (info.CgroupVersion !== "2") return yield* Effect.fail(new Error("Docker has to use cgroup v2, or nothing can be measured"))
  const needed = Number(options.cpus) + Number(options["client-cpus"]) * (variants.some(needsVia) ? 2 : 1)
  if (info.NCPU < needed) {
    return yield* Effect.fail(new Error(`Docker has ${info.NCPU} processors, and this needs ${needed}: for the proxy, the players and ViaProxy. Take less with --cpus and --client-cpus.`))
  }
  const processor = options.machine ?? cpus()[0]?.model ?? "unknown"
  const found: Machine = {
    name: machineName(info.Architecture),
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
  return !others && !held && !(options.final && isBusy(loadavg()[0]!, { cores: cpus().length }))
})
/** Looks twice, as somebody who has just stopped waiting needs a moment until their first container is there. */
const isQuiet = !options["not-with"] && !options["stops-for"] && !options["yields-to"] ? seemsQuiet : Effect.gen(function*() {
  if (!(yield* seemsQuiet)) return false
  yield* Effect.sleep("6 seconds")
  return yield* seemsQuiet
})
const untilQuiet = Effect.gen(function*() {
  if (yield* isQuiet) return
  yield* Console.log(`${new Date().toLocaleTimeString("sv")} waiting for others, the load is ${Math.round(loadavg()[0]!)}`)
  yield* quiet
})
const quiet = isQuiet.pipe(Effect.repeat({ until: (quiet) => quiet, schedule: Schedule.spaced("2 seconds") }))
/** The run itself may be the reason, so it makes no sense to go on forever */
const BUSY_RUNS = 3
const undisturbed = Effect.fn("undisturbed")(function*<A extends { readonly runs: ReadonlyArray<Run> }, E>(run: Effect.Effect<A, E>) {
  for (let tries = 1; ; tries++) {
    const result = yield* alone(run, { mayStart: isQuiet, mustStop, onStop: Console.log("  stopped, as somebody else measures. It is repeated.") })
    // One of them would make the whole file a trial
    const load = Math.max(0, ...result.runs.map(({ load }) => load))
    if (!options.final || !isBusy(load, { cores: cpus().length })) return result
    if (tries === BUSY_RUNS) {
      return yield* Effect.fail(new Error(`The machine was busy ${tries} times in a row, the last time with a load of ${load}. The same command goes on from here when it is quiet.`))
    }
    yield* Console.log(`  the machine was busy, with a load of ${load}. It is repeated.`)
  }
})

const volume = (name: string) =>
  Effect.acquireRelease(
    docker("volume", "create", `geybench-${name}`).pipe(Effect.as(`geybench-${name}`)),
    (id) => Effect.ignore(docker("volume", "rm", "-f", id))
  )

const main = Effect.scoped(Effect.gen(function*() {
  const others = yield* docker("ps", "-a", "--filter", "name=geybench-", "--format", "{{.Names}}")
  if (others.trim()) return yield* Effect.fail(new Error(`Another benchmark runs, or was interrupted. Remove its containers first:\n${others}`))

  const here = yield* machine
  yield* untilQuiet
  yield* Console.log("Preparing the images")
  const chunks = options.chunks ? resolve(options.chunks) : yield* prepareWorld
  yield* prepareHarness(options.harness, options.jobs)
  if (variants.some(({ id }) => id === "geyserite")) yield* prepareGeyserite(options.geyserite, options.jobs)
  yield* prepareReleases(variants)
  const systems: Array<System> = []
  const commit = options.commit ?? (options.geyserite ? undefined : yield* checkout)
  for (const variant of variants) systems.push(yield* describe(variant, commit, systems))
  const harness = options["harness-commit"] ?? (options.harness ? "" : yield* checkout)

  // The variants of the same program differ in flags, so they share the folder with what it has downloaded.
  // All other runs are those of a proxy that has run before. The downloads go on while the first player is there.
  const folders = new Map<string, string>()
  const playOf = (variant: Variant, scenes: Play["scenes"], flags: ReadonlyArray<string> = []): Play => ({
    variant, scenes, flags, volume: folders.get(variant.folder)!, walks: true, cold: true, chunks
  })
  const onePlayer = (transport: Transport, seconds: number): Play["scenes"] => [scene("ordinary", transport, 1, { warm_up_seconds: 0, seconds, rest_seconds: 0 })]
  for (const variant of variants) {
    if (folders.has(variant.folder)) continue
    folders.set(variant.folder, yield* volume(variant.id))
    yield* untilQuiet
    const { problem } = yield* undisturbed(playStart({ ...playOf(variant, onePlayer("raknet", 40)), cold: false }, "first", 0))
    if (problem) return yield* Effect.fail(new Error(`${variant.name} doesn't work: ${problem}`))
  }

  const now = () => new Date().toLocaleTimeString("sv")
  /** Somebody who continues a file has some of them already */
  const inRounds = <E>(name: Scene["name"], what: string, rounds: number, isDone: (variant: Variant, transport: Transport, round: number) => boolean, each: (variant: Variant, transport: Transport, round: number) => Effect.Effect<unknown, E>) =>
    Effect.gen(function*() {
      for (let round = 1; round <= rounds; round++) {
        for (const transport of transports) {
          const systems = variantsOf(name)
          for (let i = 0; i < systems.length; i++) {
            const variant = systems[(i + round - 1) % systems.length]!
            if (isDone(variant, transport, round)) continue
            yield* untilQuiet
            yield* Console.log(`${now()} ${what} ${round}/${rounds}: ${variant.name}, ${transport}`)
            yield* each(variant, transport, round)
          }
        }
      }
    })

  /** Every run is in the file at once, so an interruption costs only the one that goes on */
  const open = Effect.fn("open")(function*(name: Scene["name"]) {
    const file = options.out ?? join(folder, `${new Date().toLocaleDateString("sv")}-${here.name}${name === "heavy" ? "-heavy" : ""}${options.quick ? "-quick" : ""}.json`)
    const known: Results | undefined = (yield* Effect.promise(() => Bun.file(file).exists())) ? yield* read(file) : undefined
    if (known) {
      const reasons = mixes(known, { harness, machine: here, systems: systems.filter(({ id }) => variantsOf(name).some((variant) => variant.id === id)), scenes: transports.flatMap((transport) => scenesOf(name, transport)), limit: limitScene(name, "raknet", 1, 0) })
      if (reasons.length) return yield* Effect.fail(new Error(`${file} has numbers that can't be compared with these. Choose another file with --out.\n${reasons.join("\n")}`))
    }
    const own = systems.filter(({ id }) => variantsOf(name).some((variant) => variant.id === id))
    const earlier = options["limits-from"]
    const short = earlier && name === names[0] && parts.includes("limits")
      ? [`The search for the smallest limits started with those of ${basename(earlier)}, which was a search over all sizes of the heap. Here only the best size of it was tried and those next to it.`] : []
    const notes = [...known?.notes ?? [], ...variantsOf(name).flatMap(({ notes }) => notes), ...short, ...options.note]
    const start: Results = {
      schema: 1,
      status: options.final ? "final" : "trial",
      date: known?.date ?? new Date().toISOString(),
      machine: known?.machine ?? here,
      harness,
      systems: [...(known?.systems.filter(({ id }) => !own.some((system) => system.id === id)) ?? []), ...own],
      summary: [],
      // A run on a busy machine spoils only itself
      runs: (known?.runs ?? []).filter(({ load }) => !options.final || !isBusy(load, here)),
      notes: [...new Set(notes)]
    }
    return new Book(file, start)
  })

  const starts = (book: Book, name: Scene["name"]) => {
    const missing = (variant: Variant, transport: Transport, round: number) => (["first", "later"] as const).filter((start) =>
      !book.results.runs.some((run) => run.kind === "start" && run.system === variant.id && run.transport === transport && run.round === round && run.start === start))
    return inRounds(name, "start", roundsOf(name), (...of) => !missing(...of).length, (variant, transport, round) =>
      Effect.gen(function*() {
        for (const start of missing(variant, transport, round)) {
          // The later start has the files of the first one in memory, as after a restart
          const play = { ...playOf(variant, onePlayer(transport, 1)), cold: false }
          const { runs: [run], problem } = yield* undisturbed(Effect.scoped(Effect.gen(function*() {
            return yield* playStart(start === "first" ? { ...play, volume: yield* volume("empty") } : play, start, round)
          })))
          if (!run) { yield* Console.log(`  ${start}: ${problem}`); continue }
          yield* Console.log(`  ${start}: answers after ${run.ready_ms} ms, the first player plays after ${run.first_player_ms} ms`)
          yield* book.keep(run)
        }
      }))
  }

  const scenes = (book: Book, name: Scene["name"]) =>
    inRounds(name, name, roundsOf(name), (variant, transport, round) =>
      scenesOf(name, transport).every(({ players }) => book.results.runs.some((run) =>
        run.kind === "scene" && run.system === variant.id && run.scene.transport === transport && run.round === round && `${run.scene.players}` === `${players}`)), (variant, transport, round) =>
      Effect.gen(function*() {
        const { counted, log, runs } = yield* undisturbed(playScenes(playOf(variant, scenesOf(name, transport)), round))
        book.results = { ...book.results, machine: { ...book.results.machine, kernel_memory_is_counted: counted } }
        for (const { phase, players, container_mb, cpu_ms_per_player_second: cpu, held_back, round_trip_ms: trip, join_ms: join } of runs.flatMap(({ steps }) => steps)) {
          yield* Console.log(`  ${phase} ${players}: ${container_mb} MB${cpu === undefined ? "" : `, ${cpu} ms per player and second`}${held_back ? `, held back ${rounded(held_back * 100)} %` : ""}${trip ? `, trip ${trip.median}/${trip.p99} ms` : ""}${join ? `, join ${join.median} ms` : ""}`)
        }
        for (const { cpu_by_step, problem, scene, settled } of runs) {
          yield* Console.log(`  ${scene.players} players, ${problem ?? `${settled ? "settled" : "not settled"}: ${cpu_by_step.join(", ")} ms`}`)
        }
        if (log) yield* Console.log(log)
        yield* book.keep(...runs)
      }))

  const limits = (book: Book, name: Scene["name"]) =>
    Effect.gen(function*() {
      const rounds = roundsOf(name)
      const earlier = options["limits-from"] ? (yield* read(options["limits-from"])).runs : []
      const of = (runs: ReadonlyArray<Run>, variant: Variant, transport: Transport, count: number) =>
        runs.filter((run) => run.kind === "limit").filter(({ scene, system }) => system === variant.id && scene.transport === transport && scene.players[0] === count)
      for (const transport of transports) {
        // The most players first, as this is the number to talk about
        for (const count of playersOf(name).reverse()) {
          for (const variant of variantsOf(name).filter(({ limits }) => limits.length)) {
            yield* Console.log(`${now()} limit for ${count} players: ${variant.name}, ${transport}, ${name}`)
            const attempt = Effect.fn("attempt")(function*(memory_mb: number, flags: ReadonlyArray<string>, round: number, usual: number | undefined) {
              const done = of(book.results.runs, variant, transport, count).find((run) =>
                run.scene.memory_mb === memory_mb && run.round === round && run.flags.join(" ") === flags.join(" "))
              if (done) return done
              yield* untilQuiet
              const small = limitScene(name, transport, count, memory_mb)
              const { runs: [run], refaults } = yield* undisturbed(playLimit({ ...playOf(variant, [small], flags), scene: small }, round))
              if (!run) return yield* Effect.die("a scene without a run")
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
            // How fast it is with enough memory in a run that is as short. The usual heap may be too small for so many players,
            // which says nothing about the others.
            let usual: number | undefined
            const own = Array.from({ length: rounds }, (_, index) => ({ flags: [] as ReadonlyArray<string>, round: index + 1 }))
            const others = variant.limits.flat().filter(({ length }) => length).map((flags) => ({ flags, round: 1 }))
            const failed: Array<LimitRun> = []
            const isHopeless = (flags: ReadonlyArray<string>) => failed.some((run) => failsToo(run.flags, hadTooMuchHeap(run.problem ?? ""), flags))
            for (const { flags, round } of [...own, ...others]) {
              if (isHopeless(flags)) continue
              const run = yield* attempt(Number(options.memory), flags, round, undefined)
              if (run.survived) usual = run.round_trip_ms?.median
              if (usual !== undefined) break
              failed.push(run)
            }
            if (usual === undefined) {
              yield* Console.log("  not even all the memory is enough")
              continue
            }
            const best = smallestLimit(of(earlier, variant, transport, count))
            // A limit that is too small costs a run for each share of the heap, one that is enough only one
            const memory = best?.memory_mb ?? variant.guess
            const problems = new Map<string, string>()
            const found = yield* smallest({
              limits: LIMITS.length,
              guess: LIMITS.findIndex((limit) => limit >= memory),
              rounds,
              groups: best ? near(variant, best.flags) : variant.limits,
              survives: (limit, flags, round) => attempt(LIMITS[limit]!, flags, round, usual).pipe(Effect.map(({ problem, survived }) => {
                if (problem) problems.set(`${limit} ${flags}`, problem)
                return survived
              })),
              isHopeless: (limit, failed, flags) => failsToo(failed, hadTooMuchHeap(problems.get(`${limit} ${failed}`) ?? ""), flags)
            })
            yield* Console.log(found ? `  the smallest one is ${LIMITS[found.limit]} MB ${found.flags.join(" ")}` : "  none is enough")
          }
        }
      }
    })

  // Both before anything runs, as an old file that doesn't fit should be known now
  const books = yield* Effect.forEach(names, (name) => Effect.map(open(name), (book) => ({ name, book })))
  for (const { book, name } of books) {
    // The most important first, so that a stop leaves something that can be used. The limits take long, so one scene has to
    // do. Nobody else plays during a start, so it is the same in both.
    if (parts.includes("limits") && name === names[0]) yield* limits(book, name)
    if (parts.includes("scene")) yield* scenes(book, name)
    if (parts.includes("start") && name === names[0]) yield* starts(book, name)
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
