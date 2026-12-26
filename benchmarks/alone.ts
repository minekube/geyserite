import { Effect, Option, Schedule } from "effect"
import { statSync } from "node:fs"

/** Whether somebody waits for us: they touch this file every few seconds. An older one is left over. */
export const isWanted = (file: string, now = Date.now()) => {
  const touched = statSync(file, { throwIfNoEntry: false })?.mtimeMs
  return touched !== undefined && now - touched < 30_000
}

/**
 * Measures while nobody else does. If somebody else begins in the middle, the run is stopped, its containers are
 * removed, nothing of it is kept, and it is repeated once they are done.
 */
export const alone = <A, E, E1, E2>(run: Effect.Effect<A, E>, others: {
  /** Whether nothing speaks against a start */
  readonly mayStart: Effect.Effect<boolean, E1>
  /** Whether the run has to go */
  readonly mustStop: Effect.Effect<boolean, E2>
  readonly onStop: Effect.Effect<unknown>
  readonly every?: number
}): Effect.Effect<A, E | E1 | E2> => {
  const until = <E>(check: Effect.Effect<boolean, E>) =>
    check.pipe(Effect.repeat({ until: (it) => it, schedule: Schedule.spaced(others.every ?? 2000) }))
  return Effect.gen(function*() {
    while (true) {
      yield* until(others.mayStart)
      const result = yield* Effect.raceFirst(run.pipe(Effect.map(Option.some)), until(others.mustStop).pipe(Effect.as(Option.none<A>())))
      if (Option.isSome(result)) return result.value
      yield* others.onStop
    }
  })
}
