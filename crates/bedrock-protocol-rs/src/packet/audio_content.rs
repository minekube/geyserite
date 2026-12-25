//! Music and sounds that a server registers for its players
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundPlayAudioContentPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundPlayAudioContentPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundRegisterAudioContentPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerboundRegisterAudioContentPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundRequestOnlineMusicPlaybackPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerboundRequestOnlineMusicPlaybackPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundOnlineMusicPlaybackResponsePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundOnlineMusicPlaybackResponsePacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundMusicPlaybackFailurePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundMusicPlaybackFailurePacket.java

use super::PlaySoundPacket;
use crate::wire::prelude::*;
use crate::wire::Named;

wire_enum! {
    pub enum AudioContentPlaybackType {
        Music = 0,
        Sound = 1,
        /// Since 2259
        ConcurrentMusic = 2,
    }
}
impl Named for AudioContentPlaybackType {
    const NAMES: &'static [&'static str] = &["music", "sound", "concurrentmusic"];
}

wire_enum! {
    pub enum MusicPlaybackState {
        Local = 0,
        Online = 1,
        NotFound = 2,
        Pending = 3,
    }
}
impl Named for MusicPlaybackState {
    const NAMES: &'static [&'static str] = &["local", "online", "notfound", "pending"];
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 359, internal = true)]
pub struct ClientboundPlayAudioContentPacket {
    pub shared_metadata: String,
    pub playback_content: String,
    #[wire(Name)]
    pub playback_type: AudioContentPlaybackType,
    #[wire(Packet)]
    pub play_sound: PlaySoundPacket,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct AudioContentRegistration {
    pub audio_content_id: String,
    pub shared_metadata: String,
    pub server_content: String,
    pub playback_content: String,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 360, internal = true)]
pub struct ServerboundRegisterAudioContentPacket {
    pub registrations: Vec<AudioContentRegistration>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 362, internal = true)]
pub struct ServerboundRequestOnlineMusicPlaybackPacket {
    pub request_id: u32,
    #[wire(MaxString<256>)]
    pub sound_event_name: String,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 363, internal = true)]
pub struct ClientboundOnlineMusicPlaybackResponsePacket {
    pub request_id: u32,
    #[wire(Name)]
    pub state: MusicPlaybackState,
    pub shared_metadata: String,
    pub playback_content: String,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct MusicPlaybackFailure {
    #[wire(Name)]
    pub state: MusicPlaybackState,
    pub description: String,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 365, internal = true)]
pub struct ClientboundMusicPlaybackFailurePacket {
    pub failures: Vec<MusicPlaybackFailure>,
}
