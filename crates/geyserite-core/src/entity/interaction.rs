//! Entity interaction result simulation for the live generic entity path.
//!
//! Ported from: org/geysermc/geyser/entity/type/Entity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/Entity.java
//! Ported from: org/geysermc/geyser/entity/type/LivingEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/LivingEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/MobEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/MobEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/AnimalEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/AnimalEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/farm/CowEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/farm/CowEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/MooshroomEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/MooshroomEntity.java

use geyserite_protocol_java::data::{
    DataComponentType, DataComponentValue, Equippable, HolderSet, ResourceKey,
};
use geyserite_protocol_java::packets::serverbound::Hand;

use super::{Entity, EntityFlag, JavaEntityType};
use crate::session::GeyserSession;
use crate::util::{InteractionResult, InteractiveTag};

/// The professions nobody can trade with: none and nitwit, as numbered by Bedrock.
const JOBLESS: [i32; 2] = [0, 14];

/// Which button Bedrock should show for the entity.
///
/// Ported from: `MobEntity.testInteraction`, `AbstractMerchantEntity.testMobInteraction`
pub fn test_interaction<E: Entity + ?Sized>(
    entity: &E,
    session: &GeyserSession,
    hand: Hand,
) -> InteractiveTag {
    let villager = entity.java_entity_type() == Some(JavaEntityType::Villager);
    let merchant = villager || entity.java_entity_type() == Some(JavaEntityType::WanderingTrader);
    if !merchant || !entity.is_alive() {
        return InteractiveTag::None;
    }

    let item = {
        let inventory = session.player_inventory().read();
        match hand {
            Hand::MainHand => inventory.item_in_hand().clone(),
            Hand::OffHand => inventory.offhand().clone(),
        }
    };
    let identifier = session
        .item_mappings()
        .get_mapping(item.java_id())
        .map(|mapping| mapping.java_identifier.as_str())
        .unwrap_or("minecraft:air");
    if identifier == "minecraft:name_tag" {
        let component_cache = session.component_cache().read();
        if item
            .get_component(identifier, &component_cache, DataComponentType::CustomName)
            .is_some()
        {
            return InteractiveTag::Name;
        }
    }

    let base = entity.base();
    let has_job = matches!(
        base.get_entity_data(bedrock_protocol_rs::types::entity_data_id::VARIANT),
        Some(bedrock_protocol_rs::types::EntityDataValue::Int(profession))
            if !JOBLESS.contains(&profession)
    );
    let trades = !villager || !base.get_flag(EntityFlag::Sleeping) && has_job;
    if identifier != "minecraft:villager_spawn_egg" && trades && !base.get_flag(EntityFlag::Baby) {
        return InteractiveTag::Trade;
    }
    InteractiveTag::None
}

/// Simulate the Java interaction-result hierarchy for a live generic entity.
///
/// Mooshroom is currently the generic path with a complete hierarchy here. It
/// includes Mob priority interactions, Mooshroom, Cow, Animal, LivingEntity's
/// equip-on-interact path, and base Entity leash/shear behavior so the caller can
/// safely decide whether to try the off hand.
pub fn interact<E: Entity + ?Sized>(
    entity: &E,
    session: &GeyserSession,
    hand: Hand,
) -> InteractionResult {
    if entity.java_entity_type() != Some(JavaEntityType::Mooshroom) || !entity.is_alive() {
        return InteractionResult::Pass;
    }

    let item = {
        let inventory = session.player_inventory().read();
        match hand {
            Hand::MainHand => inventory.item_in_hand().clone(),
            Hand::OffHand => inventory.offhand().clone(),
        }
    };
    let identifier = session
        .item_mappings()
        .get_mapping(item.java_id())
        .map(|mapping| mapping.java_identifier.as_str())
        .unwrap_or("minecraft:air");

    // MobEntity.checkPriorityInteractions: a named name tag wins before the
    // species-specific interaction; every SpawnEggItem consumes the action.
    if identifier == "minecraft:name_tag" {
        let component_cache = session.component_cache().read();
        if item
            .get_component(identifier, &component_cache, DataComponentType::CustomName)
            .is_some()
        {
            return InteractionResult::Success;
        }
    } else if identifier.ends_with("_spawn_egg") {
        return InteractionResult::Consume;
    }

    let is_baby = entity.base().get_flag(EntityFlag::Baby);
    let is_brown = matches!(
        entity
            .base()
            .get_entity_data(bedrock_protocol_rs::types::entity_data_id::VARIANT),
        Some(bedrock_protocol_rs::types::EntityDataValue::Int(1))
    );
    let is_suspicious_effect_holder = crate::registry::r#type::UtilMappings::get()
        .suspicious_effect_holders()
        .iter()
        .any(|holder| holder.as_string() == identifier);

    let result = mooshroom_mob_interaction_result(
        is_baby,
        entity.is_alive(),
        is_brown,
        identifier,
        is_suspicious_effect_holder,
    );
    if result.consumes_action() {
        return result;
    }

    // CowEntity.mobInteract: adult cows can be milked. Java also plays the
    // Bedrock milk sound locally because the Java server's response does not.
    if !is_baby && identifier == "minecraft:bucket" {
        use bedrock_protocol_rs::packet::{LevelSoundEventPacket, sound_events};
        use bedrock_protocol_rs::types::Vector3f as BedrockVec3f;

        let position = entity.bedrock_position();
        session.send_packet(&LevelSoundEventPacket {
            sound: sound_events::MILK,
            position: BedrockVec3f::new(position.x, position.y, position.z),
            extra_data: -1,
            identifier: String::new(),
            baby_sound: false,
            relative_volume_disabled: false,
            entity_unique_id: 0,
            fire_at_position: None,
        });
        return InteractionResult::Success;
    }

    // AnimalEntity.mobInteract via CowEntity.getFoodTag(). Babies use SUCCESS
    // (and need Bedrock's local feed animation); adults use CONSUME.
    let cow_food = ResourceKey::minecraft("cow_food");
    if session.tag_cache().is_item_in_tag(&cow_food, item.java_id()) {
        if is_baby {
            session.send_packet(&bedrock_protocol_rs::packet::EntityEventPacket::new(
                entity.geyser_id(),
                bedrock_protocol_rs::packet::EntityEventType::BabyAnimalFeed,
                0,
            ));
            return InteractionResult::Success;
        }
        return InteractionResult::Consume;
    }

    // LivingEntity.interact: items configured to equip on interaction succeed
    // only when their target slot is empty and the holder set permits Mooshrooms.
    if let Some(equippable) = resolved_equippable(session, &item, identifier) {
        if equippable.equip_on_interact
            && equipment_usable_by_entity(session, &equippable, JavaEntityType::Mooshroom)
            && entity
                .equipment_item(to_entity_equipment_slot(equippable.slot))
                .is_empty()
        {
            return InteractionResult::Success;
        }
    }

    // Entity.interact's leash handling. Mooshrooms are non-hostile mobs and
    // therefore implement Leashable through MobEntity.
    if identifier == "minecraft:lead" {
        let leash_holder = entity.base().leash_holder_bedrock_id();
        if leash_holder == session.player_entity().geyser_id() as i64 {
            return InteractionResult::Success;
        }
        let holder_is_player = if leash_holder < 0 {
            false
        } else {
            session
                .entity_cache()
                .read()
                .get_entity_by_geyser_id(leash_holder as u64)
                .is_some_and(|holder| holder.bedrock_entity_type() == "minecraft:player")
        };
        if !holder_is_player {
            return InteractionResult::Success;
        }
    }

    // Shears can drop this mob's leash or any leash it is holding. Adult
    // Mooshroom shearing already returned above; this preserves the base
    // Entity behavior for baby Mooshrooms.
    if identifier == "minecraft:shears" {
        if has_leashes_to_drop(entity, session)
            || (!session.sneaking() && can_shear_equipment(entity, session))
        {
            return InteractionResult::Success;
        }
    }

    InteractionResult::Pass
}

fn resolved_equippable(
    session: &GeyserSession,
    item: &crate::inventory::GeyserItemStack,
    identifier: &str,
) -> Option<Equippable> {
    let component_cache = session.component_cache().read();
    match item.get_component(identifier, &component_cache, DataComponentType::Equippable) {
        Some(DataComponentValue::Equippable(equippable)) => Some(equippable),
        _ => None,
    }
}

fn equipment_usable_by_entity(
    session: &GeyserSession,
    equippable: &Equippable,
    entity_type: JavaEntityType,
) -> bool {
    match &equippable.allowed_entities {
        None => true,
        Some(HolderSet::Direct(entities)) => entities
            .iter()
            .any(|id| JavaEntityType::from_id(*id) == Some(entity_type)),
        Some(HolderSet::Tag(tag)) => session
            .tag_cache()
            .get_raw(
                &crate::session::cache::tag_cache::registry::entity_type(),
                &ResourceKey::parse(tag),
            )
            .iter()
            .any(|id| JavaEntityType::from_id(*id) == Some(entity_type)),
    }
}

fn to_entity_equipment_slot(
    slot: geyserite_protocol_java::data::EquipmentSlot,
) -> crate::entity::EquipmentSlot {
    use crate::entity::EquipmentSlot as EntitySlot;
    use geyserite_protocol_java::data::EquipmentSlot as ProtocolSlot;

    match slot {
        ProtocolSlot::MainHand => EntitySlot::MainHand,
        ProtocolSlot::OffHand => EntitySlot::OffHand,
        ProtocolSlot::Boots => EntitySlot::Boots,
        ProtocolSlot::Leggings => EntitySlot::Leggings,
        ProtocolSlot::Chestplate => EntitySlot::Chestplate,
        ProtocolSlot::Helmet => EntitySlot::Helmet,
        ProtocolSlot::Body => EntitySlot::Body,
        ProtocolSlot::Saddle => EntitySlot::Saddle,
    }
}

fn can_shear_equipment<E: Entity + ?Sized>(entity: &E, session: &GeyserSession) -> bool {
    if !entity.base().passengers().is_empty() {
        return false;
    }

    use crate::entity::EquipmentSlot;
    for slot in [
        EquipmentSlot::MainHand,
        EquipmentSlot::OffHand,
        EquipmentSlot::Boots,
        EquipmentSlot::Leggings,
        EquipmentSlot::Chestplate,
        EquipmentSlot::Helmet,
        EquipmentSlot::Body,
        EquipmentSlot::Saddle,
    ] {
        let equipped = entity.equipment_item(slot);
        if equipped.is_empty() {
            continue;
        }
        let Some(identifier) = session
            .item_mappings()
            .get_mapping(equipped.java_id())
            .map(|mapping| mapping.java_identifier.as_str())
        else {
            continue;
        };
        let Some(equippable) = resolved_equippable(session, &equipped, identifier) else {
            continue;
        };
        if equippable.can_be_sheared
            && (session.game_mode() == 1
                || !crate::util::item_utils::ItemUtils::has_effect(
                    session,
                    Some(&equipped),
                    crate::item::EnchantmentComponent::PreventArmorChange,
                ))
        {
            return true;
        }
    }
    false
}

/// Whether Java's base `Entity.interact` would find a leash to cut.
fn has_leashes_to_drop<E: Entity + ?Sized>(entity: &E, session: &GeyserSession) -> bool {
    if entity.base().leash_holder_bedrock_id() != -1 {
        return true;
    }

    let position = entity.position();
    let search = crate::level::BoundingBox::new(
        f64::from(position.x),
        f64::from(position.y),
        f64::from(position.z),
        32.0,
        32.0,
        32.0,
    );
    session.entity_cache().read().all_entities().iter().any(|candidate| {
        if candidate.base().leash_holder_bedrock_id() != entity.geyser_id() as i64 {
            return false;
        }
        let position = candidate.position();
        let width = f64::from(candidate.base().bounding_box_width());
        let leashed = crate::level::BoundingBox::new(
            f64::from(position.x),
            f64::from(position.y),
            f64::from(position.z),
            width,
            f64::from(candidate.base().bounding_box_height()),
            width,
        );
        search.intersects(&leashed)
    })
}

/// Pure decision function for `MooshroomEntity.mobInteract`.
///
/// Keeping this separate from session/cache access makes the exact Java ordering
/// regression-testable: bowl, shears, then brown-Mooshroom suspicious holders.
fn mooshroom_mob_interaction_result(
    is_baby: bool,
    is_alive: bool,
    is_brown: bool,
    item_identifier: &str,
    is_suspicious_effect_holder: bool,
) -> InteractionResult {
    if !is_baby && item_identifier == "minecraft:bowl" {
        InteractionResult::Success
    } else if !is_baby && is_alive && item_identifier == "minecraft:shears" {
        InteractionResult::Success
    } else if is_brown && !is_baby && is_suspicious_effect_holder {
        InteractionResult::Success
    } else {
        InteractionResult::Pass
    }
}

#[cfg(test)]
mod tests {
    use super::mooshroom_mob_interaction_result;
    use crate::util::InteractionResult;

    #[test]
    fn adult_bowl_and_live_shears_succeed() {
        assert_eq!(
            mooshroom_mob_interaction_result(false, true, false, "minecraft:bowl", false),
            InteractionResult::Success
        );
        assert_eq!(
            mooshroom_mob_interaction_result(false, true, false, "minecraft:shears", false),
            InteractionResult::Success
        );
        assert_eq!(
            mooshroom_mob_interaction_result(false, false, false, "minecraft:shears", false),
            InteractionResult::Pass
        );
    }

    #[test]
    fn suspicious_holder_requires_brown_adult() {
        assert_eq!(
            mooshroom_mob_interaction_result(
                false,
                true,
                true,
                "minecraft:golden_dandelion",
                true,
            ),
            InteractionResult::Success
        );
        assert_eq!(
            mooshroom_mob_interaction_result(
                false,
                true,
                false,
                "minecraft:golden_dandelion",
                true,
            ),
            InteractionResult::Pass
        );
        assert_eq!(
            mooshroom_mob_interaction_result(
                true,
                true,
                true,
                "minecraft:golden_dandelion",
                true,
            ),
            InteractionResult::Pass
        );
        assert_eq!(
            mooshroom_mob_interaction_result(
                false,
                true,
                true,
                "minecraft:brown_mushroom",
                false,
            ),
            InteractionResult::Pass
        );
    }

    #[test]
    fn babies_cannot_be_bowled_or_sheared() {
        for item in ["minecraft:bowl", "minecraft:shears"] {
            assert_eq!(
                mooshroom_mob_interaction_result(true, true, true, item, false),
                InteractionResult::Pass
            );
        }
    }
}
