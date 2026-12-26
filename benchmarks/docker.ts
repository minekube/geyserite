// Containers with the prefix geybench-, which are gone when their scope ends
import { Data, Duration, Effect } from "effect"

export class DockerError extends Data.TaggedError("DockerError")<{ command: string; output: string }> {
  override get message() {
    return `docker ${this.command}: ${this.output}`
  }
}

/** Runs docker and returns what it says on both outputs, so the log of a container is complete. */
export const docker = (...args: ReadonlyArray<string>) =>
  Effect.callback<string, DockerError>((resume) => {
    const process = Bun.spawn(["docker", ...args], { stdout: "pipe", stderr: "pipe", stdin: "ignore" })
    Promise.all([new Response(process.stdout).text(), new Response(process.stderr).text(), process.exited]).then(
      ([out, error, code]) =>
        resume(code === 0 ? Effect.succeed(out + error) : Effect.fail(new DockerError({ command: args.join(" "), output: (error || out).trim() }))),
      (cause) => resume(Effect.fail(new DockerError({ command: args.join(" "), output: String(cause) })))
    )
    return Effect.sync(() => process.kill())
  })

/** Containers have fixed addresses, as Java remembers for a while that a name was unknown */
export const PROXY = "10.253.77.2"
export const CLIENTS = "10.253.77.3"
const SUBNET = "10.253.77.0/24"

/**
 * With a way to the internet, as Geyser asks Microsoft for the public keys of logins and lets nobody in without them,
 * even if it doesn't check the logins.
 */
export const network = Effect.acquireRelease(
  docker("network", "create", "--subnet", SUBNET, "geybench").pipe(Effect.as("geybench")),
  () => Effect.ignore(docker("network", "rm", "geybench"))
)

/** The skins of the simulated players are invented, so nobody outside is asked for them */
export const NO_SKINS = ["--add-host", "textures.minecraft.net:127.0.0.1"]

export const container = (name: string, options: ReadonlyArray<string>, image: string, args: ReadonlyArray<string>) =>
  Effect.acquireRelease(
    docker("create", "--name", `geybench-${name}`, ...options, image, ...args).pipe(Effect.as(`geybench-${name}`)),
    (id) => Effect.ignore(docker("rm", "-f", "-v", id))
  )

export const inspect = Effect.fn("inspect")(function*(name: string) {
  const [found] = JSON.parse(yield* docker("inspect", name))
  return found
})

export const hasEnded = (name: string) => inspect(name).pipe(Effect.map(({ State }) => State.Status === "exited"))

/** Waits for the end of a container, or stops it after a while. */
export const ended = (name: string, patience: Duration.Input) =>
  docker("wait", name).pipe(
    Effect.timeoutOrElse({ duration: patience, orElse: () => docker("stop", "-t", "1", name) }),
    Effect.asVoid
  )
