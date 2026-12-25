//! Packet translators - convert between Bedrock and Java protocols
//!
//! Ported from: org/geysermc/geyser/translator/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator
//!
//! The translator system is the heart of Geyser - it converts packets
//! bidirectionally between Bedrock and Java Edition protocols.

mod bedrock_style_writer;
pub mod collision;
mod component;
pub mod entity;
pub mod inventory;
pub mod item;
pub mod level;
pub mod protocol;
pub mod sound;
pub mod text;

use std::any::TypeId;
use std::collections::HashMap;
use std::sync::Arc;

use crate::session::GeyserSession;

/// Trait for packet translators
pub trait PacketTranslator<P>: Send + Sync {
    /// Translate a packet
    fn translate(&self, session: &GeyserSession, packet: P);

    /// Whether this translator should execute in the session's event loop
    ///
    /// Default is true for thread safety. Set to false only for translators
    /// that are performance-critical and known to be thread-safe.
    fn should_execute_in_event_loop(&self) -> bool {
        true
    }
}

/// Type-erased translator for registry storage
pub trait AnyTranslator: Send + Sync {
    /// Get the TypeId of the packet this translator handles
    fn packet_type(&self) -> TypeId;

    /// Translate a packet (type-erased)
    fn translate_any(&self, session: &GeyserSession, packet: &dyn std::any::Any);
}

/// Registry of packet translators
pub struct TranslatorRegistry<P> {
    translators: HashMap<TypeId, Arc<dyn AnyTranslator>>,
    _phantom: std::marker::PhantomData<P>,
}

impl<P> TranslatorRegistry<P> {
    pub fn new() -> Self {
        Self {
            translators: HashMap::new(),
            _phantom: std::marker::PhantomData,
        }
    }

    /// Register a translator
    pub fn register<T: 'static>(&mut self, translator: Arc<dyn AnyTranslator>) {
        self.translators.insert(TypeId::of::<T>(), translator);
    }

    /// Get a translator for a packet type
    pub fn get<T: 'static>(&self) -> Option<&Arc<dyn AnyTranslator>> {
        self.translators.get(&TypeId::of::<T>())
    }

    /// Translate a packet
    pub fn translate<T: 'static>(&self, session: &GeyserSession, packet: &T) {
        if let Some(translator) = self.get::<T>() {
            translator.translate_any(session, packet);
        }
    }
}

impl<P> Default for TranslatorRegistry<P> {
    fn default() -> Self {
        Self::new()
    }
}
