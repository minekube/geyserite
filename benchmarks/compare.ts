#!/usr/bin/env bun
// Everything one after the other, the most important first. compare.sh starts it.
import { Console, Data, Effect } from "effect"
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { arch } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { parseArgs } from "node:util"
import { machineName } from "./docker.ts"
import { folder } from "./results.ts"

const USAGE = `benchmarks/compare.sh     measures everything, then plays the scenarios through every proxy

  --quick            a trial of a few minutes, once the images are built. Its numbers are only good to see that all of it works
  --machine <text>   what the machine is, if its processor doesn't say enough, such as "Hetzner CCX43, 16 vCPUs"
  --jobs <n>         2, how many processors the builds use
  --only <a,b>       some of the parts: search, numbers, scenarios, heavy
  --name <text>      of the files in results. After an interruption, the same command goes on with those it has`

const { values: options } = parseArgs({
  args: Bun.argv.slice(2),
  options: {
    help: { type: "boolean" }, quick: { type: "boolean", default: false }, machine: { type: "string" }, jobs: { type: "string", default: "2" },
    name: { type: "string" }, only: { type: "string" }
  }
})
if (options.help) {
  console.log(USAGE)
  process.exit(0)
}

class PartError extends Data.TaggedError("PartError")<{ part: string; code: number }> {
  override get message() {
    return `${this.part} ended with ${this.code}. The same command goes on from there.`
  }
}

const here = fileURLToPath(new URL(".", import.meta.url))
mkdirSync(join(folder, "tries"), { recursive: true })
/** The day on which it began, as it may end on the next one */
const started = join(folder, "tries", "started")
const today = `${new Date().toLocaleDateString("sv")}-${machineName(arch() === "x64" ? "x86_64" : "aarch64")}`
const name = options.name ?? (!options.quick && existsSync(started) ? readFileSync(started, "utf8") : today)
if (!options.name && !options.quick) writeFileSync(started, name)

const common = ["--jobs", options.jobs, ...options.machine ? ["--machine", options.machine] : []]
const file = (kind: string, of = folder) => join(of, `${name}${kind}${options.quick ? "-quick" : ""}.json`)
const numbers = file(""), search = file("-limits", join(folder, "tries")), heavy = file("-heavy")
const scenarios = join(folder, `${name}${options.quick ? "-quick" : ""}-scenes.json`)
const PARTS: ReadonlyArray<readonly [name: string, ...command: ReadonlyArray<string>]> = options.quick
  ? [["numbers", "run.ts", "--quick", "--out", numbers], ["scenarios", "scenes.ts", "--quick", "--out", scenarios]]
  : [
    // The smallest limits with all sizes of the heap once, then three times with those that were best
    ["search", "run.ts", "limits", "--scenes", "ordinary", "--rounds", "1", "--final", "--out", search],
    ["numbers", "run.ts", "--scenes", "ordinary", "--limits-from", search, "--final", "--out", numbers],
    ["scenarios", "scenes.ts", "--out", scenarios],
    ["heavy", "run.ts", "scene", "--scenes", "heavy", "--final", "--out", heavy]
  ]

const run = (part: string, command: ReadonlyArray<string>) =>
  Effect.callback<void, PartError>((resume) => {
    const child = Bun.spawn(["bun", ...command], { cwd: here, stdio: ["ignore", "inherit", "inherit"] })
    child.exited.then((code) => resume(code === 0 ? Effect.void : Effect.fail(new PartError({ part, code }))))
    // It takes its containers away before it ends
    return Effect.promise(async () => { child.kill("SIGTERM"); await child.exited })
  })

const main = Effect.gen(function*() {
  const only = options.only?.split(",")
  for (const [part, ...command] of PARTS) {
    if (only && !only.includes(part)) continue
    yield* Console.log(`\n== ${new Date().toLocaleString("sv")} ${part}`)
    // Whoever has played the scenarios once is done with them
    if (part === "scenarios" && !options.quick && existsSync(scenarios)) continue
    yield* run(part, [...command, ...common])
  }
  if (existsSync(numbers)) yield* run("show", ["show.ts", numbers])
  if (existsSync(scenarios)) yield* run("show", ["show.ts", scenarios])
  if (!options.quick && !only) rmSync(started, { force: true })
  yield* Console.log(`\nThe results are in ${folder}`)
})

const stopped = new AbortController()
for (const signal of ["SIGINT", "SIGTERM"] as const) process.on(signal, () => stopped.abort())
Effect.runPromise(main, { signal: stopped.signal }).catch((error) => {
  console.error(error instanceof PartError ? error.message : error)
  process.exit(1)
})
