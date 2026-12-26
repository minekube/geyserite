/**
 * What the commands read from this repository: its Rust sources, its pins and the notes in `data/`
 */

import { join } from "path";
import { Console, Data, Effect, Schema } from "effect";
import { git, listFiles, readTexts } from "./git.js";
import { readData, writeData } from "./data.js";
import { ExplanationSchema, Explanations } from "./parity/explained.js";
import { DEPENDENCIES, GEYSER } from "./sync/upstreams.js";

export const ROOT = join(import.meta.dir, "../../..");
export const OUTPUT = join(import.meta.dir, "../output");

/** Something the user has to do or to give in another way */
export class UsageError extends Data.TaggedError("UsageError")<{ message: string }> {}

/** Path -> text of what `glob` finds in our crates, from the working tree or from a commit */
const readCrates = (glob: string, commit?: string) => {
  const files = new Bun.Glob(glob);
  return commit
    ? readTexts(ROOT, commit, (path) => files.match(path), ["crates"])
    : Effect.promise(async () => {
        const paths = (await Array.fromAsync(files.scan(ROOT))).filter((it) => !it.includes("/target/")).sort();
        return new Map(await Promise.all(paths.map(async (path) => [path, await Bun.file(join(ROOT, path)).text()] as const)));
      });
};

export const readRustSources = (commit?: string) => readCrates("crates/**/*.rs", commit);

/** The bytes of packets that the libraries of Java wrote, from tools/java-wire-vectors */
export const readWireBytes = Effect.fn("readWireBytes")(function* (commit?: string) {
  const [java, bedrock] = yield* Effect.all([
    readCrates("crates/geyserite-protocol-java/tests/data/java_[0-9]*.txt", commit), readCrates("crates/bedrock-protocol-rs/tests/fixtures/cloudburst.tsv", commit),
  ], { concurrency: 2 });
  return { java: [...java.values()].join("\n"), bedrock: [...bedrock.values()].join("\n") };
});

export const readExplanations = Effect.map(readData("explained.json", Schema.mutable(Schema.Array(ExplanationSchema))), (it) => new Explanations(it));
export const writeExplanations = (it: Explanations) => writeData("explained.json", it.all);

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
const TARGET = "target.json";
const Target = Schema.Struct({ geyser: Schema.String.check(Schema.isPattern(/^[0-9a-f]{40}$/)) });

export const writeTarget = (geyser: string) => writeData(TARGET, { geyser });

/** Without a submodule, git would answer for the repository around it */
export const checkUpstreams = Effect.gen(function* () {
  for (const { path } of [GEYSER, ...DEPENDENCIES]) {
    const isThere = yield* git(join(ROOT, path), "rev-parse", "--show-prefix").pipe(Effect.map((it) => it === ""), Effect.orElseSucceed(() => false));
    if (!isThere) return yield* new UsageError({ message: `The submodule ${path} isn't there: git submodule update --init --recursive ${path.startsWith(`${GEYSER.path}/`) ? GEYSER.path : path}` });
  }
});

export const fetchUpstreams = Effect.forEach([GEYSER, ...DEPENDENCIES], (it) =>
  git(join(ROOT, it.path), "fetch", "--quiet", "--tags", "origin").pipe(
    Effect.catchTag("GitError", ({ message }) => new UsageError({
      message: `Can't fetch ${it.path}: ${message}\nWithout the submodule: git submodule update --init --recursive. Without network: --no-fetch`,
    })),
  ), { concurrency: 4, discard: true });

/** The full id of a commit of Geyser. `newest` is the end of the branch in `.gitmodules`, `target` what our code goes by. */
export const findGeyserCommit = Effect.fn("findGeyserCommit")(function* (name: string) {
  let wanted = name;
  if (name === "target") wanted = (yield* readData(TARGET, Target)).geyser;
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
