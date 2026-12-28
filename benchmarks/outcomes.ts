// Which scenarios passed with which proxy, and why the others did not. The format of results/<date>-<machine>-scenes.json,
// of which docs/readme/ shows the total, and the name and the reason of each failure.
import { Effect, Schema } from "effect"
import { KNOWN } from "./known.ts"
import { ResultsError } from "./results.ts"

/** Who is the reason if a scenario fails. Only `proxy` is a fault of the proxy. */
export const Verdict = Schema.Literals([
  /** It does something wrong that a player can notice */
  "proxy",
  /** The scenario asks for something that only Geyserite has or promises */
  "only_geyserite",
  /** The scenario is stricter than a real client, or nobody knows whether a real client ever does this */
  "too_strict",
  /** The scenario is wrong, or an earlier one disturbed it */
  "our_fault",
  /** It speaks an older version of Java, or ViaProxy changes something on the way */
  "java_version",
  /** Nobody has looked at it yet */
  "unknown"
])
export type Verdict = typeof Verdict.Type

const Optional = <S extends Schema.Top>(schema: S) => Schema.optionalKey(schema)

/** One scenario with one proxy, while they are played */
export interface Outcome {
  readonly name: string
  readonly passed: boolean
  /** How often it was played until it passed, or until nobody tried anymore */
  readonly attempts: number
  /** What the scenario said the last time it failed, also if it passed later */
  readonly problems: ReadonlyArray<string>
}

const Failed = Schema.Struct({
  name: Schema.String,
  /** One sentence for a reader */
  why: Schema.String,
  verdict: Verdict,
  /** What the scenario said the last time */
  problems: Schema.Array(Schema.String)
})

const SceneSystem = Schema.Struct({
  id: Schema.String, name: Schema.String, version: Schema.String, commit: Optional(Schema.String), source: Optional(Schema.String),
  /** The version of Java it speaks, and what translates if that isn't the one of the server */
  minecraft: Schema.String, through: Optional(Schema.String),
  passed: Schema.Number,
  /** Without those that say nothing about this proxy: only_geyserite, too_strict, our_fault and java_version */
  fair: Schema.Struct({ total: Schema.Number, passed: Schema.Number }),
  failed: Schema.Array(Failed),
  /** Those that only passed in a later attempt */
  passed_later: Schema.Array(Schema.Struct({ name: Schema.String, attempts: Schema.Number, problems: Schema.Array(Schema.String) }))
})
export type SceneSystem = typeof SceneSystem.Type

export const SceneResults = Schema.Struct({
  schema: Schema.Literal(1),
  /** Final if all of them were played as they should be, and somebody has looked at each failure */
  status: Schema.Literals(["trial", "final"]),
  complete: Schema.Boolean,
  date: Schema.String,
  command: Schema.String,
  machine: Schema.Struct({ processor: Schema.String, architecture: Schema.String, docker: Schema.String }),
  /** The commit of the scenarios */
  harness: Schema.String,
  /** The Java version of the Paper server */
  minecraft: Schema.String,
  /** How often a scenario was played at most. It passed if it did so once. */
  attempts: Schema.Number,
  total: Schema.Number,
  systems: Schema.Array(SceneSystem),
  /** Nobody uses these. They tell what of a failure is due to the version, and what to the way it was built. */
  controls: Schema.Array(SceneSystem),
  notes: Schema.Array(Schema.String)
})
export type SceneResults = typeof SceneResults.Type

const LEFT_OUT = "the original does not show it"

/** The lines that tests/live prints: `ok      name (1.2 s)`, or `FAILED  name (1.2 s)` and below what is wrong, further in */
export const outcomes = (log: string): Array<Outcome> => {
  const found: Array<Outcome & { problems: Array<string> }> = []
  let isLeftOut = false
  for (const line of log.split("\n")) {
    // first_painting isn't played where it is known to fail, and says that instead
    if (line.trim() === LEFT_OUT) isLeftOut = true
    const [, result, name] = line.match(/^(ok|FAILED) +(\S+::\S+) \([\d.]+ s\)$/) ?? []
    if (name) {
      found.push({ name, passed: result === "ok" && !isLeftOut, attempts: 1, problems: isLeftOut ? [LEFT_OUT] : [] })
      isLeftOut = false
    }
    else if (/^ {10}\S/.test(line) && found.length && !found.at(-1)!.passed) found.at(-1)!.problems.push(line.trim())
    // What belongs to the problem before is further in, or empty
    else if (/^ {11,}\S/.test(line) && found.at(-1)?.problems.length) found.at(-1)!.problems.push(found.at(-1)!.problems.pop() + "\n" + line.trim())
  }
  return found
}

/** One that passed once has passed, whoever plays it */
export const merged = (before: ReadonlyArray<Outcome>, now: ReadonlyArray<Outcome>): Array<Outcome> => {
  const all = new Map(before.map((it) => [it.name, it]))
  for (const outcome of now) {
    const known = all.get(outcome.name)
    if (known?.passed) continue
    all.set(outcome.name, known ? { ...outcome, attempts: known.attempts + 1, problems: outcome.passed ? known.problems : outcome.problems } : outcome)
  }
  return [...all.values()]
}

export const judged = (system: string, { name, problems }: Pick<Outcome, "name" | "problems">): typeof Failed.Type => {
  const all = problems.join("\n")
  const known = KNOWN.find((it) => it.scenes.includes(name) && it.systems.includes(system) && it.problem.test(all))
  // Until somebody knows better, what the scenario says
  return { name, verdict: known?.verdict ?? "unknown", why: known?.why ?? problems[0]?.split("\n")[0] ?? "It said nothing", problems }
}

const counted = <T extends Pick<SceneSystem, "failed">>(system: T, total: number) => {
  const of = (...verdicts: ReadonlyArray<Verdict>) => system.failed.filter(({ verdict }) => verdicts.includes(verdict)).length
  const passed = total - system.failed.length
  return { ...system, passed, fair: { total: total - of("only_geyserite", "too_strict", "our_fault", "java_version"), passed } }
}

export const summarize = (system: Pick<SceneSystem, "commit" | "id" | "minecraft" | "name" | "source" | "through" | "version">, outcomes: ReadonlyArray<Outcome>): SceneSystem =>
  counted({
    ...system,
    failed: outcomes.filter(({ passed }) => !passed).map((it) => judged(system.id, it)),
    passed_later: outcomes.filter(({ attempts, passed }) => passed && attempts > 1).map(({ attempts, name, problems }) => ({ name, attempts, problems }))
  }, outcomes.length)

/** With what is known today, which may be more than on the day they were played */
export const judge = (results: SceneResults): SceneResults => {
  const again = (systems: ReadonlyArray<SceneSystem>) =>
    systems.map((it) => counted({ ...it, failed: it.failed.map((failed) => judged(it.id, failed)) }, results.total))
  const [systems, controls] = [again(results.systems), again(results.controls)]
  const looked = systems.every(({ failed }) => failed.every(({ verdict }) => verdict !== "unknown"))
  return { ...results, status: results.complete && looked ? "final" : "trial", systems, controls }
}

export const readScenes = Effect.fn("readScenes")(function*(file: string) {
  const json = yield* Effect.tryPromise({ try: () => Bun.file(file).json(), catch: (cause) => new ResultsError({ file, cause }) })
  return yield* Schema.decodeUnknownEffect(SceneResults)(json).pipe(Effect.mapError((cause) => new ResultsError({ file, cause })))
})

export const writeScenes = Effect.fn("writeScenes")(function*(file: string, results: SceneResults) {
  const json = yield* Schema.encodeEffect(SceneResults)(results).pipe(Effect.mapError((cause) => new ResultsError({ file, cause })))
  yield* Effect.tryPromise({
    try: () => Bun.write(file, JSON.stringify(json, null, 2) + "\n"),
    catch: (cause) => new ResultsError({ file, cause })
  })
})
