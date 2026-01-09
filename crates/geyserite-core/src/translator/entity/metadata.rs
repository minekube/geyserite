//! Entity metadata translation
//!
//! Ported from: org/geysermc/geyser/translator/entity/EntityMetadataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/entity/EntityMetadataTranslator.java
//!
//! Translates Java entity metadata to Bedrock format.

use std::marker::PhantomData;

/// Metadata type identifiers
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum MetadataType {
    /// byte
    Byte = 0,
    /// VarInt
    Int = 1,
    /// VarLong
    Long = 2,
    /// float
    Float = 3,
    /// string
    String = 4,
    /// Chat component
    Chat = 5,
    /// Optional Chat
    OptChat = 6,
    /// Slot (ItemStack)
    Slot = 7,
    /// boolean
    Boolean = 8,
    /// Rotations (3 floats)
    Rotations = 9,
    /// Position
    Position = 10,
    /// Optional Position
    OptPosition = 11,
    /// Direction (VarInt enum)
    Direction = 12,
    /// Optional UUID
    OptUuid = 13,
    /// Block state (VarInt)
    BlockState = 14,
    /// Optional Block State
    OptBlockState = 15,
    /// NBT compound
    Nbt = 16,
    /// Particle
    Particle = 17,
    /// Particles (list)
    Particles = 18,
    /// Villager Data
    VillagerData = 19,
    /// Optional VarInt
    OptInt = 20,
    /// Pose
    Pose = 21,
    /// Cat variant
    CatVariant = 22,
    /// Wolf variant
    WolfVariant = 23,
    /// Frog variant
    FrogVariant = 24,
    /// Global Position (dimension + position)
    GlobalPosition = 25,
    /// Painting variant
    PaintingVariant = 26,
    /// Sniffer state
    SnifferState = 27,
    /// Armadillo state
    ArmadilloState = 28,
    /// Vector3
    Vector3 = 29,
    /// Quaternion
    Quaternion = 30,
}

impl MetadataType {
    /// Get from protocol ID
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(MetadataType::Byte),
            1 => Some(MetadataType::Int),
            2 => Some(MetadataType::Long),
            3 => Some(MetadataType::Float),
            4 => Some(MetadataType::String),
            5 => Some(MetadataType::Chat),
            6 => Some(MetadataType::OptChat),
            7 => Some(MetadataType::Slot),
            8 => Some(MetadataType::Boolean),
            9 => Some(MetadataType::Rotations),
            10 => Some(MetadataType::Position),
            11 => Some(MetadataType::OptPosition),
            12 => Some(MetadataType::Direction),
            13 => Some(MetadataType::OptUuid),
            14 => Some(MetadataType::BlockState),
            15 => Some(MetadataType::OptBlockState),
            16 => Some(MetadataType::Nbt),
            17 => Some(MetadataType::Particle),
            18 => Some(MetadataType::Particles),
            19 => Some(MetadataType::VillagerData),
            20 => Some(MetadataType::OptInt),
            21 => Some(MetadataType::Pose),
            22 => Some(MetadataType::CatVariant),
            23 => Some(MetadataType::WolfVariant),
            24 => Some(MetadataType::FrogVariant),
            25 => Some(MetadataType::GlobalPosition),
            26 => Some(MetadataType::PaintingVariant),
            27 => Some(MetadataType::SnifferState),
            28 => Some(MetadataType::ArmadilloState),
            29 => Some(MetadataType::Vector3),
            30 => Some(MetadataType::Quaternion),
            _ => None,
        }
    }

    /// Get protocol ID
    pub fn id(&self) -> u8 {
        *self as u8
    }
}

/// Entity metadata entry
#[derive(Debug, Clone)]
pub struct EntityMetadata<T> {
    /// Metadata index
    pub index: u8,
    /// Metadata type
    pub metadata_type: MetadataType,
    /// Value
    pub value: T,
}

impl<T> EntityMetadata<T> {
    /// Create a new metadata entry
    pub fn new(index: u8, metadata_type: MetadataType, value: T) -> Self {
        Self {
            index,
            metadata_type,
            value,
        }
    }

    /// Get the primitive value
    pub fn primitive_value(&self) -> &T {
        &self.value
    }
}

/// Entity metadata translator
///
/// Translates a given Java EntityMetadata into Bedrock format.
/// Uses a function to perform the translation for each metadata type.
pub struct EntityMetadataTranslator<E, T, F>
where
    F: Fn(&mut E, &EntityMetadata<T>) + Send + Sync,
{
    /// The metadata type this translator handles
    accepted_type: MetadataType,
    /// Translation function
    translate_fn: F,
    /// Phantom data for entity type
    _entity: PhantomData<E>,
    /// Phantom data for value type
    _value: PhantomData<T>,
}

impl<E, T, F> EntityMetadataTranslator<E, T, F>
where
    F: Fn(&mut E, &EntityMetadata<T>) + Send + Sync,
{
    /// Create a new translator
    pub fn new(accepted_type: MetadataType, translate_fn: F) -> Self {
        Self {
            accepted_type,
            translate_fn,
            _entity: PhantomData,
            _value: PhantomData,
        }
    }

    /// Get the accepted metadata type
    pub fn accepted_type(&self) -> MetadataType {
        self.accepted_type
    }

    /// Translate metadata
    pub fn translate(&self, entity: &mut E, metadata: &EntityMetadata<T>) {
        (self.translate_fn)(entity, metadata);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metadata_type() {
        assert_eq!(MetadataType::from_id(0), Some(MetadataType::Byte));
        assert_eq!(MetadataType::from_id(8), Some(MetadataType::Boolean));
        assert_eq!(MetadataType::Boolean.id(), 8);
    }

    #[test]
    fn test_entity_metadata() {
        let metadata = EntityMetadata::new(0, MetadataType::Byte, 0x01u8);
        assert_eq!(metadata.index, 0);
        assert_eq!(metadata.metadata_type, MetadataType::Byte);
        assert_eq!(*metadata.primitive_value(), 0x01u8);
    }

    #[test]
    fn test_translator() {
        struct TestEntity {
            value: i32,
        }

        let translator = EntityMetadataTranslator::new(
            MetadataType::Int,
            |entity: &mut TestEntity, metadata: &EntityMetadata<i32>| {
                entity.value = *metadata.primitive_value();
            },
        );

        let mut entity = TestEntity { value: 0 };
        let metadata = EntityMetadata::new(1, MetadataType::Int, 42);
        translator.translate(&mut entity, &metadata);
        
        assert_eq!(entity.value, 42);
    }
}
