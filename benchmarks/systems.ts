// What is compared, and how each of them is started
import { Effect } from "effect"
import { mkdtemp, rm, cp, stat } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import pin from "../tools/java-oracle/geyser.json"
import { container, docker, DockerError, execute, network, NO_SKINS, PROXY, CLIENTS } from "./docker.ts"
import { rounded, type System } from "./results.ts"
import { configFor, prepareVia, translator, VIA_PROXY } from "./via.ts"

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
  /** Those with the same one share what they have downloaded */
  readonly folder: string
  /** What was released, if this checkout doesn't build it */
  readonly release?: Release
  /** In MB, where the search for the smallest limit begins if nothing is known */
  readonly guess: number
  readonly environment: ReadonlyArray<string>
  /** Flags of the JVM, and what comes after them */
  readonly jvm: ReadonlyArray<string>
  readonly program_flags: ReadonlyArray<string>
  /** More flags that are tried with each memory limit, in groups, see search.ts and `commandOf` */
  readonly limits: ReadonlyArray<ReadonlyArray<ReadonlyArray<string>>>
  /** Belong next to its numbers */
  readonly notes: ReadonlyArray<string>
}

/** Something that others have built, exactly as it can be downloaded */
export interface Release {
  readonly version: string
  /** Of the source it was built from */
  readonly commit: string
  /** Where it is from, with its checksum */
  readonly source: string
  /** The version of Java servers that it speaks to */
  readonly minecraft: string
}

/** The Java version of Minecraft that the servers here speak, and so does Geyserite */
export const MINECRAFT = pin.java

/** Whether ViaProxy has to stand between this and the servers */
export const needsVia = ({ release }: Pick<Variant, "release">) => release !== undefined && release.minecraft !== MINECRAFT

const JAR = "/opt/geyser.jar"
interface Build extends Release {
  readonly url: string
  readonly sha256: string
}
const buildOf = (url: string, sha256: string, commit: string, minecraft: string): Build => {
  const [, version, number] = url.match(/versions\/([^/]+)\/builds\/(\d+)\//) ?? []
  return { version: `${version}-b${number}`, commit: commit.slice(0, 9), source: `${url} sha256:${sha256}`, minecraft, url, sha256 }
}
/** The one that Geyserite is a port of, see tools/java-oracle */
const PORTED = buildOf(pin.url, pin.sha256, pin.commit, pin.java)
/** The one that geyserlite is made of */
const OF_GEYSERLITE = buildOf("https://download.geysermc.org/v2/projects/geyser/versions/2.12.2/builds/1351/downloads/standalone",
  "b9dfa9f55362dcb86f72c185e3d41cfdda55ef2d8bbc3179dd9e41b7011cccab", "58c6313e8fab39991e7463d28e5182e7f98a64c4", "26.3")

const geyser = [
  // All players come from the same address, for both proxies
  "-DGeyser.RakRateLimitingDisabled=true", "-jar", JAR, "--nogui"
]
const java = (id: string, name: string, flags: ReadonlyArray<string>, options: Partial<Variant> = {}, build = PORTED): Variant => ({
  id, name, image: `geybench-java:${build.version}`, program: JAR, folder: build.version, release: build, guess: 1024,
  environment: [], jvm: flags, program_flags: geyser, limits: [], ...options,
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
// From the middle, as most limits have their best share there, and then far apart, as one that fails rules out others
const SHARES = [55, 75, 35, 65, 45, 85, 25, 15]
const HEAP = /(?:MaxRAMPercentage|MaximumHeapSizePercent)=(\d+)/
const shareOf = (flags: ReadonlyArray<string>) => Number(flags.join(" ").match(HEAP)?.[1] ?? 0)
/**
 * Whether these flags fail for the same reason as others with the same limit. If a heap was too large for its container, a
 * larger one is as well, and if one was too small, a smaller one is.
 */
export const failsToo = (failed: ReadonlyArray<string>, wasTooLarge: boolean, flags: ReadonlyArray<string>) => {
  const [before, now] = [shareOf(failed), shareOf(flags)]
  return before > 0 && now > 0 && (wasTooLarge ? now > before : now < before)
}

/**
 * geyserlite as it is released: https://github.com/minekube/geyserlite/releases/tag/v0.7.15. Its program is the same file
 * as `geyserlite-linux-<architecture>` there.
 */
const GEYSERLITE = "ghcr.io/minekube/geyserlite@sha256:0b3beb18a0335e42e7b2db59cb4e80d80ae4bc1e2585e8b4c1382ebb632a57c8"
/** What it is called here, as Docker can not mount the files of an image with a name as long as that */
const GEYSERLITE_IMAGE = "geybench-geyserlite:0.7.15"
const geyserlite = (id: string, name: string, flags: ReadonlyArray<string>, options: Partial<Variant>): Variant => ({
  id, name, image: GEYSERLITE_IMAGE, program: "/geyserlite", folder: "geyserlite", guess: 512,
  release: { version: `0.7.15, Geyser ${OF_GEYSERLITE.version} (${OF_GEYSERLITE.commit})`, commit: "d48084814", source: GEYSERLITE, minecraft: OF_GEYSERLITE.minecraft },
  environment: [], jvm: flags, program_flags: ["-DGeyser.RakRateLimitingDisabled=true"], limits: [[[]]], ...options,
  notes: [
    `geyserlite is Geyser ${OF_GEYSERLITE.version}, which only speaks Java ${OF_GEYSERLITE.minecraft}, and the servers here speak ${MINECRAFT}. So ${VIA_PROXY} translates between them, in a container of its own. Its memory and processor time don't count for geyserlite, but its time is in the round trips, the joins and the first player.`,
    ...options.notes ?? []
  ]
})
// `-Xmx0` takes away the 256 MiB, as a share only counts without them
const nativeHeap = (share: number) => `-XX:MaximumHeapSizePercent=${share}`

const COLLECTORS = { serial: "-XX:+UseSerialGC", g1: "-XX:+UseG1GC", zgc: "-XX:+UseZGC" }

/** Of those that are tuned: the collector of the scenes and the starts, then the other one, and then both without the AOT cache */
const TUNED = COLLECTORS.g1
const JAVA_LIMITS = [[], [`${WITHOUT}-XX:AOTCache`]].flatMap((cache) =>
  [[], [`${WITHOUT}${TUNED}`, COLLECTORS.serial]].map((collector) => SHARES.map((share) => [heap(share), ...collector, ...cache])))

export const VARIANTS: ReadonlyArray<Variant> = [
  {
    id: "geyserite", name: "Geyserite", image: "geybench-geyserite", program: "/usr/local/bin/geyserite", folder: "geyserite", guess: 128,
    environment: ["GEYSER_RAK_RATE_LIMITING_DISABLED=true"], jvm: [], program_flags: [], limits: [[[]]], notes: []
  },
  // https://geysermc.org/wiki/geyser/creating-a-startup-script
  java("java", "Geyser, documented command", ["-Xms1024M"], {
    limits: [[[]]],
    notes: ["With the documented command, Geyser has a heap of 1024 MiB whatever the limit is (-Xms1024M). So its smallest limit says more about this flag than about what Geyser needs, which `java-tuned` shows."]
  }),
  // The collector and the heap are the best of results/tries. The AOT cache makes the start faster, but is a large file,
  // so the limits are tried without it as well. AOTMode=off would also switch off the archive that every JDK has.
  java("java-tuned", "Geyser, tuned", [TUNED, COMPACT, heap(50), "-XX:AOTCache=/opt/geyser.aot"], {
    image: `geybench-java-tuned:${PORTED.version}`, limits: JAVA_LIMITS
  }),
  geyserlite("geyserlite", "geyserlite, as released", [], {
    notes: ["As released, geyserlite has at most 256 MiB for its heap, whatever the limit is. `geyserlite-tuned` has a share of the limit instead."]
  }),
  // The same share as java-tuned has. It has no choice of collectors, as that is decided when it is built.
  geyserlite("geyserlite-tuned", "geyserlite, tuned", ["-Xmx0", nativeHeap(50)], { guess: 512, limits: [SHARES.map((share) => [nativeHeap(share)])] }),
  // Only if it is named with --systems: the Geyser that geyserlite is made of on a usual JVM, also through ViaProxy. What
  // geyserlite has in common with it is not from GraalVM.
  java("java-of-geyserlite", "Geyser of geyserlite, tuned", [TUNED, COMPACT, heap(50), "-XX:AOTCache=/opt/geyser.aot"], {
    image: `geybench-java-tuned:${OF_GEYSERLITE.version}`, limits: JAVA_LIMITS,
    notes: [`java-of-geyserlite is Geyser ${OF_GEYSERLITE.version}, the one that geyserlite is made of, on a usual JVM and also through ${VIA_PROXY}.`]
  }, OF_GEYSERLITE),
  // Candidates for the tuned one, only if they are named with --systems
  ...Object.entries(COLLECTORS).flatMap(([name, collector]) =>
    [25, 50, 75].map((share) => java(`java-${name}-${share}`, `Geyser, ${name}, ${share} % heap`, [collector, COMPACT, heap(share)])))
]
/**
 * Only the best share of the heap in an earlier search and those next to it, instead of all from 15 to 85 %. The group it was
 * in comes first, then the same shares in the other ones, as an earlier search with one round may have been lucky.
 */
export const near = ({ limits }: Variant, best: ReadonlyArray<string>): Variant["limits"] => {
  const others = (flags: ReadonlyArray<string>) => flags.filter((flag) => !HEAP.test(flag)).join(" ")
  const distance = (flags: ReadonlyArray<string>) => Math.abs(shareOf(flags) - shareOf(best))
  const isIts = (group: Variant["limits"][number]) => group.some((flags) => others(flags) === others(best) && distance(flags) === 0)
  if (!limits.some(isIts)) return limits
  return [...limits].sort((a, b) => Number(isIts(b)) - Number(isIts(a)))
    .map((group) => group.filter((flags) => distance(flags) <= 10).sort((a, b) => distance(a) - distance(b)))
}

/** All of these, for results/tries */
export const TRIES = VARIANTS.map(({ id }) => id).filter((id) => /^java-.*-\d+$/.test(id))
export const DEFAULT = ["geyserite", "java", "java-tuned", "geyserlite", "geyserlite-tuned"]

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
export const prepareGeyserite = Effect.fn("prepareGeyserite")(function*(from: string | undefined, jobs: string) {
  if (from === undefined) {
    return yield* build("geybench-geyserite", "--build-arg", `CARGO_BUILD_JOBS=${jobs}`, repository)
  }
  if (!(yield* isFile(from))) return yield* docker("tag", from, "geybench-geyserite")
  return yield* inTemporaryFolder((folder) =>
    Effect.promise(async () => {
      await cp(from, join(folder, "geyserite"))
      await Bun.write(join(folder, "data", ".keep"), "")
    }).pipe(Effect.andThen(build("geybench-geyserite", "-f", join(images, "geyserite.Dockerfile"), folder)))
  )
})

export const prepareHarness = (from: string | undefined, jobs: string) =>
  from === undefined
    ? build("geybench-harness", "--build-arg", `CARGO_BUILD_JOBS=${jobs}`, "-f", join(images, "harness.Dockerfile"), repository)
    : docker("tag", from, "geybench-harness")

/** The players of the scenarios of tests/live, with which scenes.ts plays */
export const prepareScenes = (jobs: string) =>
  build("geybench-scenes", "--target", "scenes", "--build-arg", `CARGO_BUILD_JOBS=${jobs}`, "-f", join(images, "harness.Dockerfile"), repository)

/** Everything that is downloaded, and what is made of it. The harness has to be there. */
export const prepareReleases = Effect.fn("prepareReleases")(function*(variants: ReadonlyArray<Variant>) {
  if (variants.some(needsVia)) yield* prepareVia
  for (const variant of variants) {
    if (variant.image === GEYSERLITE_IMAGE) {
      yield* docker("pull", "--quiet", GEYSERLITE)
      yield* docker("tag", GEYSERLITE, GEYSERLITE_IMAGE)
    }
    else if (variant.release) yield* prepareJava(variant, variant.release as Build)
  }
})

/** The tuned one starts with what the JVM learned in an earlier run, which ends normally after a player joined. */
const prepareJava = Effect.fn("prepareJava")(function*(variant: Variant, { sha256, url, version }: Build) {
  const from = `geybench-java:${version}`
  yield* build(from, "--build-arg", `URL=${url}`, "--build-arg", `SHA256=${sha256}`, "-f", join(images, "java.Dockerfile"), images)
  if (variant.image === from) return
  // Made once for these flags and this image
  const [base] = JSON.parse(yield* docker("image", "inspect", from))
  const made = `made-for=${base.Id} ${commandOf(variant).join(" ")}`
  const known = yield* docker("image", "ls", "-q", "--filter", `label=${made}`, variant.image)
  if (known.trim()) return
  yield* inTemporaryFolder((folder) =>
    Effect.scoped(Effect.gen(function*() {
      const net = yield* network
      const flags = commandOf(variant).map((flag) => flag.replace("-XX:AOTCache=/opt/", "-XX:AOTCacheOutput=/data/"))
      const proxy = yield* container("training", ["--network", net, ...NO_SKINS, "--ip", PROXY, "--cpus", "2", "--memory", "3g"], from, flags)
      yield* docker("cp", yield* configFor(needsVia(variant)), `${proxy}:/data/config.yml`)
      if (needsVia(variant)) yield* translator(net, 2)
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
      yield* build(variant.image, "--build-arg", `FROM=${from}`, "--label", made, "-f", join(images, "java-tuned.Dockerfile"), folder)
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
  // One after the other, as Docker 29 mixes up several copies of the files of the same container at the same time
  const sizes = yield* Effect.scoped(Effect.gen(function*() {
    const files = yield* container(`files-${variant.id}`, [], variant.image, [])
    return yield* Effect.all({
      unpacked: bytes(`docker export ${files}`),
      packed: bytes(`docker export ${files} | gzip -6`),
      program: bytes(`docker cp ${files}:${variant.program} - | tar -xO`)
    })
  }))
  const { release } = variant
  const megabytes = (count: number) => rounded(count / 1e6)
  const runtime = (image.Config.Env as Array<string>).find((it) => it.startsWith("JAVA_VERSION="))?.slice(13)
  const system: System = {
    id: variant.id,
    name: variant.name,
    version: release ? [release.version, runtime].filter(Boolean).join(", ") : (yield* docker("run", "--rm", variant.image, "--version")).trim(),
    ...(release ? { commit: release.commit, source: release.source } : commit ? { commit } : {}),
    minecraft: release?.minecraft ?? MINECRAFT,
    ...(needsVia(variant) ? { through: VIA_PROXY } : {}),
    image: `${image.Id}`,
    command,
    image_mb: megabytes(sizes.unpacked),
    image_download_mb: megabytes(sizes.packed),
    program_mb: megabytes(sizes.program)
  }
  return system
})
