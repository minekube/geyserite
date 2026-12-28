// What stands between the Java servers and a proxy that only speaks an older version of Java than they do
import { Effect, Schedule } from "effect"
import { chmod, mkdtemp } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import pin from "../tools/java-oracle/geyser.json"
import { CLIENTS, container, docker, DockerError, VIA } from "./docker.ts"

/** images/via.Dockerfile has its checksum */
export const VIA_PROXY = "ViaProxy 3.5.1"
export const VIA_IMAGE = "geybench-via:3.5.1"

const images = fileURLToPath(new URL("images/", import.meta.url))
export const prepareVia = docker("build", "--provenance=false", "-t", VIA_IMAGE, "-f", join(images, "via.Dockerfile"), images)

/** Where it listens, and where the servers are. It finds out itself what a proxy speaks. */
export const viaArguments = (port: number, servers: string) =>
  ["--bind-address", `0.0.0.0:${port}`, "--backend-address", servers, "--backend-version", pin.java]

/** Waits until it takes connections. */
export const untilReady = (via: string) =>
  docker("logs", via).pipe(
    Effect.map((log) => log.includes("Binding proxy server to")),
    Effect.repeat({ until: (it) => it, schedule: Schedule.spaced("200 millis") }),
    Effect.timeoutOrElse({
      duration: "1 minute",
      orElse: () => docker("logs", via).pipe(Effect.flatMap((output) => Effect.fail(new DockerError({ command: "ViaProxy does not start", output }))))
    })
  )

/** For the servers in the container of the clients. Its memory and processor time belong to nobody who is compared. */
export const translator = Effect.fn("translator")(function*(network: string, processors: number) {
  const via = yield* container("via", ["--network", network, "--ip", VIA, "--memory", "4g", "--memory-swap", "4g", "--cpus", `${processors}`],
    VIA_IMAGE, viaArguments(25565, `${CLIENTS}:25565`))
  yield* docker("start", via)
  yield* untilReady(via)
  return via
})

/** The proxies change the file, and not all run as root */
const written = (change: (config: string) => string) =>
  Effect.runSync(Effect.cached(Effect.promise(async () => {
    const file = join(await mkdtemp(join(tmpdir(), "geybench-")), "config.yml")
    await Bun.write(file, change(await Bun.file(new URL("config.yml", import.meta.url)).text()))
    await chmod(file, 0o666)
    return file
  })))
const [direct, through] = [written((it) => it), written((it) => it.replace(`address: ${CLIENTS}`, `address: ${VIA}`))]

/** The same config for all, only the address of the servers differs for those who don't speak their version */
export const configFor = (needsVia: boolean) => needsVia ? through : direct
