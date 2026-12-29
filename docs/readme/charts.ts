// The charts of benchmarks/results. Every number in them comes from there.
import { Schema } from "effect"
import { bar, picture, rect, text, WIDTH, type Theme } from "./svg.ts"

const Optional = <S extends Schema.Top>(schema: S) => Schema.optionalKey(schema)

const Summary = Schema.Struct({
  metric: Schema.String,
  unit: Schema.String,
  system: Schema.String,
  transport: Optional(Schema.String),
  players: Optional(Schema.Number),
  start: Optional(Schema.String),
  median: Schema.Number,
  min: Schema.Number,
  max: Schema.Number,
  runs: Schema.Number
})

const Scene = Schema.Struct({
  name: Schema.Literals(["ordinary", "heavy"]),
  transport: Schema.String,
  players: Schema.Array(Schema.Number),
  mobs: Schema.Number,
  warm_up_seconds: Schema.Number,
  seconds: Schema.Number,
  processors: Schema.Number,
  memory_mb: Schema.Number
})

/** The part of benchmarks/results.ts that is shown here */
export const Results = Schema.Struct({
  schema: Schema.Literal(1),
  status: Schema.Literals(["trial", "final"]),
  date: Schema.String,
  machine: Schema.Struct({ processor: Schema.String, cores: Schema.Number, memory_gb: Schema.Number, system: Schema.String }),
  systems: Schema.Array(Schema.Struct({ id: Schema.String, name: Schema.String, version: Schema.String, command: Schema.Array(Schema.String) })),
  summary: Schema.Array(Summary),
  runs: Schema.Array(Schema.Struct({
    kind: Schema.String,
    system: Schema.String,
    scene: Optional(Scene),
    survived: Optional(Schema.Boolean),
    problem: Optional(Schema.String),
    flags: Optional(Schema.Array(Schema.String)),
    steps: Optional(Schema.Array(Schema.Struct({ phase: Schema.String, players: Schema.Number, held_back: Optional(Schema.Number) })))
  })),
  notes: Schema.Array(Schema.String)
})
export type Results = typeof Results.Type
type Summary = typeof Summary.Type

/** In a fixed order, so that each keeps its color. Without `required`, results may do without it. */
const SYSTEMS = [
  { id: "geyserite", short: "Geyserite", required: true },
  { id: "geyserlite", short: "geyserlite", required: false },
  { id: "geyserlite-tuned", short: "geyserlite, tuned", required: false },
  { id: "java", short: "Geyser", required: true },
  { id: "java-tuned", short: "Geyser, tuned", required: true }
] as const

/** How many of the scenes of `--test live` each proxy passes. README.md here says where this comes from. */
export const Scenes = Schema.Struct({
  schema: Schema.Literal(1),
  status: Schema.Literals(["trial", "final"]),
  date: Schema.String,
  /** What was run, without the variables that choose the proxy */
  command: Schema.String,
  /** The commit of the scenes */
  harness: Schema.String,
  total: Schema.Number,
  systems: Schema.Array(Schema.Struct({
    id: Schema.Literals(["geyserite", "geyserlite", "java"]),
    version: Schema.String,
    /** Only a failure with the verdict `proxy` counts. benchmarks/outcomes.ts has the others, for which the scene or the version is the reason */
    failed: Schema.Array(Schema.Struct({ name: Schema.String, why: Schema.String, verdict: Schema.String }))
  }))
})
export type Scenes = typeof Scenes.Type

/** The scene of these results. A file has only one, besides its players, transport and memory. */
export const sceneOf = ({ runs }: Results) => runs.find((run) => run.kind === "scene")?.scene

/** The heavy scene is an extra with a single run and without limits, and is shown as that */
export const isHeavy = (results: Results) => sceneOf(results)?.name === "heavy"

/** A single run says little on a machine that also does other things */
const enoughRuns = (results: Results) => isHeavy(results) ? 1 : 3

/** Players come in groups into the same container. How long the first of them walked before anything counted. */
export const warmUp = ({ runs }: Results) => Math.max(...runs.flatMap((run) => run.kind === "scene" && run.scene ? run.scene.warm_up_seconds : []))

/** The systems that were measured. Also one that lost its players every time. */
const measured = ({ runs }: Results) => SYSTEMS.filter(({ id }) => runs.some((run) => run.kind === "scene" && run.system === id))

const scenesWith = (results: Results, system: string, transport: string, players: number) =>
  results.runs.filter((run) =>
    run.kind === "scene" && run.system === system && run.scene?.transport === transport && run.scene.players.includes(players))

const survivedBy = (results: Results, system: string, transport: string, players: number) =>
  scenesWith(results, system, transport, players).filter((run) => run.survived).length

const triedOn = (results: Results, transport: string) =>
  [...new Set(results.runs.flatMap(({ kind, scene }) => kind === "scene" && scene?.transport === transport ? scene.players : []))].toSorted((a, b) => a - b)

/** Whether a system kept all players, often enough to believe its numbers */
const kept = (results: Results, system: string, shown: string, players: number) =>
  survivedBy(results, system, shown, players) >= enoughRuns(results)

const successes = (results: Results, shown: string) =>
  triedOn(results, shown).flatMap((players) => measured(results).filter(({ id }) => kept(results, id, shown, players))).length

/** One transport is shown, the one that went better. If both are the same it is NetherNet, the default of Geyser. */
export const transport = (results: Results) =>
  successes(results, "raknet") > successes(results, "nethernet") || !triedOn(results, "nethernet").length ? "raknet" : "nethernet"

/** With how many players there is something to show. Who lost some of them is named as that, whoever it is. */
export const playerCounts = (results: Results) => {
  const shown = transport(results)
  return triedOn(results, shown).filter((players) => measured(results).some(({ id }) => kept(results, id, shown, players)))
}

export const mostPlayers = (results: Results) => Math.max(0, ...playerCounts(results))

const limitRuns = (results: Results, system: string, players: number) =>
  results.runs.filter((run) =>
    run.kind === "limit" && run.system === system && run.scene?.transport === transport(results) && run.scene.players.includes(players))

const find = (results: Results, system: string, metric: string, more: Partial<Summary> = {}) =>
  results.summary.find((it) =>
    it.metric === metric && it.system === system && (it.transport ?? transport(results)) === transport(results) &&
    Object.entries(more).every(([key, value]) => it[key as keyof Summary] === value))

/** The memory with which a system was tried and still wasn't good enough, if it was not with any limit */
const notEnough = (results: Results, system: string, players: number) => {
  const most = sceneOf(results)?.memory_mb ?? 0
  const tries = limitRuns(results, system, players).filter((run) => (run.scene?.memory_mb ?? 0) >= most)
  return tries.length >= enoughRuns(results) && !find(results, system, "smallest_limit", { players }) ? most : undefined
}

/** The flags with which the smallest limit was enough. The heap decides much of that number. */
const flagsOf = (results: Results, { system, median, players }: Summary) => {
  const same = Map.groupBy(limitRuns(results, system, players ?? 0).filter((run) => run.scene?.memory_mb === median), (run) => run.flags?.join(" ") ?? "")
  const [best] = [...same.values()].filter((runs) => runs.every((run) => run.survived)).toSorted((a, b) => b.length - a.length)
  // "without -XX:Flag" is none of the JVM, it takes one away
  return (best?.[0]?.flags ?? []).map((flag) => flag.startsWith("without ") ? `without \`${flag.slice(8)}\`` : `with \`${flag}\``).join(" and ")
}

/** Why these results can not be shown, although they are final */
export const problemOf = (results: Results): string | undefined => {
  const systems = measured(results)
  // Most memory of the documented command is the heap that it asks for, so it is never shown alone
  const missing = SYSTEMS.find((it) => it.required && !systems.includes(it) && !(it.id === "java" && isHeavy(results)))
  if (missing) return `${missing.short} was not measured`
  if (!playerCounts(results).length) return `with no number of players did a system keep all of them in ${enoughRuns(results)} runs`
  for (const players of isHeavy(results) ? [] : playerCounts(results)) {
    const without = systems.find(({ id }) =>
      kept(results, id, transport(results), players) && !find(results, id, "smallest_limit", { players }) && !notEnough(results, id, players))
    if (without) return `the smallest memory limit of ${without.short} with ${players} players is missing`
  }
  // Who loses players needs less memory and less processor time, for the wrong reason
  for (const it of results.summary) {
    if (it.metric !== "memory_playing" || it.transport !== transport(results)) continue
    if (it.runs > survivedBy(results, it.system, it.transport, it.players ?? 0)) return `the numbers of ${it.system} also count runs in which it lost players`
  }
  for (const { title, cells } of rows(results, true)) {
    const few = cells.find(({ value }) => value && value.metric !== "program" && value.runs < enoughRuns(results))?.value
    if (few) return `"${title}" of ${few.system} was measured ${few.runs} times, ${enoughRuns(results)} are needed`
  }
  return undefined
}

const number = new Intl.NumberFormat("en-US", { maximumFractionDigits: 1 })
const whole = new Intl.NumberFormat("en-US", { maximumFractionDigits: 0 })
export const show = (value: number, unit: string): string =>
  unit === "ms" && value >= 1000 ? `${number.format(value / 1000)} s` : `${value < 10 ? number.format(value) : whole.format(value)} ${unit}`

interface Cell {
  readonly system: typeof SYSTEMS[number]
  readonly value?: Summary
  /** What to say if there is no number */
  readonly instead: string
  /** The memory that was not enough. Without it on the scale, the others would look as if they needed much. */
  readonly tried?: number
}

export interface Row {
  readonly title: string
  readonly cells: ReadonlyArray<Cell>
}

/** The table has all of them, the chart only the ones that say most */
export const rows = (results: Results, all: boolean): ReadonlyArray<Row> => {
  const counts = playerCounts(results)
  const most = mostPlayers(results)
  const row = (title: string, metric: string, more: Partial<Summary> = {}): Row => ({
    title,
    cells: measured(results).map((system): Cell => {
      const { players } = more
      const value = find(results, system.id, metric, more)
      if (metric === "smallest_limit" && players !== undefined && !value) {
        const tried = notEnough(results, system.id, players)
        if (tried) return { system, tried, instead: `${whole.format(tried)} MB are not enough` }
      }
      if (players && !kept(results, system.id, transport(results), players)) return { system, instead: "lost players" }
      // Missing in the runs in which the players had too little processor time themselves
      if (metric.startsWith("round_trip") && value && value.runs < enoughRuns(results)) return { system, instead: "too few runs" }
      return { system, ...(value && { value }), instead: "not measured" }
    })
  })
  const each = (title: (players: number) => string, metric: string) =>
    counts.filter((players) => all || players === most).map((players) => row(title(players), metric, { players }))
  return [
    ...counts.map((players) => row(`Smallest container for ${players} players`, "smallest_limit", { players })),
    ...(all ? [row("Memory before anybody plays", "memory_idle")] : []),
    ...(all ? each((players) => `Memory with ${players} players`, "memory_playing") : []),
    ...each((players) => `Processor time per player and second, ${players} players`, "cpu_per_player_second"),
    ...each((players) => `Round trip through the proxy, ${players} players`, "round_trip_median"),
    ...(all ? each((players) => `The slowest 1 % of the round trips, ${players} players`, "round_trip_p99") : []),
    row("From a restart until it answers a ping", "ready", { start: "later" }),
    ...(all ? [row("From a restart until the first player is in the world", "first_player", { start: "later" })] : []),
    // The heavy scene has the same programs
    ...(isHeavy(results) ? [] : [row("Size of the program, without a JRE", "program")])
  ].filter(({ cells }) => cells.some(({ value }) => value))
}

const sample = (theme: Theme, results: Results, height: number) =>
  results.status === "final" ? "" :
    `<g transform="rotate(-18 ${WIDTH / 2} ${height / 2})">${text(WIDTH / 2, height / 2 + 24, "SAMPLE DATA", { size: 78, weight: 800, color: theme.text, anchor: "middle" }).replace("<text ", `<text opacity="0.16" `)}</g>`

const colorOf = (theme: Theme, { id }: { readonly id: string }) => theme.series[SYSTEMS.findIndex((it) => it.id === id)]!

/** Only the smallest container for the most players, as that says most in one look */
export const smallest = (theme: Theme, results: Results) =>
  bars(theme, results, limitRows(results).slice(-1), "The smallest container for each proxy, less is better")

/** Small bars, each group on its own scale, as they have different units */
export const numbers = (theme: Theme, results: Results) =>
  bars(theme, results, rows(results, false), "The proxies in numbers, less is better everywhere")

const bars = (theme: Theme, results: Results, shown: ReadonlyArray<Row>, title: string) => {
  const left = 144
  const longest = WIDTH - left - 96
  let y = 20
  const body: Array<string> = []
  for (const { title, cells } of shown) {
    const largest = Math.max(...cells.map(({ value, tried }) => value?.median ?? tried ?? 0))
    body.push(text(0, y, title, { size: 19, weight: 600 }))
    y += 14
    for (const { system, value, instead } of cells) {
      body.push(text(0, y + 15, system.short, { size: 17, color: theme.muted }))
      if (value) {
        const width = Math.max(3, (value.median / largest) * longest)
        body.push(
          bar(left, y, width, 18, colorOf(theme, system)),
          text(left + width + 8, y + 15, show(value.median, value.unit), { size: 17, weight: 600 })
        )
      } else body.push(text(left, y + 15, instead, { size: 17 }))
      y += 24
    }
    y += 32
  }
  const height = y - 28
  return picture(theme, WIDTH, height, title, [...body, sample(theme, results, height)])
}

const niceStep = (largest: number, steps: number) => {
  const raw = largest / steps
  const size = 10 ** Math.floor(Math.log10(raw))
  return size * [1, 2, 2.5, 5, 10].find((it) => it * size >= raw)!
}

/** Memory against the number of players */
export const memory = (theme: Theme, results: Results) => {
  const shown = transport(results)
  const series = SYSTEMS.map(({ id }) =>
    results.summary
      .filter((it) => it.system === id && it.transport === shown &&
        (it.metric === "memory_idle" ? it.runs >= enoughRuns(results) : it.metric === "memory_playing" && kept(results, id, shown, it.players ?? 0)))
      .toSorted((a, b) => (a.players ?? 0) - (b.players ?? 0)))
  const [left, right, top, bottom] = [62, 14, 88, 62]
  const height = 380
  const players = Math.max(...series.flat().map((it) => it.players ?? 0))
  const step = niceStep(Math.max(...series.flat().map((it) => it.median)), 4)
  const ceiling = Math.ceil(Math.max(...series.flat().map((it) => it.median)) / step) * step
  const x = (value: number) => left + (value / players) * (WIDTH - left - right)
  const y = (value: number) => height - bottom - (value / ceiling) * (height - top - bottom)
  const body = [text(0, 22, "Memory of the container, in MB", { size: 21, weight: 600 })]
  let at = 0
  SYSTEMS.forEach(({ short }, index) => {
    if (!series[index]!.length) return
    body.push(rect(at, 43, 14, 14, theme.series[index]!, `rx="3"`), text(at + 22, 56, short, { size: 17, color: theme.muted }))
    at += 40 + short.length * 8
  })
  for (let value = 0; value <= ceiling; value += step) {
    body.push(
      `<path d="M${left} ${y(value)}H${WIDTH - right}" stroke="${theme.line}" stroke-width="1"/>`,
      text(left - 10, y(value) + 6, whole.format(value), { size: 17, color: theme.muted, anchor: "end" })
    )
  }
  for (const value of new Set(series.flat().map((it) => it.players ?? 0))) {
    // Counts that are close to each other would touch
    if (value !== 0 && value !== players && (x(value) - x(0) < 36 || x(players) - x(value) < 36)) continue
    body.push(text(x(value), height - bottom + 26, whole.format(value), { size: 17, color: theme.muted, anchor: value === players ? "end" : "middle" }))
  }
  body.push(text((left + WIDTH - right) / 2, height - 8, "players who walk around", { size: 17, color: theme.muted, anchor: "middle" }))
  series.toReversed().forEach((points, reversed) => {
    const color = theme.series[SYSTEMS.length - 1 - reversed]!
    if (!points.length) return
    body.push(
      `<path d="M${points.map((it) => `${x(it.players ?? 0).toFixed(1)} ${y(it.median).toFixed(1)}`).join("L")}" fill="none" stroke="${color}" stroke-width="3" stroke-linejoin="round" stroke-linecap="round"/>`,
      ...points.map((it) => `<circle cx="${x(it.players ?? 0).toFixed(1)}" cy="${y(it.median).toFixed(1)}" r="5" fill="${color}" stroke="${theme.surface}" stroke-width="2"/>`)
    )
  })
  return picture(theme, WIDTH, height, "Memory of the proxies with more and more players", [...body, sample(theme, results, height)])
}

const markdown = (head: ReadonlyArray<string>, lines: ReadonlyArray<ReadonlyArray<string>>) =>
  [`| ${head.join(" | ")} |`, `| --- |${head.slice(1).map(() => " ---: |").join("")}`, ...lines.map((line) => `| ${line.join(" | ")} |`)].join("\n")

/** The same numbers as text, for everybody who can not see the charts */
export const table = (results: Results) => {
  const cell = ({ instead, value }: Cell) => {
    if (!value) return instead
    const [median, min, max] = [value.median, value.min, value.max].map((it) => show(it, value.unit))
    const flags = value.metric === "smallest_limit" ? flagsOf(results, value) : ""
    // The unit once is enough, if it is the same
    const lowest = min!.split(" ")[1] === max!.split(" ")[1] ? min!.split(" ")[0] : min
    return `${min === max ? median : `${median} (${lowest} to ${max})`}${flags && ` ${flags}`}`
  }
  return markdown(["", ...measured(results).map(({ short }) => short)], rows(results, true).map(({ cells, title }) => [title, ...cells.map(cell)]))
}

const limitRows = (results: Results) => rows(results, false).filter(({ cells }) => cells.some(({ value }) => value?.metric === "smallest_limit"))

/** What the README shows: the others with the command that needs the smallest container, whoever wins */
export const overview = (results: Results) => {
  const most = mostPlayers(results)
  const best = measured(results).filter(({ id }) => id !== "java" && !(id === "geyserlite" && measured(results).some((it) => it.id === "geyserlite-tuned")))
  const names: Record<string, string> = { "geyserlite-tuned": "geyserlite", "java-tuned": "Geyser" }
  const metrics: Record<string, string> = {
    memory_playing: `Memory, ${most} players`,
    cpu_per_player_second: `Processor time per player and second, ${most} players`,
    round_trip_median: `Round trip through the proxy, ${most} players`,
    round_trip_p99: `The slowest 1 % of them, ${most} players`,
    first_player: "From a restart until somebody plays",
    program: "Size of the program"
  }
  const cell = ({ instead, tried, value }: Cell) =>
    (value ? show(value.median, value.unit) : tried ? `not with ${whole.format(tried)} MB` : instead).replaceAll(" ", "&nbsp;")
  const shown = rows(results, true).flatMap(({ cells, title }) => {
    const value = cells.find((it) => it.value)?.value
    if (!value || (value.metric !== "smallest_limit" && value.players !== undefined && value.players !== most)) return []
    const name = value.metric === "smallest_limit" ? `**${title}**` : metrics[value.metric]
    return name === undefined ? [] : [[name, ...best.map(({ id }) => {
      const text = cell(cells.find(({ system }) => system.id === id)!)
      return value.metric === "smallest_limit" ? `**${text}**` : text
    })]]
  })
  return markdown(["", ...best.map(({ id, short }) => names[id] ?? short)], shown)
}

/** The smallest container for the most players, of Geyserite and of Geyser with its better command */
export const smallestLimits = (results: Results) => {
  const players = mostPlayers(results)
  const limit = (system: string) => find(results, system, "smallest_limit", { players })
  const [own, java] = [limit("geyserite"), limit("java-tuned")]
  return { players, own: own && show(own.median, own.unit), java: java && show(java.median, java.unit) }
}

/** The most important numbers alone, whoever wins */
export const headline = (results: Results) =>
  markdown(["Smallest container for", ...measured(results).map(({ short }) => short)], limitRows(results)
    .map(({ cells, title }) => [title.replace("Smallest container for ", ""), ...cells.map(({ instead, tried, value }) =>
      value ? `**${show(value.median, value.unit)}**`.replace(" ", "&nbsp;") : tried ? `not with ${whole.format(tried)}&nbsp;MB` : instead)]))

/** Who is not in these results */
export const notMeasured = (results: Results) =>
  SYSTEMS.filter((it) => !it.required && !measured(results).includes(it)).map(({ short }) => `${short} is not in these results.`)

/** How many scenes each proxy passes, without those that failed for another reason. All of them have to be about the same scenes. */
export const scenesTable = ({ systems, total }: Scenes) => {
  const shown = SYSTEMS.flatMap(({ id, short }) => systems.filter((it) => it.id === id).map((it) => ({ ...it, short })))
    .map(({ failed, short }) => ({ short, own: failed.filter(({ verdict }) => verdict === "proxy"), others: failed.filter(({ verdict }) => verdict !== "proxy"), passed: total - failed.length }))
  // Several scenes often fail for the same reason
  const list = (failed: Scenes["systems"][number]["failed"]) =>
    [...Map.groupBy(failed, ({ why }) => why)].map(([why, all]) => `- ${all.map(({ name }) => `\`${name}\``).join(", ")}: ${why}`).join("\n")
  return [
    markdown(["", ...shown.map(({ short }) => short)], [
      ["Player scenes passed", ...shown.map(({ others, passed }) => `${passed} of ${total - others.length}`)],
      ["Not counted, see below", ...shown.map(({ others }) => String(others.length))]
    ]),
    ...shown.filter(({ others, own }) => own.length + others.length).map(({ others, own, short }) => [
      `<details>\n<summary>What ${short} did not pass</summary>`,
      ...own.length ? [list(own)] : [],
      ...others.length ? [`Not counted, as the scene or the version of Java is the reason, and not ${short}:`, list(others)] : [],
      "</details>"
    ].join("\n\n"))
  ].join("\n\n")
}

/** What has to stand beside every number */
export const conditions = (results: Results) => {
  const { mobs, processors } = sceneOf(results)!
  const { machine } = results
  const isMac = machine.system.startsWith("darwin")
  const attempt = results.runs.find((run) => run.kind === "limit")?.scene
  const limit = ` A container is large enough if everybody stays while they walk for ${(attempt?.warm_up_seconds ?? 0) + (attempt?.seconds ?? 0)} seconds, and a round trip takes at most twice as long as with ${whole.format(sceneOf(results)!.memory_mb)} MB, plus 20 ms.`
  // Whatever the limit is, so the number says more about this flag
  const heap = results.systems.find(({ id }) => id === "java")?.command.includes("-Xms1024M")
    ? " The documented command of Geyser asks for a heap of 1024 MiB (`-Xms1024M`), and its limit is mostly that. The tuned one shows what Geyser needs." : ""
  const through = measured(results).some(({ id }) => id === "geyserlite")
    ? " geyserlite as it is released has a heap of at most 256 MiB, whatever its container has, and the tuned one takes a share of the memory. Its newest release speaks an older version of Java, so ViaProxy translates for it. What ViaProxy needs is not in its numbers, only the time is." : ""
  return `Simulated players with ${mobs} mobs around each of them, over ${transport(results) === "raknet" ? "RakNet" : "NetherNet"}, with ${processors} processors
of ${isMac ? `a virtual machine on a Mac with ${machine.processor}, measured` : `this machine: ${machine.processor}. Measured`} on ${results.date.slice(0, 10)}.${isHeavy(results) ? "" : limit + heap}${through}`
}

/** Who lost players, how often */
export const lost = (results: Results): ReadonlyArray<string> => {
  const shown = transport(results)
  return triedOn(results, shown).flatMap((players) =>
    measured(results).flatMap(({ id, short }) => {
      const [all, survived] = [scenesWith(results, id, shown, players).length, survivedBy(results, id, shown, players)]
      if (survived >= Math.max(all, enoughRuns(results))) return []
      return [all ? `With ${players} players, ${short} kept all of them in ${survived} of ${all} runs.` : `${short} was not measured with ${players} players.`]
    }))
}

/** From this share of the time on, a system had too few processors for what it was asked to do */
const HELD_BACK = 0.05

export const heldBack = (results: Results) =>
  playerCounts(results).flatMap((players) => measured(results).flatMap(({ id, short }) => {
    const steps = scenesWith(results, id, transport(results), players).flatMap((run) => run.steps ?? [])
    const most = Math.max(0, ...steps.filter((it) => it.phase === "playing").map((it) => it.held_back ?? 0))
    return most > HELD_BACK
      ? [`With ${players} players, ${short} had to wait for a processor in up to ${whole.format(most * 100)} % of the time, so its round trips are partly waiting.`] : []
  }))

/** What was started, and whether everything went well */
export const howMeasured = (results: Results) => [
  ...measured(results).map(({ id, short }) => {
    const { version, command } = results.systems.find((it) => it.id === id)!
    return `- ${short}: ${version}, \`${command.join(" ")}\``
  }),
  ...measured(results).flatMap(({ id, short }) => {
    const scenes = results.runs.filter((run) => run.kind === "scene" && run.system === id)
    const failed = scenes.filter((run) => !run.survived)
    return failed.length ? [`- ${short} lost players in ${failed.length} of ${scenes.length} runs, which are not in the numbers. \`problem\` in \`runs\` says what happened.`] : []
  }),
  ...results.notes.map((note) => `- ${note}`)
].join("\n")
