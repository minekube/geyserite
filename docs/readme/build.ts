// Draws the pictures of the README, and writes the measured numbers into it and into benchmarks/RESULTS.md.
//
//   bun install && bun run build    after new measurements in benchmarks/results, or a change here
//   bun run check                   fails if something is out of date
//   bun run build --port            also counts the Java files again, after `bun run extract` in tools/port-analyzer
//   bun run build --results <file> [--scenes <file>] --out <folder>
//                                   tries results that are not final: a copy of both pages and their pictures in the folder
//
// README.md here says which files it reads.
import { Console, Data, Effect, Schema } from "effect"
import { mkdir, readdir } from "node:fs/promises"
import { basename, join, relative, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { buttons } from "./buttons.ts"
import {
  conditions, headline, heldBack, howMeasured, isHeavy, lost, memory, mostPlayers, notMeasured, numbers, overview, problemOf, Results, Scenes, sceneOf,
  scenesTable, smallest, smallestLimits, table, warmUp
} from "./charts.ts"
import { howItWorks, portMap } from "./diagrams.ts"
import { header } from "./header.ts"
import { THEMES, type Theme } from "./svg.ts"

class ReadmeError extends Data.TaggedError("ReadmeError")<{ message: string; cause?: unknown }> {}

const root = fileURLToPath(new URL("../../", import.meta.url))
const portFile = join(root, "docs/readme/port.json")

const Port = Schema.Struct({
  /** The day on which the port analyzer counted */
  date: Schema.String,
  /** How many of the files without a counterpart the analyzer has a reason for */
  explained: Schema.Number,
  areas: Schema.Array(Schema.Struct({ name: Schema.String, files: Schema.Number, ported: Schema.Number }))
})

const attempt = <A>(what: string, run: () => Promise<A>) =>
  Effect.tryPromise({ try: run, catch: (cause) => new ReadmeError({ message: `Can not ${what}`, cause }) })

const readJson = <S extends Schema.Top & { readonly DecodingServices: never }>(file: string, schema: S) =>
  attempt(`read ${file}`, () => Bun.file(file).json()).pipe(
    Effect.flatMap(Schema.decodeUnknownEffect(schema)),
    Effect.mapError((cause) => new ReadmeError({ message: `${file} is not what it should be: ${cause}`, cause }))
  )

const AnalyzerFile = Schema.Struct({ javaPath: Schema.String, ported: Schema.Boolean })
const Analyzer = Schema.Struct({
  generated: Schema.String,
  translators: Schema.Array(AnalyzerFile),
  javaFileCoverage: Schema.Array(AnalyzerFile)
})
const Dependencies = Schema.Struct({ notPorted: Schema.Array(Schema.Struct({ javaPath: Schema.String })) })

/** Areas by the folder of the Java file, small ones together */
const countPort = Effect.gen(function*() {
  const output = join(root, "tools/port-analyzer/output")
  const analyzer = yield* readJson(join(output, "porting.json"), Analyzer)
  const { notPorted } = yield* readJson(join(output, "dependencies.json"), Dependencies)
  // The translators are in both lists
  const files = new Map([...analyzer.translators, ...analyzer.javaFileCoverage].map((it) => [it.javaPath, it]))
  const names: Record<string, string> = {
    api: "API", entity: "Entities", translator: "Translators", item: "Items", registry: "Registries", level: "World",
    session: "Sessions", inventory: "Inventories", network: "Network", util: "Utilities", command: "Commands"
  }
  const areas = new Map([...Object.values(names), "Everything else"].map((name) => [name, { name, files: 0, ported: 0 }]))
  for (const { javaPath, ported } of files.values()) {
    const folder = javaPath.split("org/geysermc/geyser/")[1]?.split("/")[0] ?? ""
    const area = areas.get(names[folder] ?? "Everything else")!
    area.files++
    if (ported) area.ported++
  }
  const [other, ...known] = [...areas.values()].toReversed()
  const explained = new Set(notPorted.map((it) => it.javaPath).filter((path) => files.get(path)?.ported === false)).size
  const port = { date: analyzer.generated.slice(0, 10), explained, areas: [...known.toSorted((a, b) => b.files - a.files), other!] }
  yield* attempt("write port.json", () => Bun.write(portFile, JSON.stringify(port, null, 2) + "\n"))
})

const results = join(root, "benchmarks/results")
const SCENES = "-scenes.json"

const listResults = attempt("list the results", () => readdir(results)).pipe(
  Effect.orElseSucceed((): Array<string> => []),
  Effect.map((files) => files.filter((it) => it.endsWith(".json")).toSorted())
)

/** The newest results that may be published, if there are any */
const latestResults = Effect.gen(function*() {
  const files = yield* listResults
  const all = yield* Effect.forEach(files.filter((it) => !it.endsWith(SCENES)), (file) =>
    readJson(join(results, file), Results).pipe(Effect.map((results) => ({ file, results }))))
  // The heavy scene is no usual server, so it only gets a table
  const latest = all.filter(({ results }) => results.status === "final" && sceneOf(results) && !isHeavy(results))
    .toSorted((a, b) => b.results.date.localeCompare(a.results.date))[0]
  const problem = latest && problemOf(latest.results)
  if (problem) return yield* new ReadmeError({ message: `${latest.file} can not be shown: ${problem}` })
  const heavy = latest && all.find(({ file, results }) =>
    file === latest.file.replace(/\.json$/, "-heavy.json") && results.status === "final" && isHeavy(results))
  return latest && { ...latest, ...(heavy && { heavy }) }
})

const latestScenes = Effect.gen(function*() {
  const all = yield* Effect.forEach((yield* listResults).filter((it) => it.endsWith(SCENES)), (file) =>
    readJson(join(results, file), Scenes).pipe(Effect.map((scenes) => ({ file, scenes }))))
  return all.filter(({ scenes }) => scenes.status === "final").toSorted((a, b) => b.scenes.date.localeCompare(a.scenes.date))[0]
})

const themed = (images: string, name: string, alt: string, width: number) =>
  `<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="${images}/${name}-dark.svg">
    <img src="${images}/${name}-light.svg" alt="${alt}" width="${width}">
  </picture>
</p>`

/** The pictures, seen from benchmarks/RESULTS.md */
const IMAGES = "../docs/images"

interface Latest {
  readonly file: string
  readonly results: Results
}

interface LatestScenes {
  readonly file: string
  readonly scenes: Scenes
}

/** What happens under more load. If it can't be compared, that is a result as well. */
const heavyText = ({ file, results }: Latest) => {
  const problem = problemOf(results)
  const runs = Math.max(...results.summary.filter(({ metric }) => metric === "memory_playing").map((it) => it.runs))
  const intro = `**With more load, ${runs > 1 ? `${runs} runs:**` : "one run:** nobody knows how much these numbers would differ in another one."} The same as above, but every mob moves in each tick, about three times as often as on a real server. Geyser was only measured with the tuned command here. [All results](results/${file})`
  if (problem) return `${intro}\n\nThis can not be compared: ${lost(results).join(" ") || `${problem}.`}`
  return [intro, conditions(results), [...lost(results), ...heldBack(results)].join(" "), table(results)].filter(Boolean).join("\n\n")
}

const measuredText = ({ file, heavy, results }: Latest & { readonly heavy?: Latest }) => {
  const { machine } = results
  const { memory_mb, seconds } = sceneOf(results)!
  const more = [...notMeasured(results), ...lost(results), ...heldBack(results)]
  return `## In numbers

${headline(results)}

${conditions(results)} [All results](results/${file})${more.length ? `\n\n${more.join(" ")}` : ""}

${themed(IMAGES, "numbers", "The proxies in numbers, see the table below", 640)}

${themed(IMAGES, "memory", `Memory of the proxies with up to ${mostPlayers(results)} players, see the table below`, 640)}

Less is better everywhere. Unless it says something else, each may use ${memory_mb.toLocaleString("en-US")} MB. Java takes the heap that it is allowed to have, so the smallest container says more about what is needed. A round trip goes twice through the proxy, without a network and with \`forward-player-ping\`, which is off by default.

## All numbers, and how they were measured

${table(results)}

The median of at least three runs, with the lowest and the highest. Memory, processor time and round trips are
from ${seconds} seconds in which everybody walks around. The first players had walked for ${Number((warmUp(results) / 60).toFixed(1))} minutes before, as Java gets faster while it runs. The machine has ${machine.cores} cores, ${machine.memory_gb} GB and ${machine.system}. The start is one with the files of an earlier run.

${howMeasured(results)}${heavy ? `\n\n${heavyText(heavy)}` : ""}`
}

const scenesText = ({ file, scenes }: LatestScenes) =>
  `## What players can do

The [scenes](../e2e/README.md#whole-sessions-on-a-real-server) in which simulated players join a real Paper server, build, trade, ride and die. They were written for Geyserite, so that it passes says only that it does what we test. For every failure of the others we read their source, and it only counts if players can notice it. ${scenes.date.slice(0, 10)}, [all results](results/${file})

${scenesTable(scenes)}`

const NOTHING = "The three are being measured. There are no numbers here until that is done, and none of the older ones."
const SAMPLE = "**SAMPLE DATA, NOT MEASURED WELL ENOUGH TO PUBLISH**"

/** benchmarks/RESULTS.md, with everything that was measured */
const resultsText = (latest: Latest & { readonly heavy?: Latest } | undefined, scenes: LatestScenes | undefined) => [
  "<!-- Written by docs/readme/build.ts, don't change it by hand -->\n# Geyserite, geyserlite and Geyser in numbers",
  ...([latest?.results.status, scenes?.scenes.status].includes("trial") ? [SAMPLE] : []),
  "All numbers behind the short table in the [README](../README.md). What is compared, what each number means, what they don't tell and how to repeat them is in [README.md](README.md) here.",
  latest ? measuredText(latest) : NOTHING,
  ...(scenes ? [scenesText(scenes)] : [])
].join("\n\n") + "\n"

/** The part of the README: one look at what matters */
const numbersText = (latest: Latest | undefined) => {
  if (!latest) return `## In numbers\n\n${NOTHING}`
  const { results } = latest
  const { java, own, players } = smallestLimits(results)
  const { memory_mb, mobs, processors } = sceneOf(results)!
  return [
    `## ${own ? `${players} players in ${own}` : "In numbers"}`,
    ...(results.status === "trial" ? [SAMPLE] : []),
    ...(own && java ? [`A container with ${own} of memory is enough for ${players} players in our benchmark. Geyser needs ${java} for them, with the best flags we found.`] : []),
    themed("docs/images", "smallest", `The smallest container for ${players} players, see the table below`, 640),
    overview(results),
    `Less is better. Simulated players walk around with ${mobs} mobs near each of them. Each proxy has ${processors} processors and, except in the first two rows, ${memory_mb.toLocaleString("en-US")} MB. geyserlite and Geyser run with a tuned heap here, as they need the smallest container with it. The size of Geyser is without the Java that it needs. Measured on ${results.date.slice(0, 10)} on one rented server, and a real server with real players will differ.`,
    `**[All results](benchmarks/RESULTS.md)** also have the default commands, more load, and what players can and can't do with each of the three. **Measure it yourself** with \`benchmarks/compare.sh --quick\`, or without \`--quick\` for the whole of it. [How it works](benchmarks/README.md)`
  ].join("\n\n")
}

const program = Effect.gen(function*() {
  const option = (name: string) => {
    const at = process.argv.indexOf(name)
    return at < 0 ? undefined : process.argv[at + 1]
  }
  const isCheck = process.argv.includes("--check")
  const [trial, trialScenes, out] = [option("--results"), option("--scenes"), option("--out")]
  if ((trial ?? trialScenes) !== undefined && out === undefined) {
    return yield* new ReadmeError({ message: "--results and --scenes only work with --out, as they must not get into the README" })
  }
  if (out !== undefined && !relative(resolve(out), root)) {
    return yield* new ReadmeError({ message: "--out must be another folder than the repository" })
  }
  if (process.argv.includes("--port")) yield* countPort
  const port = yield* readJson(portFile, Port)
  const latest: Latest & { readonly heavy?: Latest } | undefined = out === undefined ? yield* latestResults
    : trial && { file: basename(trial), results: yield* readJson(trial, Results) } || undefined
  const scenes: LatestScenes | undefined = out === undefined ? yield* latestScenes
    : trialScenes && { file: basename(trialScenes), scenes: yield* readJson(trialScenes, Scenes) } || undefined
  const problem = latest && problemOf(latest.results)
  if (problem) yield* Console.error(`This could not be published: ${problem}`)
  const shown = latest?.results

  const draw: Record<string, (theme: Theme) => string> = {
    header, "how-it-works": howItWorks, port: (theme) => portMap(theme, port),
    ...(shown && { smallest: (theme: Theme) => smallest(theme, shown), numbers: (theme: Theme) => numbers(theme, shown), memory: (theme: Theme) => memory(theme, shown) })
  }
  const target = out ?? root
  const files = Object.entries(draw).flatMap(([name, picture]) =>
    THEMES.map((theme): readonly [string, string] => [join(target, "docs/images", `${name}-${theme.name}.svg`), picture(theme)]))

  for (const [name, picture] of buttons()) files.push([join(target, "docs/images", name), picture])

  const old = yield* attempt("read the README", () => Bun.file(join(root, "README.md")).text())
  const parts = old.split(/(?<=<!-- numbers:start[^\n]*-->\n)[^]*?(?=<!-- numbers:end -->)/)
  if (parts.length !== 2) return yield* new ReadmeError({ message: "The README has no place for the numbers" })
  files.push([join(target, "README.md"), `${parts[0]}${numbersText(latest)}\n${parts[1]}`])
  files.push([join(target, "benchmarks/RESULTS.md"), resultsText(latest, scenes)])
  const changed = yield* Effect.filter(files, ([file, content]) =>
    attempt(`read ${file}`, async () => !(await Bun.file(file).exists()) || (await Bun.file(file).text()) !== content))
  if (isCheck) {
    if (changed.length === 0) return yield* Console.log("Everything is up to date")
    return yield* new ReadmeError({ message: `Out of date, run "bun run build" in docs/readme:\n${changed.map(([file]) => file).join("\n")}` })
  }
  yield* Effect.forEach(["docs/images", "benchmarks"], (folder) => attempt("make the folders", () => mkdir(join(target, folder), { recursive: true })))
  yield* Effect.forEach(changed, ([file, content]) => attempt(`write ${file}`, () => Bun.write(file, content)))
  yield* Console.log(`${changed.length} of ${files.length} files changed`)
})

await Effect.runPromise(program.pipe(
  Effect.catch((error) => Console.error(error.message).pipe(Effect.andThen(Effect.sync(() => { process.exitCode = 1 }))))
))
