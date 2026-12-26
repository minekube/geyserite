/**
 * What is known about the port of each Java class, in four steps: it has one, its text was compared, it was
 * compared by running, and somebody has played with it
 */

import { basename } from "path";
import { NOT_PORTED } from "../config.js";
import type { Coverage } from "../parity/coverage.js";
import type { compareMembers } from "../parity/run.js";
import { describe } from "../parity/unread.js";

/** `unknown`: nobody has written down whether it was tested */
export type Share = "whole" | "partly" | "no" | "unknown";

export interface ClassReport {
  name: string;
  path: string;
  area: string;
  rust: string[];
  /** Why it needs no port */
  notNeeded: string | null;
  /** Differences in the text that nobody has read yet */
  unread: string[];
  gaps: string[];
  /** Against Java Geyser: its classes with the same input, or the same scene through both */
  run: Share;
  runBy: string[];
  live: Share;
  liveBy: string[];
}

/** Names that say what the packages are for. The first that fits counts. */
const AREAS: [RegExp, string][] = [
  [/^api\/|\/geyser\/api\//, "API"],
  [/\/translator\/protocol\/bedrock\//, "Packets from the player"],
  [/\/translator\/protocol\/java\//, "Packets from the Java server"],
  [/\/translator\/inventory\/|\/geyser\/inventory\//, "Inventories"],
  [/\/geyser\/(?:item|translator\/item)\//, "Items"],
  [/\/geyser\/(?:level|translator\/(?:level|collision|sound|protocol)|biome|erosion)\//, "World, blocks and sounds"],
  [/\/geyser\/(?:entity|translator\/entity)\//, "Entities"],
  [/\/geyser\/(?:network|ping)\/|\/floodgate\//, "Network and login"],
  [/\/geyser\/(?:registry|pack)\//, "Registries and packs"],
  [/\/geyser\/(?:session|scoreboard|skin|text|translator\/text)\//, "Session, texts and skins"],
  [/\/geyser\/(?:command|configuration|dump|event|extension|input)\/|^bootstrap\//, "Commands, settings and extensions"],
];

export const areaName = (path: string) => AREAS.find(([pattern]) => pattern.test(path))?.[1] ?? "Everything else";

const shareOf = (levels: string[], isListed: boolean): Share =>
  levels.length === 0 ? (isListed ? "no" : "unknown") : levels.some((it) => !it.endsWith(", partly")) ? "whole" : "partly";

const LIVE: [level: string, name: string][] = [["real client", "in the Bedrock app"], ["live", "our client on Paper"], ["servers", "our client behind a proxy"]];

interface Input {
  javaPaths: Iterable<string>;
  parity: Pick<ReturnType<typeof compareMembers>, "open" | "gaps" | "ported">;
  /** Java path from its package on -> the Rust files */
  ports: Map<string, string[]>;
  evidence: { scenes: Coverage; oracle: Coverage | null };
}

export function describeClasses({ javaPaths, parity, ports, evidence }: Input): ClassReport[] {
  const open = Map.groupBy(parity.open, (it) => it.javaPath);
  const gaps = Map.groupBy(parity.gaps, (it) => it.javaPath);
  return [...javaPaths].sort().map((path) => {
    const isPorted = parity.ported.has(path);
    const scenes = evidence.scenes.levelsOf(path);
    const own = evidence.oracle?.levelsOf(path) ?? [];
    const isListed = evidence.scenes.proofOf(path) !== null;
    const compared = scenes.filter((it) => it.startsWith("compared"));
    const live = scenes.filter((it) => LIVE.some(([level]) => it.startsWith(level)));
    const note = (level: string) => (level.endsWith(", partly") ? " (partly)" : "");
    return {
      name: basename(path, ".java"), path, area: areaName(path),
      rust: ports.get(path.replace(/^.*?src\/main\/java(?:-templates)?\//, "")) ?? [],
      notNeeded: isPorted ? null : (NOT_PORTED.find(({ pattern }) => pattern.test(`/${path}`))?.reason ?? null),
      unread: (open.get(path) ?? []).map((it) => `line ${it.line}, ${describe(it)}`),
      gaps: [...new Set((gaps.get(path) ?? []).map((it) => it.reason))],
      run: shareOf([...compared, ...own], isListed),
      runBy: [...own.map((it) => `the Java class itself${note(it)}`), ...compared.map((it) => `the same scene${note(it)}`)],
      live: shareOf(live, isListed),
      liveBy: live.map((it) => LIVE.find(([level]) => it.startsWith(level))![1] + note(it)),
    };
  });
}

/** A class counts as compared if somebody has read all its differences and none of them is a gap */
export const isRead = (it: ClassReport) => it.rust.length > 0 && it.unread.length + it.gaps.length === 0;

export interface Steps {
  /** Classes that need a port */
  all: number;
  ported: number;
  read: number;
  run: { whole: number; partly: number };
  live: { whole: number; partly: number };
  /** Classes of which nobody has written down whether they were live tested */
  unknown: number;
}

export function countSteps(classes: ClassReport[]): Steps {
  const needed = classes.filter((it) => it.notNeeded === null);
  const count = (fits: (it: ClassReport) => boolean) => needed.filter(fits).length;
  return {
    all: needed.length,
    ported: count((it) => it.rust.length > 0),
    read: count(isRead),
    run: { whole: count((it) => it.run === "whole"), partly: count((it) => it.run === "partly") },
    live: { whole: count((it) => it.live === "whole"), partly: count((it) => it.live === "partly") },
    unknown: count((it) => it.live === "unknown"),
  };
}
