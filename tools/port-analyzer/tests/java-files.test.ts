import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { mkdir, mkdtemp, rm } from "fs/promises";
import { tmpdir } from "os";
import { join } from "path";
import { findJavaFiles } from "../src/analyzer/java-files.js";

const CORE = "core/src/main/java/org/geysermc/geyser";
const STANDALONE = "bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone";

let folder: string;

beforeAll(async () => {
  folder = await mkdtemp(join(tmpdir(), "java-files-"));
});
afterAll(() => rm(folder, { recursive: true }));

describe("findJavaFiles", () => {
  test("a file that nothing imports counts, other platforms are left out with a reason", async () => {
    const counted = [
      `${STANDALONE}/GeyserStandaloneBootstrap.java`,
      "common/src/main/java/org/geysermc/floodgate/util/DeviceOs.java",
      `${CORE}/GeyserImpl.java`,
      "core/src/main/java-templates/org/geysermc/geyser/BuildData.java",
      `${CORE}/translator/protocol/java/JavaPingTranslator.java`,
    ];
    const others = [
      `${STANDALONE}/gui/GeyserStandaloneGUI.java`,
      "bootstrap/spigot/src/main/java/org/geysermc/geyser/platform/spigot/GeyserSpigotPlugin.java",
      "bootstrap/mod/fabric/src/main/java/org/geysermc/geyser/platform/fabric/GeyserFabricBootstrap.java",
      "ap/src/main/java/org/geysermc/geyser/processor/ClassProcessor.java",
      `${CORE}/package-info.java`,
      "core/src/test/java/org/geysermc/geyser/GeyserTest.java",
    ];
    for (const path of [...counted, ...others]) await Bun.write(join(folder, path), "class A {}");

    const { files, leftOut } = await findJavaFiles(folder);
    expect([...files.keys()].sort()).toEqual(counted.sort());
    expect(files.get(`${CORE}/GeyserImpl.java`)).toBe(join(folder, CORE, "GeyserImpl.java"));
    // Tests are no part of Geyser, so they need no reason
    expect([...leftOut.values()].reduce((sum, count) => sum + count)).toBe(others.length - 1);
  });

  test("a folder without Geyser is an error instead of nothing to port", async () => {
    const empty = join(folder, "empty");
    await mkdir(empty);
    expect(findJavaFiles(empty)).rejects.toThrow("is the submodule there?");
  });
});
