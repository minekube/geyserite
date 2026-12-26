#!/usr/bin/env bun
// What the server needed in each step of the clients, from memory.txt and files.txt of a run. All in MB (1000 kB = 1 MB, as in the budget).
import { existsSync, readFileSync } from "fs";
const out = process.argv[2];
const table = (name: string) => {
  const lines = readFileSync(`${out}/${name}`, "utf8").trim().split("\n").map(line => line.trim().split(/\s+/));
  const head = lines.findIndex(line => line[0] === "time");
  return lines.slice(head + 1).filter(line => /^\d+$/.test(line[0]) && line.length === lines[head].length)
    .map(line => Object.fromEntries(lines[head].map((name, index) => [name, Number(line[index])])));
};
const memory = table("memory.txt").filter(row => row.current > 0)
  // What the limit has to carry apart from files that can be read again. It is more than anon: with huge pages of 16 kB, what the
  // allocator gives back in pieces of 4 kB is no longer in anon, but stays charged until all four are free. hidden is that part.
  .map(row => ({ ...row, held: row.current - row.file, hidden: row.current - row.file - row.anon - row.kernel - row.sock }) as Record<string, number>), files = table("files.txt");
// What the server says about itself. Runs before 26 Dec, 02:20 don't have it
const stats = existsSync(`${out}/stats.txt`) ? table("stats.txt") : [];
// The clients write the time in UTC at the end of each step
const day = Math.floor(memory[0].time / 86400) * 86400;
const steps = readFileSync(`${out}/clients.txt`, "utf8").split("\n").map(line => line.match(/^(\d\d):(\d\d):(\d\d)\s+(\d+) /)).filter(Boolean)
  .map(found => { const time = day + +found![1] * 3600 + +found![2] * 60 + +found![3]; return { time: time < memory[0].time ? time + 86400 : time, players: found![4] }; });
const last = memory.at(-1)!;
if (!steps.length || steps.at(-1)!.time < last.time - 3) steps.push({ time: last.time, players: "end" });
const mb = (kb: number) => (kb * 1.024 / 1000).toFixed(1).padStart(9);
const columns = ["held", "anon", "hidden", "file", "mapped", "kernel", "sock", "current"];
console.log(["players", ...columns, "| held max", "anon max", "peak", "refault/s", "major/s", "at_limit", "oom_kill", "cpu", "| pagetab", "threads", "sockets", "buffers", "k. calc", "| store", "cached", "disk/s", "| alloc", "ms tick", "longest", "waiting"].map(name => name.padStart(9)).join(""));
// Allocated at the end of the step, then the average tick, the longest one and the most packets for clients since the step before.
// "-" if the server didn't answer
const told = (rows: Record<string, number>[]) => (rows.length
  ? [rows.at(-1)!.allocated.toFixed(1), (rows.reduce((sum, row) => sum + row.tick_avg, 0) / rows.length).toFixed(1),
    Math.max(...rows.map(row => row.tick_max)).toFixed(0), String(Math.max(...rows.map(row => row.to_clients)))]
  : ["-", "-", "-", "-"]).map(value => value.padStart(9)).join("");
let from = memory[0], read = 0, before = memory[0].time;
for (const step of steps) {
  const rows = memory.filter(row => row.time > from.time && row.time <= step.time);
  if (!rows.length) continue;
  // The middle of the last ten seconds, and the highest value since the step before
  const middle = (name: string) => rows.slice(-10).map(row => row[name]).sort((a, b) => a - b)[Math.floor(Math.min(10, rows.length) / 2)];
  const now = rows.at(-1)!, file = files.filter(row => row.time <= step.time).at(-1);
  const cpu = (now.cpu_ms - from.cpu_ms) / 10 / (now.time - from.time);
  console.log(step.players.padStart(9) + columns.map(name => mb(middle(name))).join("") + mb(Math.max(...rows.map(row => row.held))) + mb(Math.max(...rows.map(row => row.anon))) + mb(now.peak)
    + [...["refaults", "major_faults"].map(name => Math.round((now[name] - from[name]) / (now.time - from.time))), now.at_limit - from.at_limit, now.oom_kill, `${cpu.toFixed(0)}%`].map(value => String(value).padStart(9)).join("")
    + mb(file?.pagetables ?? 0) + String(file?.threads ?? "-").padStart(9) + String(file?.sockets ?? "-").padStart(9) + mb(file?.buffers ?? 0) + mb(file?.kernel_calc ?? 0)
    + mb(file?.store ?? 0) + mb(file?.store_cached ?? 0) + mb(((file?.disk_read ?? 0) - read) / Math.max(1, (file?.time ?? 0) - before))
    + told(stats.filter(row => row.time > from.time && row.time <= step.time)));
  if (file) { read = file.disk_read ?? 0; before = file.time; }
  from = now;
}
