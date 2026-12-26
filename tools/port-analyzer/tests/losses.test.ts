import { describe, expect, test } from "bun:test";
import { Comparison, indexRust } from "../src/parity/compare.js";
import { compareChange } from "../src/parity/changes.js";
import { findLosses } from "../src/parity/losses.js";

const PATH = "core/src/main/java/org/geysermc/geyser/entity/type/Goat.java";
const PORT = "crates/geyserite-core/src/entity/goat.rs";
const JAVA = `package org.geysermc.geyser.entity.type;
public class Goat {
    public static final float LONG_JUMPING_HEIGHT = 1.3f * 0.7f;
    private boolean isScreamer;

    public InteractionResult mobInteract(Hand hand, GeyserItemStack itemInHand) {
        if (!isBaby() && itemInHand.is(Items.BUCKET)) {
            session.playSoundEvent(isScreamer ? SoundEvent.MILK_SCREAMER : SoundEvent.MILK, position);
            return InteractionResult.SUCCESS;
        }
        return super.mobInteract(hand, itemInHand);
    }

    public void setHornCount(int left, int right) {
        this.horns = left + right;
        propertyManager.addProperty(HORNS, horns < 0 ? 0 : horns);
        updateBedrockEntityProperties();
    }
}`;
const RUST = `//! Ported from: org/geysermc/geyser/entity/type/Goat.java
pub const LONG_JUMPING_HEIGHT: f32 = 1.3 * 0.7;

impl Goat {
    fn mob_interact(&self, cx: &Cx, hand: Hand, item: &Item) -> InteractionResult {
        if !cx.is_baby() && cx.is(item, "bucket") {
            cx.session.play_sound_event(if self.is_screamer { SoundEvent::MilkScreamer } else { SoundEvent::Milk }, cx.position());
            return InteractionResult::Success;
        }
        self.parent.mob_interact(cx, hand, item)
    }

    fn set_horn_count(&self, cx: &Cx, left: i32, right: i32) {
        self.horns.set(left + right);
        cx.property_manager.add_property(HORNS, if self.horns.get() < 0 { 0 } else { self.horns.get() });
        update_bedrock_entity_properties(cx);
    }
}
`;
const classes = (files: Record<string, string>) => new Comparison(new Map([[PATH, JAVA]]), indexRust(new Map(Object.entries(files)), [PATH])).portedClasses();
const lose = (change: (rust: string) => string, others: Record<string, string> = {}) =>
  findLosses(classes({ [PORT]: RUST }), classes({ [PORT]: change(RUST), ...others })).map((it) => `${it.member}: ${it.lost.join(", ")}`);

describe("findLosses", () => {
  test("nothing is lost if nothing or only words change", () => {
    expect(lose((it) => it)).toEqual([]);
    expect(lose((it) => it.replace("hand: Hand, item: &Item", "with: Hand, item: &Item").replace(/\bhand, item\)/, "with, item)").replace("cx.is_baby()", "self.is_baby(cx)"))).toEqual(["Goat.mobInteract: hand (2 times)"]);
    expect(lose((it) => `${it}\n// A comment\nfn more() -> i32 { 4 }`)).toEqual([]);
  });

  test.each([
    ["a small number", "< 0 { 0 }", "< 0 { 1 }", "Goat.setHornCount: 0"],
    ["a limit", "< 0 {", "<= 0 {", "Goat.setHornCount: the number of <, the number of <="],
    ["a condition turned around", "if !cx.is_baby()", "if cx.is_baby()", "Goat.mobInteract: the number of !"],
    ["another value", "SoundEvent::MilkScreamer", "SoundEvent::Milk", "Goat.mobInteract: milkscreamer"],
    ["a call that is gone", "update_bedrock_entity_properties(cx);", "", "Goat.setHornCount: updatebedrockentityproperties"],
    ["a value that isn't kept", "self.horns.set(left + right);", "", "Goat.setHornCount: left, right, horns"],
    ["a constant", "1.3 * 0.7", "1.3 * 0.8", "Goat.LONG_JUMPING_HEIGHT: 0.699999988079071"],
    ["the function", "fn set_horn_count", "fn count", "Goat.setHornCount: its function set_horn_count"],
  ])("finds %s", (_, right, wrong, loss) => {
    expect(RUST).toContain(right);
    expect(lose((it) => it.replace(right, wrong))).toEqual([loss]);
  });

  test("code can move into a function of its own", () => {
    const body = /self\.horns\.set[\s\S]*?update_bedrock_entity_properties\(cx\);/.exec(RUST)![0];
    expect(lose((it) => `${it.replace(body, "self.store_horns(cx, left, right);")}\nimpl Goat { fn store_horns(&self, cx: &Cx, left: i32, right: i32) { ${body} } }`)).toEqual([]);
  });

  test("a class that no file names any more has lost everything", () => {
    expect(lose((it) => it.replace("Ported from", "Like"))).toEqual(["Goat.LONG_JUMPING_HEIGHT: its constant LONG_JUMPING_HEIGHT", "Goat.mobInteract: its function mob_interact", "Goat.setHornCount: its function set_horn_count"]);
  });
});

test("a list with the same names in another order stands out", () => {
  const java = new Map([["core/src/main/java/a/Colors.java", "package a;\npublic class Colors {}"]]);
  const rust = (list: string) => new Map([["crates/a/src/colors.rs", `//! Ported from: a/Colors.java\npub const COLORS: [Color; 3] = [${list}];`]]);
  const orders = (list: string) => compareChange(java, rust("Color::Red, Color::Green, Color::Blue"), rust(list)).orders;
  expect(orders("Color::Red, Color::Blue, Color::Green")).toEqual([{ file: "crates/a/src/colors.rs", values: ["blue is at another place in its list"] }]);
  // One more is a new list, and no other order
  expect(orders("Color::Red, Color::Green, Color::Blue, Color::Black")).toEqual([]);
});
