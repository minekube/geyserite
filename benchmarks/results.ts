// The format of results/<date>-<machine>.json. README.md explains it for readers, this is what is checked.
import { Data, Effect, Schema } from "effect"
import { fileURLToPath } from "node:url"

const Optional = <S extends Schema.Top>(schema: S) => Schema.optionalKey(schema)

export const Transport = Schema.Literals(["raknet", "nethernet"])

export const Machine = Schema.Struct({
  name: Schema.String,
  processor: Schema.String,
  cores: Schema.Number,
  memory_gb: Schema.Number,
  system: Schema.String,
  /** Of the machine the containers run on, which is a virtual one on a Mac */
  kernel: Schema.String,
  docker: Schema.String,
  /** Whether the kernel counts its own memory (sockets, page tables, stacks) in the container. OrbStack doesn't. */
  kernel_memory_is_counted: Schema.Boolean
})

export const System = Schema.Struct({
  id: Schema.String,
  name: Schema.String,
  version: Schema.String,
  /** Of the source it was built from, if that is known */
  commit: Optional(Schema.String),
  image: Schema.String,
  /** What was started, with all flags */
  command: Schema.Array(Schema.String),
  /** Compressed as it is downloaded, and unpacked. The program is the binary or the jar without a JRE. */
  image_mb: Schema.Number,
  image_download_mb: Schema.Number,
  program_mb: Schema.Number
})

export const Scene = Schema.Struct({
  transport: Transport,
  players: Schema.Array(Schema.Number),
  worlds: Schema.Number,
  mobs: Schema.Number,
  view_distance: Schema.Number,
  /** Which world the chunks are from */
  chunks: Schema.String,
  /** How long everybody walks in each step, and how long nobody plays before and after */
  seconds: Schema.Number,
  rest_seconds: Schema.Number,
  processors: Schema.Number,
  memory_mb: Schema.Number
})

/** From the server through the proxy to the client and back */
export const RoundTrip = Schema.Struct({ median: Schema.Number, p99: Schema.Number, max: Schema.Number })

/** One step of a scene. The memory is the median of the seconds in which everybody walks. */
export const Step = Schema.Struct({
  phase: Schema.Literals(["idle", "playing", "left"]),
  /** Who plays in this step. 0 before anybody came, and in "left" how many have left again */
  players: Schema.Number,
  /** What `docker stats` shows: everything but the files that the kernel can drop, and `kernel_mb` where it isn't counted */
  container_mb: Schema.Number,
  /** What `ps` and `top` show for the process */
  rss_mb: Schema.Number,
  /** Calculated: page tables, stacks of threads and buffers of sockets. See watch.sh. */
  kernel_mb: Schema.Number,
  /** Processor time for one player in one second */
  cpu_ms_per_player_second: Optional(Schema.Number),
  round_trip_ms: Optional(RoundTrip),
  /** From the first packet of a client until it stands in the world, for those who joined in this step, one after the other */
  join_ms: Optional(Schema.Struct({ median: Schema.Number, max: Schema.Number }))
})

const common = {
  system: Schema.String,
  round: Schema.Number,
  started: Schema.String,
  /** Load average of the machine right before */
  load: Schema.Number
}

export const SceneRun = Schema.Struct({
  ...common,
  kind: Schema.Literal("scene"),
  scene: Scene,
  /** Whether all players stayed until the end */
  survived: Schema.Boolean,
  /** What went wrong otherwise */
  problem: Optional(Schema.String),
  steps: Schema.Array(Step),
  peak_container_mb: Schema.Number,
  /** From the start of the container until everybody left */
  cpu_seconds: Schema.Number,
  /** How long the limit of processors held it back */
  throttled_seconds: Schema.Number
})

export const StartRun = Schema.Struct({
  ...common,
  kind: Schema.Literal("start"),
  transport: Transport,
  /** first: an empty folder, everything is downloaded. later: the folder of a proxy that ran before */
  start: Schema.Literals(["first", "later"]),
  /** From the start of the container until it answers to a ping, and until the first player stands in the world */
  ready_ms: Schema.Number,
  first_player_ms: Schema.Number
})

/** Whether a memory limit is enough. Every try is kept, the summary has the smallest limit that never failed. */
export const LimitRun = Schema.Struct({
  ...common,
  kind: Schema.Literal("limit"),
  scene: Scene,
  /** All players stay, and the proxy is as fast as with much memory. README.md has the exact rules. */
  survived: Schema.Boolean,
  problem: Optional(Schema.String),
  /** Pages of 4 kB that were dropped for lack of memory and read again, while everybody walks */
  refaults_per_second: Schema.Number,
  round_trip_ms: Optional(RoundTrip),
  /** Flags on top of the command of the system, such as the size of the heap */
  flags: Schema.Array(Schema.String)
})

export const Run = Schema.Union([SceneRun, StartRun, LimitRun])

/** One number to show. This is the part that the README and the video read. */
export const Summary = Schema.Struct({
  metric: Schema.Literals([
    "memory_idle",
    "memory_playing",
    "memory_left",
    "smallest_limit",
    "cpu_per_player_second",
    "cpu_scene",
    "round_trip_median",
    "round_trip_p99",
    "join_median",
    "ready",
    "first_player",
    "image",
    "image_download",
    "program"
  ]),
  unit: Schema.Literals(["MB", "ms", "s"]),
  system: Schema.String,
  transport: Optional(Transport),
  players: Optional(Schema.Number),
  start: Optional(Schema.Literals(["first", "later"])),
  /** Of all runs that kept their players. Of a single run, all three are the same. */
  median: Schema.Number,
  min: Schema.Number,
  max: Schema.Number,
  runs: Schema.Number
})

export const Results = Schema.Struct({
  schema: Schema.Literal(1),
  /** Numbers of a trial must not be published: too few runs, or a busy machine */
  status: Schema.Literals(["trial", "final"]),
  date: Schema.String,
  machine: Machine,
  /** The commit of the harness that plays the clients and the servers */
  harness: Schema.String,
  systems: Schema.Array(System),
  summary: Schema.Array(Summary),
  runs: Schema.Array(Run),
  /** What belongs next to the numbers of this file */
  notes: Schema.Array(Schema.String)
})

export type Transport = typeof Transport.Type
export type Machine = typeof Machine.Type
export type System = typeof System.Type
export type Scene = typeof Scene.Type
export type Step = typeof Step.Type
export type SceneRun = typeof SceneRun.Type
export type StartRun = typeof StartRun.Type
export type LimitRun = typeof LimitRun.Type
export type Run = typeof Run.Type
export type Summary = typeof Summary.Type
export type Results = typeof Results.Type

export class ResultsError extends Data.TaggedError("ResultsError")<{ file: string; cause: unknown }> {}

export const folder = fileURLToPath(new URL("results/", import.meta.url))

export const read = Effect.fn("read")(function*(file: string) {
  const json = yield* Effect.tryPromise({ try: () => Bun.file(file).json(), catch: (cause) => new ResultsError({ file, cause }) })
  return yield* Schema.decodeUnknownEffect(Results)(json).pipe(Effect.mapError((cause) => new ResultsError({ file, cause })))
})

export const write = Effect.fn("write")(function*(file: string, results: Results) {
  const all = { ...results, summary: summarize(results.systems, results.runs) }
  const json = yield* Schema.encodeEffect(Results)(all).pipe(Effect.mapError((cause) => new ResultsError({ file, cause })))
  yield* Effect.tryPromise({ try: () => Bun.write(file, JSON.stringify(json, null, 2) + "\n"), catch: (cause) => new ResultsError({ file, cause }) })
})

export const median = (values: ReadonlyArray<number>) => {
  const sorted = [...values].sort((a, b) => a - b)
  const middle = sorted.length >> 1
  return sorted.length % 2 ? sorted[middle]! : (sorted[middle - 1]! + sorted[middle]!) / 2
}

export const rounded = (value: number, digits = 1) => Number(value.toFixed(digits))

type Key = Omit<Summary, "median" | "min" | "max" | "runs">

export const summarize = (systems: ReadonlyArray<System>, runs: ReadonlyArray<Run>): Array<Summary> => {
  const values = new Map<string, { key: Key; values: Array<number> }>()
  const add = (key: Key, value: number | undefined) => {
    if (value === undefined) return
    const id = JSON.stringify(key)
    const known = values.get(id)
    if (known) known.values.push(value)
    else values.set(id, { key, values: [value] })
  }
  for (const system of systems) {
    add({ metric: "program", unit: "MB", system: system.id }, system.program_mb)
    add({ metric: "image", unit: "MB", system: system.id }, system.image_mb)
    add({ metric: "image_download", unit: "MB", system: system.id }, system.image_download_mb)
  }
  for (const run of runs) {
    const { system } = run
    if (run.kind === "start") {
      const key = { unit: "ms", system, transport: run.transport, start: run.start } as const
      add({ metric: "ready", ...key }, run.ready_ms)
      add({ metric: "first_player", ...key }, run.first_player_ms)
    } else if (run.kind === "scene" && run.survived) {
      // A proxy that lost players needed less memory and less time, for the wrong reason. `runs` still has it.
      const { transport } = run.scene
      for (const step of run.steps) {
        const key = { system, transport, players: step.players }
        const memory = ({ idle: "memory_idle", playing: "memory_playing", left: "memory_left" } as const)[step.phase]
        add({ metric: memory, unit: "MB", ...key }, step.container_mb)
        add({ metric: "cpu_per_player_second", unit: "ms", ...key }, step.cpu_ms_per_player_second)
        add({ metric: "round_trip_median", unit: "ms", ...key }, step.round_trip_ms?.median)
        add({ metric: "round_trip_p99", unit: "ms", ...key }, step.round_trip_ms?.p99)
        add({ metric: "join_median", unit: "ms", ...key }, step.join_ms?.median)
      }
      add({ metric: "cpu_scene", unit: "s", system, transport, players: Math.max(...run.scene.players) }, run.cpu_seconds)
    }
  }
  const limits = runs.filter((run) => run.kind === "limit")
  for (const tries of Map.groupBy(limits, (run) => `${run.system} ${run.scene.transport} ${run.scene.players}`).values()) {
    const smallest = smallestLimit(tries)
    if (smallest) {
      const { system, scene } = tries[0]!
      const key = { metric: "smallest_limit", unit: "MB", system, transport: scene.transport, players: scene.players[0]! } as const
      for (let i = 0; i < smallest.runs; i++) add(key, smallest.memory_mb)
    }
  }
  return [...values.values()].map(({ key, values }) => ({
    ...key,
    median: rounded(median(values)),
    min: rounded(Math.min(...values)),
    max: rounded(Math.max(...values)),
    runs: values.length
  }))
}

/** The smallest limit with some flags under which nobody was ever lost, also not under a larger one with the same flags */
export const smallestLimit = (tries: ReadonlyArray<LimitRun>) => {
  const passed = [...Map.groupBy(tries, (run) => run.flags.join(" ")).values()].flatMap((same) => {
    const failed = Math.max(0, ...same.filter((run) => !run.survived).map((run) => run.scene.memory_mb))
    const good = same.filter((run) => run.scene.memory_mb > failed)
    if (!good.length) return []
    const memory_mb = Math.min(...good.map((run) => run.scene.memory_mb))
    return [{ memory_mb, flags: good[0]!.flags, runs: good.filter((run) => run.scene.memory_mb === memory_mb).length }]
  })
  return passed.sort((a, b) => a.memory_mb - b.memory_mb)[0]
}
