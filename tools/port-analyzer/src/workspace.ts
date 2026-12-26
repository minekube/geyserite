/**
 * What the commands read from this repository: its Rust sources, its pins and the notes in `data/`
 */

import { join } from "path";
import { Console, Data, Effect } from "effect";
import { git, listFiles, readTexts } from "./git.js";
import { type Explanation, Explanations } from "./parity/explained.js";
import { DEPENDENCIES, GEYSER } from "./sync/upstreams.js";

export const ROOT = join(import.meta.dir, "../../..");
export const OUTPUT = join(import.meta.dir, "../output");

/** Something the user has to do or to give in another way */
export class UsageError extends Data.TaggedError("UsageError")<{ message: string }> {}

/** Path -> source, from the working tree or from a commit */
export const readRustSources = (commit?: string) =>
  commit
    ? readTexts(ROOT, commit, (path) => path.endsWith(".rs"), ["crates"])
    : Effect.promise(async () => {
        const paths = (await Array.fromAsync(new Bun.Glob("crates/**/*.rs").scan(ROOT))).filter((it) => !it.includes("/target/")).sort();
        return new Map(await Promise.all(paths.map(async (path) => [path, await Bun.file(join(ROOT, path)).text()] as const)));
      });

const EXPLAINED = join(import.meta.dir, "../data/explained.json");
export const readExplanations = Effect.promise(async () => new Explanations((await Bun.file(EXPLAINED).json()) as Explanation[]));
export const writeExplanations = (it: Explanations) => Effect.promise(() => Bun.write(EXPLAINED, `${JSON.stringify(it.all, null, 1)}\n`));

/** The commits of our submodules. The languages are a submodule of Geyser, so its pin has theirs. */
export const readPins = Effect.gen(function* () {
  const own = yield* listFiles(ROOT, "HEAD", ["upstream"]);
  const geyser = own.get(GEYSER.path);
  if (!geyser) return yield* new UsageError({ message: `HEAD has no submodule ${GEYSER.path}` });
  const pins = new Map(DEPENDENCIES.flatMap((it) => (own.has(it.path) ? [[it.name, own.get(it.path)!] as const] : [])));
  const languages = DEPENDENCIES.find((it) => it.name === "languages")!;
  const nested = (yield* listFiles(join(ROOT, GEYSER.path), geyser, [languages.submodule!])).get(languages.submodule!);
  if (nested) pins.set(languages.name, nested);
  return { geyser, pins };
});

/** The Geyser commit that our resources and code go by. The pin only follows when everything is ported. */
const TARGET = join(import.meta.dir, "../data/target.json");

export const writeTarget = (geyser: string) => Effect.promise(async () => void (await Bun.write(TARGET, `${JSON.stringify({ geyser }, null, 1)}\n`)));

export const fetchUpstreams = Effect.forEach([GEYSER, ...DEPENDENCIES], (it) =>
  git(join(ROOT, it.path), "fetch", "--quiet", "--tags", "origin").pipe(
    Effect.catchTag("GitError", ({ message }) => new UsageError({
      message: `Can't fetch ${it.path}: ${message}\nWithout the submodule: git submodule update --init --recursive. Without network: --no-fetch`,
    })),
  ), { concurrency: 4, discard: true });

/** The full id of a commit of Geyser. `newest` is the end of the branch in `.gitmodules`, `target` what our code goes by. */
export const findGeyserCommit = Effect.fn("findGeyserCommit")(function* (name: string) {
  let wanted = name;
  if (name === "target") wanted = ((yield* Effect.promise(() => Bun.file(TARGET).json())) as { geyser: string }).geyser;
  if (name === "newest") wanted = `origin/${yield* git(ROOT, "config", "-f", ".gitmodules", `submodule.${GEYSER.path}.branch`)}`;
  return yield* git(join(ROOT, GEYSER.path), "rev-parse", "--verify", "--quiet", `${wanted}^{commit}`).pipe(
    Effect.mapError(() => new UsageError({ message: `${GEYSER.path} has no commit ${wanted}, fetch it first` })));
});

/** Runs a command. It ends with 1 if the command fails or finds something. */
export function runCommand<E>(command: Effect.Effect<boolean, E>) {
  const program = command.pipe(
    Effect.map((ok) => (ok ? 0 : 1)),
    Effect.catch((error) => Console.error(`${(error as { _tag?: string })._tag ?? "Error"}: ${(error as Error).message}`).pipe(Effect.as(1))),
  );
  void Effect.runPromise(program).then((code) => (process.exitCode = code), (error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
