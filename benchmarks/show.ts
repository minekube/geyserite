#!/usr/bin/env bun
// The numbers of a results file as tables:   bun show.ts [file], without a name the newest one, and that of scenes.ts
import { Effect } from "effect"
import { existsSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { judge, readScenes } from "./outcomes.ts"
import { folder, isMeasured, read, rounded, whyTrial, type Summary } from "./results.ts"

const VERDICTS = {
  proxy: "Its own fault", unknown: "Nobody has looked at it yet", java_version: "Its Java version, or ViaProxy",
  only_geyserite: "Asks for something that only Geyserite has", too_strict: "Stricter than a real client is known to be", our_fault: "Our scene is wrong"
}
const SCENES = "-scenes.json"
const showScenes = (file: string) => Effect.runPromise(readScenes(file)).then(judge).then(({ attempts, controls, minecraft, status, systems, total }) => {
  const all = [...systems, ...controls]
  console.log(`${status.toUpperCase()}, scenarios on a Paper server with Java ${minecraft}, ${attempts} attempts at most\n`)
  console.log("| | Passed | Of those that are fair to it |\n|---|---:|---:|")
  for (const { fair, name, passed } of all) console.log(`| ${name} | ${passed} of ${total} | ${fair.passed} of ${fair.total} |`)
  for (const { failed, name, passed_later } of all) {
    if (failed.length) console.log(`\n${name}`)
    for (const { name, verdict, why } of failed) console.log(`- ${name}: ${VERDICTS[verdict]}. ${why}`)
    if (passed_later.length) console.log(`\n${name} only passed later: ${passed_later.map((it) => it.name).join(", ")}`)
  }
})

const all = existsSync(folder) ? readdirSync(folder).filter((name) => name.endsWith(".json")).sort() : []
const file = process.argv[2] ?? join(folder, all.findLast((name) => !name.endsWith(SCENES)) ?? "none")
if (file.endsWith(SCENES)) {
  await showScenes(file)
  process.exit(0)
}
const results = await Effect.runPromise(read(file))
const { status, machine, systems, summary, notes, runs } = results

const TITLES: Record<Summary["metric"], string> = {
  memory_idle: "Memory before the first player", memory_playing: "Memory", memory_left: "Memory after all left",
  smallest_limit: "Smallest memory limit that all survive", cpu_per_player_second: "Processor time per player and second",
  round_trip_median: "Round trip, median", round_trip_p99: "Round trip, 99 %",
  join_median: "Join, median", ready: "Answers to a ping after", first_player: "First player in the world after",
  image: "Image, unpacked", image_download: "Image, download", program: "Program"
}
const scenes = runs.filter((run) => run.kind === "scene")
/** Everything but the limits, starts and sizes is from the scenes that all players reached the end of */
const lost = ({ metric, players, runs, system, transport }: Summary) => {
  // A single one looks like the median of three
  const alone = isMeasured(metric) && runs === 1 ? ", 1 run" : ""
  if (metric === "smallest_limit" || players === undefined) return alone
  const all = scenes.filter((run) => run.system === system && run.scene.transport === transport && (players ? run.scene.players.includes(players) : !run.scene.after.length))
  return all.length > runs ? `, ${runs} of ${all.length} runs` : alone
}
const shown = (it: Summary) => `${it.median} ${it.unit}${it.min === it.max ? "" : ` (${it.min} - ${it.max})`}${lost(it)}`
const where = ({ transport, players, start }: Summary) =>
  [start && `${start} start`, players ? `${players} players` : undefined, transport].filter(Boolean).join(", ")

const rows = Map.groupBy(summary, (it) => `${TITLES[it.metric]}${where(it) && `, ${where(it)}`}`)
const order = Object.keys(TITLES)
const sorted = [...rows].sort(([, [a]], [, [b]]) =>
  order.indexOf(a!.metric) - order.indexOf(b!.metric) || (a!.transport ?? "").localeCompare(b!.transport ?? "") || (a!.players ?? 0) - (b!.players ?? 0))
console.log(`${status.toUpperCase()}, ${machine.processor}, ${machine.kernel}. Median (lowest - highest) of the runs.\n`)
console.log(`| | ${systems.map(({ name }) => name).join(" | ")} |\n|---|${systems.map(() => "---:|").join("")}`)
for (const [title, of] of sorted) {
  console.log(`| ${title} | ${systems.map(({ id }) => { const it = of.find(({ system }) => system === id); return it ? shown(it) : "-" }).join(" | ")} |`)
}
const list = (title: string, lines: ReadonlyArray<string>) => {
  if (lines.length) console.log(`\n${title}\n${[...new Set(lines)].map((line) => `- ${line}`).join("\n")}`)
}
const problems = scenes.filter((run) => !run.survived)
const which = ({ round, scene, system }: typeof scenes[number]) => `${system}, ${scene.players} players, ${scene.transport}, round ${round}`
list("Scenes that did not reach the end:", problems.map((run) => `${which(run)}: ${run.problem}`))
const HELD_BACK = 0.05
list("Held back by the limit of processors, so the round trips are a queue:", scenes.flatMap((run) =>
  run.steps.filter((step) => (step.held_back ?? 0) > HELD_BACK).map((step) => `${which(run)}: ${rounded(step.held_back! * 100)} % of the time`)))
list("The clients were too slow, so there are no round trips:", scenes.flatMap((run) =>
  run.steps.some((step) => step.phase === "playing" && !step.round_trip_ms) && run.survived ? [which(run)] : []))
list("Still got faster or slower when the warm-up was over:", scenes.filter((run) => run.survived && !run.settled).map((run) => `${which(run)}: ${run.cpu_by_step.join(", ")} ms`))
list("Beside the numbers:", notes)
list("Why this is not to be published:", whyTrial(results))
const scenarios = all.findLast((name) => name.endsWith(SCENES))
if (!process.argv[2] && scenarios) {
  console.log()
  await showScenes(join(folder, scenarios))
}
