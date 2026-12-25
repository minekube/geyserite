//! Public per-connection entity view.
//!
//! Ported from: org/geysermc/geyser/api/entity/type/GeyserEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/c1372cfba/api/src/main/java/org/geysermc/geyser/api/entity/type/GeyserEntity.java

use std::any::Any;
use std::sync::Arc;

use uuid::Uuid;

use super::data::{EntityDataContent, GeyserEntityDataType, GeyserEntityDataValue};
use super::property::{BatchPropertyUpdater, EntityPropertyUpdate};
use super::{EntityPropertyValue, GeyserEntityDefinition, Vector3f};
use crate::Identifier;

pub mod player;
pub use player::{GeyserAvatarEntity, GeyserPlayerEntity};

/// An entity as one connection sees it. No two connections share an entity.
///
/// Everything here is about the entity as it is now, so it can be kept. [`GeyserEntityExt`] has the
/// methods with types for its data.
pub trait GeyserEntity: Any + Send + Sync {
    /// The id the Java server gave the entity, -1 if it doesn't know it
    fn java_id(&self) -> i32;

    /// The id Bedrock knows the entity by
    fn geyser_id(&self) -> u64;

    /// `None` if the Java server doesn't know the entity
    fn uuid(&self) -> Option<Uuid>;

    fn definition(&self) -> Arc<dyn GeyserEntityDefinition>;

    /// The position on Java. That on Bedrock can be higher.
    fn position(&self) -> Vector3f;

    /// What the entity rides
    fn vehicle(&self) -> Option<Arc<dyn GeyserEntity>>;

    /// Who rides the entity right now
    fn passengers(&self) -> Vec<Arc<dyn GeyserEntity>>;

    /// See [`GeyserEntityExt::value`].
    fn data_value(&self, data_type: &Identifier) -> Result<Option<GeyserEntityDataValue>, String>;

    /// See [`GeyserEntityExt::override_of`].
    fn data_override(&self, data_type: &Identifier) -> Result<Option<GeyserEntityDataValue>, String>;

    /// See [`GeyserEntityExt::set_override`].
    fn set_data_override(&self, data_type: &Identifier, value: Option<GeyserEntityDataValue>) -> Result<(), String>;

    /// See [`GeyserEntityExt::update_properties_batched`]. Nothing changes if one of the updates is
    /// wrong.
    fn update_properties(&self, updates: Vec<EntityPropertyUpdate>, immediate: bool) -> Result<(), String>;

    /// Changes a property that was registered for this kind of entity in the
    /// [`GeyserDefineEntityPropertiesEvent`](crate::GeyserDefineEntityPropertiesEvent). `None`
    /// restores its default. The client gets it with the next tick.
    fn update_property(&self, property: &Identifier, value: Option<EntityPropertyValue>) -> Result<(), String> {
        self.update_properties(vec![(property.clone(), value)], false)
    }

    /// This entity as something that looks like a player, if it does
    fn as_avatar(&self) -> Option<&dyn GeyserAvatarEntity> {
        None
    }

    /// This entity as a player, if it is one
    fn as_player(&self) -> Option<&dyn GeyserPlayerEntity> {
        None
    }
}

/// What a trait object can't have, for every entity
pub trait GeyserEntityExt: GeyserEntity {
    /// What the client is shown: the override, or else what the entity has by itself. See
    /// [`geyser_entity_data_types`](super::geyser_entity_data_types) for what there is.
    fn value<T: EntityDataContent>(&self, data_type: &GeyserEntityDataType<T>) -> Result<Option<T>, String> {
        typed(data_type, self.data_value(data_type.identifier())?)
    }

    /// The override of an extension, if there is one
    fn override_of<T: EntityDataContent>(&self, data_type: &GeyserEntityDataType<T>) -> Result<Option<T>, String> {
        typed(data_type, self.data_override(data_type.identifier())?)
    }

    /// Shows the client another value than the entity has, no matter what the server sends. `None`
    /// goes back to that.
    fn set_override<T: EntityDataContent>(
        &self,
        data_type: &GeyserEntityDataType<T>,
        value: Option<T>,
    ) -> Result<(), String> {
        self.set_data_override(data_type.identifier(), value.map(T::into_value))
    }

    /// Changes several properties at once. They are sent with the next tick, unless `immediate`
    /// says that they are needed before it.
    fn update_properties_batched(
        &self,
        fill: impl FnOnce(&mut BatchPropertyUpdater),
        immediate: bool,
    ) -> Result<(), String> {
        let mut updater = BatchPropertyUpdater::default();
        fill(&mut updater);
        self.update_properties(updater.into_updates(), immediate)
    }
}

impl<E: GeyserEntity + ?Sized> GeyserEntityExt for E {}

fn typed<T: EntityDataContent>(
    data_type: &GeyserEntityDataType<T>,
    value: Option<GeyserEntityDataValue>,
) -> Result<Option<T>, String> {
    let wrong = || format!("the values of {} have another type", data_type.identifier());
    value.map(|value| T::from_value(value).ok_or_else(wrong)).transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::geyser_entity_data_types::{COLOR, HITBOXES, WIDTH};
    use crate::entity::Hitbox;
    use crate::test_support::MockEntity;

    #[test]
    fn a_value_has_the_type_of_its_key() {
        let entity: Arc<dyn GeyserEntity> = Arc::new(MockEntity::default());
        entity.set_override(&WIDTH, Some(2.5)).unwrap();
        entity.set_override(&HITBOXES, Some(vec![Hitbox::default()])).unwrap();
        assert_eq!(entity.override_of(&WIDTH), Ok(Some(2.5)));
        assert_eq!(entity.value(&HITBOXES).unwrap().unwrap().len(), 1);
        assert_eq!(entity.value(&COLOR), Ok(None));

        let wrong = GeyserEntityDataType::<bool>::new(WIDTH.identifier().clone());
        assert!(entity.value(&wrong).is_err());

        entity.set_override(&WIDTH, None).unwrap();
        assert_eq!(entity.override_of(&WIDTH), Ok(None));
    }

    #[test]
    fn a_batch_keeps_the_order_of_its_updates() {
        let entity = MockEntity::default();
        let property = Identifier::parse("test:age").unwrap();
        entity
            .update_properties_batched(
                |updater| {
                    updater.update(&property, Some(EntityPropertyValue::Int(3))).update(&property, None);
                },
                true,
            )
            .unwrap();
        entity.update_property(&property, Some(EntityPropertyValue::Int(1))).unwrap();
        let batches = entity.batches.lock();
        assert_eq!(batches[0].0, [(property.clone(), Some(EntityPropertyValue::Int(3))), (property.clone(), None)]);
        assert!(batches[0].1);
        assert_eq!(batches[1..], [(vec![(property, Some(EntityPropertyValue::Int(1)))], false)]);
    }
}
