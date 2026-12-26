import { describe, expect, test } from "bun:test";
import { Coverage, mergeLevels } from "../src/parity/coverage.js";
import { areaName, type ClassReport, countSteps, describeClasses } from "../src/report/classes.js";
import { percent, renderPage, type ReportInput } from "../src/report/page.js";

const core = (path: string) => `core/src/main/java/org/geysermc/geyser/${path}.java`;
const finding = (javaPath: string, value: string, more = {}) => ({ javaPath, line: 7, member: "translate", kind: "number", value, ...more }) as never;

const classesOf = (oracle: Record<string, string[]> | null = null) => {
  const [chest, cow, wolf, main] = [core("inventory/Chest"), core("entity/type/Cow"), core("entity/type/Wolf"), "bootstrap/standalone/src/main/java/org/geysermc/geyser/GeyserMain.java"];
  return describeClasses({
    javaPaths: [chest, cow, wolf, main],
    parity: { ported: new Set([chest, cow]), open: [finding(chest, "54"), finding(chest, "<27>")], gaps: [finding(cow, "3", { reason: "no milk" })] },
    ports: new Map([["org/geysermc/geyser/inventory/Chest.java", ["crates/a/chest.rs"]], ["org/geysermc/geyser/entity/type/Cow.java", ["crates/a/cow.rs"]]]),
    evidence: { scenes: new Coverage({ Chest: ["live, partly", "unit"], Cow: ["compared, partly", "real client"] }), oracle: oracle && new Coverage(oracle) },
  });
};
const named = (classes: ClassReport[], name: string) => classes.find((it) => it.name === name)!;

const pageOf = (classes: ClassReport[], more: Partial<ReportInput> = {}) =>
  renderPage({
    created: "now", classes, files: { open: 3, done: 1 }, gaps: [], hasOracle: false, measured: null, style: "", script: "",
    status: { geyser: { pin: "a".repeat(40), code: "b".repeat(40), newest: "b".repeat(40), date: "2026-12-25" }, newerThanCode: 0, upstreams: [] }, ...more,
  });

describe("the steps of a class", () => {
  test("a file with things to read or a gap isn't compared", () => {
    expect(countSteps(classesOf())).toMatchObject({ all: 3, ported: 2, read: 0 });
  });

  test("a class that nobody has written down isn't one without a test", () => {
    const classes = classesOf();
    expect([named(classes, "Chest").run, named(classes, "Wolf").run, named(classes, "Chest").live]).toEqual(["no", "unknown", "partly"]);
  });

  test("unit tests are neither running against Java nor live", () => {
    expect(named(classesOf(), "Chest").liveBy).toEqual(["our client on Paper (partly)"]);
  });

  test("the Java class itself counts as compared by running", () => {
    const classes = classesOf({ Chest: ["compared"], Cow: ["compared, partly"] });
    expect(named(classes, "Chest")).toMatchObject({ run: "whole", runBy: ["the Java class itself"] });
    expect(named(classes, "Cow")).toMatchObject({ run: "partly", runBy: ["the Java class itself (partly)", "the same scene (partly)"] });
  });

  test("a class without a port and without a reason stays visible", () => {
    const page = pageOf(classesOf());
    expect(page).toContain("1 class has no port.");
    expect(page).toContain("<td class=\"no\">No port</td>");
    expect(named(classesOf(), "GeyserMain").notNeeded).toBeTruthy();
  });

  test("whole and partly together are whole", () => {
    expect(mergeLevels({ A: ["compared, partly", "live"] }, { A: ["compared"], B: ["compared, partly"] })).toEqual({ A: ["live", "compared"], B: ["compared, partly"] });
  });

  test("areas", () => {
    expect([core("translator/protocol/java/JavaLoginTranslator"), core("translator/inventory/AnvilInventoryTranslator"), core("GeyserImpl")].map(areaName))
      .toEqual(["Packets from the Java server", "Inventories", "Everything else"]);
  });
});

describe("the page", () => {
  test("never says 100% while something is left", () => {
    expect([percent(1236, 1237), percent(5, 5), percent(0, 0)]).toEqual(["99%", "100%", "-"]);
  });

  test("says how far behind the code is, and that the pin waits", () => {
    expect(pageOf(classesOf())).toContain("The code goes by the newest Geyser");
    const behind = pageOf(classesOf(), { status: { geyser: { pin: "a".repeat(40), code: "b".repeat(40), newest: "c".repeat(40), date: "2026-12-25" }, newerThanCode: 1, upstreams: [] } });
    expect(behind).toContain("Geyser is 1 commit ahead of the code");
    expect(behind).toContain("4 files have changed since then, and only 1 of them is confirmed");
  });

  test("text of Java can't break the page, and nothing is loaded from elsewhere", () => {
    const page = pageOf(classesOf());
    expect(page).toContain("&lt;27&gt;");
    expect(page).not.toMatch(/<(?:script|link|img)[^>]+(?:src|href)=/);
  });
});
