//! The health and the other attributes of the player of a session
//!
//! Ported from: org/geysermc/geyser/entity/type/player/SessionPlayerEntity.java

use std::collections::BTreeMap;

use super::class::Cx;
use super::player::SessionPlayerEntity;
use super::{BedrockAttribute, GeyserAttributeType};
use crate::session::GeyserSession;
use crate::translator::protocol::java::update_attributes::JavaAttributeType;

pub(super) struct Attributes {
    health: f32,
    max_health: f32,
    /// What the client has. It loses all of it when it respawns.
    of_client: BTreeMap<GeyserAttributeType, BedrockAttribute>,
    /// Bedrock has no attributes like these
    java_only: BTreeMap<GeyserAttributeType, f32>,
}

impl Default for Attributes {
    fn default() -> Self {
        // What Java has before the server says something else
        Self { health: 1.0, max_health: 20.0, of_client: BTreeMap::new(), java_only: BTreeMap::new() }
    }
}

impl SessionPlayerEntity {
    pub fn health(&self) -> f32 {
        self.attributes.lock().health
    }

    /// This can be more than the maximum, as the server may only send a larger maximum after it.
    pub fn set_health(&self, health: f32) {
        self.attributes.lock().health = health;
    }

    pub fn max_health(&self) -> f32 {
        self.attributes.lock().max_health
    }

    pub fn set_max_health(&self, max_health: f32) {
        self.attributes.lock().max_health = max_health;
    }

    pub fn health_attribute(&self) -> BedrockAttribute {
        let mut attributes = self.attributes.lock();
        // Bedrock wants whole hearts
        if attributes.max_health % 2.0 == 1.0 {
            attributes.max_health += 1.0;
        }
        let max_health = attributes.max_health;
        // Rounded up, as Bedrock takes less than half a heart for dead
        BedrockAttribute::new("minecraft:health", 0.0, max_health, attributes.health.ceil(), max_health)
    }

    pub fn send_health(&self, session: &GeyserSession) {
        self.send_attributes(session, &[self.health_attribute()]);
    }

    pub fn send_attributes(&self, session: &GeyserSession, attributes: &[BedrockAttribute]) {
        Cx::new(session, self).send_attributes(attributes);
    }

    /// All that the client was told, even if that is nothing yet
    pub fn resend_attributes(&self, session: &GeyserSession) {
        let attributes: Vec<_> = self.attributes.lock().of_client.values().copied().collect();
        Cx::new(session, self).send_attribute_list(&attributes);
    }

    /// The value of an attribute, or its default if the server never sent it
    pub fn attribute_value(&self, kind: GeyserAttributeType) -> f32 {
        let java_only = self.attributes.lock().java_only.get(&kind).copied();
        java_only
            .or_else(|| self.attribute_of_client(kind).map(|attribute| attribute.value))
            .unwrap_or(kind.default_value())
    }

    pub fn attribute_of_client(&self, kind: GeyserAttributeType) -> Option<BedrockAttribute> {
        self.attributes.lock().of_client.get(&kind).copied()
    }

    /// Remembers an attribute that is sent to the client.
    pub fn remember_attribute(&self, kind: GeyserAttributeType, attribute: BedrockAttribute) -> BedrockAttribute {
        self.attributes.lock().of_client.insert(kind, attribute);
        attribute
    }

    pub fn remember_health(&self) -> BedrockAttribute {
        self.remember_attribute(GeyserAttributeType::Health, self.health_attribute())
    }

    /// Returns the attribute that has to be sent, `None` if Bedrock has none like it.
    pub fn remember_value(&self, kind: GeyserAttributeType, value: f32) -> Option<BedrockAttribute> {
        BedrockAttribute::from_type(kind, value).map(|attribute| self.remember_attribute(kind, attribute))
    }

    /// Some attributes are only used by Geyser. Returns whether it is one of them.
    pub fn set_java_attribute(&self, kind: JavaAttributeType, value: f32) -> bool {
        let kind = match kind {
            JavaAttributeType::BlockInteractionRange => GeyserAttributeType::BlockInteractionRange,
            JavaAttributeType::MiningEfficiency => GeyserAttributeType::MiningEfficiency,
            JavaAttributeType::BlockBreakSpeed => GeyserAttributeType::BlockBreakSpeed,
            JavaAttributeType::SubmergedMiningSpeed => GeyserAttributeType::SubmergedMiningSpeed,
            _ => return false,
        };
        self.attributes.lock().java_only.insert(kind, value);
        true
    }

    pub fn set_absorption(&self, session: &GeyserSession, hearts: f32) {
        // Sometimes the client only takes them the second time, so they are remembered
        let absorption = self.remember_value(GeyserAttributeType::Absorption, hearts);
        self.send_attributes(session, absorption.as_slice());
    }

    /// Absorption is metadata on Java, so it isn't reset with the attributes.
    pub fn reset_absorption(&self, session: &GeyserSession) {
        self.attributes.lock().of_client.remove(&GeyserAttributeType::Absorption);
        let absorption = BedrockAttribute::from_type(GeyserAttributeType::Absorption, 0.0);
        self.send_attributes(session, absorption.as_slice());
    }

    /// Forgets the attributes, except for the ones about how fast blocks break.
    pub fn reset_attributes(&self, session: &GeyserSession) {
        let mut attributes = self.attributes.lock();
        attributes.of_client.clear();
        attributes.max_health = GeyserAttributeType::MaxHealth.default_value();
        attributes.java_only.remove(&GeyserAttributeType::BlockInteractionRange);
        drop(attributes);
        let speed = GeyserAttributeType::MovementSpeed;
        self.send_attributes(session, BedrockAttribute::from_type(speed, speed.default_value()).as_slice());
    }
}
