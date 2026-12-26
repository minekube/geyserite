// What is compared, and how each of them is started
import { Effect } from "effect"
import { mkdtemp, rm, cp, stat } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { container, docker, DockerError, execute, network, NO_SKINS, PROXY, CLIENTS } from "./docker.ts"
import { rounded, type System } from "./results.ts"

export const images = fileURLToPath(new URL("images/", import.meta.url))
const repository = fileURLToPath(new URL("../", import.meta.url))

/** The commit of this checkout, and whether something that is built from it was changed since */
export const checkout = Effect.gen(function*() {
  const git = (...args: ReadonlyArray<string>) => execute(["git", "-C", repository, ...args]).pipe(Effect.map((it) => it.trim()))
  const commit = yield* git("rev-parse", "--short=9", "HEAD")
  const changes = yield* git("status", "--porcelain", "--", ".", ":!benchmarks/results")
  return changes ? `${commit} + changes` : commit
})

export interface Variant {
  readonly id: string
  readonly name: string
  readonly image: string
  /** Where the program is in the image */
  readonly program: string
  readonly environment: ReadonlyArray<string>
  /** Flags of the JVM, and what comes after them */
  readonly jvm: ReadonlyArray<string>
  readonly program_flags: ReadonlyArray<string>
  /** More flags that are tried with each memory limit, in groups, see search.ts and `commandOf` */
  readonly limits: ReadonlyArray<ReadonlyArray<ReadonlyArray<string>>>
  /** Belong next to its numbers */
  readonly notes: ReadonlyArray<string>
}

const JAR = "/opt/geyser.jar"
const geyser = [
  // All players come from the same address, for both proxies
  "-DGeyser.RakRateLimitingDisabled=true", "-jar", JAR, "--nogui"
]
const java = (id: string, name: string, flags: ReadonlyArray<string>, options: Partial<Variant> = {}): Variant => ({
  id, name, image: "geybench-java", program: JAR, environment: [], jvm: flags, program_flags: geyser, limits: [], ...options,
  notes: ["The Java images are our own: Geyser is only a jar, and they have it on eclipse-temurin:25-jre. Compare `program`, not the images.", ...options.notes ?? []]
})

const WITHOUT = "without "
/**
 * Everything that is started, with more flags for the JVM. Of the same flag Java takes the last one, and "without -XX:Flag"
 * takes one away.
 */
export const commandOf = ({ jvm, program_flags }: Variant, more: ReadonlyArray<string> = []) => {
  const gone = more.flatMap((flag) => flag.startsWith(WITHOUT) ? flag.slice(WITHOUT.length) : [])
  return [...jvm.filter((flag) => !gone.some((it) => flag.startsWith(it))), ...more.filter((flag) => !flag.startsWith(WITHOUT)), ...program_flags]
}

const COMPACT = "-XX:+UseCompactObjectHeaders"
// How much of the limit the heap may have, in percent. The rest is for classes, compiled code, threads and buffers.
const heap = (share: number) => `-XX:MaxRAMPercentage=${share}`
// From the middle, as most limits have their best share there
const heaps = [55, 45, 65, 35, 75, 25, 85, 15].map((share) => [heap(share)])

const COLLECTORS = { serial: "-XX:+UseSerialGC", g1: "-XX:+UseG1GC", zgc: "-XX:+UseZGC" }

export const VARIANTS: ReadonlyArray<Variant> = [
  {
    id: "geyserite", name: "Geyserite", image: "geybench-geyserite", program: "/usr/local/bin/geyserite",
    environment: ["GEYSER_RAK_RATE_LIMITING_DISABLED=true"], jvm: [], program_flags: [], limits: [[[]]], notes: []
  },
  // https://geysermc.org/wiki/geyser/creating-a-startup-script
  java("java", "Geyser, documented command", ["-Xms1024M"], {
    limits: [[[]]],
    notes: ["With the documented command, Geyser has a heap of 1024 MiB whatever the limit is (-Xms1024M). So its smallest limit says more about this flag than about what Geyser needs, which `java-tuned` shows."]
  }),
  // The collector and the heap are the best of results/tries. The AOT cache makes the start faster, but is a large file,
  // so the limits are tried without it as well. AOTMode=off would also switch off the archive that every JDK has.
  java("java-tuned", "Geyser, tuned", [COLLECTORS.serial, COMPACT, heap(50), "-XX:AOTCache=/opt/geyser.aot"], {
    image: "geybench-java-tuned", limits: [heaps, heaps.map((flags) => [...flags, `${WITHOUT}-XX:AOTCache`])]
  }),
  // Candidates for the tuned one, only if they are named with --systems
  ...Object.entries(COLLECTORS).flatMap(([name, collector]) =>
    [25, 50, 75].map((share) => java(`java-${name}-${share}`, `Geyser, ${name}, ${share} % heap`, [collector, COMPACT, heap(share)])))
]
/**
 * Only the best share of the heap in an earlier search and those next to it, instead of all from 15 to 85 %. The group it was
 * in comes first, then the same shares in the other ones, as an earlier search with one round may have been lucky.
 */
export const near = ({ limits }: Variant, best: ReadonlyArray<string>): Variant["limits"] => {
  const share = (flags: ReadonlyArray<string>) => Number(flags.join(" ").match(/MaxRAMPercentage=(\d+)/)?.[1] ?? 0)
  const others = (flags: ReadonlyArray<string>) => flags.filter((flag) => !flag.includes("MaxRAMPercentage")).join(" ")
  const distance = (flags: ReadonlyArray<string>) => Math.abs(share(flags) - share(best))
  const isIts = (group: Variant["limits"][number]) => group.some((flags) => others(flags) === others(best) && distance(flags) === 0)
  if (!limits.some(isIts)) return limits
  return [...limits].sort((a, b) => Number(isIts(b)) - Number(isIts(a)))
    .map((group) => group.filter((flags) => distance(flags) <= 10).sort((a, b) => distance(a) - distance(b)))
}

/** All of these, for results/tries */
export const TRIES = VARIANTS.map(({ id }) => id).filter((id) => /^java-.*-\d+$/.test(id))
export const DEFAULT = ["geyserite", "java", "java-tuned"]

/** The id of an image has the time of the build in it if it has a provenance, and then another one each time */
const build = (tag: string, ...args: ReadonlyArray<string>) => docker("build", "--provenance=false", "-t", tag, ...args)

const inTemporaryFolder = <A, E, R>(use: (folder: string) => Effect.Effect<A, E, R>) =>
  Effect.acquireUseRelease(
    Effect.promise(() => mkdtemp(join(tmpdir(), "geybench-"))),
    use,
    (folder) => Effect.promise(() => rm(folder, { recursive: true, force: true }))
  )

const isFile = (path: string) => Effect.promise(() => stat(path).then((it) => it.isFile(), () => false))

/** Takes a Linux binary, an image, or builds the image of this checkout. */
export const prepareGeyserite = Effect.fn("prepareGeyserite")(function*(from: string | undefined) {
  if (from === undefined) {
    return yield* build("geybench-geyserite", "--build-arg", "CARGO_BUILD_JOBS=2", repository)
  }
  if (!(yield* isFile(from))) return yield* docker("tag", from, "geybench-geyserite")
  return yield* inTemporaryFolder((folder) =>
    Effect.promise(async () => {
      await cp(from, join(folder, "geyserite"))
      await Bun.write(join(folder, "data", ".keep"), "")
    }).pipe(Effect.andThen(build("geybench-geyserite", "-f", join(images, "geyserite.Dockerfile"), folder)))
  )
})

export const prepareHarness = (from: string | undefined) =>
  from === undefined
    ? build("geybench-harness", "-f", join(images, "harness.Dockerfile"), repository)
    : docker("tag", from, "geybench-harness")

/** The tuned one starts with what the JVM learned in an earlier run, which ends normally after a player joined. */
export const prepareJava = Effect.fn("prepareJava")(function*(tuned: Variant | undefined) {
  yield* build("geybench-java", "-f", join(images, "java.Dockerfile"), images)
  if (!tuned) return
  // Made once for these flags and this image
  const [base] = JSON.parse(yield* docker("image", "inspect", "geybench-java"))
  const made = `made-for=${base.Id} ${commandOf(tuned).join(" ")}`
  const known = yield* docker("image", "ls", "-q", "--filter", `label=${made}`, "geybench-java-tuned")
  if (known.trim()) return
  yield* inTemporaryFolder((folder) =>
    Effect.scoped(Effect.gen(function*() {
      const net = yield* network
      const flags = commandOf(tuned).map((flag) => flag.replace("-XX:AOTCache=/opt/", "-XX:AOTCacheOutput=/data/"))
      const proxy = yield* container("training", ["--network", net, ...NO_SKINS, "--ip", PROXY, "--cpus", "2", "--memory", "3g"], "geybench-java", flags)
      yield* docker("cp", fileURLToPath(new URL("config.yml", import.meta.url)), `${proxy}:/data/config.yml`)
      const clients = yield* container("clients", ["--network", net, "--ip", CLIENTS, "-v", `${images}play.sh:/play.sh:ro`, "--entrypoint", "bash"],
        "geybench-harness", ["/play.sh", PROXY, "--players", "2", "--seconds", "5", "--rest", "0", "--walk", "yes"])
      yield* docker("start", clients, proxy)
      const code = yield* docker("wait", clients)
      if (code.trim() !== "0") {
        return yield* new DockerError({ command: "nobody could join for the training", output: yield* docker("logs", clients) })
      }
      yield* docker("stop", "-t", "120", proxy)
      yield* docker("cp", `${proxy}:/data/geyser.aot`, join(folder, "geyser.aot")).pipe(
        Effect.catch(() => docker("logs", proxy).pipe(Effect.flatMap((output) => Effect.fail(new DockerError({ command: "no AOT cache", output })))))
      )
      yield* build("geybench-java-tuned", "--label", made, "-f", join(images, "java-tuned.Dockerfile"), folder)
    }))
  )
})

/** The number of bytes that come out of a pipe */
const bytes = (command: string) =>
  execute(["bash", "-o", "pipefail", "-c", `${command} | wc -c`]).pipe(
    Effect.map(Number),
    Effect.filterOrFail((count) => count > 0, () => new DockerError({ command, output: "it gives nothing" }))
  )

/** The sizes are those of the unpacked files, and of the same files with gzip, about what is downloaded. */
export const describe = Effect.fn("describe")(function*(variant: Variant, commit: string | undefined, known: ReadonlyArray<System>) {
  const [image] = JSON.parse(yield* docker("image", "inspect", variant.image))
  const command = [...image.Config.Entrypoint, ...commandOf(variant)]
  // Several variants can have the same image
  const same = known.find((system) => system.image === image.Id)
  if (same) return { ...same, id: variant.id, name: variant.name, command }
  const sizes = yield* Effect.scoped(Effect.gen(function*() {
    const files = yield* container(`files-${variant.id}`, [], variant.image, [])
    return yield* Effect.all({
      unpacked: bytes(`docker export ${files}`),
      packed: bytes(`docker export ${files} | gzip -6`),
      program: bytes(`docker cp ${files}:${variant.program} - | tar -xO`)
    }, { concurrency: "unbounded" })
  }))
  const isJava = variant.id !== "geyserite"
  const megabytes = (count: number) => rounded(count / 1e6)
  const runtime = (image.Config.Env as Array<string>).find((it) => it.startsWith("JAVA_VERSION="))?.slice(13)
  const system: System = {
    id: variant.id,
    name: variant.name,
    version: isJava ? `2.13.0-b1354, ${runtime}` : (yield* docker("run", "--rm", variant.image, "--version")).trim(),
    ...(isJava ? { commit: "c1372cf" } : commit ? { commit } : {}),
    image: `${image.Id}`,
    command,
    image_mb: megabytes(sizes.unpacked),
    image_download_mb: megabytes(sizes.packed),
    program_mb: megabytes(sizes.program)
  }
  return system
})
