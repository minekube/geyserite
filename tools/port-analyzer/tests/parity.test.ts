import { describe, expect, test } from "bun:test";
import { compareClass, indexRust, mapMembers } from "../src/parity/compare.js";
import { Coverage } from "../src/parity/coverage.js";
import { Explanations } from "../src/parity/explained.js";
import { compareBedrockDispatch, compareJavaDispatch, compareJavaPackets } from "../src/parity/registrations.js";
import { Unread } from "../src/parity/unread.js";

const PATH = "core/src/main/java/org/geysermc/geyser/util/Sample.java";
const PORT = "crates/geyserite-core/src/util/sample.rs";
const JAVA = `package org.geysermc.geyser.util;
public class Sample {
    private static final String PREFIX = "geyser.command.";
    private static final double STEP = 0.009999999776482582;

    public boolean mayOpen(GeyserSession session) {
        // A comment about "nothing" and 4711
        session.getLogger().debug("not behavior");
        if (session.level() > 42) throw new IllegalStateException("a failure");
        return session.hasPermission(Permissions.SERVER_SETTINGS);
    }

    public void help(GeyserSession session) {
        session.sendMessage("geyser.command.help");
        session.send(new SetTitlePacket());
    }

    enum Color { RED, DARK_BLUE }
}`;
const RUST = `//! Ported from: org/geysermc/geyser/util/Sample.java
const PREFIX: &str = "geyser.command.";
const STEP: f64 = 0.01;
const COLORS: [&str; 2] = ["red", "dark_blue"];

pub fn may_open(session: &Session) -> bool {
    session.level() > 42 && session.has_permission(Permission::ServerSettings)
}

pub fn help(session: &Session) {
    session.send_message(&format!("geyser.command.{}", "help"));
    session.send(&SetTitle::default());
}
`;

const compare = (rust: string, others: Record<string, string> = {}, java = JAVA) =>
  compareClass(PATH, java, indexRust(new Map([[PORT, rust], ...Object.entries(others)]), [PATH, "core/src/main/java/org/geysermc/geyser/Permissions.java"]));
const values = (rust: string, others?: Record<string, string>) => compare(rust, others).map((it) => `${it.member} ${it.value} ${it.distance}`);

describe("compareClass", () => {
  test("a complete port has no findings, whatever its names look like", () => {
    expect(values(RUST)).toEqual([]);
  });

  test.each([
    ["a number", ["> 42", "> 41"], "mayOpen 42 nowhere"],
    ["a text", ['"help")', '"halp")'], "help geyser.command.help nowhere"],
    ["a packet", ["SetTitle", "SetText"], "help SetTitlePacket nowhere"],
    ["a value of an enum", ['"dark_blue"', '"blue"'], "Color.DARK_BLUE DARK_BLUE nowhere"],
    ["a decimal", ["0.01", "0.02"], "STEP 0.009999999776482582 nowhere"],
  ])("finds %s that is wrong", (_, [right, wrong], finding) => {
    expect(values(RUST.replace(right!, wrong!))).toEqual([finding]);
  });

  test("a constant that only another file mentions was forgotten here", () => {
    const without = RUST.replace(" && session.has_permission(Permission::ServerSettings)", "");
    const other = { "crates/geyserite-core/src/command/settings.rs": "const PERMISSION: Permission = Permission::ServerSettings;" };
    expect(values(without, other)).toEqual(["mayOpen SERVER_SETTINGS elsewhere"]);
    // The port of Permissions is compared itself. If nobody mentions it, it may have another name.
    expect(values(without)).toEqual([]);
  });

  test("what only a test or a comment mentions is not ported", () => {
    const rust = `${RUST.replace("> 42", "> 41")}\n// 42\n#[cfg(test)]\nmod tests { const LEVEL: i32 = 42; }`;
    expect(values(rust)).toEqual(["mayOpen 42 nowhere"]);
  });

  test("a file that the port uses belongs to it", () => {
    const rust = RUST.replace("> 42", "> super::limits::LEVEL");
    expect(values(rust, { "crates/geyserite-core/src/util/limits.rs": "pub const LEVEL: i32 = 42;" })).toEqual([]);
  });

  test("maps methods to functions", () => {
    const index = indexRust(new Map([[PORT, RUST]]), [PATH]);
    expect(mapMembers(PATH, JAVA, index).map((it) => [it.member, it.line, it.rust])).toEqual([
      ["mayOpen", 6, [`${PORT}:6`]], ["help", 13, [`${PORT}:10`]],
    ]);
  });
});

describe("findings that somebody has read", () => {
  const findings = compare(RUST.replace("> 42", "> 41").replace("SetTitle", "SetText"));

  test("an explanation counts only for what it names", () => {
    const explanations = new Explanations([
      { class: "Sample", member: "mayOpen", kind: "number", reason: "the server checks it" },
      { class: "Sample", member: "help", value: "other", reason: "is not there" },
    ]);
    expect(findings.map((it) => explanations.find(it)?.reason ?? null)).toEqual(["the server checks it", null]);
    expect(explanations.unused().map((it) => it.value)).toEqual(["other"]);
  });

  test("an explanation without a reason is refused", () => {
    expect(() => new Explanations([{ class: "Sample", reason: " " }])).toThrow("no reason");
  });

  test("only new findings stand out", () => {
    const unread = new Unread({ [PATH]: ["mayOpen: number 42", "gone: text old"] });
    const { fresh, gone } = unread.compare(findings);
    expect([fresh.map((it) => it.value), gone]).toEqual([["SetTitlePacket"], 1]);
  });
});

test("the strongest proof of a class counts", () => {
  const coverage = new Coverage({ A: ["unit", "live, partly", "compared"], B: ["unit", "live, partly"], C: [] });
  expect(["x/A.java", "x/B.java", "x/C.java", "x/D.java"].map((it) => coverage.proofOf(it))).toEqual(["compared", "live, partly", "only read", null]);
  expect(coverage.unknown(["x/A.java", "x/C.java"])).toEqual(["B"]);
  expect(() => new Coverage({ A: ["seen"] })).toThrow("unknown level");
});

describe("registered packets", () => {
  const codec = (...names: string[]) => `.state(ProtocolState.CONFIGURATION, x()\n${names.map((it) => `.registerClientboundPacket(${it}.class, ${it}::new)`).join("\n")}`;
  const own = (...names: string[]) => `\nfn configuration_state_registry() {\n${names.map((it) => `\n        .register_clientbound::<${it}>(x)`).join("")}\n}`;
  const [transfer, commands] = ["ClientboundTransferPacket", "ClientboundCommandsPacket"];

  test("packets have the same id", () => {
    expect(compareJavaPackets(codec(transfer, commands), own(transfer, commands))).toEqual([]);
    expect(compareJavaPackets(codec(transfer, commands), own(commands, transfer)).map((it) => it.subject))
      .toEqual(["CONFIGURATION clientbound 0x00"]);
    expect(() => compareJavaPackets("", own(transfer))).toThrow("another form");
  });

  test("a packet with a translator is handled in every state that has it", () => {
    const java = new Map([["a/JavaCommandsTranslator.java", `@Translator(packet = ${commands}.class)\npublic class JavaCommandsTranslator {}`]]);
    const files = (handler: string) => new Map(["login", "config"].map((it) => [`crates/geyserite-core/src/network/java_${it}_handler.rs`, handler]).concat([["crates/geyserite-core/src/network/java_handler.rs", ""]]) as [string, string][]);
    const run = (handler: string) => compareJavaDispatch({ java, javaCodec: codec(transfer, commands), rust: files(handler) }).map((it) => it.subject);
    expect(run(`Packet::Commands => ClientboundCommands::read()`)).toEqual([]);
    expect(run(`// ${commands} is ignored\nuse x::${commands};`)).toEqual([`${commands} in CONFIGURATION`]);
  });

  test("a packet of the client has a handler", () => {
    const java = new Map([["core/translator/protocol/bedrock/BedrockEmoteTranslator.java", "@Translator(packet = EmotePacket.class)\nclass BedrockEmoteTranslator {}"]]);
    const rust = (source: string) => new Map([["crates/geyserite-core/src/network/handler.rs", source]]);
    expect(compareBedrockDispatch({ java, rust: rust("packet_ids::EMOTE => emote()") })).toEqual([]);
    expect(compareBedrockDispatch({ java, rust: rust("") }).map((it) => it.subject)).toEqual(["EmotePacket"]);
  });
});
