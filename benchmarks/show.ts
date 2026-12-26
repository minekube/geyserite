#!/usr/bin/env bun
// The numbers of a results file as tables:   bun show.ts [file], without a name the newest one
import { Effect } from "effect"
import { readdirSync } from "node:fs"
import { join } from "node:path"
import { folder, read, type Summary } from "./results.ts"

const file = process.argv[2] ?? join(folder, readdirSync(folder).filter((name) => name.endsWith(".json")).sort().at(-1) ?? "none")
const { status, machine, systems, summary, notes, runs } = await Effect.runPromise(read(file))

const TITLES: Record<Summary["metric"], string> = {
  memory_idle: "Memory before the first player", memory_playing: "Memory", memory_left: "Memory after all left",
  smallest_limit: "Smallest memory limit that all survive", cpu_per_player_second: "Processor time per player and second",
  cpu_scene: "Processor time of the whole scene", round_trip_median: "Round trip, median", round_trip_p99: "Round trip, 99 %",
  join_median: "Join, median", ready: "Answers to a ping after", first_player: "First player in the world after",
  image: "Image, unpacked", image_download: "Image, download", program: "Program"
}
const shown = ({ median, min, max, unit }: Summary) => min === max ? `${median} ${unit}` : `${median} ${unit} (${min} - ${max})`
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
const problems = runs.filter((run) => run.kind === "scene" && !run.survived)
if (problems.length) console.log(`\nScenes that did not reach the end:`)
for (const run of problems) if (run.kind === "scene") console.log(`- ${run.system}, ${run.scene.transport}, round ${run.round}: ${run.problem}`)
if (notes.length) console.log(`\n${notes.map((note) => `- ${note}`).join("\n")}`)
