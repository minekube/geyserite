#!/usr/bin/env bun
// The time in which the highest number of players is in the game, without the joining:   steady.ts <run>...
// refaults: 4 kB pages of files read again. held = memory.current without files, in MB (1000 kB)
import { readFileSync } from "fs";
const table = (file: string) => { const lines = readFileSync(file, "utf8").trim().split("\n").map(it => it.trim().split(/\s+/)); const head = lines.findIndex(it => it[0] === "time");
  return lines.slice(head + 1).filter(it => /^\d+$/.test(it[0]) && it.length === lines[head].length).map(it => Object.fromEntries(lines[head].map((name, i) => [name, +it[i]]))); };
const at = (list: number[], part: number) => [...list].sort((a, b) => a - b)[Math.min(list.length - 1, Math.floor(list.length * part))];
for (const run of process.argv.slice(2)) {
  const stats = table(`${run}/stats.txt`), most = Math.max(...stats.map(it => it.sessions)), full = stats.filter(it => it.sessions === most);
  const [start, end] = [full[0].time, full.at(-1)!.time], rows = table(`${run}/memory.txt`).filter(it => it.time >= start && it.time <= end && it.current > 0);
  const held = rows.map(it => (it.current - it.file) * 1.024 / 1000), seconds = end - start, first = rows[0], last = rows.at(-1)!;
  const perSecond = rows.slice(1).map((it, i) => it.refaults - rows[i].refaults);
  const gaps = stats.filter(it => it.time > start && it.time < end && it.sessions !== most).length;
  console.log(run.split("/").at(-1), `${most} players for ${seconds} s, samples with fewer in between: ${gaps}, chunks ${Math.min(...full.map(it => it.chunks))}-${Math.max(...full.map(it => it.chunks))}`,
    `\n   held middle ${at(held, .5).toFixed(1)}, highest ${Math.max(...held).toFixed(1)}, least left for files ${((Math.max(...rows.map(it => it.peak)) - Math.max(...rows.map(it => it.current - it.file))) * 1.024 / 1000).toFixed(1)}`,
    `| refaults per s ${((last.refaults - first.refaults) / seconds).toFixed(0)}, most in one ${Math.max(...perSecond)} | major faults ${last.major_faults - first.major_faults} | cpu ${((last.cpu_ms - first.cpu_ms) / seconds / 10).toFixed(0)} %`,
    `| longest tick ${Math.max(...full.map(it => it.tick_max))} ms | waiting middle ${at(full.map(it => it.to_clients), .5)}, most ${Math.max(...full.map(it => it.to_clients))}`);
}
