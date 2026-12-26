import { describe, expect, test } from "bun:test";
import { Effect, Schema } from "effect";
import { decode } from "../src/data.js";
import { Comparison, indexRust } from "../src/parity/compare.js";
import { Coverage, LevelsSchema } from "../src/parity/coverage.js";
import { ExplanationSchema, Explanations } from "../src/parity/explained.js";
import { compareBedrockBytes, compareBedrockDispatch, compareJavaBytes, compareJavaDispatch, compareJavaPackets } from "../src/parity/registrations.js";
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

const compareAll = (rust: string, others: Record<string, string> = {}, java = JAVA) =>
  new Comparison(new Map([[PATH, java]]), indexRust(new Map([[PORT, rust], ...Object.entries(others)]), [PATH, "core/src/main/java/org/geysermc/geyser/Permissions.java"])).compareClass(PATH);
const compare = (...input: Parameters<typeof compareAll>) => compareAll(...input).findings;
const values = (rust: string, others?: Record<string, string>) => compare(rust, others).map((it) => `${it.member} ${it.value} ${it.distance}`);

describe("compareClass", () => {
  test("a complete port has no findings, whatever its names look like", () => {
    expect(values(RUST)).toEqual([]);
  });

  test.each<[string, [string, string], ...string[]]>([
    ["a number", ["> 42", "> 41"], "mayOpen 42 nowhere", "mayOpen level<43 / level<42 here"],
    ["a text", ['"help")', '"halp")'], "help geyser.command.help nowhere"],
    ["a packet", ["SetTitle", "SetText"], "help SetTitlePacket nowhere"],
    ["a value of an enum", ['"dark_blue"', '"blue"'], "Color.DARK_BLUE DARK_BLUE nowhere"],
    ["a decimal", ["0.01", "0.02"], "STEP 0.009999999776482582 nowhere"],
  ])("finds %s that is wrong", (_, [right, wrong], ...findings) => {
    expect(values(RUST.replace(right!, wrong!))).toEqual(findings);
  });

  test.each<[string, string, string, string]>([
    ["a key that looks like a format", '"%disconnect.lost"', '"%disconnect.lost"', '"%disconnect.lots"'],
    ["a text in two parts", '"first part " + "second part"', 'concat!("first part ", "second part")', 'concat!("first part ", "other part")'],
    ["a text with the line break elsewhere", '"first part " + "second part"', '"first part \\\n        second part"', '"first part \\\n        other part"'],
    ["a text block", '"""\n        {\n          "size": [1, 2]\n        }"""', 'r#"{"size":[1,2]}"#', 'r#"{"size":[1,3]}"#'],
  ])("reads %s", (_, java, right, wrong) => {
    const source = `package org.geysermc.geyser.util;\nclass Sample {\n    void run(Session session) {\n        session.send(${java});\n    }\n}`;
    const port = (text: string) => `//! Ported from: org/geysermc/geyser/util/Sample.java\npub fn run(session: &Session) {\n    session.send(${text});\n}\n`;
    expect(compare(port(right), {}, source)).toEqual([]);
    expect(compare(port(wrong), {}, source).length).toBeGreaterThan(0);
  });

  test("the arguments of an enum value can stand in one match each", () => {
    const java = `package org.geysermc.geyser.util;\nenum Sample {\n    SLOW("walk", 17), FAST("run", 23);\n    Sample(String name, int speed) {}\n}`;
    const port = (speed: number) => `//! Ported from: org/geysermc/geyser/util/Sample.java
enum Sample { Slow, Fast }
impl Sample {
    fn name(self) -> &'static str { match self { Self::Slow => "walk", Self::Fast => "run" } }
    fn speed(self) -> i32 { match self { Self::Slow => ${speed}, Self::Fast => 23 } }
}
`;
    expect(compare(port(17), {}, java)).toEqual([]);
    expect(compare(port(23), {}, java).map((it) => `${it.member} ${it.value}`)).toEqual(["SLOW 17"]);
  });

  test("the values of an enum have the order of Java", () => {
    const java = "package org.geysermc.geyser.util;\nenum Sample { SMALL, MEDIUM, VERY_LARGE; }";
    const port = (body: string) => `//! Ported from: org/geysermc/geyser/util/Sample.java\n${body}\n`;
    const all = (body: string) => {
      const { findings, weak } = compareAll(port(body), {}, java);
      return [findings, weak].map((list) => list.map((it) => `${it.kind} ${it.value}`));
    };
    const wrong = "enum Sample { Small, VeryLarge { size: i32 }, Medium }";
    const right = 'const SAMPLES: [&str; 3] = ["small", "medium", "minecraft:very_large"];';
    expect(all("enum Sample { Small, Medium(i32), VeryLarge }")).toEqual([[], []]);
    expect(all(wrong)).toEqual([["order MEDIUM before VERY_LARGE"], []]);
    // One of the two can be sorted for another reason, but a change that brings it is worth a look
    expect(all(`${right}\n${wrong}`)).toEqual([[], ["order MEDIUM before VERY_LARGE"]]);
  });

  test("a number that only an unrelated file has is weak, not lost", () => {
    const { findings, weak } = compareAll(RUST.replace("0.01", "0.02"), { "crates/a/src/other.rs": "const X: f64 = 0.01;" });
    expect([findings.length, weak.map((it) => `${it.member} ${it.distance}`)]).toEqual([0, ["STEP elsewhere"]]);
  });

  test("a method can have another name if one function has all of it", () => {
    const java = `package org.geysermc.geyser.util;\nclass Sample {\n    void run(Session session) {\n        session.send("some.text", 4711);\n    }\n}`;
    const port = (body: string) => `//! Ported from: org/geysermc/geyser/util/Sample.java\n${body}\n`;
    expect(compare(port(`fn start(session: &Session) { session.send("some.text", 4711); }`), {}, java)).toEqual([]);
    // Two functions that share it are not this method
    expect(compare(port(`fn start(session: &Session) { session.send("some.text", 1); }\nfn stop() -> i32 { 4711 }`), {}, java).length).toBeGreaterThan(0);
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
    expect(values(rust)).toContain("mayOpen 42 nowhere");
  });

  test("a file that the port uses belongs to it", () => {
    const rust = RUST.replace("> 42", "> super::limits::LEVEL");
    expect(values(rust, { "crates/geyserite-core/src/util/limits.rs": "pub const LEVEL: i32 = 42;" })).toEqual([]);
  });

  test("maps methods to functions", () => {
    const index = indexRust(new Map([[PORT, RUST]]), [PATH]);
    expect(new Comparison(new Map([[PATH, JAVA]]), index).compareClass(PATH).methods.map((it) => [it.member, it.line, it.rust])).toEqual([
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
    expect(findings.map((it) => explanations.find(it)?.reason ?? null)).toEqual(["the server checks it", null, null]);
    expect(explanations.unused().map((it) => it.value)).toEqual(["other"]);
  });

  test.each([
    ["without a reason", { class: "Sample", reason: " " }],
    ["with a name that nobody reads", { class: "Sample", memeber: "help", reason: "why not" }],
    ["with an unknown kind", { class: "Sample", kind: "packets", reason: "why not" }],
  ])("an explanation %s is refused", async (_, explanation) => {
    const read = decode("explained.json", Schema.Array(ExplanationSchema), JSON.stringify([explanation]));
    expect((await Effect.runPromise(Effect.flip(read))).message).toStartWith("data/explained.json: ");
  });

  test("a reason doesn't count any more after Java has changed what it is about", () => {
    const explanations = new Explanations([{ class: "Sample", member: "mayOpen", reason: "the server checks it" }]);
    const number = findings.find((it) => it.value === "42")!;
    const explains = (java: string) => (explanations.checkJava(new Map([[PATH, java]])), explanations.find(number) !== null);
    expect(explains(JAVA)).toBe(false);
    expect(explanations.confirm(null)).toHaveLength(1);
    expect(explains(JAVA)).toBe(true);
    expect(explains(JAVA.replace("A comment about", "Another one about").replace("SetTitlePacket", "SetTextPacket"))).toBe(true);
    expect(explains(JAVA.replace("> 42", "> 43"))).toBe(false);
    expect([explanations.stale().length, explanations.unused().length]).toEqual([1, 0]);
    expect(explanations.confirm("Other")).toHaveLength(0);
    expect(explanations.confirm("Sample")).toHaveLength(1);
  });

  test("only new findings stand out", () => {
    const unread = new Unread({ [PATH]: ["mayOpen: number 42", "mayOpen: condition level<43 / level<42", "gone: text old"] });
    const elsewhere = findings.map((it) => ({ ...it, distance: "elsewhere" as const }));
    const { fresh, gone } = unread.compare(elsewhere);
    expect([fresh.map((it) => it.value), gone]).toEqual([["SetTitlePacket"], 1]);
    // Nobody can put off what is nowhere in the port
    expect(unread.compare(findings).fresh.map((it) => it.value)).toEqual(["42", "SetTitlePacket"]);
  });
});

test("the strongest proof of a class counts", async () => {
  const coverage = new Coverage({ A: ["unit", "live, partly", "compared"], B: ["unit", "live, partly"], C: [] });
  expect(["x/A.java", "x/B.java", "x/C.java", "x/D.java"].map((it) => coverage.proofOf(it))).toEqual(["compared", "live, partly", "only read", null]);
  expect(coverage.unknown(["x/A.java", "x/C.java"])).toEqual(["B"]);
  expect((await Effect.runPromise(Effect.flip(decode("coverage.json", LevelsSchema, '{ "A": ["seen"] }')))).message).toMatch(/^data\/coverage\.json: Expected .*"unit"[^]*at \["A"\]\[0\]$/);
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

  test("every packet has bytes that Java wrote", () => {
    const bytes = `configuration-clientbound 0 ${commands} 00ff\n`;
    expect(compareJavaBytes(codec(commands), bytes)).toEqual([]);
    // The bytes under the id before are not its bytes
    expect(compareJavaBytes(codec(transfer, commands), bytes).map((it) => it.subject)).toEqual([`${commands} in CONFIGURATION`]);

    const codecs = new Map([
      ["v900/Bedrock_v900.java", "BedrockCodec CODEC = x().registerPacket(OldPacket::new, y, 1, PacketRecipient.BOTH)\n}"],
      ["v2168/Bedrock_v2168.java", "BedrockCodec CODEC = Bedrock_v900.CODEC.toBuilder().registerPacket(NewPacket::new, y, 2, PacketRecipient.BOTH)\n}"],
    ]);
    const old = "2168_hotfix4\tOldPacket\t1\tff\n";
    expect(compareBedrockBytes(codecs, `${old}2168_hotfix4\tNewPacket\t2\tff\n`)).toEqual([]);
    expect(compareBedrockBytes(codecs, old).map((it) => [it.subject, it.problem.includes("NewPacket")])).toEqual([["Bedrock 2168", true]]);
  });

  test("a packet with a translator is handled in every state that has it", () => {
    const java = new Map([["a/JavaCommandsTranslator.java", `@Translator(packet = ${commands}.class)\npublic class JavaCommandsTranslator {}`]]);
    const files = (handler: string) => new Map(["login", "config"].map((it) => [`crates/geyserite-core/src/network/java_${it}_handler.rs`, handler]).concat([["crates/geyserite-core/src/network/java_handler.rs", ""]]) as [string, string][]);
    const run = (handler: string) => compareJavaDispatch({ java, javaCodec: codec(transfer, commands), rust: files(handler) }).map((it) => it.subject);
    expect(run(`match read::<${commands}>(data) { Ok(it) => JavaCommandsTranslator.translate(it) }`)).toEqual([]);
    expect(run(`use a::${commands} as Wire;\nmatch read::<Wire>(data) { Ok(it) => JavaCommandsTranslator.translate(it) }`)).toEqual([]);
    expect(run(`match read::<${commands}>(data) { Ok(it) => {} }`)).toEqual([`${commands} in CONFIGURATION`]);
    expect(run(`// Ported from: JavaCommandsTranslator\nmatch read::<${commands}>(data) { Ok(it) => it.run() }`)).toEqual([]);
    // Nobody finds the function if the table doesn't have it
    const inTable = (packet: string) => `add::<${packet}>(handlers, handle);\nmatch read::<${commands}>(data) { Ok(it) => JavaCommandsTranslator.translate(it) }`;
    expect(run(inTable(commands))).toEqual([]);
    expect(run(inTable(transfer))).toEqual([`${commands} in CONFIGURATION`]);
    expect(run(`// ${commands} is ignored\nuse x::${commands};`)).toEqual([`${commands} in CONFIGURATION`]);
  });

  test("a packet of the client has a handler", () => {
    const java = new Map([["core/translator/protocol/bedrock/BedrockEmoteTranslator.java", "@Translator(packet = EmotePacket.class)\nclass BedrockEmoteTranslator {}"]]);
    const rust = (source: string) => new Map([["crates/geyserite-core/src/network/handler.rs", source]]);
    expect(compareBedrockDispatch({ java, rust: rust("packet_ids::EMOTE => self.translate(BedrockEmoteTranslator, packet)") })).toEqual([]);
    expect(compareBedrockDispatch({ java, rust: rust("packet_ids::EMOTE => {}") }).map((it) => it.problem)).toEqual(["nothing here calls BedrockEmoteTranslator"]);
    expect(compareBedrockDispatch({ java, rust: rust("") }).map((it) => it.subject)).toEqual(["EmotePacket"]);
  });
});
