#!/usr/bin/env bun
/**
 * Writes one page that shows how far the port is. See README.md.
 */

import { join, relative } from "path";
import { parseArgs } from "util";
import { Console, Effect } from "effect";
import { indexRust } from "./src/parity/compare.js";
import { readEvidence } from "./src/parity/coverage.js";
import { compareMembers, compareRegistrations, readGeyserSources } from "./src/parity/run.js";
import { readMeasured } from "./src/report/measured.js";
import { countSteps, describeClasses } from "./src/report/classes.js";
import { percent, renderPage } from "./src/report/page.js";
import { countStates } from "./src/sync/plan.js";
import { readPlan, readRange } from "./src/sync/run.js";
import { readStatus } from "./src/sync/status.js";
import { findRevisions } from "./src/sync/upstreams.js";
import { findGeyserCommit, OUTPUT, readExplanations, ROOT, runCommand } from "./src/workspace.js";

const USAGE = `Usage: bun run report [--no-fetch]

Writes output/report.html: how up to date the port is, its known gaps, and for each Java class whether it is ported,
compared by text, compared by running and live tested. Open it in a browser, it needs no server.

  --no-fetch   Don't look for new commits of the upstreams`;

const { values: options } = parseArgs({ options: { "no-fetch": { type: "boolean", default: false }, help: { type: "boolean", short: "h", default: false } } });
const readHere = (name: string) => Effect.promise(() => Bun.file(join(import.meta.dir, "src/report", name)).text());

const report = Effect.gen(function* () {
  const range = yield* readRange({ to: "newest", fetch: !options["no-fetch"] });
  const code = yield* findGeyserCommit("target");
  const [{ plan, rust }, java, revisions, explanations, evidence, measured, style, script] = yield* Effect.all([
    readPlan(range), readGeyserSources(code), findRevisions(ROOT, code), readExplanations, readEvidence, readMeasured, readHere("page.css"), readHere("page.client.js"),
  ], { concurrency: 8 });
  const [status, registrations] = yield* Effect.all([readStatus(ROOT, plan, code), compareRegistrations(java, rust, revisions)], { concurrency: 2 });
  const parity = compareMembers(java, rust, explanations);
  const classes = describeClasses({ javaPaths: java.keys(), parity, ports: indexRust(rust, java.keys()).ports, evidence });
  const gaps = [
    ...[...Map.groupBy(parity.gaps, (it) => it.reason)].map(([text, [first]]) => ({ place: `${classes.find((it) => it.path === first!.javaPath)!.name}.${first!.member}`, text })),
    ...registrations.map((it) => ({ place: it.subject, text: it.problem })),
  ];
  const created = new Date().toLocaleString("en-GB", { dateStyle: "long", timeStyle: "short", timeZone: "Europe/Berlin" });
  const file = join(OUTPUT, "report.html");
  const page = renderPage({ created, status, files: countStates(plan), classes, gaps, hasOracle: evidence.oracle !== null, measured, style, script });
  yield* Effect.promise(() => Bun.write(file, page));
  const { all, ported, read, run, live } = countSteps(classes);
  yield* Console.log(`Of ${all} classes ${percent(ported, all)} are ported, ${percent(read, all)} compared by text, ${percent(run.whole, all)} by running, ${percent(live.whole, all)} live tested. ${gaps.length} known gaps.
Written to ${relative(process.cwd(), file)}`);
  return true;
});

if (options.help) console.log(USAGE);
else runCommand(report);
