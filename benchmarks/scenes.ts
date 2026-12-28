#!/usr/bin/env bun
// Plays the scenarios of crates/geyserite-test-harness/tests/live through every proxy, on a real Paper server.
// README.md says what comes out, `bun scenes.ts --help` with which options.
import { Console, Effect, Schedule } from "effect"
import { chmod, mkdtemp, rm } from "node:fs/promises"
import { cpus, tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { parseArgs } from "node:util"
import { container, docker, DockerError, execute, inspect, machineName } from "./docker.ts"
import { judge, merged, outcomes, type Outcome, readScenes, type SceneSystem, summarize, writeScenes } from "./outcomes.ts"
import { folder } from "./results.ts"
import { checkout, commandOf, images, MINECRAFT, needsVia, prepareGeyserite, prepareReleases, prepareScenes, VARIANTS, type Variant } from "./systems.ts"
import { untilReady, VIA_IMAGE, VIA_PROXY, viaArguments } from "./via.ts"

const COMPARED = ["geyserite", "java", "geyserlite"]
const DEFAULT = [...COMPARED, "java-of-geyserlite"]
/** One or two of each kind, for a trial of a few minutes */
const QUICK = ["join::raknet", "join::nethernet", "world::chunks", "world::chest", "entities::mob", "movement::water", "items::move_and_split", "talk::chat", "vehicles::horse", "containers::furnaces"]

const USAGE = `bun scenes.ts [name...]     only scenarios with one of these in their names

  --systems <a,b>        ${DEFAULT.join(", ")}
  --quick                a trial of a few minutes: ${QUICK.length} scenarios, once, without java-of-geyserlite
  --attempts <n>         3, how often a scenario may be played that fails. It counts as passed if it passes once, for every proxy
  --at-once <n>          how many proxies play at the same time. Each has a Paper server of its own, so it is one for every
                         6 processors, or how many --paper-cpus and --cpus are together
  --paper-cpus <n>       4
  --cpus <n>             2, for the players and the proxy together
  --machine <text>       what the machine is, if its processor doesn't say enough
  --jobs <n>             2, how many processors the builds use
  --geyserite <it>       an image or a Linux binary of Geyserite, instead of building this checkout
  --commit <hash>        what it was built from
  --note <text>          belongs next to the numbers, can be used more than once
  --out <file>           results/<date>-<machine>-scenes.json
  --judge <file>         plays nothing, but writes what known.ts says about the failures into this file. Somebody has to have
                         looked at each of them before it is final`

const { values: options, positionals } = parseArgs({
  args: Bun.argv.slice(2),
  allowPositionals: true,
  options: {
    help: { type: "boolean" }, quick: { type: "boolean", default: false }, systems: { type: "string" }, attempts: { type: "string" }, "at-once": { type: "string" },
    "paper-cpus": { type: "string", default: "4" }, cpus: { type: "string", default: "2" }, jobs: { type: "string", default: "2" },
    geyserite: { type: "string" }, commit: { type: "string" }, machine: { type: "string" }, note: { type: "string", multiple: true, default: [] }, out: { type: "string" }, judge: { type: "string" }
  }
})
if (options.help) {
  console.log(USAGE)
  process.exit(0)
}
if (options.judge) {
  const { controls, status, systems } = await Effect.runPromise(readScenes(options.judge).pipe(Effect.map(judge), Effect.tap((all) => writeScenes(options.judge!, all))))
  for (const { failed, name } of [...systems, ...controls]) {
    const unknown = failed.filter(({ verdict }) => verdict === "unknown")
    if (unknown.length) console.log(`Nobody has looked at ${name}: ${unknown.map((it) => it.name).join(", ")}`)
  }
  console.log(status)
  process.exit(0)
}
const variants = (options.systems?.split(",") ?? DEFAULT.filter((id) => !options.quick || id !== "java-of-geyserlite")).map((id) => {
  const variant = VARIANTS.find((variant) => variant.id === id)
  if (!variant) throw new Error(`There is no system ${id}`)
  return variant
})
const attempts = Number(options.attempts ?? (options.quick ? 1 : 3))
const names = positionals.length ? positionals : options.quick ? QUICK : []

const repository = fileURLToPath(new URL("../", import.meta.url))
/** In the container of Paper, whose network all of them share. Nothing of it can be reached from outside. */
const [PAPER, CONSOLE, VIA] = [25565, 25575, 25566]
const PATIENCE = "3 hours"
const logs = join(folder, "logs")

/** The one of e2e/docker-compose.yml, with a new world. Its ports on this machine are any that are free, and only local. */
const paper = Effect.fn("paper")(function*(id: string) {
  const project = `geybench-scenes-${id}`, name = `${project}-paper`
  const compose = (...args: ReadonlyArray<string>) =>
    execute(["env", `GEYSERITE_LIVE_PAPER_NAME=${name}`, "GEYSERITE_LIVE_PAPER_PORT=0", "GEYSERITE_LIVE_RCON_PORT=0", `GEYSERITE_LIVE_PAPER_CPUS=${options["paper-cpus"]}`,
      "docker", "compose", "-p", project, "-f", join(repository, "e2e/docker-compose.yml"), "--profile", "live", ...args])
  return yield* Effect.acquireRelease(
    compose("up", "-d", "--build", "paper-live").pipe(Effect.as(name)),
    () => Effect.ignore(compose("down", "-v", "--rmi", "local"))
  )
})

const inTemporaryFolder = Effect.acquireRelease(
  Effect.promise(() => mkdtemp(join(tmpdir(), "geybench-"))),
  (folder) => Effect.promise(() => rm(folder, { recursive: true, force: true }))
)

/** The program of an image, so that all of them run in the same container next to their players */
const programOf = Effect.fn("programOf")(function*(variant: Variant) {
  const files = yield* container(`files-${variant.id}`, [], variant.image, [])
  const file = join(yield* inTemporaryFolder, "program")
  yield* docker("cp", `${files}:${variant.program}`, file)
  yield* Effect.promise(() => chmod(file, 0o755))
  const { Config: { Entrypoint: entrypoint } } = yield* inspect(files)
  const PROGRAM = "/program"
  // Without the archive of an earlier run, which only makes the start faster
  const [first, ...others] = [...entrypoint as Array<string>, ...commandOf(variant, ["without -XX:AOTCache"])]
  return { file, command: [first === "java" ? first : PROGRAM, ...others.map((it) => it === variant.program ? PROGRAM : it)].join(" "), PROGRAM }
})

/** Plays them all, and those that failed again, always with a proxy that has just started. */
const playAll = Effect.fn("playAll")(function*(variant: Variant) {
  const { id } = variant
  const server = yield* paper(id)
  const network = ["--network", `container:${server}`]
  if (needsVia(variant)) {
    const via = yield* container(`scenes-${id}-via`, [...network, "--memory", "1g", "--cpus", "2"], VIA_IMAGE, viaArguments(VIA, `127.0.0.1:${PAPER}`))
    yield* docker("start", via)
    yield* untilReady(via)
  }
  const { command, file, PROGRAM } = yield* programOf(variant)
  // The folder of the proxy stays between the attempts, as the original shows the names of texts until it has downloaded them
  const own = yield* Effect.acquireRelease(
    docker("volume", "create", `geybench-scenes-${id}`).pipe(Effect.as(`geybench-scenes-${id}`)),
    (volume) => Effect.ignore(docker("volume", "rm", "-f", volume))
  )
  const run = Effect.fn("run")(function*(chosen: ReadonlyArray<string>, attempt: number) {
    const players = yield* container(`scenes-${id}-${attempt}`, [
      ...network, "--memory", "4g", "--cpus", options.cpus, "--init", "-v", "/var/run/docker.sock:/var/run/docker.sock", "-v", `${own}:/build/target/tmp`,
      "-v", `${join(images, "proxy.sh")}:/proxy.sh:ro`, "-e", "GEYSERITE_BIN=/proxy.sh", "-e", `PROXY=${command}`, ...needsVia(variant) ? ["-e", `VIA=${PAPER}:${VIA}`] : [],
      // Where the scenarios know that something is only a habit of the original
      ...variant.release ? ["-e", `GEYSER_JAR=${PROGRAM}`] : [], ...variant.environment.flatMap((it) => ["-e", it]),
      "-e", "GEYSERITE_LIVE_PAPER_RUNS=1", "-e", "GEYSERITE_LIVE_KEEP_PAPER=1", "-e", `GEYSERITE_LIVE_PAPER_NAME=${server}`,
      "-e", `GEYSERITE_LIVE_PAPER_PORT=${PAPER}`, "-e", `GEYSERITE_LIVE_RCON_PORT=${CONSOLE}`, "--entrypoint", "/live"
    ], "geybench-scenes", chosen)
    yield* docker("cp", file, `${players}:${PROGRAM}`)
    yield* docker("start", players)
    // It fails if a scenario did, which its output says
    yield* docker("wait", players).pipe(Effect.timeoutOption(PATIENCE))
    const log = yield* docker("logs", players)
    yield* Effect.promise(() => Bun.write(join(logs, `${id}-${attempt}.log`), log))
    // Some of them need a second proxy with another configuration
    for (const log of ["proxy.log", "second-proxy.log"]) {
      yield* Effect.ignore(docker("cp", `${players}:/build/target/tmp/${log}`, join(logs, `${id}-${attempt}-${log}`)))
    }
    return outcomes(log)
  })
  const all = yield* listed
  const wanted = names.length ? all.filter((it) => names.some((name) => it.includes(name))) : all
  let known: ReadonlyArray<Outcome> = []
  for (let attempt = 1; attempt <= attempts; attempt++) {
    const missing = wanted.filter((name) => !known.some((it) => it.name === name && it.passed))
    if (!missing.length) break
    yield* Console.log(`${new Date().toLocaleTimeString("sv")} ${variant.name}: ${missing.length} scenarios${attempt > 1 ? `, attempt ${attempt}` : ""}`)
    // All of them have to be tried, also after one that ends the proxy
    let left = missing
    while (left.length) {
      const played = (yield* run(left, attempt)).filter(({ name }) => left.includes(name))
      if (!played.length) {
        return yield* new DockerError({ command: `scenarios of ${id}`, output: `nothing was played, see results/logs/${id}-${attempt}.log` })
      }
      known = merged(known, played)
      left = left.filter((name) => !played.some((it) => it.name === name))
    }
    yield* Console.log(`  ${variant.name}: ${known.filter(({ passed }) => passed).length} of ${wanted.length} passed`)
  }
  return known
})

/** Without those that only run if they are named */
const listed = docker("run", "--rm", "--entrypoint", "/live", "geybench-scenes", "--list").pipe(
  Effect.map((names) => names.trim().split("\n").filter((it) => it.includes("::")))
)

const main = Effect.gen(function*() {
  const others = yield* docker("ps", "-a", "--filter", "name=geybench-", "--format", "{{.Names}}")
  if (others.trim()) return yield* Effect.fail(new Error(`Another benchmark runs, or was interrupted. Remove its containers first:\n${others}`))
  yield* Console.log("Preparing the images")
  yield* prepareScenes(options.jobs)
  if (variants.some(({ id }) => id === "geyserite")) yield* prepareGeyserite(options.geyserite, options.jobs)
  yield* prepareReleases(variants.map((variant) => ({ ...variant, image: variant.image.replace("geybench-java-tuned:", "geybench-java:") })))
  const commit = yield* checkout
  const info = JSON.parse(yield* docker("info", "--format", "{{json .}}"))
  const processor = options.machine ?? cpus()[0]?.model ?? "unknown", machine = machineName(info.Architecture)
  const file = options.out ?? join(folder, `${new Date().toLocaleDateString("sv")}-${machine}${options.quick ? "-quick" : ""}-scenes.json`)
  const date = new Date().toISOString()
  const done: Array<SceneSystem> = []
  yield* Effect.forEach(variants, (each) => Effect.gen(function*() {
    const variant = { ...each, image: each.image.replace("geybench-java-tuned:", "geybench-java:") }
    const { id, name, release } = variant
    const played = yield* Effect.scoped(playAll(variant))
    done.push(summarize({
      id, name, ...(release ? { version: release.version, commit: release.commit, source: release.source } : { version: (yield* docker("run", "--rm", variant.image, "--version")).trim(), commit: options.commit ?? commit }),
      minecraft: release?.minecraft ?? MINECRAFT, ...(needsVia(variant) ? { through: VIA_PROXY } : {})
    }, played))
    const of = (isControl: boolean) => VARIANTS.flatMap(({ id }) => done.filter((it) => it.id === id && (id === "java-of-geyserlite") === isControl))
    yield* writeScenes(file, judge({
      schema: 1, status: "trial",
      // Whoever plays only some, or changes something, has a trial
      complete: !names.length && attempts >= 3 && !commit.includes("changes") && COMPARED.every((id) => done.some((it) => it.id === id)),
      date, command: "cargo test -p geyserite-test-harness --test live",
      machine: { processor, docker: `${info.ServerVersion}, ${info.OperatingSystem}`, architecture: info.Architecture }, harness: commit, minecraft: MINECRAFT, attempts,
      total: played.length, systems: of(false), controls: of(true), notes: options.note
    }))
  }), { concurrency: Number(options["at-once"] ?? Math.max(1, Math.floor(info.NCPU / (Number(options["paper-cpus"]) + Number(options.cpus))))) })
  yield* Console.log(`${file}\n\`bun show.ts ${file}\` shows it`)
})

const stopped = new AbortController()
for (const signal of ["SIGINT", "SIGTERM"] as const) process.on(signal, () => stopped.abort())
Effect.runPromise(main, { signal: stopped.signal }).catch((error) => {
  console.error(error)
  process.exit(1)
})
