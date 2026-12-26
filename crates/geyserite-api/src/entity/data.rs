//! Public entity metadata data types.
//!
//! Ported from:
//! - org/geysermc/geyser/api/entity/data/GeyserEntityDataType.java
//! - org/geysermc/geyser/api/entity/data/GeyserListEntityDataType.java
//! - org/geysermc/geyser/api/entity/data/GeyserEntityDataTypes.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/entity/data

use std::{fmt, marker::PhantomData, ops::Deref};
use std::sync::LazyLock;


use crate::util::Identifier;

pub mod types;

/// Describes one supported value which can be overridden on an entity.
///
/// Values are identified solely by their identifier, matching Java's
/// `GeyserEntityDataType.equals` implementation. The type parameter prevents
/// assigning a value of the wrong Rust type to a known data key.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct GeyserEntityDataType<T> {
    identifier: Identifier,
    marker: PhantomData<fn() -> T>,
}

impl<T> GeyserEntityDataType<T> {
    /// Constructs a built-in entity data key.
    pub fn new(identifier: Identifier) -> Self {
        Self {
            identifier,
            marker: PhantomData,
        }
    }

    /// The key's namespaced identifier.
    pub fn identifier(&self) -> &Identifier {
        &self.identifier
    }
}

impl<T> fmt::Debug for GeyserEntityDataType<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GeyserEntityDataType")
            .field("identifier", &self.identifier)
            .field("value_type", &std::any::type_name::<T>())
            .finish()
    }
}

/// A metadata type containing a list of a known entry type.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct GeyserListEntityDataType<T> {
    inner: GeyserEntityDataType<Vec<T>>,
}

impl<T> GeyserListEntityDataType<T> {
    /// Constructs a built-in list metadata key.
    pub fn new(identifier: Identifier) -> Self {
        Self {
            inner: GeyserEntityDataType::new(identifier),
        }
    }

    /// The key's namespaced identifier.
    pub fn identifier(&self) -> &Identifier {
        self.inner.identifier()
    }

    /// Views this list key as a generic entity-data key.
    pub fn as_data_type(&self) -> &GeyserEntityDataType<Vec<T>> {
        &self.inner
    }
}

/// So that it can be used like any other key
impl<T> Deref for GeyserListEntityDataType<T> {
    type Target = GeyserEntityDataType<Vec<T>>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<T> fmt::Debug for GeyserListEntityDataType<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GeyserListEntityDataType")
            .field("identifier", self.identifier())
            .field("entry_type", &std::any::type_name::<T>())
            .finish()
    }
}

/// A value of one of the [`geyser_entity_data_types`]
#[derive(Debug, Clone, PartialEq)]
pub enum GeyserEntityDataValue {
    Byte(i8),
    Int(i32),
    Float(f32),
    Bool(bool),
    Vector(types::Vector3f),
    Hitboxes(Vec<types::Hitbox>),
}

/// A Rust type that entity data can have
pub trait EntityDataContent: Sized {
    fn into_value(self) -> GeyserEntityDataValue;

    /// `None` if the value has another type
    fn from_value(value: GeyserEntityDataValue) -> Option<Self>;
}

macro_rules! entity_data_content {
    ($($variant:ident($content:ty)),* $(,)?) => {$(
        impl EntityDataContent for $content {
            fn into_value(self) -> GeyserEntityDataValue {
                GeyserEntityDataValue::$variant(self)
            }

            fn from_value(value: GeyserEntityDataValue) -> Option<Self> {
                match value {
                    GeyserEntityDataValue::$variant(value) => Some(value),
                    _ => None,
                }
            }
        }
    )*};
}

entity_data_content! {
    Byte(i8),
    Int(i32),
    Float(f32),
    Bool(bool),
    Vector(types::Vector3f),
    Hitboxes(Vec<types::Hitbox>),
}

fn key<T>(namespace: &str, path: &str) -> GeyserEntityDataType<T> {
    GeyserEntityDataType::new(
        Identifier::new(namespace, path).expect("built-in entity data key is valid"),
    )
}

/// The built-in entity metadata keys accepted by Geyser.
pub mod geyser_entity_data_types {
    use super::*;
    use types::{Hitbox, Vector3f};

    pub static COLOR: LazyLock<GeyserEntityDataType<i8>> = LazyLock::new(|| key("minecraft", "color"));
    pub static VARIANT: LazyLock<GeyserEntityDataType<i32>> = LazyLock::new(|| key("minecraft", "variant"));
    pub static WIDTH: LazyLock<GeyserEntityDataType<f32>> = LazyLock::new(|| key("geysermc", "width"));
    pub static HEIGHT: LazyLock<GeyserEntityDataType<f32>> = LazyLock::new(|| key("geysermc", "height"));
    pub static VERTICAL_OFFSET: LazyLock<GeyserEntityDataType<f32>> =
        LazyLock::new(|| key("geysermc", "vertical_offset"));
    pub static SCALE: LazyLock<GeyserEntityDataType<f32>> = LazyLock::new(|| key("minecraft", "scale"));
    pub static HITBOXES: LazyLock<GeyserListEntityDataType<Hitbox>> = LazyLock::new(|| {
        GeyserListEntityDataType::new(
            Identifier::new("minecraft", "custom_hit_test").expect("valid key"),
        )
    });
    pub static SEAT_OFFSET: LazyLock<GeyserEntityDataType<Vector3f>> =
        LazyLock::new(|| key("geysermc", "seat_offset"));
    pub static ROTATION_LOCKED_TO_VEHICLE: LazyLock<GeyserEntityDataType<bool>> =
        LazyLock::new(|| key("minecraft", "rotation_locked_to_vehicle"));
    pub static SEAT_LOCK_RIDER_ROTATION_DEGREES: LazyLock<GeyserEntityDataType<f32>> =
        LazyLock::new(|| key("minecraft", "seat_lock_rider_rotation_degrees"));
    pub static SEAT_HAS_ROTATION: LazyLock<GeyserEntityDataType<bool>> =
        LazyLock::new(|| key("geysermc", "seat_has_rotation"));
    pub static ROTATE_RIDER_DEGREES: LazyLock<GeyserEntityDataType<f32>> =
        LazyLock::new(|| key("minecraft", "rotate_rider_by"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_keys_compare_by_identifier() {
        let a = GeyserEntityDataType::<f32>::new(Identifier::parse("geysermc:width").unwrap());
        let b = GeyserEntityDataType::<f32>::new(Identifier::parse("geysermc:width").unwrap());
        assert_eq!(a, b);
    }

    #[test]
    fn built_in_namespaces_match_geyser() {
        assert_eq!(
            geyser_entity_data_types::WIDTH.identifier().as_string(),
            "geysermc:width"
        );
        assert_eq!(
            geyser_entity_data_types::COLOR.identifier().as_string(),
            "minecraft:color"
        );
    }
}
