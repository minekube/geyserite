//! How item stacks and their data components are read and written
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/ItemTypes.java
//! Ported from: org/geysermc/mcprotocollib/protocol/codec/MinecraftTypes.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/item/component/ItemTypes.java

use bytes::{Buf, BufMut, Bytes, BytesMut};
use uuid::Uuid;

use super::component::*;
use super::{Effect, NbtComponentSerializer, Sound};
use crate::{memory, nesting};
use crate::packet::{write_string, write_varint};

type Result<T> = std::result::Result<T, ComponentReadError>;

fn invalid(message: impl std::fmt::Display) -> ComponentReadError {
    ComponentReadError::InvalidData(message.to_string())
}

/// Something that components are made of
trait Wire: Sized {
    fn read(buf: &mut Bytes) -> Result<Self>;
    fn write(&self, buf: &mut BytesMut);
}

/// Implements [`Wire`] for a struct, whose fields are listed in the order they are sent in. The
/// ones with an `as` use that module and not the implementation of their type.
macro_rules! wire {
    ($($type:ident { $($field:ident $(as $codec:ident)?),* $(,)? })*) => {$(
        impl Wire for $type {
            fn read(buf: &mut Bytes) -> Result<Self> {
                Ok(Self { $($field: wire!(@read buf $($codec)?),)* })
            }

            fn write(&self, buf: &mut BytesMut) {
                $(wire!(@write buf, self.$field $(, $codec)?);)*
            }
        }
    )*};
    (@read $buf:ident) => { Wire::read($buf)? };
    (@read $buf:ident $codec:ident) => { $codec::read($buf)? };
    (@write $buf:ident, $value:expr) => { Wire::write(&$value, $buf) };
    (@write $buf:ident, $value:expr, $codec:ident) => { $codec::write(&$value, $buf) };
}

wire! {
    UseEffects { can_sprint, interact_vibrations, speed_multiplier }
    ItemEnchantments { enchantments as enchantments }
    AdventureModePredicate { predicates }
    BlockPredicate { blocks, properties, nbt as optional_compound, components }
    PartialComponentMatcher { is_predicate, id, value as compound }
    ToolData { rules, default_mining_speed, damage_per_block, can_destroy_blocks_in_creative }
    ToolRule { blocks, speed, correct_for_drops }
    Weapon { item_damage_per_attack, disable_blocking_for_seconds }
    AttackRange {
        min_reach, max_reach, min_creative_reach, max_creative_reach, hitbox_margin, mob_factor,
    }
    Equippable {
        slot, equip_sound, model as optional_key, camera_overlay as optional_key,
        allowed_entities, dispensable, swappable, damage_on_hurt, equip_on_interact, can_be_sheared, shearing_sound,
    }
    BlocksAttacks {
        block_delay_seconds, disable_cooldown_scale, damage_reductions, item_damage, bypassed_by,
        block_sound, disable_sound,
    }
    DamageReduction { horizontal_blocking_angle, damage_type, base, factor }
    ItemDamageFunction { threshold, base, factor }
    PiercingWeapon { deals_knockback, dismounts, sound, hit_sound }
    KineticWeapon {
        contact_cooldown_ticks, delay_ticks, dismount_conditions, knockback_conditions,
        damage_conditions, forward_movement, damage_multiplier, sound, hit_sound,
    }
    KineticWeaponCondition { max_duration_ticks, min_speed, min_relative_speed }
    SwingAnimation { animation_type, duration }
    PotDecorations { back, left, right, front }
    CookingFuel { burn_time, speed_multiplier }
    BrewingFuel { uses, speed_multiplier }
    MobVisibility { targeting_entity_types, visibility }
    SignText {
        messages as messages, filtered_messages as optional_messages, color, has_glowing_text,
    }
    ItemAttributeModifiers { modifiers }
    ItemAttributeModifierEntry { attribute, id as key, amount, operation, slot, display }
    TooltipDisplay { split_lines, hide_tooltip, hidden_components }
    CustomModelData { floats, bools, strings, colors as ints }
    FoodProperties { nutrition, saturation, can_always_eat }
    Consumable { consume_seconds, animation, sound, has_consume_particles, on_consume_effects }
    UseCooldown { seconds, cooldown_group as optional_key }
    MobEffectInstance { effect, details }
    MobEffectDetails {
        amplifier, duration, ambient, show_particles, show_icon, hidden_effect as nested_details,
    }
    SuspiciousStewEffect { mob_effect_id, duration }
    WritableBookContent { pages }
    ArmorTrim { material, pattern }
    TrimMaterial { palette_id as key, description as text }
    TrimPattern { asset_id as key, description as text, decal }
    TypedEntityData { type_id, tag as compound }
    Instrument { sound_event, use_duration, range, durability_damage, description as text }
    JukeboxSong { sound_event, description as text, length_in_seconds, comparator_output }
    LodestoneTracker { target, tracked }
    Fireworks { flight_duration, explosions }
    FireworkExplosion { shape_id, colors as ints, fade_colors as ints, has_trail, has_twinkle }
    BannerPatternLayer { pattern, color_id }
    BannerPattern { asset_id as key, translation_key }
    BeehiveOccupant { entity_data as entity_data, ticks_in_hive, min_ticks_in_hive }
    PaintingVariant {
        width, height, asset_id as key, title as optional_text, author as optional_text,
    }
    ProfileProperty { name, value, signature }
    ItemStackTemplate { item_id, count, data_components }
}

/// Most numbers are sent as a VarInt
impl Wire for i32 {
    fn read(buf: &mut Bytes) -> Result<Self> {
        read_varint(buf)
    }

    fn write(&self, buf: &mut BytesMut) {
        write_varint(buf, *self);
    }
}

/// A number with a fixed size
mod int {
    use super::*;

    pub fn read(buf: &mut Bytes) -> Result<i32> {
        buf.try_get_i32().map_err(|_| ComponentReadError::BufferTooShort)
    }

    pub fn write(value: &i32, buf: &mut BytesMut) {
        buf.put_i32(*value);
    }
}

mod ints {
    use super::*;

    pub fn read(buf: &mut Bytes) -> Result<Vec<i32>> {
        read_list(buf, usize::MAX, int::read)
    }

    pub fn write(values: &[i32], buf: &mut BytesMut) {
        write_list(values, buf, int::write);
    }
}

/// Java refuses to read no tag at all in most places
///
/// Ported from: `MinecraftTypes.readAnyTagOrThrow`
fn read_any_tag<T>(buf: &mut Bytes, read: impl FnOnce(&mut Bytes) -> Result<T>) -> Result<T> {
    if buf.first() == Some(&0) {
        return Err(invalid("expected a tag, but got an end tag"));
    }
    read(buf)
}

/// NBT whose tag has to have this type
fn read_tag_of(tag_type: u8, buf: &mut Bytes) -> Result<RawNbt> {
    match buf.first() {
        Some(found) if *found != tag_type => {
            Err(invalid(format!("expected a tag of the type {tag_type}, but got {found}")))
        }
        _ => RawNbt::read_from(buf),
    }
}

/// NBT that has to be a compound
///
/// Ported from: `MinecraftTypes.readCompoundTagOrThrow`
mod compound {
    use super::*;

    pub fn read(buf: &mut Bytes) -> Result<RawNbt> {
        read_tag_of(10, buf)
    }

    pub fn write(tag: &RawNbt, buf: &mut BytesMut) {
        tag.write_to(buf);
    }
}

mod optional_compound {
    use super::*;

    pub fn read(buf: &mut Bytes) -> Result<Option<RawNbt>> {
        read_nullable(buf, compound::read)
    }

    pub fn write(tag: &Option<RawNbt>, buf: &mut BytesMut) {
        write_nullable(tag, buf, compound::write);
    }
}

/// Data of an entity whose type has to be known
mod entity_data {
    use super::*;

    pub fn read(buf: &mut Bytes) -> Result<TypedEntityData> {
        let data = TypedEntityData::read(buf)?;
        if u32::try_from(data.type_id).ok().and_then(super::super::EntityType::from_id).is_none() {
            return Err(invalid(format!("unknown entity type {}", data.type_id)));
        }
        Ok(data)
    }

    pub fn write(data: &TypedEntityData, buf: &mut BytesMut) {
        data.write(buf);
    }
}

/// The lines of a sign
mod messages {
    use super::*;

    pub fn read(buf: &mut Bytes) -> Result<[String; 4]> {
        Ok([text::read(buf)?, text::read(buf)?, text::read(buf)?, text::read(buf)?])
    }

    pub fn write(messages: &[String; 4], buf: &mut BytesMut) {
        messages.iter().for_each(|message| text::write(message, buf));
    }
}

mod optional_messages {
    use super::*;

    pub fn read(buf: &mut Bytes) -> Result<Option<[String; 4]>> {
        read_nullable(buf, messages::read)
    }

    pub fn write(messages: &Option<[String; 4]>, buf: &mut BytesMut) {
        write_nullable(messages, buf, messages::write);
    }
}

/// A name like `minecraft:stone`
mod key {
    use super::*;

    pub fn read(buf: &mut Bytes) -> Result<String> {
        read_key(buf)
    }

    pub fn write(key: &String, buf: &mut BytesMut) {
        write_string(buf, key);
    }
}

mod optional_key {
    use super::*;

    pub fn read(buf: &mut Bytes) -> Result<Option<String>> {
        read_nullable(buf, read_key)
    }

    pub fn write(key: &Option<String>, buf: &mut BytesMut) {
        write_nullable(key, buf, key::write);
    }
}

/// A text component, which is sent as NBT and kept as JSON
mod text {
    use super::*;

    pub fn read(buf: &mut Bytes) -> Result<String> {
        let json = memory::temporary(|| -> Result<String> {
            let mut json = NbtComponentSerializer::tag_component_to_json(&read_any_tag(buf, read_nbt)?).map_err(invalid)?;
            json.shrink_to_fit();
            Ok(json)
        })?;
        memory::spend(json.len())?;
        Ok(json)
    }

    pub fn write(json: &str, buf: &mut BytesMut) {
        write_nbt(buf, &NbtComponentSerializer::json_component_to_tag(json));
    }
}

mod optional_text {
    use super::*;

    pub fn read(buf: &mut Bytes) -> Result<Option<String>> {
        read_nullable(buf, text::read)
    }

    pub fn write(json: &Option<String>, buf: &mut BytesMut) {
        write_nullable(json, buf, |json, buf| text::write(json, buf));
    }
}

/// The effect under an effect, which can have one itself
mod nested_details {
    use super::*;

    pub fn read(buf: &mut Bytes) -> Result<Option<Box<MobEffectDetails>>> {
        let _level = nesting::enter()?;
        Wire::read(buf)
    }

    pub fn write(details: &Option<Box<MobEffectDetails>>, buf: &mut BytesMut) {
        details.write(buf);
    }
}

/// Java has these in a map, so their order must not make a difference
mod enchantments {
    use super::*;
    use std::collections::BTreeMap;

    pub fn read(buf: &mut Bytes) -> Result<Vec<Enchantment>> {
        let levels: BTreeMap<i32, i32> = <Vec<(i32, i32)>>::read(buf)?.into_iter().collect();
        Ok(levels.into_iter().map(|(id, level)| Enchantment { id, level }).collect())
    }

    pub fn write(enchantments: &[Enchantment], buf: &mut BytesMut) {
        write_list(enchantments, buf, |enchantment, buf| {
            enchantment.id.write(buf);
            enchantment.level.write(buf);
        });
    }
}

fn read_list<T>(
    buf: &mut Bytes,
    max_size: usize,
    read: impl Fn(&mut Bytes) -> Result<T>,
) -> Result<Vec<T>> {
    let size = read_count(buf)?;
    if size > max_size {
        return Err(invalid(format!("{size} elements exceeded max size of: {max_size}")));
    }
    let mut list = memory::list(size)?;
    for _ in 0..size {
        list.push(read(buf)?);
    }
    // It is kept for as long as the item is
    list.shrink_to_fit();
    Ok(list)
}

fn write_list<T>(values: &[T], buf: &mut BytesMut, write: impl Fn(&T, &mut BytesMut)) {
    write_varint(buf, values.len() as i32);
    values.iter().for_each(|value| write(value, buf));
}

fn read_nullable<T>(
    buf: &mut Bytes,
    read: impl FnOnce(&mut Bytes) -> Result<T>,
) -> Result<Option<T>> {
    bool::read(buf)?.then(|| read(buf)).transpose()
}

fn write_nullable<T>(value: &Option<T>, buf: &mut BytesMut, write: impl FnOnce(&T, &mut BytesMut)) {
    value.is_some().write(buf);
    if let Some(value) = value {
        write(value, buf);
    }
}

impl<T: Wire> Wire for Vec<T> {
    fn read(buf: &mut Bytes) -> Result<Self> {
        read_list(buf, usize::MAX, T::read)
    }

    fn write(&self, buf: &mut BytesMut) {
        write_list(self, buf, T::write);
    }
}

impl<T: Wire> Wire for Option<T> {
    fn read(buf: &mut Bytes) -> Result<Self> {
        read_nullable(buf, T::read)
    }

    fn write(&self, buf: &mut BytesMut) {
        write_nullable(self, buf, T::write);
    }
}

impl<T: Wire> Wire for Box<T> {
    fn read(buf: &mut Bytes) -> Result<Self> {
        memory::spend(size_of::<T>())?;
        T::read(buf).map(Box::new)
    }

    fn write(&self, buf: &mut BytesMut) {
        (**self).write(buf);
    }
}

impl<A: Wire, B: Wire> Wire for (A, B) {
    fn read(buf: &mut Bytes) -> Result<Self> {
        Ok((A::read(buf)?, B::read(buf)?))
    }

    fn write(&self, buf: &mut BytesMut) {
        self.0.write(buf);
        self.1.write(buf);
    }
}

impl<T: Wire> Wire for Holder<T> {
    fn read(buf: &mut Bytes) -> Result<Self> {
        match read_varint(buf)? {
            0 => T::read(buf).map(Self::Custom),
            id => Ok(Self::RegistryId(id - 1)),
        }
    }

    fn write(&self, buf: &mut BytesMut) {
        match self {
            Self::RegistryId(id) => write_varint(buf, id + 1),
            Self::Custom(value) => {
                write_varint(buf, 0);
                value.write(buf);
            }
        }
    }
}

impl Wire for bool {
    fn read(buf: &mut Bytes) -> Result<Self> {
        buf.try_get_u8().map(|value| value != 0).map_err(|_| ComponentReadError::BufferTooShort)
    }

    fn write(&self, buf: &mut BytesMut) {
        buf.put_u8(u8::from(*self));
    }
}

impl Wire for f32 {
    fn read(buf: &mut Bytes) -> Result<Self> {
        buf.try_get_f32().map_err(|_| ComponentReadError::BufferTooShort)
    }

    fn write(&self, buf: &mut BytesMut) {
        buf.put_f32(*self);
    }
}

impl Wire for f64 {
    fn read(buf: &mut Bytes) -> Result<Self> {
        buf.try_get_f64().map_err(|_| ComponentReadError::BufferTooShort)
    }

    fn write(&self, buf: &mut BytesMut) {
        buf.put_f64(*self);
    }
}

impl Wire for String {
    fn read(buf: &mut Bytes) -> Result<Self> {
        read_string(buf)
    }

    fn write(&self, buf: &mut BytesMut) {
        write_string(buf, self);
    }
}

impl Wire for Uuid {
    fn read(buf: &mut Bytes) -> Result<Self> {
        buf.try_get_u128().map(Self::from_u128).map_err(|_| ComponentReadError::BufferTooShort)
    }

    fn write(&self, buf: &mut BytesMut) {
        buf.put_u128(self.as_u128());
    }
}

impl Wire for RawNbt {
    fn read(buf: &mut Bytes) -> Result<Self> {
        Self::read_from(buf)
    }

    fn write(&self, buf: &mut BytesMut) {
        self.write_to(buf);
    }
}

impl Wire for Sound {
    fn read(buf: &mut Bytes) -> Result<Self> {
        match read_varint(buf)? {
            0 => Ok(Self::Custom { name: Wire::read(buf)?, range: Wire::read(buf)? }),
            id => Ok(Self::Builtin(id - 1)),
        }
    }

    fn write(&self, buf: &mut BytesMut) {
        Sound::write(self, buf);
    }
}

impl Wire for Effect {
    fn read(buf: &mut Bytes) -> Result<Self> {
        let id = read_varint(buf)?;
        Self::from_id(id).ok_or_else(|| invalid(format!("unknown effect {id}")))
    }

    fn write(&self, buf: &mut BytesMut) {
        write_varint(buf, *self as i32);
    }
}

impl Wire for DataComponentType {
    fn read(buf: &mut Bytes) -> Result<Self> {
        let id = read_varint(buf)?;
        Self::from_id(id).ok_or(ComponentReadError::UnknownComponentType(id))
    }

    fn write(&self, buf: &mut BytesMut) {
        write_varint(buf, *self as i32);
    }
}

impl Wire for SwingAnimationType {
    fn read(buf: &mut Bytes) -> Result<Self> {
        Ok(Self::from_id(read_varint(buf)?).unwrap_or(Self::None))
    }

    fn write(&self, buf: &mut BytesMut) {
        write_varint(buf, *self as i32);
    }
}

/// The numbers have four bytes here
///
/// Ported from: `MinecraftTypes.readResolvableInt`
impl Wire for Resolvable<i32> {
    fn read(buf: &mut Bytes) -> Result<Self> {
        read_resolvable(buf, int::read)
    }

    fn write(&self, buf: &mut BytesMut) {
        write_resolvable(self, buf, int::write);
    }
}

/// Ported from: `MinecraftTypes.readResolvableFloat`
impl Wire for Resolvable<f32> {
    fn read(buf: &mut Bytes) -> Result<Self> {
        read_resolvable(buf, f32::read)
    }

    fn write(&self, buf: &mut BytesMut) {
        write_resolvable(self, buf, f32::write);
    }
}

fn read_resolvable<T>(
    buf: &mut Bytes,
    read: impl FnOnce(&mut Bytes) -> Result<T>,
) -> Result<Resolvable<T>> {
    if bool::read(buf)? {
        read(buf).map(Resolvable::Constant)
    } else {
        read_key(buf).map(Resolvable::Key)
    }
}

fn write_resolvable<T>(
    value: &Resolvable<T>,
    buf: &mut BytesMut,
    write: impl FnOnce(&T, &mut BytesMut),
) {
    match value {
        Resolvable::Constant(value) => {
            true.write(buf);
            write(value, buf);
        }
        Resolvable::Key(key) => {
            false.write(buf);
            key.write(buf);
        }
    }
}

impl Wire for EquipmentSlot {
    fn read(buf: &mut Bytes) -> Result<Self> {
        read_varint(buf).map(Self::from_network_id)
    }

    fn write(&self, buf: &mut BytesMut) {
        write_varint(buf, self.network_id());
    }
}

impl Wire for AttributeModifierOperation {
    fn read(buf: &mut Bytes) -> Result<Self> {
        match read_varint(buf)? {
            0 => Ok(Self::Add),
            1 => Ok(Self::AddMultipliedBase),
            2 => Ok(Self::AddMultipliedTotal),
            other => Err(invalid(format!("invalid attribute modifier operation {other}"))),
        }
    }

    fn write(&self, buf: &mut BytesMut) {
        write_varint(buf, *self as i32);
    }
}

impl Wire for EquipmentSlotGroup {
    fn read(buf: &mut Bytes) -> Result<Self> {
        Ok(match read_varint(buf)? {
            0 => Self::Any,
            1 => Self::MainHand,
            2 => Self::OffHand,
            3 => Self::Hand,
            4 => Self::Feet,
            5 => Self::Legs,
            6 => Self::Chest,
            7 => Self::Head,
            8 => Self::Armor,
            9 => Self::Body,
            10 => Self::Saddle,
            other => return Err(invalid(format!("invalid equipment slot group {other}"))),
        })
    }

    fn write(&self, buf: &mut BytesMut) {
        write_varint(buf, *self as i32);
    }
}

impl Wire for AttributeModifierDisplay {
    fn read(buf: &mut Bytes) -> Result<Self> {
        Ok(match read_varint(buf)? {
            1 => Self::Hidden,
            2 => Self::Override(text::read(buf)?),
            _ => Self::Default,
        })
    }

    fn write(&self, buf: &mut BytesMut) {
        match self {
            Self::Default => write_varint(buf, 0),
            Self::Hidden => write_varint(buf, 1),
            Self::Override(json) => {
                write_varint(buf, 2);
                text::write(json, buf);
            }
        }
    }
}

impl Wire for HolderSet {
    fn read(buf: &mut Bytes) -> Result<Self> {
        match read_varint(buf)? {
            0 => read_key(buf).map(Self::Tag),
            size if size < 0 => Err(invalid("negative holder set size")),
            size if size as usize - 1 > buf.len() => Err(ComponentReadError::BufferTooShort),
            size => (1..size).map(|_| read_varint(buf)).collect::<Result<_>>().map(Self::Direct),
        }
    }

    fn write(&self, buf: &mut BytesMut) {
        match self {
            Self::Tag(tag) => {
                write_varint(buf, 0);
                write_string(buf, tag);
            }
            Self::Direct(holders) => {
                write_varint(buf, holders.len() as i32 + 1);
                holders.iter().for_each(|holder| write_varint(buf, *holder));
            }
        }
    }
}

impl Wire for PropertyMatcher {
    fn read(buf: &mut Bytes) -> Result<Self> {
        let name = read_string(buf)?;
        let value = <Option<String>>::read(buf)?;
        let (min_value, max_value) = match value {
            Some(_) => (None, None),
            None => (Some(read_string(buf)?), Some(read_string(buf)?)),
        };
        Ok(Self { name, value, min_value, max_value })
    }

    fn write(&self, buf: &mut BytesMut) {
        self.name.write(buf);
        self.value.write(buf);
        if self.value.is_none() {
            write_string(buf, self.min_value.as_deref().unwrap_or_default());
            write_string(buf, self.max_value.as_deref().unwrap_or_default());
        }
    }
}

impl Wire for DataComponentMatchers {
    fn read(buf: &mut Bytes) -> Result<Self> {
        let exact = read_exact_component_matcher(buf)?;
        Ok(Self { exact, partial: read_list(buf, 64, Wire::read)? })
    }

    fn write(&self, buf: &mut BytesMut) {
        write_varint(buf, self.exact.len() as i32);
        for (component, value) in self.exact.iter() {
            component.write(buf);
            write_value(buf, component, value);
        }
        self.partial.write(buf);
    }
}

impl Wire for ConsumeEffect {
    fn read(buf: &mut Bytes) -> Result<Self> {
        Ok(match read_varint(buf)? {
            0 => Self::ApplyEffects { effects: Wire::read(buf)?, probability: Wire::read(buf)? },
            1 => Self::RemoveEffects(Wire::read(buf)?),
            2 => Self::ClearAllEffects,
            3 => Self::TeleportRandomly {
                diameter: Wire::read(buf)?,
                directional_particles: Wire::read(buf)?,
            },
            4 => Self::PlaySound(Wire::read(buf)?),
            other => return Err(invalid(format!("unknown consume effect {other}"))),
        })
    }

    fn write(&self, buf: &mut BytesMut) {
        match self {
            Self::ApplyEffects { effects, probability } => {
                write_varint(buf, 0);
                effects.write(buf);
                probability.write(buf);
            }
            Self::RemoveEffects(effects) => {
                write_varint(buf, 1);
                effects.write(buf);
            }
            Self::ClearAllEffects => write_varint(buf, 2),
            Self::TeleportRandomly { diameter, directional_particles } => {
                write_varint(buf, 3);
                diameter.write(buf);
                directional_particles.write(buf);
            }
            Self::PlaySound(sound) => {
                write_varint(buf, 4);
                Wire::write(sound, buf);
            }
        }
    }
}

impl Wire for PotionContents {
    fn read(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            potion_id: <Option<i32>>::read(buf)?.unwrap_or(-1),
            custom_color: read_nullable(buf, int::read)?.unwrap_or(-1),
            custom_effects: Wire::read(buf)?,
            custom_name: Wire::read(buf)?,
        })
    }

    fn write(&self, buf: &mut BytesMut) {
        // Java treats every negative one as none
        Some(self.potion_id).filter(|id| *id >= 0).write(buf);
        write_nullable(&Some(self.custom_color).filter(|color| *color >= 0), buf, int::write);
        self.custom_effects.write(buf);
        self.custom_name.write(buf);
    }
}

impl Wire for Filterable<String> {
    fn read(buf: &mut Bytes) -> Result<Self> {
        Ok(Self { raw: Wire::read(buf)?, filtered: Wire::read(buf)? })
    }

    fn write(&self, buf: &mut BytesMut) {
        self.raw.write(buf);
        self.filtered.write(buf);
    }
}

impl Wire for WrittenBookContent {
    fn read(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            title: Wire::read(buf)?,
            author: Wire::read(buf)?,
            generation: Wire::read(buf)?,
            pages: read_list(buf, usize::MAX, |buf| {
                Ok(Filterable { raw: text::read(buf)?, filtered: optional_text::read(buf)? })
            })?,
            resolved: Wire::read(buf)?,
        })
    }

    fn write(&self, buf: &mut BytesMut) {
        self.title.write(buf);
        self.author.write(buf);
        self.generation.write(buf);
        write_list(&self.pages, buf, |page, buf| {
            text::write(&page.raw, buf);
            optional_text::write(&page.filtered, buf);
        });
        self.resolved.write(buf);
    }
}

/// Ported from: `MinecraftTypes.readResolvableProfile`
impl Wire for ResolvableProfile {
    fn read(buf: &mut Bytes) -> Result<Self> {
        let dynamic = !bool::read(buf)?;
        let (uuid, name) = if dynamic {
            let name = Wire::read(buf)?;
            (Wire::read(buf)?, name)
        } else {
            (Some(Wire::read(buf)?), Some(Wire::read(buf)?))
        };
        Ok(Self {
            name,
            uuid,
            properties: Wire::read(buf)?,
            body: optional_key::read(buf)?,
            cape: optional_key::read(buf)?,
            elytra: optional_key::read(buf)?,
            slim: Wire::read(buf)?,
            dynamic,
        })
    }

    fn write(&self, buf: &mut BytesMut) {
        match (&self.uuid, &self.name) {
            (Some(uuid), Some(name)) if !self.dynamic => {
                true.write(buf);
                uuid.write(buf);
                name.write(buf);
            }
            _ => {
                false.write(buf);
                self.name.write(buf);
                self.uuid.write(buf);
            }
        }
        self.properties.write(buf);
        self.body.write(buf);
        self.cape.write(buf);
        self.elytra.write(buf);
        self.slim.write(buf);
    }
}

impl Wire for GlobalPos {
    fn read(buf: &mut Bytes) -> Result<Self> {
        let dimension = read_key(buf)?;
        let position = buf.try_get_i64().map_err(|_| ComponentReadError::BufferTooShort)?;
        Ok(Self {
            dimension,
            x: (position >> 38) as i32,
            y: (position << 52 >> 52) as i32,
            z: (position << 26 >> 38) as i32,
        })
    }

    fn write(&self, buf: &mut BytesMut) {
        write_string(buf, &self.dimension);
        let (x, y, z) = (i64::from(self.x), i64::from(self.y), i64::from(self.z));
        buf.put_i64((x & 0x3FF_FFFF) << 38 | (z & 0x3FF_FFFF) << 12 | y & 0xFFF);
    }
}

impl Wire for DataComponents {
    fn read(buf: &mut Bytes) -> Result<Self> {
        read_patch(buf, false)
    }

    fn write(&self, buf: &mut BytesMut) {
        write_data_component_patch(buf, self, false);
    }
}

fn read_component(buf: &mut Bytes, components: &mut DataComponents) -> Result<()> {
    let component = DataComponentType::read(buf)?;
    let value = read_value(buf, component)?;
    let size = components.list_size();
    components.put(component, value);
    Ok(memory::spend(components.list_size() - size)?)
}

/// Reads a value. Items in each other need the stack of this again and again, so everything that has
/// no items is read elsewhere.
///
/// Ported from: `DataComponentTypes`
fn read_value(buf: &mut Bytes, component: DataComponentType) -> Result<DataComponentValue> {
    use DataComponentType::*;
    use DataComponentValue as Value;
    let _level = nesting::enter()?;
    match component {
        UseRemainder | SulfurCubeContent => Ok(Value::ItemStack(Wire::read(buf)?)),
        ChargedProjectiles => Ok(Value::ItemStackList(read_list(buf, 1024, Wire::read)?)),
        BundleContents => Ok(Value::ItemStackList(Wire::read(buf)?)),
        Container => Ok(Value::Container(read_list(buf, 256, Wire::read)?)),
        CanPlaceOn | CanBreak => Ok(Value::AdventureModePredicate(Wire::read(buf)?)),
        PotDecorations => Ok(Value::PotDecorations(Wire::read(buf)?)),
        _ => read_flat_value(buf, component),
    }
}

#[inline(never)]
fn read_flat_value(buf: &mut Bytes, component: DataComponentType) -> Result<DataComponentValue> {
    use DataComponentType::*;
    use DataComponentValue as Value;
    Ok(match component {
        CustomData | MapDecorations | DebugStickState | BucketEntityData | Lock | ContainerLoot => {
            Value::Nbt(compound::read(buf)?)
        }
        // A list
        Recipes => Value::Nbt(read_tag_of(9, buf)?),
        // A key, or data that only the server knows
        DispenseBehavior => Value::Nbt(read_any_tag(buf, RawNbt::read_from)?),
        MaxStackSize | MaxDamage | Damage | DamageType | Rarity | RepairCost | Enchantable
        | AdditionalTradeCost | BlockTransformer | VillagerFood | ProvidesPotteryPattern
        | CushionColor | Dye | MapId | MapPostProcessing | OminousBottleAmplifier
        | BaseColor | VillagerVariant | WolfVariant | WolfSoundVariant | WolfCollar | FoxVariant
        | SalmonSize | ParrotVariant | TropicalFishPattern | TropicalFishBaseColor
        | TropicalFishPatternColor | MooshroomVariant | RabbitVariant | PigVariant
        | PigSoundVariant | CowVariant | CowSoundVariant | ChickenVariant | ChickenSoundVariant
        | ZombieNautilusVariant | FrogVariant | HorseVariant | LlamaVariant | AxolotlVariant
        | CatVariant | CatSoundVariant | CatCollar | SheepColor | ShulkerColor => {
            Value::Int(Wire::read(buf)?)
        }
        DyedColor => Value::Int(int::read(buf)?),
        Unbreakable | CreativeSlotLock | Glider | Waxed => Value::Unit,
        IntangibleProjectile => {
            read_nbt(buf)?;
            Value::Unit
        }
        MinimumAttackCharge | PotionDurationScale => Value::Float(Wire::read(buf)?),
        EnchantmentGlintOverride => Value::Bool(Wire::read(buf)?),
        ItemModel | TooltipStyle | NoteBlockSound => Value::String(read_key(buf)?),
        CustomName | ItemName => Value::TextComponent(text::read(buf)?),
        Lore => Value::StringList(read_list(buf, 256, text::read)?),
        UseEffects => Value::UseEffects(Wire::read(buf)?),
        Enchantments | StoredEnchantments => Value::Enchantments(Wire::read(buf)?),
        AttributeModifiers => Value::AttributeModifiers(Wire::read(buf)?),
        CustomModelData => Value::CustomModelData(Wire::read(buf)?),
        TooltipDisplay => Value::TooltipDisplay(Wire::read(buf)?),
        Food => Value::Food(Wire::read(buf)?),
        Consumable => Value::Consumable(Wire::read(buf)?),
        UseCooldown => Value::UseCooldown(Wire::read(buf)?),
        DamageResistant | Repairable | ProvidesBannerPatterns => {
            Value::HolderSet(Wire::read(buf)?)
        }
        Tool => Value::Tool(Wire::read(buf)?),
        Weapon => Value::Weapon(Wire::read(buf)?),
        AttackRange => Value::AttackRange(Wire::read(buf)?),
        Equippable => Value::Equippable(Wire::read(buf)?),
        DeathProtection => Value::ConsumeEffects(Wire::read(buf)?),
        BlocksAttacks => Value::BlocksAttacks(Wire::read(buf)?),
        PiercingWeapon => Value::PiercingWeapon(Wire::read(buf)?),
        KineticWeapon => Value::KineticWeapon(Wire::read(buf)?),
        AttackAnimation | InteractAnimation => Value::SwingAnimation(Wire::read(buf)?),
        PotionContents => Value::PotionContents(Wire::read(buf)?),
        SuspiciousStewEffects => Value::SuspiciousStewEffects(Wire::read(buf)?),
        WritableBookContent => Value::WritableBookContent(Wire::read(buf)?),
        WrittenBookContent => Value::WrittenBookContent(Wire::read(buf)?),
        Trim => Value::Trim(Wire::read(buf)?),
        EntityData => Value::TypedEntityData(Box::new(entity_data::read(buf)?)),
        BlockEntityData => {
            let data = super::component::TypedEntityData::read(buf)?;
            if super::level::BlockEntityType::from_id(data.type_id).is_none() {
                return Err(invalid(format!("unknown block entity {}", data.type_id)));
            }
            Value::TypedEntityData(Box::new(data))
        }
        Instrument => Value::Instrument(Wire::read(buf)?),
        ProvidesTrimMaterial => Value::ProvidesTrimMaterial(Wire::read(buf)?),
        JukeboxPlayable => Value::JukeboxPlayable(Wire::read(buf)?),
        LodestoneTracker => Value::LodestoneTracker(Wire::read(buf)?),
        FireworkExplosion => Value::FireworkExplosion(Wire::read(buf)?),
        Fireworks => Value::Fireworks(Wire::read(buf)?),
        Profile => Value::Profile(Wire::read(buf)?),
        BannerPatterns => Value::BannerPatterns(Wire::read(buf)?),
        BlockState => {
            Value::BlockState(<Vec<(String, String)>>::read(buf)?.into_iter().collect())
        }
        Bees => Value::Bees(Wire::read(buf)?),
        BreakSound => Value::Sound(Wire::read(buf)?),
        PaintingVariant => Value::PaintingVariant(Wire::read(buf)?),
        Compostable => Value::Compostable(Wire::read(buf)?),
        CookingFuel => Value::CookingFuel(Wire::read(buf)?),
        BrewingFuel => Value::BrewingFuel(Wire::read(buf)?),
        MobVisibility => Value::MobVisibility(Wire::read(buf)?),
        SignTextFront | SignTextBack => Value::SignText(Wire::read(buf)?),
        UseRemainder | SulfurCubeContent | ChargedProjectiles | BundleContents | Container | CanPlaceOn
        | CanBreak | PotDecorations => unreachable!("{component:?} has items"),
    })
}

fn write_value(buf: &mut BytesMut, component: DataComponentType, value: &DataComponentValue) {
    use DataComponentValue::*;
    match value {
        Unit if component == DataComponentType::IntangibleProjectile => {
            write_nbt(buf, &nbtx::Value::Compound(Default::default()));
        }
        Unit => {}
        Int(value) => match component {
            DataComponentType::DyedColor => int::write(value, buf),
            _ => value.write(buf),
        },
        Float(value) => value.write(buf),
        Bool(value) => value.write(buf),
        String(value) => value.write(buf),
        TextComponent(json) => text::write(json, buf),
        StringList(lines) => write_list(lines, buf, |line, buf| text::write(line, buf)),
        PotDecorations(value) => value.write(buf),
        Nbt(value) => value.write(buf),
        Sound(value) => Wire::write(value, buf),
        HolderSet(value) => value.write(buf),
        ItemStack(value) => value.write(buf),
        ItemStackList(values) => values.write(buf),
        Container(slots) => slots.write(buf),
        CustomModelData(value) => value.write(buf),
        TooltipDisplay(value) => value.write(buf),
        UseCooldown(value) => value.write(buf),
        UseEffects(value) => value.write(buf),
        Food(value) => value.write(buf),
        Consumable(value) => value.write(buf),
        ConsumeEffects(values) => values.write(buf),
        Tool(value) => value.write(buf),
        Weapon(value) => value.write(buf),
        AdventureModePredicate(value) => value.write(buf),
        AttackRange(value) => value.write(buf),
        PiercingWeapon(value) => value.write(buf),
        KineticWeapon(value) => value.write(buf),
        SwingAnimation(value) => value.write(buf),
        BlocksAttacks(value) => value.write(buf),
        Enchantments(value) => value.write(buf),
        AttributeModifiers(value) => value.write(buf),
        WritableBookContent(value) => value.write(buf),
        WrittenBookContent(value) => value.write(buf),
        Profile(value) => value.write(buf),
        Equippable(value) => value.write(buf),
        Trim(value) => value.write(buf),
        PotionContents(value) => value.write(buf),
        SuspiciousStewEffects(values) => values.write(buf),
        Instrument(value) => value.write(buf),
        ProvidesTrimMaterial(value) => value.write(buf),
        JukeboxPlayable(value) => value.write(buf),
        TypedEntityData(value) => value.write(buf),
        LodestoneTracker(value) => value.write(buf),
        FireworkExplosion(value) => value.write(buf),
        Fireworks(value) => value.write(buf),
        BannerPatterns(layers) => layers.write(buf),
        BlockState(properties) => {
            write_varint(buf, properties.len() as i32);
            for (name, value) in properties {
                name.write(buf);
                value.write(buf);
            }
        }
        Bees(values) => values.write(buf),
        PaintingVariant(value) => value.write(buf),
        Compostable(value) => value.write(buf),
        CookingFuel(value) => value.write(buf),
        BrewingFuel(value) => value.write(buf),
        MobVisibility(value) => value.write(buf),
        SignText(value) => value.write(buf),
    }
}

impl DataComponents {
    /// The same for components that are equal, but not the one that Java has.
    pub fn content_hash(&self) -> u64 {
        let mut buf = BytesMut::new();
        write_data_component_patch(&mut buf, self, false);
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        std::hash::Hasher::write(&mut hasher, &buf);
        std::hash::Hasher::finish(&hasher)
    }
}

/// Reads the components that an item has in addition to its default ones, and the default ones
/// that it lacks.
///
/// Equal ones that some item already has are shared.
///
/// Ported from: `MinecraftTypes.readDataComponentPatch`
pub fn read_data_component_patch(buf: &mut Bytes) -> Result<DataComponents> {
    let start = buf.clone();
    let components = read_patch(buf, false)?;
    Ok(components.shared(&start[..start.len() - buf.len()]))
}

/// Reads what [`write_data_component_patch`] writes for an `untrusted` item
pub fn read_untrusted_component_patch(buf: &mut Bytes) -> Result<DataComponents> {
    read_patch(buf, true)
}

fn read_patch(buf: &mut Bytes, untrusted: bool) -> Result<DataComponents> {
    let additions = read_varint(buf)?;
    let removals = read_varint(buf)?;
    let mut components = DataComponents::new();
    for _ in 0..additions {
        if !untrusted {
            read_component(buf, &mut components)?;
            continue;
        }
        let component = DataComponentType::read(buf)?;
        let length = usize::try_from(read_varint(buf)?).map_err(|_| invalid("negative length"))?;
        if length > buf.remaining() {
            return Err(ComponentReadError::BufferTooShort);
        }
        let mut value = buf.split_to(length);
        components.put(component, read_value(&mut value, component)?);
    }
    for _ in 0..removals {
        let size = components.list_size();
        components.mark_removed(DataComponentType::read(buf)?);
        memory::spend(components.list_size() - size)?;
    }
    components.shrink_to_fit();
    Ok(components)
}

/// Writes a component patch.
///
/// The data of `untrusted` components, those that a client made up, has its length in front.
///
/// Ported from: `MinecraftTypes.writeDataComponentPatch`
pub fn write_data_component_patch(buf: &mut BytesMut, patch: &DataComponents, untrusted: bool) {
    write_varint(buf, patch.len() as i32);
    write_varint(buf, patch.removed_types().count() as i32);
    for (component, value) in patch.iter() {
        component.write(buf);
        if untrusted {
            let mut data = BytesMut::new();
            write_value(&mut data, component, value);
            write_varint(buf, data.len() as i32);
            buf.put_slice(&data);
        } else {
            write_value(buf, component, value);
        }
    }
    for component in patch.removed_types() {
        component.write(buf);
    }
}

/// Reads an item stack that can't be empty.
///
/// Ported from: `MinecraftTypes.readItemStackTemplate`
pub fn read_item_stack_template(buf: &mut Bytes) -> Result<ItemStackTemplate> {
    Wire::read(buf)
}

/// Ported from: `MinecraftTypes.writeItemStackTemplate`
pub fn write_item_stack_template(buf: &mut BytesMut, stack: &ItemStackTemplate) {
    stack.write(buf);
}

/// Ported from: `MinecraftTypes.readExactComponentMatcher`
pub fn read_exact_component_matcher(buf: &mut Bytes) -> Result<DataComponents> {
    let mut components = DataComponents::new();
    for _ in 0..read_varint(buf)? {
        read_component(buf, &mut components)?;
    }
    Ok(components)
}

/// Ported from: `MinecraftTypes.readHolder` with `ItemTypes.readTrimPattern`
pub fn read_trim_pattern_holder(buf: &mut Bytes) -> Result<TrimPatternHolder> {
    Wire::read(buf)
}

/// Ported from: `MinecraftTypes.writeExactComponentMatcher`
pub(crate) fn write_exact_component_matcher(buf: &mut BytesMut, components: &DataComponents) {
    write_varint(buf, components.len() as i32);
    for (component, value) in components.iter() {
        component.write(buf);
        write_value(buf, component, value);
    }
}

/// Reads a text component as its JSON text.
///
/// Ported from: `MinecraftTypes.readComponent`
pub(crate) fn read_text_component(buf: &mut Bytes) -> Result<String> {
    text::read(buf)
}


pub(crate) fn read_resolvable_profile(buf: &mut Bytes) -> Result<ResolvableProfile> {
    Wire::read(buf)
}

pub(crate) fn write_resolvable_profile(buf: &mut BytesMut, profile: &ResolvableProfile) {
    profile.write(buf);
}

pub(crate) fn write_trim_pattern_holder(buf: &mut BytesMut, pattern: &TrimPatternHolder) {
    pattern.write(buf);
}

impl SwingAnimation {
    /// Ported from: `ItemTypes.readSwingAnimation`
    pub(crate) fn read(buf: &mut Bytes) -> crate::error::Result<Self> {
        Ok(Wire::read(buf)?)
    }

    /// Ported from: `ItemTypes.writeSwingAnimation`
    pub(crate) fn write(&self, buf: &mut BytesMut) {
        Wire::write(self, buf);
    }
}

impl HolderSet {
    /// Ported from: `MinecraftTypes.readHolderSet`
    pub(crate) fn read(buf: &mut Bytes) -> crate::error::Result<Self> {
        Ok(Wire::read(buf)?)
    }

    /// Ported from: `MinecraftTypes.writeHolderSet`
    pub(crate) fn write(&self, buf: &mut BytesMut) {
        Wire::write(self, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_charged_projectiles_uses_item_stack_templates() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1)); // non-null component count
        bytes.extend(wire_varint(0)); // null component count
        bytes.extend(wire_varint(DataComponentType::ChargedProjectiles as i32));
        bytes.extend(wire_varint(1)); // list size
        bytes.extend(wire_varint(7)); // template item id
        bytes.extend(wire_varint(1)); // template count
        bytes.extend(wire_varint(0)); // template non-null patch count
        bytes.extend(wire_varint(0)); // template null patch count

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse charged projectiles");
        assert_eq!(buf.remaining(), 0);
        assert!(matches!(
            components.get(DataComponentType::ChargedProjectiles),
            Some(DataComponentValue::ItemStackList(stacks)) if stacks.len() == 1 && stacks[0].item_id == 7 && stacks[0].count == 1
        ));
    }

    #[test]
    fn test_use_cooldown_decodes_duration_and_optional_group() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1)); // non-null component count
        bytes.extend(wire_varint(0)); // null component count
        bytes.extend(wire_varint(DataComponentType::UseCooldown as i32));
        bytes.extend_from_slice(&1.5f32.to_be_bytes());
        bytes.push(1); // custom cooldown group present
        bytes.extend(wire_string("example:shared_shield"));

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse use cooldown");
        assert_eq!(buf.remaining(), 0);
        let cooldown = UseCooldown { seconds: 1.5, cooldown_group: Some("example:shared_shield".to_string()) };
        assert_eq!(
            components.get(DataComponentType::UseCooldown),
            Some(&DataComponentValue::UseCooldown(Box::new(cooldown)))
        );
    }

    #[test]
    fn test_use_cooldown_decodes_missing_group() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1));
        bytes.extend(wire_varint(0));
        bytes.extend(wire_varint(DataComponentType::UseCooldown as i32));
        bytes.extend_from_slice(&0.5f32.to_be_bytes());
        bytes.push(0); // no custom cooldown group

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse use cooldown");
        assert_eq!(buf.remaining(), 0);
        let cooldown = UseCooldown { seconds: 0.5, cooldown_group: None };
        assert_eq!(
            components.get(DataComponentType::UseCooldown),
            Some(&DataComponentValue::UseCooldown(Box::new(cooldown)))
        );
    }

    /// VarInt-length-prefixed UTF-8 string, matching `read_string`/`MinecraftTypes.writeString`
    /// for the short ASCII strings these tests use (length always < 128, so a single length
    /// byte is correct).
    fn wire_string(s: &str) -> Vec<u8> {
        let mut out = vec![s.len() as u8];
        out.extend_from_slice(s.as_bytes());
        out
    }

    #[test]
    fn test_read_armor_trim_both_registry_ids() {
        // Holder wire format: 0 = custom, N = registry id (N - 1). id=5 -> 6, id=3 -> 4.
        let bytes = vec![6u8, 4u8];
        let mut buf = Bytes::from(bytes.clone());
        let trim = ArmorTrim::read(&mut buf).expect("parse armor trim");

        match trim.material {
            TrimMaterialHolder::RegistryId(id) => assert_eq!(id, 5),
            TrimMaterialHolder::Custom(_) => panic!("expected registry id material"),
        }
        match trim.pattern {
            TrimPatternHolder::RegistryId(id) => assert_eq!(id, 3),
            TrimPatternHolder::Custom(_) => {
                panic!("expected registry id pattern")
            }
        }
        // Exactly the two bytes should have been consumed.
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn test_read_armor_trim_custom_material_registry_pattern() {
        let mut bytes = vec![0u8]; // material: custom
        bytes.extend(wire_string("minecraft:diamond")); // paletteId
        bytes.extend_from_slice(&[8, 0, 0]); // description: an empty string
        bytes.push(1); // pattern: registry id (0)

        let mut buf = Bytes::from(bytes);
        let trim = ArmorTrim::read(&mut buf).expect("parse armor trim");

        match trim.material {
            TrimMaterialHolder::Custom(material) => {
                assert_eq!(material.palette_id, "minecraft:diamond");
            }
            TrimMaterialHolder::RegistryId(_) => panic!("expected custom material"),
        }
        match trim.pattern {
            TrimPatternHolder::RegistryId(id) => assert_eq!(id, 0),
            TrimPatternHolder::Custom(_) => {
                panic!("expected registry id pattern")
            }
        }
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn names_in_components_belong_to_minecraft_if_they_do_not_say_whose_they_are() {
        const FOO: &[u8] = b"\x03foo";
        const SOME_FOO: &[u8] = b"\x01\x03foo";
        // An empty text in NBT
        const TEXT: &[u8] = &[8, 0, 0];
        fn read<T: Wire>(parts: &[&[u8]]) -> T {
            let mut buf = Bytes::from(parts.concat());
            let value = T::read(&mut buf).unwrap();
            assert!(buf.is_empty());
            value
        }
        let foo = || Some("minecraft:foo".to_string());

        assert_eq!(read::<UseCooldown>(&[&[0; 4], SOME_FOO]).cooldown_group, foo());
        let equippable: Equippable = read(&[&[0, 0], SOME_FOO, SOME_FOO, &[0; 7]]);
        assert_eq!([equippable.model, equippable.camera_overlay], [foo(), foo()]);
        // Dynamic, without a name, an id and properties
        let profile: ResolvableProfile = read(&[&[0; 4], SOME_FOO, SOME_FOO, SOME_FOO, &[0]]);
        assert_eq!([profile.body, profile.cape, profile.elytra], [foo(), foo(), foo()]);
        assert_eq!(read::<ItemAttributeModifierEntry>(&[&[0], FOO, &[0; 11]]).id, "minecraft:foo");
        assert_eq!(read::<TrimMaterial>(&[FOO, TEXT]).palette_id, "minecraft:foo");
        assert_eq!(read::<TrimPattern>(&[FOO, TEXT, &[0]]).asset_id, "minecraft:foo");
        assert_eq!(read::<PaintingVariant>(&[&[1, 1], FOO, &[0, 0]]).asset_id, "minecraft:foo");
        let pattern: BannerPattern = read(&[FOO, FOO]);
        assert_eq!((pattern.asset_id.as_str(), pattern.translation_key.as_str()), ("minecraft:foo", "foo"));
    }

    /// VarInt encoding matching `read_varint`'s LEB128-style decode (7 bits per byte, MSB set
    /// on all but the last byte).
    fn wire_varint(mut value: i32) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            let mut byte = (value as u32 & 0x7F) as u8;
            value = ((value as u32) >> 7) as i32;
            if value != 0 {
                byte |= 0x80;
            }
            out.push(byte);
            if value == 0 {
                break;
            }
        }
        out
    }

    /// The head of a player that the server knows by name only, then of one it knows all about
    #[test]
    fn heads_have_a_profile() {
        let profile = |value: &[u8]| {
            let mut bytes = vec![2, 0, DataComponentType::Profile as u8];
            bytes.extend(value);
            bytes.extend([DataComponentType::MapId as u8, 9]);
            let mut buf = Bytes::from(bytes);
            let components = read_data_component_patch(&mut buf).unwrap();
            assert!(buf.is_empty());
            assert_eq!(components.get_int(DataComponentType::MapId), Some(9));
            components.get_profile().unwrap().clone()
        };
        let by_name = profile(b"\0\x01\x05Notch\0\0\0\0\0\0");
        assert_eq!((by_name.name.as_deref(), by_name.dynamic), (Some("Notch"), true));
        assert_eq!(by_name.uuid, None);

        let mut known = vec![1];
        known.extend([7; 16]);
        known.extend(b"\x05Notch\x01\x08textures\x02ab\x01\x01c\0\0\0\x01\x01");
        let known = profile(&known);
        assert!(!known.dynamic);
        assert_eq!(known.uuid, Some(uuid::Uuid::from_bytes([7; 16])));
        assert_eq!(known.properties[0].value, "ab");
    }

    /// A shulker box with a slot in use, an empty one and another item, followed by a map id.
    #[test]
    fn a_container_has_optional_slots() {
        let mut bytes = Vec::new();
        bytes.extend([2, 0]);
        bytes.extend([DataComponentType::Container as u8, 3]);
        bytes.extend([1, 20, 5, 0, 0]); // item id 20, five of it, no components
        bytes.push(0);
        bytes.extend([1, 21, 1, 1, 0, DataComponentType::Damage as u8, 7]);
        bytes.extend([DataComponentType::MapId as u8, 9]);

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).unwrap();
        assert!(buf.is_empty());
        assert_eq!(components.get_int(DataComponentType::MapId), Some(9));
        let Some(DataComponentValue::Container(slots)) = components.get(DataComponentType::Container)
        else {
            panic!("the container is missing");
        };
        let slots: Vec<_> =
            slots.iter().map(|slot| slot.as_ref().map(|item| (item.item_id, item.count))).collect();
        assert_eq!(slots, [Some((20, 5)), None, Some((21, 1))]);
    }

    #[test]
    fn test_read_data_component_patch_empty_patch_is_empty() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(0)); // non-null component count
        bytes.extend(wire_varint(0)); // null component count

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse empty patch");

        assert!(components.is_empty());
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn test_read_data_component_patch_custom_name_and_lore() {
        // NBT TAG_String "Excalibur" for CustomName, and a one-entry Lore list of the NBT
        // TAG_String "A legendary blade" - both use the same unnamed-NBT text-component format
        // MinecraftTypes.readComponent uses (tag type byte + payload, no name field).
        fn nbt_string(s: &str) -> Vec<u8> {
            let mut out = vec![8u8]; // TAG_String
            out.extend_from_slice(&(s.len() as u16).to_be_bytes());
            out.extend_from_slice(s.as_bytes());
            out
        }

        let mut bytes = Vec::new();
        bytes.extend(wire_varint(2)); // non-null component count
        bytes.extend(wire_varint(0)); // null component count

        bytes.extend(wire_varint(DataComponentType::CustomName as i32));
        bytes.extend(nbt_string("Excalibur"));

        bytes.extend(wire_varint(DataComponentType::Lore as i32));
        bytes.extend(wire_varint(1)); // one lore line
        bytes.extend(nbt_string("A legendary blade"));

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse patch");

        assert_eq!(buf.remaining(), 0);
        assert_eq!(
            components.get_text_component(DataComponentType::CustomName),
            Some("\"Excalibur\"")
        );
        match components.get(DataComponentType::Lore) {
            Some(DataComponentValue::StringList(lines)) => {
                assert_eq!(lines, &vec!["\"A legendary blade\"".to_string()]);
            }
            other => panic!("expected Lore StringList, got {other:?}"),
        }
    }

    #[test]
    fn test_read_instrument_holder_registry_id() {
        // Holder wire format: 0 = custom, N = registry id (N - 1). id=7 -> 8.
        let mut buf = Bytes::from(vec![8u8]);
        let holder = InstrumentHolder::read(&mut buf).expect("parse instrument holder");
        match holder {
            InstrumentHolder::RegistryId(id) => assert_eq!(id, 7),
            InstrumentHolder::Custom(_) => panic!("expected registry id"),
        }
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn test_read_instrument_holder_custom() {
        let mut bytes = vec![0u8]; // holder: custom
        bytes.push(3); // soundEvent: builtin id 2 (wire value id+1)
        bytes.extend_from_slice(&4.0f32.to_be_bytes()); // useDuration
        bytes.extend_from_slice(&16.0f32.to_be_bytes()); // range
        bytes.push(1); // durabilityDamage
        bytes.extend_from_slice(&[8, 0, 0]); // description: an empty string

        let mut buf = Bytes::from(bytes);
        let holder = InstrumentHolder::read(&mut buf).expect("parse instrument holder");
        match holder {
            InstrumentHolder::Custom(instrument) => {
                assert!(matches!(
                    instrument.sound_event,
                    crate::data::Sound::Builtin(2)
                ));
                assert_eq!(instrument.use_duration, 4.0);
                assert_eq!(instrument.range, 16.0);
                assert_eq!(instrument.durability_damage, 1);
            }
            InstrumentHolder::RegistryId(_) => panic!("expected custom instrument"),
        }
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn test_read_jukebox_song_holder_registry_id() {
        let mut buf = Bytes::from(vec![2u8]); // registry id 1
        let holder = JukeboxSongHolder::read(&mut buf).expect("parse jukebox song holder");
        match holder {
            JukeboxSongHolder::RegistryId(id) => assert_eq!(id, 1),
            JukeboxSongHolder::Custom(_) => panic!("expected registry id"),
        }
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn test_read_jukebox_song_holder_custom() {
        let mut bytes = vec![0u8]; // holder: custom
        bytes.push(1); // soundEvent: builtin id 0 (wire value id+1)
        bytes.extend_from_slice(&[8, 0, 0]); // description: an empty string
        bytes.extend_from_slice(&123.5f32.to_be_bytes()); // lengthInSeconds
        bytes.push(15); // comparatorOutput (VarInt)

        let mut buf = Bytes::from(bytes);
        let holder = JukeboxSongHolder::read(&mut buf).expect("parse jukebox song holder");
        match holder {
            JukeboxSongHolder::Custom(song) => {
                assert!(matches!(song.sound_event, crate::data::Sound::Builtin(0)));
                assert_eq!(song.length_in_seconds, 123.5);
                assert_eq!(song.comparator_output, 15);
            }
            JukeboxSongHolder::RegistryId(_) => panic!("expected custom song"),
        }
        assert_eq!(buf.remaining(), 0);
    }

    #[test]
    fn test_read_data_component_patch_equippable() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1)); // non-null component count
        bytes.extend(wire_varint(0)); // null component count
        bytes.extend(wire_varint(DataComponentType::Equippable as i32));
        bytes.extend(wire_varint(6)); // BODY slot
        bytes.extend_from_slice(&[1, 1]); // registry sound id 0
        bytes.push(0); // no model
        bytes.push(0); // no camera overlay
        bytes.push(1); // allowedEntities present
        bytes.extend(wire_varint(3)); // two explicit holder IDs
        bytes.extend(wire_varint(78)); // llama
        bytes.extend(wire_varint(135)); // trader llama
        bytes.extend_from_slice(&[1, 1, 1, 0, 1]);
        bytes.extend_from_slice(&[1, 2]); // shearing sound registry id 1

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse equippable patch");
        assert_eq!(buf.remaining(), 0);

        let equippable = components
            .get_equippable()
            .expect("equippable should be retained");
        assert_eq!(equippable.slot, EquipmentSlot::Body);
        assert!(!equippable.equip_on_interact);
        assert!(equippable.can_be_sheared);
        assert_eq!(
            equippable.allowed_entities,
            Some(HolderSet::Direct(vec![78, 135]))
        );
    }

    #[test]
    fn test_read_trim_material_holder_registry_id() {
        // Holder wire format: 0 = custom, N = registry id (N - 1). id=5 -> 6.
        let mut buf = Bytes::from(vec![6u8]);
        let holder = TrimMaterialHolder::read(&mut buf).expect("parse trim material holder");
        match holder {
            TrimMaterialHolder::RegistryId(id) => assert_eq!(id, 5),
            TrimMaterialHolder::Custom(_) => panic!("expected registry id"),
        }
        assert_eq!(buf.remaining(), 0);
    }

    /// End-to-end test of [`read_data_component_patch`] decoding a real `Holder<Instrument>`
    /// value for the `Instrument` component.
    #[test]
    fn test_read_data_component_patch_instrument_registry_id() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1)); // non-null component count
        bytes.extend(wire_varint(0)); // null component count

        bytes.extend(wire_varint(DataComponentType::Instrument as i32));
        bytes.push(8); // Holder<Instrument>: registry id 7

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse patch");
        assert_eq!(buf.remaining(), 0);

        match components
            .get_instrument()
            .expect("instrument should be decoded")
        {
            InstrumentHolder::RegistryId(id) => assert_eq!(*id, 7),
            InstrumentHolder::Custom(_) => panic!("expected registry id instrument"),
        }
    }

    /// Same as above but for a fully inline (`custom`) `Holder<Instrument>`, exercising the
    /// sound/useDuration/range/description fields.
    #[test]
    fn test_read_data_component_patch_instrument_custom() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1));
        bytes.extend(wire_varint(0));

        bytes.extend(wire_varint(DataComponentType::Instrument as i32));
        bytes.push(0); // Holder<Instrument>: custom
        bytes.push(5); // soundEvent: builtin id 4 (wire value id+1)
        bytes.extend_from_slice(&8.0f32.to_be_bytes()); // useDuration
        bytes.extend_from_slice(&32.0f32.to_be_bytes()); // range
        bytes.push(1); // durabilityDamage
        bytes.extend_from_slice(&[8, 0, 0]); // description: an empty string

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse patch");
        assert_eq!(buf.remaining(), 0);

        match components
            .get_instrument()
            .expect("instrument should be decoded")
        {
            InstrumentHolder::Custom(instrument) => {
                assert!(matches!(
                    instrument.sound_event,
                    crate::data::Sound::Builtin(4)
                ));
                assert_eq!(instrument.range, 32.0);
            }
            InstrumentHolder::RegistryId(_) => panic!("expected custom instrument"),
        }
    }

    /// End-to-end test of [`read_data_component_patch`] decoding a real
    /// `Holder<ArmorTrim.TrimMaterial>` value for the `ProvidesTrimMaterial` component.
    #[test]
    fn test_read_data_component_patch_provides_trim_material_registry_id() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1));
        bytes.extend(wire_varint(0));

        bytes.extend(wire_varint(DataComponentType::ProvidesTrimMaterial as i32));
        bytes.push(6); // Holder<TrimMaterial>: registry id 5

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse patch");
        assert_eq!(buf.remaining(), 0);

        match components
            .get_provides_trim_material()
            .expect("provides_trim_material should be decoded")
        {
            TrimMaterialHolder::RegistryId(id) => assert_eq!(*id, 5),
            TrimMaterialHolder::Custom(_) => panic!("expected registry id material"),
        }
    }

    /// Same as above but for a fully inline (`custom`) `Holder<ArmorTrim.TrimMaterial>`.
    #[test]
    fn test_read_data_component_patch_provides_trim_material_custom() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1));
        bytes.extend(wire_varint(0));

        bytes.extend(wire_varint(DataComponentType::ProvidesTrimMaterial as i32));
        bytes.push(0); // Holder<TrimMaterial>: custom
        bytes.extend(wire_string("modded_alloy")); // paletteId
        bytes.extend_from_slice(&[8, 0, 0]); // description: an empty string

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse patch");
        assert_eq!(buf.remaining(), 0);

        match components
            .get_provides_trim_material()
            .expect("provides_trim_material should be decoded")
        {
            TrimMaterialHolder::Custom(material) => {
                assert_eq!(material.palette_id, "minecraft:modded_alloy");
            }
            TrimMaterialHolder::RegistryId(_) => panic!("expected custom material"),
        }
    }

    #[test]
    fn test_read_data_component_patch_tooltip_display() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1)); // one non-null component
        bytes.extend(wire_varint(0)); // no removals
        bytes.extend(wire_varint(DataComponentType::TooltipDisplay as i32));
        bytes.push(1); // splitLines = true
        bytes.push(0); // hideTooltip = false
        bytes.extend(wire_varint(2));
        bytes.extend(wire_varint(DataComponentType::Lore as i32));
        bytes.extend(wire_varint(DataComponentType::Unbreakable as i32));

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse tooltip display");
        assert_eq!(buf.remaining(), 0);
        assert_eq!(
            components.get_tooltip_display(),
            Some(&TooltipDisplay {
                split_lines: true,
                hide_tooltip: false,
                hidden_components: vec![DataComponentType::Lore, DataComponentType::Unbreakable,],
            })
        );
    }

    #[test]
    fn test_read_data_component_patch_tool_with_rules() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1)); // one non-null component
        bytes.extend(wire_varint(0)); // no removals
        bytes.extend(wire_varint(DataComponentType::Tool as i32));

        bytes.extend(wire_varint(2)); // 2 rules
        // Rule 1: explicit block IDs [5, 6], speed 4.0, correctForDrops = true
        bytes.extend(wire_varint(3)); // holder set: 2 holders + 1
        bytes.extend(wire_varint(5));
        bytes.extend(wire_varint(6));
        bytes.push(1); // has speed
        bytes.extend_from_slice(&4.0f32.to_be_bytes());
        bytes.push(1); // has correctForDrops
        bytes.push(1); // true
        // Rule 2: tag reference, no speed, no correctForDrops
        bytes.extend(wire_varint(0)); // holder set: tag
        bytes.extend(wire_string("minecraft:mineable/pickaxe"));
        bytes.push(0); // no speed
        bytes.push(0); // no correctForDrops

        bytes.extend_from_slice(&1.5f32.to_be_bytes()); // defaultMiningSpeed
        bytes.extend(wire_varint(2)); // damagePerBlock
        bytes.push(1); // canDestroyBlocksInCreative = true

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse tool component");
        assert_eq!(buf.remaining(), 0);

        let tool = match components.get(DataComponentType::Tool) {
            Some(DataComponentValue::Tool(tool)) => tool,
            other => panic!("expected Tool component, got {other:?}"),
        };
        assert_eq!(tool.rules.len(), 2);
        assert_eq!(tool.rules[0].blocks, HolderSet::Direct(vec![5, 6]));
        assert_eq!(tool.rules[0].speed, Some(4.0));
        assert_eq!(tool.rules[0].correct_for_drops, Some(true));
        assert_eq!(tool.rules[1].blocks, HolderSet::Tag("minecraft:mineable/pickaxe".to_string()));
        assert_eq!(tool.rules[1].speed, None);
        assert_eq!(tool.rules[1].correct_for_drops, None);
        assert_eq!(tool.default_mining_speed, 1.5);
        assert_eq!(tool.damage_per_block, 2);
        assert!(tool.can_destroy_blocks_in_creative);
    }

    #[test]
    fn test_read_data_component_patch_can_break_predicate() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(1)); // one non-null component
        bytes.extend(wire_varint(0)); // no removals
        bytes.extend(wire_varint(DataComponentType::CanBreak as i32));

        bytes.extend(wire_varint(1)); // 1 predicate
        bytes.push(1); // has blocks
        bytes.extend(wire_varint(2)); // 1 holder + 1
        bytes.extend(wire_varint(42));
        bytes.push(0); // no properties
        bytes.push(0); // no nbt
        // DataComponentMatchers: exact (0 count) + partial (0 count)
        bytes.extend(wire_varint(0));
        bytes.extend(wire_varint(0));

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse can_break component");
        assert_eq!(buf.remaining(), 0);

        let predicate = match components.get(DataComponentType::CanBreak) {
            Some(DataComponentValue::AdventureModePredicate(p)) => p,
            other => panic!("expected AdventureModePredicate component, got {other:?}"),
        };
        assert_eq!(predicate.predicates.len(), 1);
        assert_eq!(predicate.predicates[0].blocks, Some(HolderSet::Direct(vec![42])));
        assert_eq!(predicate.predicates[0].properties, None);
    }

    #[test]
    fn test_read_data_component_patch_preserves_item_model_and_custom_model_data() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(2)); // two non-null components
        bytes.extend(wire_varint(0)); // no removals
        bytes.extend(wire_varint(DataComponentType::ItemModel as i32));
        bytes.extend(wire_string("example:wand"));
        bytes.extend(wire_varint(DataComponentType::CustomModelData as i32));
        bytes.extend(wire_varint(2));
        bytes.extend_from_slice(&2.0f32.to_be_bytes());
        bytes.extend_from_slice(&4.0f32.to_be_bytes());
        bytes.extend(wire_varint(2));
        bytes.extend_from_slice(&[1, 0]);
        bytes.extend(wire_varint(1));
        bytes.extend(wire_string("selected"));
        bytes.extend(wire_varint(1));
        bytes.extend_from_slice(&(0xff00ff00u32 as i32).to_be_bytes());

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse custom item patch");
        assert_eq!(buf.remaining(), 0);
        assert_eq!(components.get_string(DataComponentType::ItemModel), Some("example:wand"));
        assert_eq!(
            components.get_custom_model_data(),
            Some(&CustomModelData {
                floats: vec![2.0, 4.0],
                bools: vec![true, false],
                strings: vec!["selected".to_string()],
                colors: vec![0xff00ff00u32 as i32],
            })
        );
    }

    #[test]
    fn test_read_data_component_patch_decodes_custom_item_weapon_defaults() {
        let mut bytes = Vec::new();
        bytes.extend(wire_varint(4)); // non-null components
        bytes.extend(wire_varint(0)); // removals
        bytes.extend(wire_varint(DataComponentType::Repairable as i32));
        bytes.extend(wire_varint(2));
        bytes.extend(wire_varint(99));
        bytes.extend(wire_varint(DataComponentType::PiercingWeapon as i32));
        bytes.extend_from_slice(&[1, 0, 0, 0]);
        bytes.extend(wire_varint(DataComponentType::KineticWeapon as i32));
        bytes.extend(wire_varint(2)); // contact cooldown
        bytes.extend(wire_varint(3)); // delay
        bytes.push(1); // dismount condition present
        bytes.extend(wire_varint(4));
        bytes.extend_from_slice(&1.5f32.to_be_bytes());
        bytes.extend_from_slice(&2.5f32.to_be_bytes());
        bytes.extend_from_slice(&[0, 0]); // no knockback/damage conditions
        bytes.extend_from_slice(&0.0f32.to_be_bytes());
        bytes.extend_from_slice(&1.0f32.to_be_bytes());
        bytes.extend_from_slice(&[0, 0]); // no sounds
        bytes.extend(wire_varint(DataComponentType::AttackAnimation as i32));
        bytes.extend(wire_varint(1)); // type
        bytes.extend(wire_varint(8)); // duration

        let mut buf = Bytes::from(bytes);
        let components = read_data_component_patch(&mut buf).expect("parse weapon defaults");
        assert_eq!(buf.remaining(), 0);
        assert!(matches!(components.get(DataComponentType::Repairable), Some(DataComponentValue::HolderSet(HolderSet::Direct(ids))) if ids == &vec![99]));
        assert!(matches!(components.get(DataComponentType::PiercingWeapon), Some(DataComponentValue::PiercingWeapon(weapon)) if weapon.deals_knockback && !weapon.dismounts));
        let Some(DataComponentValue::KineticWeapon(weapon)) = components.get(DataComponentType::KineticWeapon) else { panic!("there is one") };
        let condition = KineticWeaponCondition { max_duration_ticks: 4, min_speed: 1.5, min_relative_speed: 2.5 };
        assert_eq!((weapon.delay_ticks, &weapon.dismount_conditions), (3, &Some(condition)));
        assert!(matches!(components.get(DataComponentType::AttackAnimation), Some(DataComponentValue::SwingAnimation(SwingAnimation { animation_type: SwingAnimationType::Whack, duration: 8 }))));
    }

    #[test]
    fn components_of_the_server_go_back_unchanged() {
        let mut wire = BytesMut::new();
        write_varint(&mut wire, 2);
        write_varint(&mut wire, 1);
        write_varint(&mut wire, DataComponentType::Damage as i32);
        write_varint(&mut wire, 300);
        write_varint(&mut wire, DataComponentType::PotionContents as i32);
        wire.put_slice(&[1, 4, 0, 0, 1]);
        write_string(&mut wire, "name");
        write_varint(&mut wire, DataComponentType::Rarity as i32);

        let patch = read_data_component_patch(&mut wire.clone().freeze()).unwrap();
        let mut written = BytesMut::new();
        write_data_component_patch(&mut written, &patch, false);
        assert_eq!(written, wire);
    }

    #[test]
    fn changed_components_are_written_anew() {
        let mut patch = DataComponents::new();
        patch.put(DataComponentType::DyedColor, DataComponentValue::Int(0x0102_0304));
        patch.put(
            DataComponentType::StoredEnchantments,
            DataComponentValue::Enchantments(ItemEnchantments {
                enchantments: vec![Enchantment { id: 7, level: 2 }],
            }),
        );
        patch.put(DataComponentType::PotionContents, DataComponentValue::PotionContents(Box::new(PotionContents::new(3))));
        patch.put(DataComponentType::Instrument, DataComponentValue::Instrument(Box::new(InstrumentHolder::RegistryId(0))));
        patch.put(
            DataComponentType::ItemName,
            DataComponentValue::TextComponent(r#"{"translate":"a"}"#.to_string()),
        );
        patch.put(
            DataComponentType::BundleContents,
            DataComponentValue::ItemStackList(vec![ItemStackTemplate {
                item_id: 5,
                count: 6,
                data_components: DataComponents::new(),
            }]),
        );
        let mut written = BytesMut::new();
        write_data_component_patch(&mut written, &patch, false);
        let mut written = written.freeze();
        assert_eq!(read_data_component_patch(&mut written).unwrap(), patch);
        assert!(written.is_empty());
    }

    #[test]
    fn untrusted_components_have_their_length_in_front() {
        let mut patch = DataComponents::new();
        patch.put(DataComponentType::Damage, DataComponentValue::Int(300));
        let mut written = BytesMut::new();
        write_data_component_patch(&mut written, &patch, true);
        assert_eq!(&written[..], &[1, 0, 3, 2, 0xAC, 0x02]);
        assert_eq!(read_untrusted_component_patch(&mut written.freeze()).unwrap(), patch);
    }

    #[test]
    fn positions_have_a_sign() {
        let pos = GlobalPos { dimension: "minecraft:overworld".to_string(), x: -30, y: -64, z: 12 };
        let mut buf = BytesMut::new();
        pos.write(&mut buf);
        assert_eq!(GlobalPos::read(&mut buf.freeze()).unwrap(), pos);
    }

    #[test]
    fn a_list_must_not_be_too_long() {
        let lore = |lines: usize| {
            let mut patch = vec![1, 0, DataComponentType::Lore as u8];
            patch.extend(wire_varint(lines as i32));
            patch.extend([8, 0, 0].repeat(lines));
            read_data_component_patch(&mut Bytes::from(patch))
        };
        assert!(lore(256).is_ok());
        assert!(lore(257).is_err());
    }

    #[test]
    fn malformed_components_are_refused() {
        let read = |bytes: &[u8]| read_data_component_patch(&mut Bytes::copy_from_slice(bytes));
        assert!(read(&[1, 0, 123, 0]).is_err(), "unknown component");
        assert!(read(&[0, 1, 123]).is_err(), "unknown removed component");
        assert!(read(&[1, 0, 11, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F]).is_err(), "negative list");
        assert!(read(&[1, 0, 6, 0]).is_err(), "a name must be a tag");
        // Lists in lists without an end
        let nested = [9u8, 0, 0, 0, 1].repeat(100_000);
        assert!(read_nbt(&mut Bytes::from([&[9], nested.as_slice()].concat())).is_err());
        for array in [7, 11, 12] {
            assert!(read_nbt(&mut Bytes::copy_from_slice(&[array, 0xFF, 0xFF, 0xFF, 0xFF])).is_err());
        }
        // Not for a list, which is empty then
        let list = read_nbt(&mut Bytes::from_static(&[9, 1, 0xFF, 0xFF, 0xFF, 0xFF])).unwrap();
        assert_eq!(list, nbtx::Value::List(Vec::new()));
    }
}
