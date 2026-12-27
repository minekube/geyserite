//! What the data types of the entity API stand for on Bedrock
//!
//! Ported from: org/geysermc/geyser/entity/EntityDataBehaviorRegistry.java
//! Ported from: org/geysermc/geyser/impl/entity/HitboxImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/c1372cfba/core/src/main/java/org/geysermc/geyser/entity/EntityDataBehaviorRegistry.java

use std::io::Cursor;

use bedrock_protocol_rs::types::entity_data_id as id;
use bedrock_protocol_rs::types::EntityDataValue;
use geyserite_api::{GeyserEntityDataValue as Value, Hitbox, Identifier, Vector3f};

use super::class::Cx;
use super::Entity;

/// The entity data that extensions can read and override
pub const TRACKED: [u32; 11] = [
    id::COLOR,
    id::VARIANT,
    id::WIDTH,
    id::HEIGHT,
    id::SCALE,
    id::SEAT_OFFSET,
    id::SEAT_LOCK_RIDER_ROTATION,
    id::SEAT_LOCK_RIDER_ROTATION_DEGREES,
    id::SEAT_HAS_ROTATION,
    id::SEAT_ROTATION_OFFSET_DEGREES,
    id::HITBOX,
];

enum Behavior {
    /// Entity data that is stored as it is, only booleans are bytes on Bedrock
    Data(u32, Kind),
    Hitboxes,
    /// Belongs to the position of the entity and not to its data
    VerticalOffset,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Byte,
    Int,
    Float,
    Bool,
    Vector,
}

fn behavior(data_type: &Identifier) -> Result<Behavior, String> {
    let name = data_type.to_string();
    Ok(match name.as_str() {
        "minecraft:color" => Behavior::Data(id::COLOR, Kind::Byte),
        "minecraft:variant" => Behavior::Data(id::VARIANT, Kind::Int),
        "geysermc:width" => Behavior::Data(id::WIDTH, Kind::Float),
        "geysermc:height" => Behavior::Data(id::HEIGHT, Kind::Float),
        "minecraft:scale" => Behavior::Data(id::SCALE, Kind::Float),
        "geysermc:seat_offset" => Behavior::Data(id::SEAT_OFFSET, Kind::Vector),
        "minecraft:rotation_locked_to_vehicle" => Behavior::Data(id::SEAT_LOCK_RIDER_ROTATION, Kind::Bool),
        "minecraft:seat_lock_rider_rotation_degrees" => {
            Behavior::Data(id::SEAT_LOCK_RIDER_ROTATION_DEGREES, Kind::Float)
        }
        "geysermc:seat_has_rotation" => Behavior::Data(id::SEAT_HAS_ROTATION, Kind::Bool),
        "minecraft:rotate_rider_by" => Behavior::Data(id::SEAT_ROTATION_OFFSET_DEGREES, Kind::Float),
        "minecraft:custom_hit_test" => Behavior::Hitboxes,
        "geysermc:vertical_offset" => Behavior::VerticalOffset,
        _ => {
            return Err(format!(
                "Unknown entity data type: {name}; only types defined in GeyserEntityDataTypes are supported"
            ))
        }
    })
}

/// What the client is shown
pub fn value(entity: &dyn Entity, data_type: &Identifier) -> Result<Option<Value>, String> {
    let read = |id| entity.base().entity_data_value(id).map_err(|error| error.to_string());
    Ok(match behavior(data_type)? {
        Behavior::Data(id, kind) => read(id)?.and_then(|value| from_bedrock(kind, value)),
        Behavior::Hitboxes => read(id::HITBOX)?.and_then(hitboxes_from_nbt),
        Behavior::VerticalOffset => Some(Value::Float(entity.bedrock_offset())),
    })
}

/// What an extension set, if it did
pub fn override_of(entity: &dyn Entity, data_type: &Identifier) -> Result<Option<Value>, String> {
    let read = |id| entity.base().entity_data_override(id).map_err(|error| error.to_string());
    Ok(match behavior(data_type)? {
        Behavior::Data(id, kind) => read(id)?.and_then(|value| from_bedrock(kind, value)),
        Behavior::Hitboxes => read(id::HITBOX)?.and_then(hitboxes_from_nbt),
        Behavior::VerticalOffset => entity.base().offset_override().map(Value::Float),
    })
}

/// The client gets entity data with the next tick, and the vertical offset right away.
pub fn set_override(cx: Cx, data_type: &Identifier, value: Option<Value>) -> Result<(), String> {
    let wrong = |value: Value| format!("{value:?} is not a value for {data_type}");
    let write = |id, value| cx.base().update_entity_data_override(id, value).map_err(|error| error.to_string());
    match behavior(data_type)? {
        Behavior::Data(id, kind) => {
            let value = value.map(|value| to_bedrock(kind, value).map_err(wrong)).transpose()?;
            write(id, value)
        }
        Behavior::Hitboxes => {
            let hitboxes = match value {
                None => None,
                Some(Value::Hitboxes(hitboxes)) => Some(hitboxes),
                Some(value) => return Err(wrong(value)),
            };
            write(id::HITBOX, Some(EntityDataValue::Nbt(hitboxes_to_nbt(hitboxes.as_deref())?)))
        }
        Behavior::VerticalOffset => {
            let offset = match value {
                None => None,
                Some(Value::Float(offset)) => Some(offset),
                Some(value) => return Err(wrong(value)),
            };
            let base = cx.base();
            base.set_offset_override(offset);
            // Java moves it by nothing here, which only resets the rotation of most entities
            if base.is_valid() {
                cx.class().move_absolute_raw(cx, base.position(), cx.rotation(), base.is_on_ground(), false);
            }
            Ok(())
        }
    }
}

fn to_bedrock(kind: Kind, value: Value) -> Result<EntityDataValue, Value> {
    Ok(match (kind, value) {
        (Kind::Byte, Value::Byte(value)) => EntityDataValue::Byte(value),
        (Kind::Int, Value::Int(value)) => EntityDataValue::Int(value),
        (Kind::Float, Value::Float(value)) => EntityDataValue::Float(value),
        (Kind::Bool, Value::Bool(value)) => EntityDataValue::Byte(value.into()),
        (Kind::Vector, Value::Vector(value)) => EntityDataValue::Vector3f(value.x, value.y, value.z),
        (_, value) => return Err(value),
    })
}

fn from_bedrock(kind: Kind, value: EntityDataValue) -> Option<Value> {
    match (kind, value) {
        (Kind::Byte, EntityDataValue::Byte(value)) => Some(Value::Byte(value)),
        (Kind::Int, EntityDataValue::Int(value)) => Some(Value::Int(value)),
        (Kind::Float, EntityDataValue::Float(value)) => Some(Value::Float(value)),
        (Kind::Bool, EntityDataValue::Byte(value)) => Some(Value::Bool(value != 0)),
        (Kind::Vector, EntityDataValue::Vector3f(x, y, z)) => Some(Value::Vector(Vector3f::new(x, y, z))),
        _ => None,
    }
}

const CORNERS: [[&str; 3]; 3] = [["MinX", "MinY", "MinZ"], ["MaxX", "MaxY", "MaxZ"], ["PivotX", "PivotY", "PivotZ"]];

fn hitbox_to_nbt(hitbox: &Hitbox) -> nbtx::Value {
    let corners = [hitbox.min(), hitbox.max(), hitbox.pivot()];
    let entries = CORNERS.iter().zip(corners).flat_map(|(names, corner)| {
        names
            .iter()
            .zip([corner.x, corner.y, corner.z])
            .map(|(name, value)| (name.to_string(), nbtx::Value::Float(value)))
    });
    nbtx::Value::Compound(entries.collect())
}

/// The client goes back to the hitbox of the model with an empty compound, and has none at all with
/// one that is as small as possible.
fn hitboxes_to_nbt(hitboxes: Option<&[Hitbox]>) -> Result<Vec<u8>, String> {
    let tag = match hitboxes {
        None => nbtx::Value::Compound(Default::default()),
        Some([]) => hitbox_to_nbt(&Hitbox::default()),
        Some(hitboxes) => {
            let list = nbtx::Value::list(nbtx::FieldType::Compound, hitboxes.iter().map(hitbox_to_nbt).collect());
            nbtx::Value::Compound([("Hitboxes".to_string(), list)].into_iter().collect())
        }
    };
    nbtx::to_net_bytes(&tag).map_err(|error| error.to_string())
}

fn hitboxes_from_nbt(value: EntityDataValue) -> Option<Value> {
    let EntityDataValue::Nbt(bytes) = value else { return None };
    let Ok(nbtx::Value::Compound(tag)) = nbtx::from_net_bytes(&mut Cursor::new(bytes.as_slice())) else { return None };
    if tag.is_empty() {
        return None;
    }
    let Some(nbtx::Value::List(list)) = tag.get("Hitboxes") else { return Some(Value::Hitboxes(Vec::new())) };
    let hitboxes = list.iter().map(|hitbox| {
        let number = |name: &str| match hitbox {
            nbtx::Value::Compound(hitbox) => match hitbox.get(name) {
                Some(nbtx::Value::Float(value)) => *value,
                _ => 0.0,
            },
            _ => 0.0,
        };
        let [min, max, pivot] = CORNERS.map(|[x, y, z]| Vector3f::new(number(x), number(y), number(z)));
        Hitbox::new(min, max, pivot)
    });
    Some(Value::Hitboxes(hitboxes.collect()))
}
