/**
 * The report as one page without a server. Whoever opens it sees in a minute how far the port is.
 */

import { short } from "../sync/plan.js";
import type { Status, UpstreamStatus } from "../sync/status.js";
import { type ClassReport, countSteps, isRead, type Share, type Steps } from "./classes.js";

export interface Measured {
  date: string;
  /** Shares of the mistakes in functions of a Java method that are found, from 0 to 1 */
  compared: number;
  changed: number;
  count: number;
}

export interface ReportInput {
  created: string;
  status: Status;
  /** Files that changed since the pin */
  files: { open: number; done: number };
  classes: ClassReport[];
  gaps: { place: string; text: string }[];
  /** Whether the comparison with the classes of Geyser has left its results */
  hasOracle: boolean;
  measured: Measured | null;
  style: string;
  script: string;
}

const escape = (text: string) => text.replace(/[&<>"]/g, (it) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[it]!);
const number = (it: number) => it.toLocaleString("en-US");
/** Never 100 % while something is left */
export const percent = (part: number, all: number) => (all === 0 ? "-" : `${part < all ? Math.min(99, Math.round((part / all) * 100)) : 100}%`);
const plural = (count: number, one: string, many = `${one}s`) => `${number(count)} ${count === 1 ? one : many}`;

const meter = (all: number, whole: number, partly = 0) => {
  const part = (count: number, name: string) => (count > 0 ? `<i class="${name}" style="width:${(count / all) * 100}%"></i>` : "");
  const title = partly > 0 ? `${whole} whole, ${partly} partly, of ${all}` : `${whole} of ${all}`;
  return `<div class="meter" role="img" aria-label="${title}" title="${title}">${part(whole, "whole")}${part(partly, "partly")}</div>`;
};

function steps(classes: ClassReport[], hasOracle: boolean): string {
  const it = countSteps(classes);
  const notNeeded = classes.length - it.all;
  const unread = classes.reduce((sum, { unread }) => sum + unread.length, 0);
  const row = (name: string, about: string, whole: number, partly = 0) =>
    `<li><div><strong>${name}</strong><span class="quiet">${about}</span></div>${meter(it.all, whole, partly)}
<div class="number"><b>${percent(whole, it.all)}</b><span class="quiet">${number(whole)} of ${number(it.all)}</span>${partly > 0 ? `<span class="quiet">and ${number(partly)} partly</span>` : ""}</div></li>`;
  return `<ol class="steps card">
${row("Ported", `A Rust file says that it has the class. ${plural(notNeeded, "other")} need${notNeeded === 1 ? "s" : ""} no port.`, it.ported)}
${row("Text compared", `Every difference is read and has a reason. ${plural(unread, "difference")} ${unread === 1 ? "is" : "are"} left to read.`, it.read)}
${row("Compared by running", hasOracle ? "The Java class got the same input, or Java Geyser the same scene." : "Java Geyser got the same scene. The comparison with the Java classes themselves is not in here yet.", it.run.whole, it.run.partly)}
${row("Live tested", `Seen in the Bedrock app, or with our own client on a Paper server.${it.unknown > 0 ? ` For ${plural(it.unknown, "class", "classes")} nobody has written it down.` : ""}`, it.live.whole, it.live.partly)}
</ol>
<div class="legend quiet"><span><i></i>the whole class</span><span><i class="partly"></i>a part of it</span></div>`;
}

const areas = (classes: ClassReport[]) => {
  const share = (all: number, whole: number, partly = 0) => `<td><div class="share">${meter(all, whole, partly)}<span class="number">${percent(whole, all)}</span></div></td>`;
  const rows = [...Map.groupBy(classes, (it) => it.area)].sort(([a], [b]) => a.localeCompare(b)).map(([name, own]) => {
    const it = countSteps(own);
    const proven = ({ whole, partly }: Steps["run"]) => (whole + partly === 0 && it.unknown === it.all ? `<td><span class="none">No record</span></td>` : share(it.all, whole, partly));
    return `<tr><td>${escape(name)}</td><td class="number">${it.all}</td>${share(it.all, it.read)}${proven(it.run)}${proven(it.live)}</tr>`;
  });
  return `<div class="card scroll"><table><thead><tr><th>Area</th><th class="number">Classes</th><th>Text compared</th><th>By running</th><th>Live</th></tr></thead><tbody>${rows.join("\n")}</tbody></table></div>`;
};

const upstreams = (all: UpstreamStatus[]) => {
  const rows = all.map(({ name, pin, wanted, commits, onlyInPin }) => {
    const open = commits.filter((it) => it.state === "open").length;
    const state = !wanted ? "Unknown which commit Geyser builds with"
      : pin?.commit === wanted.commit ? "The same"
      : [commits.length > 0 ? `${plural(commits.length, "commit")}, ${open} with code to confirm` : "", onlyInPin > 0 ? `${plural(onlyInPin, "commit")} only in the pin` : ""].filter(Boolean).join(", ") || "Another branch";
    const at = (it: UpstreamStatus["pin"]) => (it ? `<span class="at"><code>${short(it.commit)}</code> <span class="quiet">${it.date}</span></span>` : "-");
    return `<tr><td>${escape(name)}</td><td>${at(pin)}</td><td>${at(wanted)}</td><td>${state}</td></tr>`;
  });
  return `<div class="card scroll"><table><thead><tr><th>Source</th><th>Pin</th><th>Newest Geyser needs</th><th>Between them</th></tr></thead><tbody>${rows.join("\n")}</tbody></table></div>`;
};

const WORDS: Record<Share, string> = { whole: "Yes", partly: "Partly", no: "No", unknown: "No record" };

function classTable(classes: ClassReport[], commit: string): string {
  const cell = (share: Share, by: string[]) => `<td class="${share}">${by.length === 0 ? WORDS[share] : `<span title="${escape(by.join(", "))}">${WORDS[share]}</span>`}</td>`;
  const rows = classes.map((it) => {
    const text = it.notNeeded !== null ? "Needs no port" : it.rust.length === 0 ? "No port" : it.gaps.length > 0 ? plural(it.gaps.length, "gap") : it.unread.length > 0 ? `${it.unread.length} to read` : "Yes";
    const states = [
      it.rust.length === 0 && it.notNeeded === null ? "unported" : "", it.gaps.length > 0 ? "gap" : "", it.unread.length > 0 ? "unread" : "",
      ...(it.notNeeded === null ? [it.run !== "whole" ? "unrun" : "", it.live !== "whole" ? "unlive" : "", it.runBy.length + it.liveBy.length === 0 ? "unproven" : ""] : ["unneeded"]),
    ].filter(Boolean);
    const list = (title: string, items: string[]) => (items.length > 0 ? `${title}<ul>${items.map((item) => `<li>${escape(item)}</li>`).join("")}</ul>` : "");
    const details = [
      `<a href="https://github.com/GeyserMC/Geyser/blob/${commit}/${it.path}">Java source</a>`,
      it.notNeeded === null ? "" : `<br>Needs no port: ${escape(it.notNeeded)}`,
      list("<br>Rust", it.rust), list("Gaps", it.gaps), list("To read", it.unread.length > 40 ? [...it.unread.slice(0, 40), `and ${it.unread.length - 40} more, bun run parity ${it.name} shows all`] : it.unread),
      list("Compared by running", it.runBy), list("Live", it.liveBy),
    ].join("");
    return `<tr data-text="${escape(`${it.name} ${it.path} ${it.rust.join(" ")}`.toLowerCase())}" data-area="${escape(it.area)}" data-state="${states.join(" ")}"><td><details><summary>${it.name}</summary><div>${details}</div></details></td><td class="${isRead(it) ? "whole" : "no"}">${text}</td>${it.notNeeded === null ? cell(it.run, it.runBy) + cell(it.live, it.liveBy) : `<td class="no">-</td><td class="no">-</td>`}</tr>`;
  });
  const option = ([value, name]: readonly [string, string]) => `<option value="${escape(value)}">${escape(name)}</option>`;
  const names = [...new Set(classes.map((it) => it.area))].sort((a, b) => a.localeCompare(b));
  return `<div class="filters"><input id="search" type="search" placeholder="Java class or Rust file" aria-label="Java class or Rust file">
<select id="area" aria-label="Area">${option(["", "All areas"])}${names.map((it) => option([it, it])).join("")}</select>
<select id="state" aria-label="State">${([["", "All states"], ["gap", "Has a known gap"], ["unread", "Has text to read"], ["unrun", "Not wholly compared by running"], ["unlive", "Not wholly live tested"], ["unproven", "Neither of both"], ["unported", "Has no port"], ["unneeded", "Needs no port"]] as const).map(option).join("")}</select></div>
<p id="shown" class="quiet" style="margin:10px 2px 0" aria-live="polite">${number(classes.length)} classes</p>
<div class="card scroll" id="classes"><table><thead><tr><th>Class</th><th>Text compared</th><th>By running</th><th>Live</th></tr></thead><tbody>${rows.join("\n")}</tbody></table></div>`;
}

export function renderPage(input: ReportInput): string {
  const { status: { geyser, newerThanCode, upstreams: sources }, files, classes, gaps, measured } = input;
  const unported = classes.filter((it) => it.notNeeded === null && it.rust.length === 0).length;
  const title = newerThanCode === 0 ? "The code goes by the newest Geyser" : `Geyser is ${plural(newerThanCode, "commit")} ahead of the code`;
  const known = [
    unported > 0 ? `${plural(unported, "class", "classes")} ${unported === 1 ? "has" : "have"} no port.` : "Every class that needs a port has one.",
    gaps.length > 0 ? `${plural(gaps.length, "gap")} ${gaps.length === 1 ? "is" : "are"} known.` : "No gap is known.",
  ].join(" ");
  const date = new Date(geyser.date).toLocaleDateString("en-GB", { dateStyle: "long", timeZone: "UTC" });
  const all = files.open + files.done;
  const at = newerThanCode === 0 ? `${short(geyser.newest)} of ${date}` : `The code goes by ${short(geyser.code)}, the newest is ${short(geyser.newest)} of ${date}`;
  const pin = files.open === 0 ? "Every file that changed since the pin is confirmed, so the pin can move."
    : `The pin is still at ${short(geyser.pin)}: ${number(all)} files have changed since then, and ${files.done === 0 ? "none" : `only ${number(files.done)}`} of them ${files.done === 1 ? "is" : "are"} confirmed one by one.`;
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Geyserite port report</title>
<style>
${input.style}</style>
</head>
<body>
<main>
<h1>${title}</h1>
<p class="quiet">${at}. ${known} ${pin}</p>
${steps(classes, input.hasOracle)}

<h2>Known gaps</h2>
${gaps.length === 0 ? `<p class="quiet"><span class="mark good">✓</span> None. What nobody has read or run yet can still have some.</p>`
    : `<ul class="gaps card">${gaps.map((it) => `<li><span class="mark bad" aria-hidden="true">✕</span><div><strong>${escape(it.place)}</strong><br><span class="quiet">${escape(it.text)}</span></div></li>`).join("\n")}</ul>`}

<h2>Areas</h2>
<p class="quiet">All shares are of the classes that need a port.</p>
${areas(classes)}

<h2>Sources</h2>
<p class="quiet">What our submodules are at, and what the newest Geyser builds with.</p>
${upstreams(sources)}

<h2>What the steps mean</h2>
<dl>
<dt>Ported</dt><dd>Only says that a Rust file names the class. The other steps say whether it does the same.</dd>
<dt>Text compared</dt><dd>Numbers, texts, enum values, calls and conditions of each Java method are looked up in its Rust function. ${measured
    ? `Of ${number(measured.count)} mistakes put in on purpose it finds ${percent(measured.compared, 1)} in a new port, and ${percent(measured.changed, 1)} if a later change makes them (${measured.date}). So it can't prove that a port is right.`
    : "It doesn't find every mistake, bun run parity --measure says how many."}</dd>
<dt>Compared by running</dt><dd>Java and Rust get the same and have to answer the same. Partly: some methods never ran, or something differs.</dd>
<dt>Live tested</dt><dd>Somebody has played with it. Partly: some of it was never seen.</dd>
</dl>

<h2>All classes</h2>
${classTable(classes, geyser.code)}

<p class="quiet" style="margin-top:40px">Made by <code>bun run report</code> on ${input.created}. It has the ${number(classes.length)} Java classes of Geyser Standalone.</p>
</main>
<script>
${input.script}</script>
</body>
</html>
`;
}
