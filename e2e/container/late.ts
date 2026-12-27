#!/usr/bin/env bun
// How late the players answer the Java servers around every stop (run.sh with LATE and STALL): late.ts <run>...
//   before    the longest that a question was open in the 5 s before the stop. A question is due every half second
//   longest   the same from the stop until the next one, over all players, and of the player in the middle
//   above 15  the most players at a time whose oldest question was open for more than 15 s. A vanilla server would have sent them away
//   again     seconds after the end of the stop until nobody's question is open for more than a second, for three seconds in a row
import { readFileSync } from "fs";
for (const run of process.argv.slice(2)) {
  const stops = readFileSync(`${run}/stalls.txt`, "utf8").trim().split("\n").map(line => line.split(" ").map(Number)), day = new Date(stops[0][0]).toISOString().slice(0, 11);
  const late = readFileSync(`${run}/clients.txt`, "utf8").split("\n").map(line => line.match(/^late: ([\d:]{8}) (\d+) (\d+) (\d+) (\d+) (\d+)$/)).filter(it => it != null)
    .map(it => ({ time: Date.parse(`${day}${it[1]}Z`), players: +it[2], middle: +it[3], longest: +it[4], slow: +it[5], above: +it[6] }));
  const all = Math.max(...late.map(it => it.players)), end = late.findLast(it => it.players === all)?.time ?? 0;
  console.log(`${run}   ${all} players\n   seconds | before | longest, in the middle | above 1 s, above 15 s | players | again`);
  for (const [index, [start, seconds]] of stops.entries()) {
    const next = Math.min(stops[index + 1]?.[0] ?? Infinity, late.at(-1)!.time + 1), then = late.filter(it => it.time > start && it.time < next), done = start + seconds * 1000;
    if (!then.length || start > end && then[0].players < all * 0.6) continue;
    const most = (key: "middle" | "longest" | "slow" | "above") => Math.max(...then.map(it => it[key])), after = then.filter(it => it.time > done);
    const well = after.find((_, i) => after.length > i + 2 && after.slice(i, i + 3).every(it => it.longest < 1000));
    const before = late.filter(it => it.time <= start && it.time > start - 5000);
    console.log(`   ${String(seconds).padStart(7)} | ${String(Math.max(...before.map(it => it.longest))).padStart(6)} | ${String(most("longest")).padStart(7)} ${String(most("middle")).padStart(7)} ms    | ${String(most("slow")).padStart(5)} ${String(most("above")).padStart(9)}       | ${String(Math.min(...then.map(it => it.players))).padStart(7)} | ${well ? `${((well.time - done) / 1000).toFixed(0)} s` : "not before the next stop"}`);
  }
}
