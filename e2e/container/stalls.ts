#!/usr/bin/env bun
// What every stop of the server costs (run.sh with STALL): stalls.ts <run>...   MB = 1000 kB
//   held      memory without files, in the 2 s before the stop, and the highest from its start until 8 s after it
//   sockets   buffers of the kernel, the same way
//   together  the highest of held + sockets + the rest of the kernel's part (page tables, stacks, open files; calculated).
//             A machine that counts all of it compares this with the limit: 64m are 67.1 MB. If the kernel of this one does, held has it all
//   players   the fewest that the server has until the next stop
//   normal    seconds after the end of the stop until, for three lines of stats.txt in a row (about a second each), the longest tick is
//             below 50 ms AND the server answers /stats within 100 ms. The tick alone isn't enough: most versions only say how long it
//             works and not how late it is, and a server that is stuck looks well then
// Passed if nobody left, everything is back to normal within 10 s after every stop, and the server never got stuck or was killed
import { existsSync, readFileSync } from "fs";
const MB = 1.024 / 1000;
const table = (file: string, fractions = false) => { const lines = readFileSync(file, "utf8").trim().split("\n").map(it => it.trim().split(/\s+/)), names = lines[0];
  return lines.slice(1).filter(it => it.length === names.length && it.every(value => (fractions ? /^[\d.]+$/ : /^\d+$/).test(value))).map(it => Object.fromEntries(names.map((name, i) => [name, +it[i]]))); };
const most = (list: number[]) => list.reduce((a, b) => Math.max(a, b), 0), show = (value: number) => value.toFixed(1).padStart(6);
for (const run of process.argv.slice(2)) {
  if (!existsSync(`${run}/stalls.txt`)) { console.log(`${run}: no stops`); continue; }
  const fine = table(`${run}/fine.txt`), files = table(`${run}/files.txt`), stats = table(`${run}/stats.txt`, true);
  // Where the kernel counts its own part (memory.txt), sockets and page tables are in held already
  const counted = table(`${run}/memory.txt`).some(it => it.kernel > 0), rest = counted ? 0 : most(files.map(it => it.kernel_calc - it.buffers)) * MB;
  // The kernel shows a little less than nothing in reserve as 4 GB
  for (const it of fine) for (const name of ["sock_tcp_read", "sock_tcp_write", "sock_udp_read", "sock_reserved"]) if (it[name] > 2e6) it[name] = 0;
  const held = (it: any) => (it.current - it.file) * MB, sockets = (it: any) => (it.sock_tcp_read + it.sock_tcp_write + it.sock_udp_read + it.sock_reserved) * MB;
  const all = (it: any) => held(it) + (counted ? 0 : sockets(it));
  const stops = readFileSync(`${run}/stalls.txt`, "utf8").trim().split("\n").map(line => line.split(" ").map(Number));
  console.log(`${run}   ${counted ? "held has the kernel's part in it" : `the rest of the kernel's part ${rest.toFixed(1)}`}\n   seconds | held before, highest | sockets before, highest | together | anon then, sockets then | players | normal`);
  let worst = 0, left = 0, slow = 0, fewest = Infinity;
  const players = most(stats.map(it => it.sessions)), line = readFileSync(`${run}/clients.txt`, "utf8").split("\n").findLast(it => +it.trim().split(/\s+/)[1] === players);
  // The clients write a line with the number of players when they are done with it. Without one the run was ended before
  const day = new Date(stats[0].time * 1000).toISOString().slice(0, 11), last = line ? Date.parse(`${day}${line.trim().split(" ")[0]}Z`) : most(stats.map(it => it.time * 1000));
  for (const [index, [start, seconds]] of stops.entries()) {
    if (start > last) { left++; continue; } // The players have left
    const before = fine.filter(it => it.time_ms >= start - 2000 && it.time_ms < start), after = fine.filter(it => it.time_ms >= start && it.time_ms < start + seconds * 1000 + 8000);
    if (!before.length || !after.length) { console.log(`   ${seconds}: nothing measured`); continue; }
    const top = after.reduce((a, b) => all(a) > all(b) ? a : b), together = all(top) + rest; worst = Math.max(worst, together);
    // A line of stats.txt has the longest tick since the line before it, so the first one after the stop still has the stop in it
    const end = start + seconds * 1000, next = Math.min(stops[index + 1]?.[0] ?? Infinity, last), then = stats.filter(it => it.time * 1000 > end + 1000 && it.time * 1000 <= next);
    const here = then.reduce((a, it) => Math.min(a, it.sessions), players), well = (it: any) => !it || (it.tick_max < 50 && it.answer_ms < 100), back = then.find((it, i) => well(it) && well(then[i + 1]) && well(then[i + 2]) && then.length > i + 2); fewest = Math.min(fewest, here);
    const wait = back ? (back.time * 1000 - end) / 1000 : Infinity; if (!(wait <= 10)) slow++;
    console.log(`   ${String(seconds).padStart(7)} | ${show(most(before.map(held)))} ${show(most(after.map(held)))} | ${show(most(before.map(sockets)))} ${show(most(after.map(sockets)))} | ${show(together)} | ${show(top.anon * MB)} ${show(sockets(top))} | ${String(here).padStart(7)} | ${wait < Infinity ? wait.toFixed(0) + " s" : "not before the next stop"}`);
  }
  console.log(`   ${stops.length - left} stops with ${players} players, the worst together ${worst.toFixed(1)}`);
  const broken = /FAILED|OOMKilled true|its own files again/.test(readFileSync(`${run}/about.txt`, "utf8"));
  console.log(`   ${!broken && !slow && fewest === players ? "PASSED" : "NOT PASSED"}: ${players - fewest} players lost, not back to normal within 10 s after ${slow} stops${broken ? ", stuck or killed" : ""}${worst > 67.1 ? ", above 64m with sockets" : ""}`);
}
