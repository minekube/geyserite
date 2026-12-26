// A real overworld with a fixed seed, as made up chunks are either too simple or need more memory than real ones
import { Effect, Schedule } from "effect"
import { cp, mkdir, readdir, rm } from "node:fs/promises"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { container, docker } from "./docker.ts"

const VERSION = "26.4.1"
const SEED = "264"
const IMAGE = "itzg/minecraft-server@sha256:1065421b13390309df56def94dc413bc113eb0525115f8d00af968a09886a761"
/** In blocks. `forceload` takes 256 chunks at once, so these are 1024 around the center. The server also finishes two rows around them, 1296 in all. */
const SQUARES = [[-256, -256], [0, -256], [-256, 0], [0, 0]] as const
const folder = fileURLToPath(new URL("world/", import.meta.url))

export const WORLD = `Minecraft ${VERSION}, overworld, seed ${SEED}, 1296 chunks around the center`

const said = (name: string, text: string) =>
  docker("logs", name).pipe(Effect.map((log) => log.includes(text)), Effect.repeat({ until: (it) => it, schedule: Schedule.spaced("2 seconds") }))

/** Lets the server of Mojang generate it once, which takes a few minutes. Returns the folder with the region files. */
export const prepareWorld = Effect.gen(function*() {
  const files = yield* Effect.promise(() => readdir(folder).catch((): Array<string> => []))
  if (files.some((file) => file.endsWith(".mca"))) return folder
  yield* Effect.scoped(Effect.gen(function*() {
    const server = yield* container("world", [
      "--cpus", "2", "--memory", "3g", "-e", "EULA=TRUE", "-e", "TYPE=VANILLA", "-e", `VERSION=${VERSION}`, "-e", `SEED=${SEED}`, "-e", "MEMORY=2G"
    ], IMAGE, [])
    yield* docker("start", server)
    yield* said(server, "RCON running")
    // As one argument, or it takes a negative number for an option of its own
    const run = (command: string) => docker("exec", server, "rcon-cli", command)
    for (const [x, z] of SQUARES) yield* run(`forceload add ${x} ${z} ${x + 255} ${z + 255}`)
    // Finished once the last chunk of each row is there, in all squares
    const missing = Effect.fn("missing")(function*() {
      const checks = SQUARES.flatMap(([x, z]) => Array.from({ length: 16 }, (_, row) => `execute if loaded ${x + 255} 0 ${z + row * 16}`))
      const answers = yield* Effect.forEach(checks, (check) => run(check))
      return answers.filter((answer) => !answer.includes("passed")).length
    })
    yield* missing().pipe(Effect.repeat({ until: (count) => count === 0, schedule: Schedule.spaced("5 seconds") }))
    // It saves everything when it stops
    yield* docker("stop", "-t", "120", server)
    yield* Effect.promise(() => mkdir(folder, { recursive: true }))
    const copy = join(folder, "copy")
    // Where the overworld is depends on the version
    yield* docker("cp", `${server}:/data/world/dimensions/minecraft/overworld/region`, copy).pipe(
      Effect.catch(() => docker("cp", `${server}:/data/world/region`, copy))
    )
    yield* Effect.promise(async () => {
      for (const file of await readdir(copy)) await cp(join(copy, file), join(folder, file))
      await rm(copy, { recursive: true })
    })
  }))
  return folder
})
