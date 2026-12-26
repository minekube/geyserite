//! Hashes everything that is made of registry entries, which are hashed by their key
//!
//! Ported from: org/geysermc/geyser/item/hashing/RegistryHasher.java
//! Ported from: org/geysermc/geyser/item/hashing/data/ConsumeEffectType.java

use geyserite_protocol_java::data::level::BlockEntityType;
use geyserite_protocol_java::data::component::*;
use geyserite_protocol_java::data::{AttributeType, Effect, Sound};
use nbtx::Value;

use super::component_hasher::text_component;
use super::data::FireworkExplosionShape;
use super::encoder::{hash_list, hash_map, key, HashCode, MinecraftHash};
use super::map_hasher::MapHasher;
use crate::inventory::banner::DyeColor;
use crate::inventory::potion::Potion;
use crate::registry::java::{JavaRegistries, JavaRegistryKey, JavaRegistryProvider};

/// Everything returns `None` if a part of the value doesn't exist on Java
pub struct RegistryHasher<'a> {
    pub registries: &'a JavaRegistryProvider,
}

pub fn by_id(names: &[&str], id: i32) -> Option<HashCode> {
    Some(names.get(usize::try_from(id).ok()?)?.hash_code())
}

pub fn dye_color(id: i32) -> Option<HashCode> {
    let color = DyeColor::from_id(u8::try_from(id).ok()?)?;
    Some(color.java_identifier().hash_code())
}

pub fn potion(id: i32) -> Option<HashCode> {
    Potion::from_java_id(id).map(|potion| potion.java_identifier().hash_code())
}

pub fn sound(sound: &Sound) -> Option<HashCode> {
    match sound {
        Sound::Builtin(_) => sound.builtin_name().map(key),
        Sound::Custom { name, range } => {
            Some(MapHasher::new().accept("sound_id", key(name)).nullable("range", *range).build())
        }
    }
}

/// The effect of an ID, `EFFECT` and `EFFECT_ID` in Java
fn effect(id: i32) -> Option<HashCode> {
    Effect::from_id(id).map(|effect| key(effect.name()))
}

fn mob_effect(MobEffectInstance { effect, details }: &MobEffectInstance) -> HashCode {
    // Hidden effects can't be hashed, and `show_icon` has no default
    MapHasher::new()
        .accept("id", key(effect.name()))
        .optional("amplifier", details.amplifier as i8, 0)
        .optional("duration", details.duration, 0)
        .optional("ambient", details.ambient, false)
        .optional("show_particles", details.show_particles, true)
        .accept("show_icon", details.show_icon)
        .build()
}

pub fn mob_effects(effects: &[MobEffectInstance]) -> Vec<HashCode> {
    effects.iter().map(mob_effect).collect()
}

pub fn suspicious_stew_effect(stew: &SuspiciousStewEffect) -> Option<HashCode> {
    let map = MapHasher::new().accept("id", effect(stew.mob_effect_id)?);
    Some(map.optional("duration", stew.duration, 160).build())
}

pub fn firework_explosion(explosion: &FireworkExplosion) -> Option<HashCode> {
    let shape = FireworkExplosionShape::values().get(usize::try_from(explosion.shape_id).ok()?)?;
    Some(
        MapHasher::new()
            .accept("shape", shape.to_java_identifier())
            .list("colors", &explosion.colors)
            .list("fade_colors", &explosion.fade_colors)
            .optional("has_trail", explosion.has_trail, false)
            .optional("has_twinkle", explosion.has_twinkle, false)
            .build(),
    )
}

pub fn attribute_modifier(entry: &ItemAttributeModifierEntry) -> Option<HashCode> {
    let attribute = AttributeType::from_id(u32::try_from(entry.attribute).ok()?)?;
    let operation = match entry.operation {
        AttributeModifierOperation::Add => "add_value",
        AttributeModifierOperation::AddMultipliedBase => "add_multiplied_base",
        AttributeModifierOperation::AddMultipliedTotal => "add_multiplied_total",
    };
    let slot = match entry.slot {
        EquipmentSlotGroup::Any => "any",
        EquipmentSlotGroup::MainHand => "mainhand",
        EquipmentSlotGroup::OffHand => "offhand",
        EquipmentSlotGroup::Hand => "hand",
        EquipmentSlotGroup::Feet => "feet",
        EquipmentSlotGroup::Legs => "legs",
        EquipmentSlotGroup::Chest => "chest",
        EquipmentSlotGroup::Head => "head",
        EquipmentSlotGroup::Armor => "armor",
        EquipmentSlotGroup::Body => "body",
        EquipmentSlotGroup::Saddle => "saddle",
    };
    let display = match &entry.display {
        AttributeModifierDisplay::Default => None,
        AttributeModifierDisplay::Hidden => Some(MapHasher::new().accept("type", "hidden")),
        AttributeModifierDisplay::Override(text) => {
            Some(MapHasher::new().accept("type", "override").accept("value", text_component(text)?))
        }
    };
    Some(
        MapHasher::new()
            .accept("type", key(attribute.identifier()))
            .accept("id", key(&entry.id))
            .accept("amount", entry.amount)
            .accept("operation", operation)
            .optional("slot", slot, "any")
            .nullable("display", display.map(MapHasher::build))
            .build(),
    )
}

pub fn kinetic_weapon_condition(condition: &KineticWeaponCondition) -> HashCode {
    MapHasher::new()
        .accept("max_duration_ticks", condition.max_duration_ticks)
        .optional("min_speed", condition.min_speed, 0.0)
        .optional("min_relative_speed", condition.min_relative_speed, 0.0)
        .build()
}

pub fn item_damage_function(function: &ItemDamageFunction) -> HashCode {
    MapHasher::new()
        .accept("threshold", function.threshold)
        .accept("base", function.base)
        .accept("factor", function.factor)
        .build()
}

/// An entity or a block entity, both of which have the ID of their type next to their data
fn typed_entity_data(id: HashCode, data: &TypedEntityData) -> Option<HashCode> {
    Some(MapHasher::new().accept("id", id).inline_nbt(&data.tag.values().ok()?).build())
}

pub fn block_entity_data(data: &TypedEntityData) -> Option<HashCode> {
    let mut name = String::new();
    for character in BlockEntityType::from_id(data.type_id)?.name().chars() {
        if character.is_uppercase() && !name.is_empty() {
            name.push('_');
        }
        name.push(character.to_ascii_lowercase());
    }
    typed_entity_data(key(&name), data)
}

pub fn direct_instrument(instrument: &Instrument) -> Option<HashCode> {
    Some(
        MapHasher::new()
            .accept("sound_event", sound(&instrument.sound_event)?)
            .accept("use_duration", instrument.use_duration)
            .accept("range", instrument.range)
            .optional("durability_damage", instrument.durability_damage, 0)
            .accept("description", text_component(&instrument.description)?)
            .build(),
    )
}

pub fn resolvable<T: MinecraftHash>(value: &Resolvable<T>) -> HashCode {
    match value {
        Resolvable::Constant(value) => value.hash_code(),
        Resolvable::Key(provider) => key(provider),
    }
}

pub fn sign_text(sign: &SignText) -> Option<HashCode> {
    let lines = |lines: &[String; 4]| -> Option<Vec<_>> { lines.iter().map(|line| text_component(line)).collect() };
    let filtered = match &sign.filtered_messages {
        Some(filtered) => Some(hash_list(lines(filtered)?)),
        None => None,
    };
    Some(
        MapHasher::new()
            .accept("messages", hash_list(lines(&sign.messages)?))
            .nullable("filtered_messages", filtered)
            .accept("color", dye_color(sign.color)?)
            .accept("has_glowing_text", sign.has_glowing_text)
            .build(),
    )
}

pub fn direct_jukebox_song(song: &JukeboxSong) -> Option<HashCode> {
    Some(
        MapHasher::new()
            .accept("sound_event", sound(&song.sound_event)?)
            .accept("description", text_component(&song.description)?)
            .accept("length_in_seconds", song.length_in_seconds)
            .accept("comparator_output", song.comparator_output)
            .build(),
    )
}

pub fn direct_trim_material(material: &TrimMaterial) -> Option<HashCode> {
    Some(
        MapHasher::new()
            .accept("palette_id", key(&material.palette_id))
            .accept("description", text_component(&material.description)?)
            .build(),
    )
}

fn direct_trim_pattern(pattern: &TrimPattern) -> Option<HashCode> {
    Some(
        MapHasher::new()
            .accept("asset_id", key(&pattern.asset_id))
            .accept("description", text_component(&pattern.description)?)
            .accept("decal", pattern.decal)
            .build(),
    )
}

fn direct_banner_pattern(pattern: &BannerPattern) -> Option<HashCode> {
    Some(
        MapHasher::new()
            .accept("asset_id", key(&pattern.asset_id))
            .accept("translation_key", &pattern.translation_key)
            .build(),
    )
}

impl RegistryHasher<'_> {
    pub fn entry<R>(&self, registry: JavaRegistryKey<R>, id: i32) -> Option<HashCode> {
        self.registries.registry(registry).key(id).map(key)
    }

    pub fn holder<R, T>(
        &self,
        registry: JavaRegistryKey<R>,
        holder: &Holder<T>,
        direct: fn(&T) -> Option<HashCode>,
    ) -> Option<HashCode> {
        match holder {
            Holder::RegistryId(id) => self.entry(registry, *id),
            Holder::Custom(value) => direct(value),
        }
    }

    pub fn holder_set<R>(&self, registry: JavaRegistryKey<R>, holders: &HolderSet) -> Option<HashCode> {
        holder_set(holders, |id| self.entry(registry, id))
    }

    /// Like [`Self::holder_set`], but keeps `None` if there is no set
    pub fn optional_holder_set<R>(
        &self,
        registry: JavaRegistryKey<R>,
        holders: &Option<HolderSet>,
    ) -> Option<Option<HashCode>> {
        match holders {
            Some(holders) => self.holder_set(registry, holders).map(Some),
            None => Some(None),
        }
    }

    pub fn enchantments(&self, enchantments: &ItemEnchantments) -> Option<HashCode> {
        let entries = enchantments.enchantments.iter();
        let entries: Option<Vec<_>> = entries
            .map(|Enchantment { id, level }| {
                Some((self.entry(JavaRegistries::ENCHANTMENT, *id)?, level.hash_code()))
            })
            .collect();
        entries.map(hash_map)
    }

    /// A predicate on its own is not in a list. Those for properties and components are too
    /// complicated for Java as well.
    pub fn adventure_mode_predicate(&self, predicate: &AdventureModePredicate) -> Option<HashCode> {
        let predicates: Option<Vec<_>> = predicate
            .predicates
            .iter()
            .map(|predicate| {
                let blocks = self.optional_holder_set(JavaRegistries::BLOCK, &predicate.blocks)?;
                let nbt = predicate.nbt.as_ref().map(RawNbt::values).transpose().ok()?;
                Some(
                    MapHasher::new()
                        .nullable("blocks", blocks)
                        .nullable("nbt", nbt.as_ref().map(nbt_string))
                        .build(),
                )
            })
            .collect();
        Some(match predicates?.as_slice() {
            [predicate] => *predicate,
            predicates => hash_list(predicates.iter().copied()),
        })
    }

    pub fn tool_rule(&self, rule: &ToolRule) -> Option<HashCode> {
        Some(
            MapHasher::new()
                .accept("blocks", self.holder_set(JavaRegistries::BLOCK, &rule.blocks)?)
                .nullable("speed", rule.speed)
                .nullable("correct_for_drops", rule.correct_for_drops)
                .build(),
        )
    }

    pub fn damage_reduction(&self, reduction: &DamageReduction) -> Option<HashCode> {
        let types = self.optional_holder_set(JavaRegistries::DAMAGE_TYPE, &reduction.damage_type)?;
        Some(
            MapHasher::new()
                .optional("horizontal_blocking_angle", reduction.horizontal_blocking_angle, 90.0)
                .nullable("type", types)
                .accept("base", reduction.base)
                .accept("factor", reduction.factor)
                .build(),
        )
    }

    pub fn armor_trim(&self, trim: &ArmorTrim) -> Option<HashCode> {
        let material =
            self.holder(JavaRegistries::TRIM_MATERIAL, &trim.material, direct_trim_material)?;
        let pattern = self.holder(JavaRegistries::TRIM_PATTERN, &trim.pattern, direct_trim_pattern)?;
        Some(MapHasher::new().accept("material", material).accept("pattern", pattern).build())
    }

    pub fn banner_layer(&self, layer: &BannerPatternLayer) -> Option<HashCode> {
        let pattern =
            self.holder(JavaRegistries::BANNER_PATTERN, &layer.pattern, direct_banner_pattern)?;
        Some(MapHasher::new().accept("pattern", pattern).accept("color", dye_color(layer.color_id)?).build())
    }

    pub fn entity_data(&self, data: &TypedEntityData) -> Option<HashCode> {
        typed_entity_data(self.entry(JavaRegistries::ENTITY_TYPE, data.type_id)?, data)
    }

    pub fn beehive_occupant(&self, bee: &BeehiveOccupant) -> Option<HashCode> {
        Some(
            MapHasher::new()
                .accept("entity_data", self.entity_data(&bee.entity_data)?)
                .accept("ticks_in_hive", bee.ticks_in_hive)
                .accept("min_ticks_in_hive", bee.min_ticks_in_hive)
                .build(),
        )
    }
}

fn holder_set(holders: &HolderSet, entry: impl Fn(i32) -> Option<HashCode>) -> Option<HashCode> {
    match holders {
        HolderSet::Tag(tag) if tag.contains(':') => Some(format!("#{tag}").hash_code()),
        HolderSet::Tag(tag) => Some(format!("#minecraft:{tag}").hash_code()),
        HolderSet::Direct(ids) => match ids.as_slice() {
            [id] => entry(*id),
            ids => ids.iter().copied().map(entry).collect::<Option<Vec<_>>>().map(hash_list),
        },
    }
}

pub fn consume_effect(consume_effect: &ConsumeEffect) -> Option<HashCode> {
    let map = MapHasher::new();
    let map = match consume_effect {
        ConsumeEffect::ApplyEffects { effects, probability } => map
            .accept("type", key("apply_effects"))
            .accept("effects", hash_list(mob_effects(effects)))
            .optional("probability", *probability, 1.0),
        ConsumeEffect::RemoveEffects(effects) => {
            map.accept("type", key("remove_effects")).accept("effects", holder_set(effects, effect)?)
        }
        ConsumeEffect::ClearAllEffects => map.accept("type", key("clear_all_effects")),
        ConsumeEffect::TeleportRandomly { diameter, directional_particles } => map
            .accept("type", key("teleport_randomly"))
            .optional("diameter", *diameter, 16.0)
            .optional("directional_particles", *directional_particles, true),
        ConsumeEffect::PlaySound(played) => {
            map.accept("type", key("play_sound")).accept("sound", sound(played)?)
        }
    };
    Some(map.build())
}

/// The text of NBT, without any spaces
///
/// Ported from: `MinecraftHasher.nbtObjectToCompressedString`, `NbtUtils.toString`
fn nbt_string(value: &Value) -> String {
    let join = |values: Vec<String>, separator: &str| values.join(separator);
    match value {
        Value::Compound(map) => {
            let mut entries: Vec<_> = map.iter().collect();
            entries.sort_unstable_by_key(|(key, _)| *key);
            let entries = entries.into_iter().map(|(key, value)| {
                let quote = if key.contains(' ') { "\"" } else { "" };
                format!("{quote}{key}{quote}:{}", nbt_string(value))
            });
            format!("{{{}}}", join(entries.collect(), ","))
        }
        Value::List(values) => format!("[{}]", join(values.iter().map(nbt_string).collect(), ",")),
        Value::EmptyList(_) => "[]".to_string(),
        Value::Byte(value) => format!("{value}b"),
        Value::Short(value) => format!("{value}s"),
        Value::Int(value) => format!("{value}i"),
        Value::Long(value) => format!("{value}l"),
        Value::Float(value) => format!("{}f", java_decimal(*value)),
        Value::Double(value) => format!("{}d", java_decimal(*value)),
        Value::String(value) => format!("\"{value}\""),
        Value::ByteArray(bytes) => {
            format!("0x{}", bytes.iter().map(|byte| format!("{byte:02X}")).collect::<String>())
        }
        Value::IntArray(ints) => {
            format!("[ {} ]", join(ints.iter().map(|int| format!("{int}i")).collect(), ", "))
        }
        Value::LongArray(longs) => {
            format!("[ {} ]", join(longs.iter().map(|long| format!("{long}l")).collect(), ", "))
        }
    }
}

/// A decimal number as Java writes it, with an exponent if it's very large or small
pub fn java_decimal<T: Copy + Into<f64> + std::fmt::Debug + std::fmt::UpperExp>(number: T) -> String {
    let size = number.into().abs();
    if size == 0.0 || (1e-3..1e7).contains(&size) {
        return format!("{number:?}");
    }
    let number = format!("{number:E}");
    match number.split_once('E') {
        Some((digits, exponent)) if !digits.contains('.') => format!("{digits}.0E{exponent}"),
        _ => number,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compound<const N: usize>(entries: [(&str, Value); N]) -> Value {
        Value::Compound(entries.into_iter().map(|(key, value)| (key.to_string(), value)).collect())
    }

    #[test]
    fn nbt_as_text() {
        let tag = compound([
            ("wawawa", Value::Byte(1)),
            ("blah blah", Value::Float(0.5)),
            ("Items", Value::List(vec![compound([("id", Value::String("minecraft:diamond".into()))])])),
        ]);
        assert_eq!(nbt_string(&tag), r#"{Items:[{id:"minecraft:diamond"}],"blah blah":0.5f,wawawa:1b}"#);
        assert_eq!(nbt_string(&Value::IntArray(vec![1, 2])), "[ 1i, 2i ]");
        assert_eq!(nbt_string(&Value::ByteArray(vec![10, 255])), "0x0AFF");
    }

    #[test]
    fn decimals_look_like_in_java() {
        assert_eq!(java_decimal(5.0f32), "5.0");
        assert_eq!(java_decimal(1e7f64), "1.0E7");
        assert_eq!(java_decimal(1.25e-5f64), "1.25E-5");
        assert_eq!(java_decimal(0.0f64), "0.0");
    }
}
