//! An entity swings its arm, wakes up or is hit critically
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AnimatePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AnimatePacket.java

use bytes::{Bytes, BytesMut};

use super::HandSlot;
use crate::types::ProtocolResult;
use crate::wire::prelude::*;
use crate::wire::Codec;

wire_enum! {
    pub enum AnimateAction {
        NoAction = 0,
        SwingArm = 1,
        WakeUp = 3,
        CriticalHit = 4,
        MagicCriticalHit = 5,
        RowRight = 128,
        RowLeft = 129,
    }
}

wire_enum! {
    pub enum SwingSource {
        None = 0,
        Build = 1,
        Mine = 2,
        Interact = 3,
        Attack = 4,
        UseItem = 5,
        ThrowItem = 6,
        DropItem = 7,
        Event = 8,
    }
}

/// The names in the order of [`SwingSource`]
const SOURCE_NAMES: [&str; 9] =
    ["none", "build", "mine", "interact", "attack", "useitem", "throwitem", "dropitem", "event"];

struct SourceName;
impl Codec<SwingSource> for SourceName {
    fn write(source: &SwingSource, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        let name = (*source != SwingSource::None).then(|| SOURCE_NAMES[*source as usize].to_string());
        name.write(buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<SwingSource> {
        let name = Option::<String>::read(buf, version)?;
        // Java doesn't fail for a name it doesn't know either
        let id = SOURCE_NAMES.iter().position(|known| name.as_deref() == Some(known));
        Ok(id.and_then(|id| SwingSource::from_id(id as i64)).unwrap_or_default())
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 44, internal = true)]
pub struct AnimatePacket {
    #[wire(U8)]
    pub action: AnimateAction,
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
    pub data: f32,
    #[wire(SourceName)]
    pub swing_source: SwingSource,
    #[since(2225)]
    #[wire(U8)]
    pub hand: HandSlot,
}

impl AnimatePacket {
    pub fn swing_arm(runtime_entity_id: u64) -> Self {
        Self { action: AnimateAction::SwingArm, runtime_entity_id, ..Default::default() }
    }
}
