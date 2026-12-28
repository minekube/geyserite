// Turns what the containers wrote into numbers
import { CLIENTS_BUSY, median, rounded, type Step } from "./results.ts"

export interface Sample {
  readonly time: number
  readonly container: number
  readonly rss: number
  readonly kernel: number
  readonly counted: boolean
  readonly oom: number
  /** Since the start, pages of files that had to be read again */
  readonly refaults: number
  /** Since the start, in microseconds */
  readonly cpu: number
  readonly throttled: number
  /** Since the start: periods of the scheduler, and those in which the limit of processors was reached */
  readonly periods: number
  readonly full: number
  readonly clientsPeriods: number
  readonly clientsFull: number
  /** Of ViaProxy, if there is one */
  readonly viaPeriods: number
  readonly viaFull: number
}

/** The lines of watch.sh, which have kB, as MB of a million bytes */
export const samples = (log: string): Array<Sample> => {
  const lines = log.split("\n").map((line) => line.trim().split(" "))
  const names = lines.find(([first]) => first === "time") ?? []
  const megabytes = (kilobytes: number) => kilobytes * 1024 / 1e6
  return lines.filter((line) => line.length === names.length && /^\d+$/.test(line[0]!)).map((line) => {
    const row = Object.fromEntries(names.map((name, index) => [name, Number(line[index])])) as Record<string, number>
    if (!row.current) throw new Error("watch.sh can't read the memory of the container")
    const counted = row.kernel! > 0
    const files = row.current! - row.inactive_file!
    return {
      time: row.time!,
      container: megabytes(counted ? files : files + row.calculated!),
      rss: megabytes(row.rss!),
      kernel: megabytes(counted ? row.kernel! : row.calculated!),
      counted,
      oom: row.oom_kill!,
      refaults: row.refaults!,
      cpu: row.cpu_us!,
      throttled: row.throttled_us!,
      periods: row.periods!,
      full: row.full!,
      clientsPeriods: row.clients_periods!,
      clientsFull: row.clients_full!,
      viaPeriods: row.via_periods ?? 0,
      viaFull: row.via_full ?? 0
    }
  })
}

export interface Line {
  /** When it was written: the end of a step */
  readonly time: number
  readonly players: number
  readonly join?: { median: number; max: number }
  readonly trip?: { median: number; p99: number; max: number }
}

/** The log of the harness with the timestamps of docker, a line for each step */
export const steps = (log: string): Array<Line> =>
  log.split("\n").flatMap((line) => {
    const found = line.match(/^(\S+Z) \d\d:\d\d:\d\d +(\d+) +-/)
    if (!found) return []
    const times = [...line.matchAll(/([\d.]+) ms/g)].map((time) => Number(time[1]))
    // Nobody joins in a step with as many players as the one before
    const [trip, p99, max] = times.slice(-3)
    const [join, slowest] = times.length === 5 ? times : []
    return [{
      time: Date.parse(found[1]!),
      players: Number(found[2]),
      ...(join === undefined ? {} : { join: { median: join, max: slowest! } }),
      ...(times.length < 3 ? {} : { trip: { median: trip!, p99: p99!, max: max! } })
    }]
  })

/** Of several steps with as many players only the last one counts, and how long the players took to join in the first one. */
export const warm = (lines: ReadonlyArray<Line>): Array<Line> =>
  lines.flatMap((line, index) => {
    if (line.players > 0 && lines[index + 1]?.players === line.players) return []
    const join = lines.find(({ join, players }) => join && players === line.players)?.join
    return [join ? { ...line, join } : line]
  })

/** The lines of one number of players out of a container that had several: the first has the time before, the last the one after */
export const linesOf = (lines: ReadonlyArray<Line>, count: number) => {
  const from = lines.findIndex(({ players }) => players === count), to = lines.findLastIndex(({ players }) => players === count)
  return from < 0 ? [] : lines.filter(({ players }, index) => players === count || players === 0 && (index === from - 1 || index === to + 1))
}

/** Whether nobody was missing at the end of so many steps with so many players */
export const stayed = (log: string, count: number, steps: number) =>
  [...log.matchAll(new RegExp(` all ${count} are still there$`, "gm"))].length >= steps

/** When the proxy answered for the first time */
export const ready = (log: string) => {
  const found = log.match(/ready (\d+)/)
  return found ? Number(found[1]) : undefined
}

const between = (all: ReadonlyArray<Sample>, from: number, to: number) => all.filter(({ time }) => time > from && time <= to)

/** Processor time in microseconds until then, on the line between the two samples around it */
const cpuAt = (all: ReadonlyArray<Sample>, time: number) => {
  const after = all.findIndex((sample) => sample.time >= time)
  if (after <= 0) return (after === 0 ? all[0] : all.at(-1))?.cpu ?? 0
  const [a, b] = [all[after - 1]!, all[after]!]
  return a.cpu + (b.cpu - a.cpu) * (time - a.time) / (b.time - a.time)
}

/** How many pages of its files the proxy read again in each second of this time */
export const refaults = (all: ReadonlyArray<Sample>, from: number, to: number) => {
  const now = between(all, from, to)
  const [first, last] = [now[0], now.at(-1)]
  return first && last && last.time > first.time ? (last.refaults - first.refaults) / (last.time - first.time) * 1000 : 0
}

/** Processor time in milliseconds for one player in one second */
const cpuOf = (all: ReadonlyArray<Sample>, { players, time }: Line, seconds: number) =>
  rounded((cpuAt(all, time) - cpuAt(all, time - seconds * 1000)) / 1000 / seconds / players, 2)

/** The same for each step with so many players, the warm-up too */
export const cpuByStep = (all: ReadonlyArray<Sample>, lines: ReadonlyArray<Line>, count: number, seconds: number) =>
  lines.filter(({ players }) => players === count).map((line) => cpuOf(all, line, seconds))

/** Whether a JVM has compiled what it needs: the last two steps took about as long. */
export const hasSettled = (steps: ReadonlyArray<number>) => {
  const [before, last] = steps.slice(-2)
  return before !== undefined && last !== undefined && Math.abs(last - before) < 0.05 * before
}

/** The share of the periods in which a container used all processors it may use */
const heldBack = (now: ReadonlyArray<Sample>, full: "full" | "clientsFull" | "viaFull", periods: "periods" | "clientsPeriods" | "viaPeriods") => {
  const [first, last] = [now[0]!, now.at(-1)!]
  return last[periods] > first[periods] ? rounded((last[full] - first[full]) / (last[periods] - first[periods]), 3) : 0
}

export const stepsOf = (all: ReadonlyArray<Sample>, lines: ReadonlyArray<Line>, seconds: number): Array<Step> =>
  lines.flatMap((line, index): Array<Step> => {
    const phase = line.players > 0 ? "playing" : index === 0 ? "idle" : "left"
    // Without players only the end counts: the memory after the start is still in use, or not given back yet
    const from = line.time - (phase === "playing" ? seconds * 1000 : 5000)
    const now = between(all, from, line.time + 500)
    if (!now.length) return []
    const clients = Math.max(heldBack(now, "clientsFull", "clientsPeriods"), heldBack(now, "viaFull", "viaPeriods"))
    const of = (name: "container" | "rss" | "kernel") => rounded(median(now.map((sample) => sample[name])))
    return [{
      phase,
      players: phase === "left" ? Math.max(...lines.map(({ players }) => players)) : line.players,
      container_mb: of("container"),
      rss_mb: of("rss"),
      kernel_mb: of("kernel"),
      ...(phase === "playing"
        ? { cpu_ms_per_player_second: cpuOf(all, line, seconds), held_back: heldBack(now, "full", "periods"), clients_held_back: clients }
        : {}),
      ...(line.trip && clients <= CLIENTS_BUSY ? { round_trip_ms: line.trip } : {}),
      ...(line.join ? { join_ms: line.join } : {})
    }]
  })
