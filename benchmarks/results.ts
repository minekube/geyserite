// The format of results/<date>-<machine>.json. README.md explains it for readers, this is what is checked.
import { Data, Effect, Schema } from "effect"
import { fileURLToPath } from "node:url"
import { isDeepStrictEqual } from "node:util"

const Optional = <S extends Schema.Top>(schema: S) => Schema.optionalKey(schema)

export const Transport = Schema.Literals(["raknet", "nethernet"])

export const Machine = Schema.Struct({
  name: Schema.String,
  processor: Schema.String,
  architecture: Schema.String,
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
  /** Where it was downloaded, with its checksum, if this checkout didn't build it */
  source: Optional(Schema.String),
  /** The version of Java servers that it speaks to. Files from before geyserlite came don't have it, all were the same. */
  minecraft: Optional(Schema.String),
  /** What translates between it and the servers, if they speak another version. It has a container of its own. */
  through: Optional(Schema.String),
  image: Schema.String,
  /** What was started, with all flags */
  command: Schema.Array(Schema.String),
  /** Compressed as it is downloaded, and unpacked. The program is the binary or the jar without a JRE. */
  image_mb: Schema.Number,
  image_download_mb: Schema.Number,
  program_mb: Schema.Number
})

export const SceneName = Schema.Literals(["ordinary", "heavy"])

export const Scene = Schema.Struct({
  name: SceneName,
  transport: Transport,
  players: Schema.Array(Schema.Number),
  worlds: Schema.Number,
  /** Around each player, and in how many ticks each of them moves once. A real server does it in 3 at most. */
  mobs: Schema.Number,
  moves_every: Schema.Number,
  view_distance: Schema.Number,
  /** Which world the chunks are from */
  chunks: Schema.String,
  /**
   * How many the same proxy had before in the same container, with a warm-up of their own. It is a scene for itself, so a
   * proxy that loses some of 100 players keeps its numbers with 20.
   */
  after: Schema.Array(Schema.Number),
  /** How long everybody walks before anything counts, then how long it counts, and how long nobody plays before and after */
  warm_up_seconds: Schema.Number,
  seconds: Schema.Number,
  rest_seconds: Schema.Number,
  processors: Schema.Number,
  memory_mb: Schema.Number,
  /** Of the players, and of what is between the servers and a proxy, if they had less than usual */
  clients_processors: Optional(Schema.Number)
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
  /** In which share of the time (0 to 1) the limit of processors held the proxy back. Then its round trips are a queue. */
  held_back: Optional(Schema.Number),
  /** The same for the container of the clients, or for ViaProxy if that was held back more. With more than CLIENTS_BUSY there is no `round_trip_ms`, it would be theirs. */
  clients_held_back: Optional(Schema.Number),
  round_trip_ms: Optional(RoundTrip),
  /** From the first packet of a client until it stands in the world, for those who joined in this step, one after the other */
  join_ms: Optional(Schema.Struct({ median: Schema.Number, max: Schema.Number }))
})

const common = {
  system: Schema.String,
  round: Schema.Number,
  started: Schema.String,
  /** The highest load average of the machine from right before the run until its end */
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
  /** Processor time for one player in one second, for each step of the warm-up and the one that counts, as long as that */
  cpu_by_step: Schema.Array(Schema.Number),
  /** Whether the last two of them differ by less than 5 % */
  settled: Schema.Boolean,
  peak_container_mb: Schema.Number,
  /** From the start of the container until the end of this scene */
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
  processors: Schema.Number,
  memory_mb: Schema.Number,
  /** From the start of the container until it answers to a ping, and until the first player stands in the world, by the clock */
  ready_ms: Schema.Number,
  first_player_ms: Schema.Number
})

/** Whether a memory limit is enough. Every try is kept, the summary has the smallest limit that was enough in every round. */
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
  /** Flags on top of the command of the system, such as the size of the heap. "without -XX:Flag" takes one away. */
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
  /** The commit of the harness that plays the clients and the servers, with " + changes" if it wasn't clean */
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

/** From this share on the clients are too slow to measure anything with them */
export const CLIENTS_BUSY = 0.05

export class ResultsError extends Data.TaggedError("ResultsError")<{ file: string; cause: unknown }> {}

export const folder = fileURLToPath(new URL("results/", import.meta.url))

export const read = Effect.fn("read")(function*(file: string) {
  const json = yield* Effect.tryPromise({ try: () => Bun.file(file).json(), catch: (cause) => new ResultsError({ file, cause }) })
  return yield* Schema.decodeUnknownEffect(Results)(json).pipe(Effect.mapError((cause) => new ResultsError({ file, cause })))
})

export const write = Effect.fn("write")(function*(file: string, results: Results) {
  const status = results.status === "final" && whyTrial(results).length ? "trial" : results.status
  const all = { ...results, status, summary: summarize(results.systems, results.runs) }
  const json = yield* Schema.encodeEffect(Results)(all).pipe(Effect.mapError((cause) => new ResultsError({ file, cause })))
  yield* Effect.tryPromise({ try: () => Bun.write(file, JSON.stringify(json, null, 2) + "\n"), catch: (cause) => new ResultsError({ file, cause }) })
})

export const median = (values: ReadonlyArray<number>) => {
  const sorted = [...values].sort((a, b) => a - b)
  const middle = sorted.length >> 1
  return sorted.length % 2 ? sorted[middle]! : (sorted[middle - 1]! + sorted[middle]!) / 2
}

export const rounded = (value: number, digits = 1) => Number(value.toFixed(digits))

/** The sizes are the same each time */
export const isMeasured = (metric: Summary["metric"]) => !["image", "image_download", "program"].includes(metric)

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

/** The smallest limit that was enough in every round with the same flags. What other flags did there doesn't matter. */
export const smallestLimit = (tries: ReadonlyArray<LimitRun>) =>
  [...Map.groupBy(tries, (run) => `${run.scene.memory_mb} ${run.flags.join(" ")}`).values()]
    .filter((same) => same.every((run) => run.survived))
    .map((same) => ({ memory_mb: same[0]!.scene.memory_mb, flags: same[0]!.flags, runs: same.length }))
    .sort((a, b) => a.memory_mb - b.memory_mb || b.runs - a.runs)[0]

const ROUNDS = 3
/** Work of others takes away processors that the proxy may use */
export const isBusy = (load: number, { cores }: Pick<Machine, "cores">) => load > cores
const CHANGED = " + changes"

/** Everything that speaks against publishing these numbers. It isn't enough that somebody calls them final. */
export const whyTrial = ({ harness, machine, runs, systems }: Pick<Results, "harness" | "machine" | "runs" | "systems">): Array<string> => {
  const reasons: Array<string> = []
  if (!harness || harness.endsWith(CHANGED)) reasons.push(`the harness is ${harness || "unknown"}`)
  for (const { id, commit } of systems) {
    if (!commit || commit.endsWith(CHANGED)) reasons.push(`the source of ${id} is ${commit ?? "unknown"}`)
  }
  const busy = runs.filter(({ load }) => isBusy(load, machine))
  if (busy.length) reasons.push(`the machine was busy in ${busy.length} of ${runs.length} runs, with a load of up to ${Math.max(...busy.map(({ load }) => load))}`)
  if (runs.some((run) => run.kind !== "start" && run.scene.clients_processors !== undefined)) reasons.push("the players had fewer processors than usual")
  const transports = new Set(runs.map((run) => run.kind === "start" ? run.transport : run.scene.transport))
  // The heavy scene is an extra, once and without starts and limits. Starts come last and are only missing if some are there.
  const isHeavy = runs.some((run) => run.kind !== "start" && run.scene.name === "heavy")
  const rounds = isHeavy ? 1 : ROUNDS
  const starts = isHeavy || !runs.some(({ kind }) => kind === "start") ? [] : ["first", "later"]
  const players = new Set(runs.flatMap((run) => run.kind === "scene" ? run.scene.players : []))
  if (!players.size) reasons.push("there are no scenes")
  const most = Math.max(...runs.flatMap((run) => run.kind === "scene" ? run.scene.memory_mb : []))
  for (const { id } of systems) {
    const own = runs.filter(({ system }) => system === id)
    for (const transport of transports) {
      for (const start of starts) {
        const count = own.filter((run) => run.kind === "start" && run.transport === transport && run.start === start).length
        if (count < ROUNDS) reasons.push(`${id} has ${count} ${start} starts, ${transport}`)
      }
      for (const of of players) {
        // Lost players are a result too, and `summary` has the number of runs without
        const scenes = own.filter((run) => run.kind === "scene" && run.scene.transport === transport && run.scene.players.includes(of)).length
        if (scenes < rounds) reasons.push(`${id} has ${scenes} scenes with ${of} players, ${transport}`)
        const tries = own.filter((run) => run.kind === "limit").filter(({ scene }) => scene.transport === transport && scene.players.includes(of))
        const found = smallestLimit(tries)?.runs ?? 0
        // That no limit is enough is a result too, if all the memory of the scenes was tried
        const none = !found && tries.filter(({ scene }) => scene.memory_mb >= most).length >= ROUNDS
        if (!isHeavy && !none && found < ROUNDS) reasons.push(`the smallest limit of ${id} for ${of} players has ${found} runs, ${transport}`)
      }
    }
  }
  return reasons
}

/** What makes the runs of two files, or of one, incomparable. The numbers would be mixed in one median. */
export const mixes = (known: Pick<Results, "harness" | "machine" | "runs" | "systems">, now: Pick<Results, "harness" | "machine" | "systems"> & { readonly scenes: ReadonlyArray<Scene>; readonly limit: Scene }) => {
  const reasons: Array<string> = []
  const differs = (what: string, a: unknown, b: unknown) => {
    if (!isDeepStrictEqual(a, b)) reasons.push(`${what}: ${JSON.stringify(a)} and ${JSON.stringify(b)}`)
  }
  const { kernel_memory_is_counted: _, ...before } = known.machine
  const { kernel_memory_is_counted: __, ...here } = now.machine
  differs("machine", before, here)
  differs("harness", known.harness, now.harness)
  for (const system of now.systems) {
    const same = known.systems.find(({ id }) => id === system.id)
    if (!same) continue
    differs(`image of ${system.id}`, same.image, system.image)
    differs(`command of ${system.id}`, same.command, system.command)
  }
  const rest = ({ after: _, players: __, transport: ___, warm_up_seconds: ____, worlds: _____, ...rest }: Scene) => rest
  const limit = known.runs.find((run) => run.kind === "limit")
  const start = known.runs.find((run) => run.kind === "start")
  const container = ({ memory_mb, processors }: Pick<Scene, "memory_mb" | "processors">) => ({ memory_mb, processors })
  if (start) differs("container of the starts", container(start), container(now.scenes[0]!))
  for (const scene of now.scenes) {
    const all = known.runs.flatMap((run) => run.kind === "scene" ? run.scene : [])
    const same = all.find(({ players, transport }) => transport === scene.transport && `${players}` === `${scene.players}`)
    if (same) differs(`scene with ${scene.players} players`, same, scene)
    else if (all[0]) differs("scene", rest(all[0]), rest(scene))
  }
  if (limit) differs("scene of the limits", { ...rest(limit.scene), memory_mb: 0 }, { ...rest(now.limit), memory_mb: 0 })
  return reasons
}
