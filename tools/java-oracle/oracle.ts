#!/usr/bin/env bun
/**
 * Asks the classes of the Java Geyser, and compares what they say with our code. See README.md.
 */

import { existsSync, mkdirSync, readdirSync } from "fs";
import { join } from "path";
import { parseArgs } from "util";
import { Console, Data, Effect } from "effect";
import geyser from "./geyser.json";

const USAGE = `Usage: bun run oracle [topic...] [options]

Topics: ${["texts", "items", "blocks", "slots", "entities", "effects", "packets", "client", "world", "mixed", "stories", "bedrock-codec", "java-codec", "links"].join(", ")}

  --many <n>    Ask n times as many random questions (default 1)
  --seed <n>    Ask other random questions (default 0)
  --store       Keep the answers in the repository, for the tests without Java
  --java-only   Do not compare, only write the answers to target/oracle/answers
  --jar <file>  A Geyser-Standalone.jar of the same commit, instead of downloading it`;

const { values: options, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    many: { type: "string", default: "1" }, seed: { type: "string", default: "0" }, store: { type: "boolean", default: false },
    "java-only": { type: "boolean", default: false }, jar: { type: "string" }, help: { type: "boolean", short: "h", default: false },
  },
});

const ROOT = join(import.meta.dir, "../..");
const WORK = join(ROOT, "target/oracle");
const ANSWERS = join(WORK, "answers");
const CLASSES = join(WORK, "classes");
const AGENT = join(WORK, "covered.jar");
const JAR = join(WORK, "geyser.jar");
const COVERAGE = join(ROOT, "tools/port-analyzer/data/oracle.json");
const CORE = join(ROOT, "crates/geyserite-core/tests/oracle");
const BEDROCK = join(ROOT, "crates/bedrock-protocol-rs/tests/fixtures/cloudburst.tsv");
const TYPE_MAPS = join(ROOT, "crates/bedrock-protocol-rs/tests/fixtures/type_maps.tsv");
const JAVA = join(ROOT, `crates/geyserite-protocol-java/tests/data/java_${geyser.java}.txt`);
/** How many random values of each packet are stored */
const STORED_PER_PACKET = 3;
const LINKS = join(ROOT, "crates/geyserite-protocol-java/tests/data/java_links.txt");

class OracleError extends Data.TaggedError("OracleError")<{ message: string }> {}

const attempt = <A>(what: string, action: () => Promise<A>) =>
  Effect.tryPromise({ try: action, catch: (error) => new OracleError({ message: `${what}: ${error}` }) });

/** Runs a program. What it prints goes to a file, whose end is shown if it fails. */
const run = (name: string, command: string[], cwd: string, env: Record<string, string> = {}) =>
  attempt(name, async () => {
    mkdirSync(cwd, { recursive: true });
    const log = join(WORK, `${name}.log`);
    const child = Bun.spawn(command, { cwd, env: { ...process.env, ...env }, stdout: Bun.file(log), stderr: "pipe" });
    const [errors, code] = await Promise.all([new Response(child.stderr).text(), child.exited]);
    await Bun.write(`${log}.errors`, errors);
    return { code, output: await Bun.file(log).text(), errors };
  });

const mustRun = (...parameters: Parameters<typeof run>) =>
  run(...parameters).pipe(Effect.flatMap((it) =>
    it.code === 0 ? Effect.succeed(it) : Effect.fail(new OracleError({ message: `${parameters[0]} ended with ${it.code}\n${(it.output + it.errors).slice(-3000)}` }))));

/** The build of Geyser that was made from our target. Its classes are the ones that players use. */
const findJar = Effect.gen(function* () {
  const isRight = (file: string) => attempt(file, async () =>
    existsSync(file) && new Bun.CryptoHasher("sha256").update(await Bun.file(file).arrayBuffer()).digest("hex") === geyser.sha256);
  if (options.jar) yield* attempt("copy", async () => Bun.write(JAR, Bun.file(options.jar!)));
  if (yield* isRight(JAR)) return;
  if (options.jar) return yield* Effect.fail(new OracleError({ message: `${options.jar} is not the build of geyser.json` }));
  yield* Console.log(`Downloading Geyser ${geyser.commit.slice(0, 7)}`);
  yield* attempt("download", async () => {
    const response = await fetch(geyser.url);
    if (!response.ok) throw new Error(`${response.status}`);
    await Bun.write(JAR, response);
  });
  if (!(yield* isRight(JAR))) return yield* Effect.fail(new OracleError({ message: "the download has another checksum than geyser.json" }));
});

const compile = Effect.gen(function* () {
  const vectors = join(ROOT, "tools/java-wire-vectors");
  const sources = [...readdirSync(import.meta.dir).filter((it) => it.endsWith(".java")).map((it) => join(import.meta.dir, it)),
    join(vectors, "Vectors.java"), join(vectors, "BedrockVectors.java"), join(vectors, "TypeMaps.java")];
  yield* mustRun("javac", ["javac", "-nowarn", "-cp", JAR, "-d", CLASSES, ...sources], WORK);
  const manifest = join(WORK, "manifest");
  yield* attempt("manifest", () => Bun.write(manifest, "Premain-Class: Covered\n"));
  yield* mustRun("jar", ["jar", "--create", "--file", AGENT, "--manifest", manifest], WORK);
});

const java = (name: string, main: string, ...parameters: string[]) =>
  mustRun(`java-${name}`, ["java", ...(main === "Oracle" ? [`-javaagent:${AGENT}`] : []), "-Xmx2g", "--enable-native-access=ALL-UNNAMED", "--enable-final-field-mutation=ALL-UNNAMED",
    // For its random numbers
    "--add-opens=java.base/java.lang=ALL-UNNAMED",
    `-Dmany=${options.many}`, `-Dseed=${options.seed}`, "-cp", `${CLASSES}:${JAR}`, main, ...parameters], join(WORK, "run", name));

const cargo = (crate: string, test: string[], env: Record<string, string>) =>
  run(`rust-${crate}-${test.at(-1)}`, ["nice", "-n", "19", "cargo", "test", "-p", crate, ...test], ROOT, env);

interface Topic { ask: Effect.Effect<unknown, OracleError>; store: Effect.Effect<unknown, OracleError>; compare: ReturnType<typeof cargo> }

const NEWEST = String(geyser.bedrock.at(-1));

/** The repository only gets the answers for the newest version. The others are as large again, and rarely differ. */
const newest = () => {
  let version = NEWEST;
  return (line: string) => {
    const [first, second] = line.split("\t", 2);
    if (first === "scene") version = second!;
    return /^\d+$/.test(first!) ? first === NEWEST : version === NEWEST;
  };
};

/** Questions for the translators of the core, one file each */
const core = (name: string): Topic => ({
  ask: java(name, "Oracle", JAR, ANSWERS, name),
  store: attempt("store", async () => {
    for (const file of ["registries", name]) {
      const answers = (await Bun.file(join(ANSWERS, `${file}.tsv`)).text()).split("\n").filter(newest()).join("\n");
      await Bun.write(join(CORE, `${file}.tsv.gz`), Bun.gzipSync(answers, { level: 9 }));
    }
    await Bun.write(join(CORE, "geyser-commit"), `${geyser.commit}\n`);
  }),
  compare: cargo("geyserite-core", ["--lib", `oracle::${name}`], { ORACLE_ANSWERS: ANSWERS, ORACLE_REPORT: WORK }),
});

/** Packets of every version, which our codecs read and write again */
const codec = (name: string, fixture: string, ask: (file: string, count: number) => Effect.Effect<unknown, OracleError>, crate: string, test: string[], environment: Record<string, string>, variable: string): Topic => {
  const file = join(ANSWERS, `${name}.txt`);
  return {
    ask: ask(file, 40 * Number(options.many)),
    store: ask(fixture, STORED_PER_PACKET),
    compare: cargo(crate, test, { ...environment, [variable]: file }),
  };
};

const bedrock = codec("bedrock-codec", BEDROCK, (file, count) => java("bedrock-codec", "BedrockVectors", JAR, file, String(count), geyser.bedrock.join(",")),
  "bedrock-protocol-rs", ["--test", "cloudburst", "--test", "type_maps"], { CLOUDBURST_TYPE_MAPS: join(ANSWERS, "type-maps.tsv") }, "CLOUDBURST_VECTORS");

/** The ids of sounds, particles, entity data and so on in every version */
const typeMaps = (file: string) => java("type-maps", "TypeMaps", file, geyser.bedrock.join(","));

/** Which texts `java.net.URI` accepts: the chosen ones, and if there is a count, every character and that many random texts */
const links = (file: string, count: number) => java("links", "Links", file, String(count));

const TOPICS: Record<string, Topic> = {
  texts: core("texts"),
  items: core("items"),
  blocks: core("blocks"),
  slots: core("slots"),
  entities: core("entities"),
  effects: core("effects"),
  packets: core("packets"),
  client: core("client"),
  world: core("world"),
  mixed: core("mixed"),
  stories: core("stories"),
  "bedrock-codec": {
    ask: Effect.all([bedrock.ask, typeMaps(join(ANSWERS, "type-maps.tsv"))]),
    store: Effect.all([bedrock.store, typeMaps(TYPE_MAPS)]),
    compare: bedrock.compare,
  },
  "java-codec": codec("java-codec", JAVA, (file, count) => java("java-codec", "Vectors", JAR, file, String(count)),
    "geyserite-protocol-java", ["--lib", "java_vectors"], {}, "JAVA_VECTORS"),
  links: {
    ask: links(join(ANSWERS, "links.txt"), 500_000 * Number(options.many)),
    store: links(LINKS, 0),
    compare: cargo("geyserite-protocol-java", ["--lib", "link::"], { JAVA_LINKS: join(ANSWERS, "links.txt") }),
  },
};

/**
 * The classes whose methods ran in Java while it answered, in the format of `coverage.json` of the port analyzer.
 * A class counts as `partly` if one of its methods did not run, if a topic that it is part of differs, or if `known.tsv` names it.
 */
const writeCoverage = (equal: Map<string, boolean>) => attempt("coverage", async () => {
  const classes: Record<string, { ran: number; all: number; equal: boolean }> = {};
  const known = (await Bun.file(join(CORE, "known.tsv")).text()).split("\n").filter((line) => line && !line.startsWith("#"));
  const differing = new Set(known.map((line) => line.split("\t")[2]!));
  for (const [topic, isEqual] of equal) {
    const file = Bun.file(join(ANSWERS, `${topic}.covered`));
    if (!(await file.exists())) continue;
    for (const line of (await file.text()).split("\n").filter(Boolean)) {
      const [name, ran, all] = line.split("\t") as [string, string, string];
      const before = classes[name] ?? { ran: 0, all: 0, equal: !differing.has(name.split("/").at(-1)!.replace(".java", "")) };
      // Nobody knows if two topics ran the same methods, so the better one counts
      classes[name] = { ran: Math.max(before.ran, Number(ran)), all: Number(all), equal: before.equal && isEqual };
    }
  }
  const lines = Object.entries(classes).sort(([a], [b]) => (a < b ? -1 : 1))
    .map(([name, it]) => `  ${JSON.stringify(name)}: ["compared${it.ran === it.all && it.equal ? "" : ", partly"}"]`);
  await Bun.write(COVERAGE, `{\n${lines.join(",\n")}\n}\n`);
  return lines.length;
});

const main = Effect.gen(function* () {
  const unknown = positionals.filter((it) => !TOPICS[it]);
  if (unknown.length > 0) return yield* Effect.fail(new OracleError({ message: `There is no topic ${unknown.join(", ")}\n\n${USAGE}` }));
  const names = positionals.length > 0 ? positionals : Object.keys(TOPICS);
  mkdirSync(ANSWERS, { recursive: true });
  yield* findJar;
  yield* compile;
  yield* Effect.all(names.map((it) => TOPICS[it]!.ask), { concurrency: 2 });
  if (options.store) yield* Effect.all(names.map((it) => TOPICS[it]!.store), { concurrency: 2 });
  yield* Console.log(`Java ${geyser.commit.slice(0, 7)} has answered: ${names.join(", ")}`);
  if (options["java-only"]) return true;
  const equal = new Map<string, boolean>();
  for (const name of names) {
    // One after the other, as they share the build
    const { code, output, errors } = yield* TOPICS[name]!.compare;
    equal.set(name, code === 0);
    if (code === 0) {
      const report = Bun.file(join(WORK, `${name}.txt`));
      const summary = yield* attempt("report", async () => ((await report.exists()) ? (await report.text()).split("\n")[0]! : name));
      yield* Console.log(`${summary}: the same`);
      continue;
    }
    const start = output.indexOf("panicked at");
    yield* Console.log(`${name}: differs\n${(start < 0 ? errors.slice(-3000) : output.slice(start, start + 6000))}`);
  }
  // Only all of them together say what is covered
  if (positionals.length === 0) yield* Console.log(`${yield* writeCoverage(equal)} Java classes are in tools/port-analyzer/data/oracle.json`);
  return [...equal.values()].every(Boolean);
});

if (options.help) console.log(USAGE);
else process.exitCode = await Effect.runPromise(main.pipe(
  Effect.map((equal) => (equal ? 0 : 1)),
  Effect.catch((error) => Console.error(error.message).pipe(Effect.as(2))),
));
