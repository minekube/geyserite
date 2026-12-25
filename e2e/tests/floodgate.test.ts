import { expect, test } from "bun:test";

const agentOS = process.env.GEYSERITE_E2E_MODE === "agentos";
const hasDocker = Bun.spawnSync(["docker", "compose", "version"]).exitCode === 0;
const hasTmpfs = Bun.spawnSync(["test", "-d", "/dev/shm"]).exitCode === 0;
const proof = new URL("../gophertunnel-probe/paper-proof.sh", import.meta.url).pathname;

// On GitHub it has to run, so there it fails without them
if ((!hasDocker || !hasTmpfs) && !agentOS && !process.env.CI) {
  test.skip(
    "synthetic Floodgate proof prerequisites are unavailable locally",
    () => {},
  );
} else {
  test("synthetic Floodgate proof reaches pinned Paper and real Floodgate", async () => {
    const child = Bun.spawn(["bash", proof, "--floodgate"], {
      env: { ...process.env, GEYSERITE_E2E_MODE: agentOS ? "agentos" : "local" },
      stdout: "inherit",
      stderr: "inherit",
    });
    expect(await child.exited).toBe(0);
  }, 600_000);
}
