/**
 * Everything `bun run parity` compares, also used by `sync:check`
 */

import { join } from "path";
import { Effect } from "effect";
import { OUT_OF_SCOPE } from "../config.js";
import { readTexts } from "../git.js";
import { GEYSER, type Revision, DEPENDENCIES } from "../sync/upstreams.js";
import { ROOT, UsageError } from "../workspace.js";
import { Comparison, indexRust, type ParityFinding, type PortedMember } from "./compare.js";
import type { Explanation, Explanations } from "./explained.js";
import {
  compareBedrockDispatch, compareBedrockPackets, compareJavaDispatch, compareJavaPackets, type RegistrationFinding,
} from "./registrations.js";

const RUST_CODEC = "crates/geyserite-protocol-java/src/minecraft_codec.rs";
const RUST_BEDROCK_PACKETS = "crates/bedrock-protocol-rs/src/codec/packets.rs";

export const readGeyserSources = (commit: string) =>
  readTexts(join(ROOT, GEYSER.path), commit, (path) => /\/src\/main\/java(?:-templates)?\/.*\.java$/.test(path) && !OUT_OF_SCOPE.some((it) => it.pattern.test(path)));

export const compareRegistrations = Effect.fn("compareRegistrations")(function* (
  java: Map<string, string>, rust: Map<string, string>, revisions: Revision[],
) {
  const read = Effect.fnUntraced(function* (name: string, fits: (path: string) => boolean) {
    const commit = revisions.find((it) => it.name === name)?.commit;
    if (!commit) return yield* new UsageError({ message: `Don't know which commit of ${name} this Geyser needs` });
    return yield* readTexts(join(ROOT, DEPENDENCIES.find((it) => it.name === name)!.path), commit, fits);
  });
  const [codec, bedrock] = yield* Effect.all([
    read("MCProtocolLib", (it) => it.endsWith("/codec/MinecraftCodec.java")), read("Protocol", (it) => /\/codec\/v\d+\/Bedrock_\w+\.java$/.test(it)),
  ], { concurrency: 2 });
  const javaCodec = [...codec.values()][0] ?? "";
  return [
    ...compareJavaPackets(javaCodec, rust.get(RUST_CODEC) ?? ""),
    ...compareJavaDispatch({ java, javaCodec, rust }),
    ...compareBedrockDispatch({ java, rust }),
    ...compareBedrockPackets(bedrock, rust.get(RUST_BEDROCK_PACKETS) ?? ""),
  ] satisfies RegistrationFinding[];
});

export type Gap = ParityFinding & { reason: string };

export interface ParityReport {
  geyser: string;
  registrations: RegistrationFinding[];
  /** Differences without an explanation */
  open: ParityFinding[];
  /** What somebody has confirmed to be missing */
  gaps: Gap[];
  explained: { reason: string; count: number }[];
  /** Explanations that explain nothing any more */
  unused: Explanation[];
  members: PortedMember[];
}

export function compareMembers(java: Map<string, string>, rust: Map<string, string>, explanations: Explanations) {
  const index = indexRust(rust, java.keys());
  const comparison = new Comparison(java, index);
  explanations.checkJava(java);
  const open: ParityFinding[] = [];
  const gaps: Gap[] = [];
  const reasons = new Map<string, number>();
  const members: PortedMember[] = [];
  for (const path of java.keys()) {
    if (!index.ports.has(path.replace(/^.*?src\/main\/java(?:-templates)?\//, ""))) continue;
    const { findings, methods } = comparison.compareClass(path);
    members.push(...methods);
    for (const finding of findings) {
      const { reason, gap } = explanations.find(finding) ?? {};
      if (reason && gap) gaps.push({ ...finding, reason });
      else if (reason) reasons.set(reason, (reasons.get(reason) ?? 0) + 1);
      else open.push(finding);
    }
  }
  const ported = new Set([...java.keys()].filter((path) => index.ports.has(path.replace(/^.*?src\/main\/java(?:-templates)?\//, ""))));
  const explained = [...reasons].map(([reason, count]) => ({ reason, count })).sort((a, b) => b.count - a.count);
  return { open, gaps, explained, members, ported };
}
