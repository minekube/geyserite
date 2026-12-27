//! Hashes the components of an item
//!
//! Ported from: org/geysermc/geyser/item/hashing/DataComponentHashers.java
//! Ported from: org/geysermc/geyser/item/hashing/data/ItemContainerSlot.java

use geyserite_protocol_java::data::DataComponentType as Type;
use geyserite_protocol_java::data::DataComponentValue as Value;
use geyserite_protocol_java::data::component::*;
use geyserite_protocol_java::data::Sound;
use geyserite_protocol_java::packets::serverbound::HashedStack;

use super::component_hasher::{hash_uuid, text_component};
use super::data::entity_variant as variant;
use super::encoder::{hash_list, hash_map, int_array, key, unit, HashCode, MinecraftHash};
use super::map_hasher::MapHasher;
use super::registry_hasher::*;
use crate::inventory::item_stack::GeyserItemStack;
use crate::registry::java::{JavaRegistries, JavaRegistryProvider};
use crate::text::brief;

/// Components that only exist while an item is sent, never when it's saved or hashed
const NOT_HASHED: [Type; 3] = [Type::CreativeSlotLock, Type::MapPostProcessing, Type::AdditionalTradeCost];

const ITEM_USE_ANIMATIONS: &[&str] = &[
    "none", "eat", "drink", "block", "bow", "trident", "crossbow", "spyglass", "toot_horn", "brush",
    "bundle", "spear",
];
const SWING_ANIMATIONS: &[&str] = &["none", "whack", "stab"];
const RARITIES: &[&str] = &["common", "uncommon", "rare", "epic"];

/// `None` for an empty stack
///
/// A component without a hash is left out on purpose. Java throws then: the server never hears of
/// the click, and the client gets no answer. This way the click counts, and as the hashes differ,
/// the server sends the slot again.
pub fn hash_stack(registries: &JavaRegistryProvider, item: &GeyserItemStack) -> Option<HashedStack> {
    if item.is_empty() {
        return None;
    }
    let mut hashed = HashedStack::unpatched(item.java_id(), item.amount());
    let Some(patch) = item.component_patch() else {
        return Some(hashed);
    };
    let hasher = RegistryHasher { registries };
    for (component, value) in patch.iter().filter(|(component, _)| !NOT_HASHED.contains(component)) {
        match hasher.component(component, value) {
            Some(hash) => hashed.added_components.push((component as i32, hash.0)),
            None => tracing::error!(
                "Failed to hash item data component {} with value {}",
                component.key(),
                brief(format_args!("{value:?}"))
            ),
        }
    }
    hashed.removed_components = patch
        .removed_types()
        .filter(|component| !NOT_HASHED.contains(component))
        .map(|component| component as i32)
        .collect();
    Some(hashed)
}

/// All hashes of a list, or `None` if one of the elements has none
fn all<T>(values: &[T], hash: impl Fn(&T) -> Option<HashCode>) -> Option<Vec<HashCode>> {
    values.iter().map(hash).collect()
}

fn optional_sound(value: &Option<Sound>) -> Option<Option<HashCode>> {
    match value {
        Some(value) => sound(value).map(Some),
        None => Some(None),
    }
}

fn filterable<T: MinecraftHash>(raw: T, filtered: Option<T>) -> HashCode {
    MapHasher::new().accept("raw", raw).nullable("filtered", filtered).build()
}

impl RegistryHasher<'_> {
    /// `None` if the value doesn't belong to the component or has an ID that doesn't exist
    pub fn component(&self, component: Type, value: &Value) -> Option<HashCode> {
        let map = MapHasher::new();
        Some(match value {
            Value::Unit => unit(),
            Value::Int(value) => self.int_component(component, *value)?,
            Value::Float(value) => value.hash_code(),
            Value::Bool(value) => value.hash_code(),
            Value::String(value) => key(value),
            Value::TextComponent(json) => text_component(json)?,
            Value::StringList(lines) => hash_list(all(lines, |line| text_component(line))?),
            Value::PotDecorations(pot) => {
                let face = |item: &Option<ItemStackTemplate>| match item {
                    Some(item) => self.item_stack(item).map(Some),
                    None => Some(None),
                };
                map.nullable("back", face(&pot.back)?)
                    .nullable("left", face(&pot.left)?)
                    .nullable("right", face(&pot.right)?)
                    .nullable("front", face(&pot.front)?)
                    .build()
            }
            Value::Nbt(value) => match value.values().ok()? {
                // The key of a behavior, or one that isn't in the registry
                nbtx::Value::String(value) if component == Type::DispenseBehavior => key(&value),
                value => value.hash_code(),
            },
            Value::Sound(value) => sound(value)?,
            Value::HolderSet(holders) => match component {
                Type::DamageResistant => {
                    map.accept("types", self.holder_set(JavaRegistries::DAMAGE_TYPE, holders)?).build()
                }
                Type::Repairable => {
                    map.accept("items", self.holder_set(JavaRegistries::ITEM, holders)?).build()
                }
                Type::ProvidesBannerPatterns => {
                    self.holder_set(JavaRegistries::BANNER_PATTERN, holders)?
                }
                _ => return None,
            },
            Value::ItemStack(item) => self.item_stack(item)?,
            Value::ItemStackList(items) => hash_list(all(items, |item| self.item_stack(item))?),
            Value::Container(slots) => {
                let mut hashes = Vec::new();
                for (slot, item) in slots.iter().enumerate() {
                    if let Some(item) = item {
                        let item = self.item_stack(item)?;
                        hashes.push(
                            MapHasher::new().accept("slot", slot as i32).accept("item", item).build(),
                        );
                    }
                }
                hash_list(hashes)
            }
            Value::CustomModelData(data) => map
                .list("floats", &data.floats)
                .list("flags", &data.bools)
                .list("strings", &data.strings)
                .list("colors", &data.colors)
                .build(),
            Value::TooltipDisplay(display) => map
                .optional("split_lines", display.split_lines, true)
                .optional("hide_tooltip", display.hide_tooltip, false)
                .list("hidden_components", display.hidden_components.iter().map(|hidden| hidden.key()))
                .build(),
            Value::UseCooldown(cooldown) => map
                .accept("seconds", cooldown.seconds)
                .nullable("cooldown_group", cooldown.cooldown_group.as_deref().map(key))
                .build(),
            Value::UseEffects(effects) => map
                .optional("can_sprint", effects.can_sprint, false)
                .optional("interact_vibrations", effects.interact_vibrations, true)
                .optional("speed_multiplier", effects.speed_multiplier, 0.2)
                .build(),
            Value::Food(food) => map
                .accept("nutrition", food.nutrition)
                .accept("saturation", food.saturation)
                .optional("can_always_eat", food.can_always_eat, false)
                .build(),
            Value::Consumable(consumable) => map
                .optional("consume_seconds", consumable.consume_seconds, 1.6)
                .optional(
                    "animation",
                    by_id(ITEM_USE_ANIMATIONS, consumable.animation)?,
                    "eat".hash_code(),
                )
                .nullable("sound", optional_sound(&consumable.sound)?)
                .optional("has_consume_particles", consumable.has_consume_particles, true)
                .list("on_consume_effects", all(&consumable.on_consume_effects, consume_effect)?)
                .build(),
            Value::ConsumeEffects(effects) => {
                map.list("death_effects", all(effects, consume_effect)?).build()
            }
            Value::Tool(tool) => map
                .accept("rules", hash_list(all(&tool.rules, |rule| self.tool_rule(rule))?))
                .optional("default_mining_speed", tool.default_mining_speed, 1.0)
                .optional("damage_per_block", tool.damage_per_block, 1)
                .optional("can_destroy_blocks_in_creative", tool.can_destroy_blocks_in_creative, true)
                .build(),
            Value::Weapon(weapon) => map
                .optional("item_damage_per_attack", weapon.item_damage_per_attack, 1)
                .optional("disable_blocking_for_seconds", weapon.disable_blocking_for_seconds, 0.0)
                .build(),
            Value::AdventureModePredicate(predicate) => self.adventure_mode_predicate(predicate)?,
            Value::AttackRange(range) => map
                .optional("min_reach", range.min_reach, 0.0)
                .optional("max_reach", range.max_reach, 3.0)
                .optional("min_creative_reach", range.min_creative_reach, 0.0)
                .optional("max_creative_reach", range.max_creative_reach, 5.0)
                .optional("hitbox_margin", range.hitbox_margin, 0.3)
                .optional("mob_factor", range.mob_factor, 1.0)
                .build(),
            Value::PiercingWeapon(weapon) => map
                .optional("deals_knockback", weapon.deals_knockback, true)
                .optional("dismounts", weapon.dismounts, false)
                .nullable("sound", optional_sound(&weapon.sound)?)
                .nullable("hit_sound", optional_sound(&weapon.hit_sound)?)
                .build(),
            Value::KineticWeapon(weapon) => {
                let condition = |condition: &Option<KineticWeaponCondition>| {
                    condition.as_ref().map(kinetic_weapon_condition)
                };
                map.optional("contact_cooldown_ticks", weapon.contact_cooldown_ticks, 10)
                    .optional("delay_ticks", weapon.delay_ticks, 0)
                    .nullable("dismount_conditions", condition(&weapon.dismount_conditions))
                    .nullable("knockback_conditions", condition(&weapon.knockback_conditions))
                    .nullable("damage_conditions", condition(&weapon.damage_conditions))
                    .optional("forward_movement", weapon.forward_movement, 0.0)
                    .optional("damage_multiplier", weapon.damage_multiplier, 1.0)
                    .nullable("sound", optional_sound(&weapon.sound)?)
                    .nullable("hit_sound", optional_sound(&weapon.hit_sound)?)
                    .build()
            }
            Value::SwingAnimation(animation) => map
                .optional("type", by_id(SWING_ANIMATIONS, animation.animation_type as i32)?, "whack".hash_code())
                .optional("duration", animation.duration, 6)
                .build(),
            Value::BlocksAttacks(blocking) => {
                let default_reduction =
                    DamageReduction { horizontal_blocking_angle: 90.0, damage_type: None, base: 0.0, factor: 1.0 };
                let default_damage = ItemDamageFunction { threshold: 1.0, base: 0.0, factor: 1.0 };
                map.optional("block_delay_seconds", blocking.block_delay_seconds, 0.0)
                    .optional("disable_cooldown_scale", blocking.disable_cooldown_scale, 1.0)
                    .optional(
                        "damage_reductions",
                        hash_list(all(&blocking.damage_reductions, |it| self.damage_reduction(it))?),
                        hash_list([self.damage_reduction(&default_reduction)?]),
                    )
                    .optional(
                        "item_damage",
                        item_damage_function(&blocking.item_damage),
                        item_damage_function(&default_damage),
                    )
                    .nullable(
                        "bypassed_by",
                        self.optional_holder_set(JavaRegistries::DAMAGE_TYPE, &blocking.bypassed_by)?,
                    )
                    .nullable("block_sound", optional_sound(&blocking.block_sound)?)
                    .nullable("disabled_sound", optional_sound(&blocking.disable_sound)?)
                    .build()
            }
            Value::Enchantments(enchantments) => self.enchantments(enchantments)?,
            Value::AttributeModifiers(attributes) => {
                hash_list(all(&attributes.modifiers, attribute_modifier)?)
            }
            Value::WritableBookContent(book) => {
                let pages = book.pages.iter();
                map.list("pages", pages.map(|page| filterable(&page.raw, page.filtered.as_ref()))).build()
            }
            Value::WrittenBookContent(book) => {
                let pages = all(&book.pages, |page| {
                    let filtered = match &page.filtered {
                        Some(filtered) => Some(text_component(filtered)?),
                        None => None,
                    };
                    Some(filterable(text_component(&page.raw)?, filtered))
                });
                map.accept("title", filterable(&book.title.raw, book.title.filtered.as_ref()))
                    .accept("author", &book.author)
                    .optional("generation", book.generation, 0)
                    .list("pages", pages?)
                    .optional("resolved", book.resolved, false)
                    .build()
            }
            Value::Profile(profile) => {
                let properties = profile.properties.iter().map(|property| {
                    MapHasher::new()
                        .accept("name", &property.name)
                        .accept("value", &property.value)
                        .nullable("signature", property.signature.as_ref())
                        .build()
                });
                let texture = |key_of: &Option<String>| key_of.as_deref().map(key);
                map.nullable("name", profile.name.as_ref())
                    .nullable("id", profile.uuid.map(hash_uuid))
                    .list("properties", properties)
                    .nullable("texture", texture(&profile.body))
                    .nullable("cape", texture(&profile.cape))
                    .nullable("elytra", texture(&profile.elytra))
                    .nullable("model", profile.slim.map(|slim| if slim { "slim" } else { "wide" }))
                    .build()
            }
            Value::Equippable(equippable) => {
                let slot = match equippable.slot {
                    EquipmentSlot::MainHand => "mainhand",
                    EquipmentSlot::OffHand => "offhand",
                    EquipmentSlot::Boots => "feet",
                    EquipmentSlot::Leggings => "legs",
                    EquipmentSlot::Chestplate => "chest",
                    EquipmentSlot::Helmet => "head",
                    EquipmentSlot::Body => "body",
                    EquipmentSlot::Saddle => "saddle",
                };
                let entities =
                    self.optional_holder_set(JavaRegistries::ENTITY_TYPE, &equippable.allowed_entities)?;
                map.accept("slot", slot)
                    .nullable("equip_sound", optional_sound(&equippable.equip_sound)?)
                    .nullable("asset_id", equippable.model.as_deref().map(key))
                    .nullable("camera_overlay", equippable.camera_overlay.as_deref().map(key))
                    .nullable("allowed_entities", entities)
                    .optional("dispensable", equippable.dispensable, true)
                    .optional("swappable", equippable.swappable, true)
                    .optional("damage_on_hurt", equippable.damage_on_hurt, true)
                    .optional("equip_on_interact", equippable.equip_on_interact, false)
                    .optional("can_be_sheared", equippable.can_be_sheared, false)
                    .nullable("shearing_sound", optional_sound(&equippable.shearing_sound)?)
                    .build()
            }
            Value::Trim(trim) => self.armor_trim(trim)?,
            Value::PotionContents(contents) => {
                let potion = match contents.potion_id {
                    -1 => None,
                    id => Some(potion(id)?),
                };
                map.nullable("potion", potion)
                    .optional("custom_color", contents.custom_color, -1)
                    .list("custom_effects", mob_effects(&contents.custom_effects))
                    .nullable("custom_name", contents.custom_name.as_ref())
                    .build()
            }
            Value::SuspiciousStewEffects(effects) => hash_list(all(effects, suspicious_stew_effect)?),
            Value::Instrument(instrument) => {
                self.holder(JavaRegistries::INSTRUMENT, instrument, direct_instrument)?
            }
            Value::ProvidesTrimMaterial(material) => {
                self.holder(JavaRegistries::TRIM_MATERIAL, material, direct_trim_material)?
            }
            Value::JukeboxPlayable(song) => {
                self.holder(JavaRegistries::JUKEBOX_SONG, song, direct_jukebox_song)?
            }
            Value::TypedEntityData(data) if component == Type::EntityData => self.entity_data(data)?,
            Value::TypedEntityData(data) => block_entity_data(data)?,
            Value::LodestoneTracker(tracker) => {
                let target = tracker.target.as_ref().map(|target| {
                    MapHasher::new()
                        .accept("dimension", key(&target.dimension))
                        .accept("pos", int_array(&[target.x, target.y, target.z]))
                        .build()
                });
                map.nullable("target", target).optional("tracked", tracker.tracked, true).build()
            }
            Value::FireworkExplosion(explosion) => firework_explosion(explosion)?,
            Value::Fireworks(fireworks) => map
                .optional("flight_duration", fireworks.flight_duration as i8, 0)
                .list("explosions", all(&fireworks.explosions, firework_explosion)?)
                .build(),
            Value::BannerPatterns(layers) => hash_list(all(layers, |layer| self.banner_layer(layer))?),
            Value::BlockState(properties) => hash_map(
                properties.iter().map(|(name, value)| (name.hash_code(), value.hash_code())),
            ),
            Value::Bees(bees) => hash_list(all(bees, |bee| self.beehive_occupant(bee))?),
            // The hash of a painting that is in no registry is not possible, on Java neither
            Value::PaintingVariant(painting) => {
                self.entry(JavaRegistries::PAINTING_VARIANT, painting.id()?)?
            }
            Value::Compostable(layers) => map.accept("layers", resolvable(layers)).build(),
            Value::CookingFuel(fuel) => map
                .accept("burn_time", resolvable(&fuel.burn_time))
                .accept("speed_multiplier", resolvable(&fuel.speed_multiplier))
                .build(),
            Value::BrewingFuel(fuel) => map
                .accept("uses", resolvable(&fuel.uses))
                .accept("speed_multiplier", resolvable(&fuel.speed_multiplier))
                .build(),
            Value::MobVisibility(visibility) => {
                let entities = &visibility.targeting_entity_types;
                map.accept("targeting_entity_types", self.holder_set(JavaRegistries::ENTITY_TYPE, entities)?)
                    .accept("visibility", visibility.visibility)
                    .build()
            }
            Value::SignText(sign) => sign_text(sign)?,
        })
    }

    fn int_component(&self, component: Type, value: i32) -> Option<HashCode> {
        match component {
            Type::DamageType => self.entry(JavaRegistries::DAMAGE_TYPE, value),
            Type::WolfVariant => self.entry(JavaRegistries::WOLF_VARIANT, value),
            Type::WolfSoundVariant => self.entry(JavaRegistries::WOLF_SOUND_VARIANT, value),
            Type::PigVariant => self.entry(JavaRegistries::PIG_VARIANT, value),
            Type::PigSoundVariant => self.entry(JavaRegistries::PIG_SOUND_VARIANT, value),
            Type::CowVariant => self.entry(JavaRegistries::COW_VARIANT, value),
            Type::CowSoundVariant => self.entry(JavaRegistries::COW_SOUND_VARIANT, value),
            Type::ChickenVariant => self.entry(JavaRegistries::CHICKEN_VARIANT, value),
            Type::ChickenSoundVariant => self.entry(JavaRegistries::CHICKEN_SOUND_VARIANT, value),
            Type::ZombieNautilusVariant => self.entry(JavaRegistries::ZOMBIE_NAUTILUS_VARIANT, value),
            Type::FrogVariant => self.entry(JavaRegistries::FROG_VARIANT, value),
            Type::CatVariant => self.entry(JavaRegistries::CAT_VARIANT, value),
            Type::CatSoundVariant => self.entry(JavaRegistries::CAT_SOUND_VARIANT, value),
            Type::BlockTransformer => self.entry(JavaRegistries::BLOCK_TRANSFORMER, value),
            Type::ProvidesPotteryPattern => self.entry(JavaRegistries::DECORATED_POT_PATTERN, value),
            Type::Rarity => by_id(RARITIES, value),
            Type::VillagerVariant => {
                variant::VILLAGER.get(usize::try_from(value).ok()?).copied().map(key)
            }
            Type::FoxVariant => by_id(variant::FOX, value),
            Type::SalmonSize => by_id(variant::SALMON, value),
            Type::ParrotVariant => by_id(variant::PARROT, value),
            Type::MooshroomVariant => by_id(variant::MOOSHROOM, value),
            Type::HorseVariant => by_id(variant::HORSE, value),
            Type::LlamaVariant => by_id(variant::LLAMA, value),
            Type::AxolotlVariant => by_id(variant::AXOLOTL, value),
            Type::RabbitVariant => variant::rabbit(value).map(MinecraftHash::hash_code),
            Type::TropicalFishPattern => {
                variant::tropical_fish_pattern(value).map(MinecraftHash::hash_code)
            }
            Type::Dye
            | Type::BaseColor
            | Type::WolfCollar
            | Type::CatCollar
            | Type::SheepColor
            | Type::CushionColor
            | Type::ShulkerColor
            | Type::TropicalFishBaseColor
            | Type::TropicalFishPatternColor => dye_color(value),
            Type::Enchantable => Some(MapHasher::new().accept("value", value).build()),
            Type::VillagerFood => Some(MapHasher::new().accept("nutrition", value).build()),
            _ => Some(value.hash_code()),
        }
    }

    fn item_stack(&self, item: &ItemStackTemplate) -> Option<HashCode> {
        let mut components = Vec::new();
        for (component, value) in item.data_components.iter() {
            components.push((component.key().hash_code(), self.component(component, value)?));
        }
        for component in item.data_components.removed_types() {
            components.push((format!("!{}", component.key()).hash_code(), unit()));
        }
        Some(
            MapHasher::new()
                .accept("id", self.entry(JavaRegistries::ITEM, item.item_id)?)
                .optional("count", item.count, 1)
                .nullable("components", Some(components).filter(|it| !it.is_empty()).map(hash_map))
                .build(),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};
    use std::sync::LazyLock;

    use geyserite_protocol_java::data::{builtin_sound_name, AttributeType, Effect};
    use serde_json::json;

    use super::*;
    use crate::inventory::potion::Potion;
    use crate::registry::java::JavaRegistryKey;
    use crate::registry::Registries;
    use crate::session::cache::registry::JavaRegistryTagCache;

    static REGISTRIES: LazyLock<JavaRegistryProvider> = LazyLock::new(|| {
        Registries::load();
        let entries = ["first", "second", "third"].map(|key| (key, None));
        let registries: Vec<_> = JavaRegistries::NETWORKED.iter().map(|it| (*it, entries.as_slice())).collect();
        let cache = JavaRegistryTagCache::default();
        cache.set_for_test(&registries);
        cache.get()
    });

    fn hash(component: Type, value: Value) -> i32 {
        RegistryHasher { registries: &REGISTRIES }.component(component, &value).expect("a hash").0
    }

    fn id<T>(registry: JavaRegistryKey<T>, name: &str) -> i32 {
        REGISTRIES.registry(registry).id(name).unwrap()
    }

    fn item(name: &str, count: i32, components: &[(Type, Value)]) -> ItemStackTemplate {
        let mut data_components = DataComponents::new();
        for (component, value) in components {
            data_components.put(*component, value.clone());
        }
        ItemStackTemplate { item_id: id(JavaRegistries::ITEM, name), count, data_components }
    }

    fn builtin(name: &str) -> Sound {
        Sound::Builtin((0..).find(|id| builtin_sound_name(*id).unwrap() == name).unwrap())
    }

    fn text(value: serde_json::Value) -> Value {
        Value::TextComponent(value.to_string())
    }

    fn compound<const N: usize>(entries: [(&str, nbtx::Value); N]) -> nbtx::Value {
        nbtx::Value::Compound(entries.into_iter().map(|(key, value)| (key.to_string(), value)).collect())
    }

    // The hashes were generated by vanilla Java for `DataComponentHashers.testHashing`

    #[test]
    fn simple_components() {
        assert_eq!(hash(Type::MaxStackSize, Value::Int(64)), 733160003);
        assert_eq!(hash(Type::MaxDamage, Value::Int(13)), -801733367);
        assert_eq!(hash(Type::Damage, Value::Int(459)), 1211405277);
        assert_eq!(hash(Type::Unbreakable, Value::Unit), -982207288);
        assert_eq!(hash(Type::ItemModel, Value::String("testing".into())), -689946239);
        assert_eq!(hash(Type::Rarity, Value::Int(0)), 75150990);
        assert_eq!(hash(Type::Rarity, Value::Int(2)), -1420566726);
        assert_eq!(hash(Type::Rarity, Value::Int(3)), -292715907);
        assert_eq!(hash(Type::EnchantmentGlintOverride, Value::Bool(true)), -1019818302);
        assert_eq!(hash(Type::EnchantmentGlintOverride, Value::Bool(false)), 828198337);
        assert_eq!(hash(Type::Enchantable, Value::Int(3)), -1834983819);
    }

    #[test]
    fn nbt() {
        let string = |text: &str| nbtx::Value::String(text.to_string());
        let data = compound([
            ("hello", string("g'day")),
            ("nice?", nbtx::Value::Byte(0)),
            ("coolness", nbtx::Value::Byte(100)),
            ("geyser", compound([("is", string("very cool"))])),
            ("a list", nbtx::Value::List(vec![nbtx::Value::List(vec![string("in a list")])])),
        ]);
        assert_eq!(hash(Type::CustomData, Value::Nbt((&data).into())), -385053299);

        let decoration = compound([
            ("type", string("minecraft:player")),
            ("x", nbtx::Value::Double(45.0)),
            ("z", nbtx::Value::Double(67.4)),
            ("rotation", nbtx::Value::Float(39.5)),
        ]);
        let decorations = compound([("test_decoration", decoration)]);
        assert_eq!(hash(Type::MapDecorations, Value::Nbt((&decorations).into())), -625782954);
    }

    #[test]
    fn names() {
        let hash = |value| hash(Type::CustomName, text(value));
        assert_eq!(hash(json!("simple component test!")), 950545066);
        assert_eq!(hash(json!({"translate": "a.translatable"})), 1983484873);
        let styled = json!({"text": "component with *style*", "color": "red", "italic": true});
        assert_eq!(hash(styled), -886479206);
        assert_eq!(
            hash(json!({"text": "component with more stuff", "extra": [{
                "translate": "a.translate.string",
                "fallback": "fallback!",
                "color": "#446688",
                "bold": true,
            }]})),
            -1591253390
        );
    }

    #[test]
    fn attribute_modifiers() {
        let modifier = |attribute: AttributeType, id: &str, amount, operation, slot, display| {
            ItemAttributeModifierEntry {
                attribute: attribute.id() as i32,
                id: id.into(),
                amount,
                operation,
                slot,
                display,
            }
        };
        let hash = |modifiers| {
            hash(Type::AttributeModifiers, Value::AttributeModifiers(ItemAttributeModifiers { modifiers }))
        };
        use AttributeModifierDisplay as Display;
        use AttributeModifierOperation as Operation;
        use EquipmentSlotGroup as Slot;
        assert_eq!(
            hash(vec![
                modifier(
                    AttributeType::AttackDamage,
                    "minecraft:test_modifier_1",
                    2.0,
                    Operation::Add,
                    Slot::Any,
                    Display::Default
                ),
                modifier(
                    AttributeType::JumpStrength,
                    "minecraft:test_modifier_2",
                    4.2,
                    Operation::AddMultipliedTotal,
                    Slot::Head,
                    Display::Hidden
                ),
                modifier(
                    AttributeType::WaypointReceiveRange,
                    "geyser_mc:test_modifier_3",
                    5.4,
                    Operation::AddMultipliedBase,
                    Slot::Feet,
                    Display::Default
                ),
            ]),
            1889444548
        );
        assert_eq!(
            hash(vec![modifier(
                AttributeType::WaypointTransmitRange,
                "geyser_mc:test_modifier_4",
                2.0,
                Operation::Add,
                Slot::Any,
                Display::Override(json!("give me a test").to_string())
            )]),
            1375953017
        );
    }

    #[test]
    fn custom_model_data() {
        let hash = |floats: &[f32], bools: &[bool], strings: &[&str], colors: &[i32]| {
            let data = CustomModelData {
                floats: floats.into(),
                bools: bools.into(),
                strings: strings.iter().map(ToString::to_string).collect(),
                colors: colors.into(),
            };
            hash(Type::CustomModelData, Value::CustomModelData(Box::new(data)))
        };
        assert_eq!(
            hash(&[5.0, 3.0, -1.0], &[false, true, false], &["1", "3", "2"], &[3424, -123, 345]),
            1947635619
        );
        assert_eq!(hash(&[5.03, 3.0, -1.11], &[true, true, false], &["2", "5", "7"], &[]), -512419908);
    }

    #[test]
    fn tooltip_display() {
        let hash = |hide_tooltip, hidden_components, split_lines| {
            let display = TooltipDisplay { hide_tooltip, hidden_components, split_lines };
            hash(Type::TooltipDisplay, Value::TooltipDisplay(Box::new(display)))
        };
        assert_eq!(hash(false, vec![Type::Consumable, Type::Damage], true), -816418453);
        assert_eq!(hash(true, vec![], true), 14016722);
        assert_eq!(hash(false, vec![], true), -982207288);
        // The default isn't part of the hash
        let split = MapHasher::new().accept("split_lines", false).build();
        assert_eq!(hash(false, vec![], false), split.0);
        assert_ne!(split.0, -982207288);
    }

    #[test]
    fn food() {
        let food = |nutrition, saturation, can_always_eat| {
            hash(Type::Food, Value::Food(FoodProperties { nutrition, saturation, can_always_eat }))
        };
        assert_eq!(food(5, 1.4, false), 445786378);
        assert_eq!(food(3, 5.7, true), 1917653498);
        assert_eq!(food(7, 0.15, false), -184166204);

        let effects = [Effect::BadOmen, Effect::Regeneration].map(Effect::ordinal);
        let consumable = Consumable {
            consume_seconds: 2.0,
            animation: 1,
            sound: Some(builtin("item.ominous_bottle.dispose")),
            has_consume_particles: true,
            on_consume_effects: vec![
                ConsumeEffect::RemoveEffects(HolderSet::Direct(effects.into())),
                ConsumeEffect::TeleportRandomly { diameter: 3.0, directional_particles: true },
            ],
        };
        assert_eq!(hash(Type::Consumable, Value::Consumable(Box::new(consumable))), 1742669333);
    }

    #[test]
    fn items_in_items() {
        let remainder = |item| hash(Type::UseRemainder, Value::ItemStack(Box::new(item)));
        assert_eq!(remainder(item("melon", 52, &[])), -1279684916);
        let components =
            [(Type::ItemModel, Value::String("minecraft:testing".into())), (Type::MaxStackSize, Value::Int(44))];
        assert_eq!(remainder(item("pumpkin", 32, &components)), 1991032843);

        // A single item has no count since 26.1
        let single = item("pumpkin", 1, &[]);
        let expected = hash_map([("id".hash_code(), key("pumpkin"))]);
        assert_eq!(remainder(single.clone()), expected.0);

        let melons = item("melon", 24, &[]);
        let melons_hash = HashCode(remainder(melons.clone()));
        assert_eq!(
            hash(Type::BundleContents, Value::ItemStackList(vec![single, melons])),
            hash_list([expected, melons_hash]).0
        );
    }

    #[test]
    fn holder_sets() {
        let tag = |tag: &str| Value::HolderSet(HolderSet::Tag(tag.into()));
        assert_eq!(hash(Type::DamageResistant, tag("minecraft:testing")), -1230493835);
        let items = ["amethyst_block", "pumpkin"].map(|name| id(JavaRegistries::ITEM, name));
        let items = Value::HolderSet(HolderSet::Direct(items.into()));
        assert_eq!(hash(Type::Repairable, items), -36715567);
    }

    #[test]
    fn tools() {
        let tool = |rules, default_mining_speed, damage_per_block, can_destroy_blocks_in_creative| {
            let tool =
                ToolData { rules, default_mining_speed, damage_per_block, can_destroy_blocks_in_creative };
            hash(Type::Tool, Value::Tool(Box::new(tool)))
        };
        assert_eq!(tool(vec![], 5.0, 3, false), -1789071928);
        assert_eq!(tool(vec![], 3.0, 1, true), -7422944);
        let blocks = |names: &[&str]| {
            HolderSet::Direct(names.iter().map(|name| id(JavaRegistries::BLOCK, name)).collect())
        };
        let rule = |blocks, speed, correct_for_drops| ToolRule { blocks, speed, correct_for_drops };
        let rules = vec![
            rule(HolderSet::Tag("minecraft:acacia_logs".into()), None, None),
            rule(blocks(&["jack_o_lantern", "wall_torch"]), Some(4.2), Some(true)),
            rule(blocks(&["pumpkin"]), Some(7.0), Some(false)),
        ];
        assert_eq!(tool(rules, 1.0, 1, true), 2103678261);

        let weapon = |item_damage_per_attack, disable_blocking_for_seconds| {
            let weapon = Weapon { item_damage_per_attack, disable_blocking_for_seconds };
            hash(Type::Weapon, Value::Weapon(weapon))
        };
        assert_eq!(weapon(5, 2.0), -154556976);
        assert_eq!(weapon(1, 7.3), 885347995);
    }

    #[test]
    fn equippable() {
        let default = |slot| Equippable {
            slot,
            equip_sound: None,
            model: None,
            camera_overlay: None,
            allowed_entities: None,
            dispensable: true,
            swappable: true,
            damage_on_hurt: true,
            equip_on_interact: false,
            can_be_sheared: false,
            shearing_sound: None,
        };
        let hash = |equippable| hash(Type::Equippable, Value::Equippable(Box::new(equippable)));
        assert_eq!(hash(default(EquipmentSlot::Body)), 1294431019);
        assert_eq!(hash(default(EquipmentSlot::Helmet)), 497790992);
        assert_eq!(
            hash(Equippable {
                equip_sound: Some(builtin("item.armor.equip_chain")),
                model: Some("minecraft:testing".into()),
                can_be_sheared: true,
                shearing_sound: Some(builtin("item.bone_meal.use")),
                ..default(EquipmentSlot::Body)
            }),
            -801616214
        );
        assert_eq!(
            hash(Equippable {
                equip_sound: Some(builtin("ambient.cave")),
                dispensable: false,
                damage_on_hurt: false,
                shearing_sound: Some(Sound::Custom { name: "testing_equippable".into(), range: Some(10.0) }),
                ..default(EquipmentSlot::Body)
            }),
            -1145684769
        );
        assert_eq!(
            hash(Equippable {
                equip_sound: Some(builtin("entity.breeze.wind_burst")),
                camera_overlay: Some("minecraft:testing".into()),
                allowed_entities: Some(HolderSet::Direct(vec![0])),
                dispensable: false,
                damage_on_hurt: false,
                can_be_sheared: true,
                shearing_sound: Some(builtin("block.netherite_block.place")),
                ..default(EquipmentSlot::Body)
            }),
            -115079770
        );
        assert_eq!(
            hash(Equippable {
                allowed_entities: Some(HolderSet::Tag("minecraft:aquatic".into())),
                ..default(EquipmentSlot::Helmet)
            }),
            264760955
        );
    }

    #[test]
    fn potions() {
        let contents = |potion_id, custom_color, effect: Option<(Effect, [i32; 2], [bool; 3])>, name: Option<&str>| {
            let effects = effect.map(|(effect, [amplifier, duration], [ambient, show_particles, show_icon])| {
                let details = MobEffectDetails {
                    amplifier,
                    duration,
                    ambient,
                    show_particles,
                    show_icon,
                    hidden_effect: None,
                };
                MobEffectInstance { effect, details }
            });
            let contents = PotionContents {
                potion_id,
                custom_color,
                custom_effects: effects.into_iter().collect(),
                custom_name: name.map(str::to_string),
            };
            hash(Type::PotionContents, Value::PotionContents(Box::new(contents)))
        };
        let fire_resistance = Potion::FireResistance.to_component().potion_id;
        assert_eq!(contents(fire_resistance, -1, None, None), -772576502);
        assert_eq!(
            contents(-1, 20, Some((Effect::ConduitPower, [0, 0], [false, true, true])), None),
            -902075187
        );
        assert_eq!(
            contents(-1, 96, Some((Effect::JumpBoost, [57, 17], [true, false, false])), None),
            -17231244
        );
        assert_eq!(
            contents(-1, 87, Some((Effect::Speed, [29, 1004], [false, true, true])), Some("testing")),
            2007296036
        );
    }

    #[test]
    fn lodestone_tracker() {
        let target = GlobalPos { dimension: "minecraft:overworld".into(), x: 5, y: 6, z: 7 };
        let hash = |target, tracked| {
            hash(Type::LodestoneTracker, Value::LodestoneTracker(Box::new(LodestoneTracker { target, tracked })))
        };
        assert_eq!(hash(Some(target), true), 63561894);
        assert_eq!(hash(None, false), 1595667667);
    }

    // The rest has no hashes of vanilla, so these compare with the map that vanilla's codec writes

    #[test]
    fn registry_entries_are_hashed_by_their_key() {
        let second = "minecraft:second".hash_code().0;
        for component in [
            Type::DamageType,
            Type::WolfVariant,
            Type::WolfSoundVariant,
            Type::PigVariant,
            Type::PigSoundVariant,
            Type::CowVariant,
            Type::CowSoundVariant,
            Type::ChickenVariant,
            Type::ChickenSoundVariant,
            Type::ZombieNautilusVariant,
            Type::FrogVariant,
            Type::CatVariant,
            Type::CatSoundVariant,
            Type::BlockTransformer,
            Type::ProvidesPotteryPattern,
        ] {
            assert_eq!(hash(component, Value::Int(1)), second, "{}", component.key());
        }
        assert_eq!(hash(Type::PaintingVariant, Value::PaintingVariant(Box::new(Holder::RegistryId(1)))), second);
        assert_eq!(hash(Type::Instrument, Value::Instrument(Box::new(Holder::RegistryId(1)))), second);
        assert_eq!(hash(Type::VillagerVariant, Value::Int(2)), "minecraft:plains".hash_code().0);
        assert_eq!(hash(Type::FoxVariant, Value::Int(1)), "snow".hash_code().0);
        assert_eq!(hash(Type::SheepColor, Value::Int(3)), "light_blue".hash_code().0);

        let enchantments = ItemEnchantments {
            enchantments: vec![Enchantment { id: 2, level: 3 }, Enchantment { id: 0, level: 1 }],
        };
        let expected = MapHasher::new().accept("minecraft:third", 3).accept("minecraft:first", 1).build();
        assert_eq!(hash(Type::Enchantments, Value::Enchantments(enchantments)), expected.0);

        let trim = ArmorTrim { material: Holder::RegistryId(0), pattern: Holder::RegistryId(1) };
        let expected = MapHasher::new()
            .accept("material", "minecraft:first")
            .accept("pattern", "minecraft:second")
            .build();
        assert_eq!(hash(Type::Trim, Value::Trim(Box::new(trim))), expected.0);
    }

    #[test]
    fn containers_skip_their_empty_slots() {
        let stone = item("stone", 2, &[]);
        let stone_hash = MapHasher::new().accept("id", "minecraft:stone").accept("count", 2).build();
        let expected = hash_list([MapHasher::new().accept("slot", 1).accept("item", stone_hash).build()]);
        assert_eq!(hash(Type::Container, Value::Container(vec![None, Some(stone)])), expected.0);
    }

    #[test]
    fn components_of_java_26_4() {
        let brick = item("brick", 1, &[]);
        let pot = PotDecorations { left: Some(brick), ..Default::default() };
        let brick = MapHasher::new().accept("id", "minecraft:brick").build();
        let expected = MapHasher::new().accept("left", brick).build();
        assert_eq!(hash(Type::PotDecorations, Value::PotDecorations(Box::new(pot))), expected.0);

        let fuel = CookingFuel {
            burn_time: Resolvable::Constant(200),
            speed_multiplier: Resolvable::Key("minecraft:fast".into()),
        };
        let expected = MapHasher::new().accept("burn_time", 200).accept("speed_multiplier", "minecraft:fast").build();
        assert_eq!(hash(Type::CookingFuel, Value::CookingFuel(Box::new(fuel))), expected.0);
        let expected = MapHasher::new().accept("layers", 2).build();
        assert_eq!(hash(Type::Compostable, Value::Compostable(Resolvable::Constant(2))), expected.0);
        let expected = MapHasher::new().accept("nutrition", 4).build();
        assert_eq!(hash(Type::VillagerFood, Value::Int(4)), expected.0);

        let visibility =
            MobVisibility { targeting_entity_types: HolderSet::Tag("minecraft:undead".into()), visibility: 0.5 };
        let expected =
            MapHasher::new().accept("targeting_entity_types", "#minecraft:undead").accept("visibility", 0.5f32).build();
        assert_eq!(hash(Type::MobVisibility, Value::MobVisibility(Box::new(visibility))), expected.0);

        let line = |text: &str| serde_json::json!(text).to_string();
        let sign = SignText {
            messages: ["a", "b", "", ""].map(line),
            filtered_messages: None,
            color: 15,
            has_glowing_text: true,
        };
        let expected = MapHasher::new()
            .accept("messages", hash_list(["a", "b", "", ""].map(MinecraftHash::hash_code)))
            .accept("color", "black")
            .accept("has_glowing_text", true)
            .build();
        assert_eq!(hash(Type::SignTextFront, Value::SignText(Box::new(sign))), expected.0);

        // Both kinds of animations have the same defaults
        let animation = SwingAnimation { animation_type: SwingAnimationType::Stab, duration: 6 };
        let expected = MapHasher::new().accept("type", "stab").build();
        for component in [Type::AttackAnimation, Type::InteractAnimation] {
            assert_eq!(hash(component, Value::SwingAnimation(animation)), expected.0);
        }
        let behavior = |tag: nbtx::Value| hash(Type::DispenseBehavior, Value::Nbt((&tag).into()));
        assert_eq!(behavior(nbtx::Value::String("boat".into())), "minecraft:boat".hash_code().0);
    }

    #[test]
    fn removed_components_of_an_inner_item() {
        let mut stone = item("stone", 1, &[]);
        stone.data_components.mark_removed(Type::MaxStackSize);
        let components = MapHasher::new().accept("!minecraft:max_stack_size", unit()).build();
        let expected = MapHasher::new().accept("id", "minecraft:stone").accept("components", components);
        assert_eq!(
            hash(Type::UseRemainder, Value::ItemStack(Box::new(stone))),
            expected.build().0
        );
    }

    #[test]
    fn predicates() {
        let predicate = |tag: &str, nbt| BlockPredicate {
            blocks: Some(HolderSet::Tag(tag.into())),
            properties: None,
            nbt,
            components: DataComponentMatchers::default(),
        };
        let hash = |predicates| {
            hash(Type::CanBreak, Value::AdventureModePredicate(AdventureModePredicate { predicates }))
        };
        let flowers = MapHasher::new().accept("blocks", "#minecraft:flowers").build();
        let air = MapHasher::new().accept("blocks", "#minecraft:air").accept("nbt", "{a:1b}").build();
        let nbt = (&compound([("a", nbtx::Value::Byte(1))])).into();
        assert_eq!(hash(vec![predicate("flowers", None)]), flowers.0);
        assert_eq!(
            hash(vec![predicate("flowers", None), predicate("air", Some(nbt))]),
            hash_list([flowers, air]).0
        );
    }

    #[test]
    fn block_entities_keep_their_data_next_to_the_id() {
        let data = TypedEntityData { type_id: 3, tag: (&compound([("Lock", nbtx::Value::Short(4))])).into() };
        let expected = MapHasher::new().accept("id", "minecraft:ender_chest").accept("Lock", 4i16).build();
        assert_eq!(hash(Type::BlockEntityData, Value::TypedEntityData(Box::new(data))), expected.0);
    }

    #[test]
    fn profiles() {
        let profile = ResolvableProfile {
            name: Some("Bob".into()),
            uuid: Some(uuid::Uuid::from_u128(1)),
            properties: vec![ProfileProperty { name: "textures".into(), value: "x".into(), signature: None }],
            slim: Some(true),
            ..Default::default()
        };
        let property = MapHasher::new().accept("name", "textures").accept("value", "x").build();
        let expected = MapHasher::new()
            .accept("name", "Bob")
            .accept("id", int_array(&[0, 0, 0, 1]))
            .accept("properties", hash_list([property]))
            .accept("model", "slim")
            .build();
        assert_eq!(hash(Type::Profile, Value::Profile(Box::new(profile))), expected.0);
    }

    #[test]
    fn default_values_are_left_out() {
        let blocking = BlocksAttacks {
            block_delay_seconds: 0.0,
            disable_cooldown_scale: 1.0,
            damage_reductions: vec![DamageReduction {
                horizontal_blocking_angle: 90.0,
                damage_type: None,
                base: 0.0,
                factor: 1.0,
            }],
            item_damage: ItemDamageFunction { threshold: 1.0, base: 0.0, factor: 1.0 },
            bypassed_by: None,
            block_sound: None,
            disable_sound: None,
        };
        assert_eq!(hash(Type::BlocksAttacks, Value::BlocksAttacks(Box::new(blocking))), unit().0);
        assert_eq!(hash(Type::BlockState, Value::BlockState(BTreeMap::new())), unit().0);
    }

    #[test]
    fn a_stack_has_the_hashes_of_its_patch() {
        assert!(hash_stack(&REGISTRIES, &GeyserItemStack::EMPTY).is_none());

        let unpatched = hash_stack(&REGISTRIES, &GeyserItemStack::new(1, 64)).unwrap();
        assert_eq!((unpatched.item_id, unpatched.count), (1, 64));
        assert!(unpatched.added_components.is_empty() && unpatched.removed_components.is_empty());

        let mut patch = DataComponents::new();
        patch.put(Type::Damage, Value::Int(459));
        patch.put(Type::CustomName, text(json!("simple component test!")));
        patch.put(Type::CreativeSlotLock, Value::Unit);
        patch.mark_removed(Type::Lore);
        let hashed = hash_stack(&REGISTRIES, &GeyserItemStack::with_data_components(1, 1, patch)).unwrap();
        let added: HashMap<_, _> = hashed.added_components.into_iter().collect();
        assert_eq!(
            added,
            HashMap::from([(Type::Damage as i32, 1211405277), (Type::CustomName as i32, 950545066)])
        );
        assert_eq!(hashed.removed_components, [Type::Lore as i32]);
    }

    #[test]
    fn ids_that_do_not_exist_have_no_hash() {
        let mut patch = DataComponents::new();
        patch.put(Type::WolfVariant, Value::Int(3));
        let hashed = hash_stack(&REGISTRIES, &GeyserItemStack::with_data_components(1, 1, patch)).unwrap();
        assert!(hashed.added_components.is_empty());
    }
}
