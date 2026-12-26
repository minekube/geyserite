//! What a client answers while it logs in to a Java server
//!
//! The server announces encryption and compression first. They start with the packet that has
//! the `ConnectionOptions` for them, right after the client has answered it.
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/ClientListener.java (login state)

use bytes::BytesMut;

use crate::crypt::{ConnectionSettings, Encryption, PublicPeerInfo, SessionCommonInfo, SessionKeyExchange};
use crate::error::{JavaProtocolError, Result};
use crate::minecraft_codec::{MINECRAFT_CODEC, PROTOCOL_VERSION};
use crate::packet::RawPacket;
use crate::packets::login::{
    ClientboundKeyPacket, ConnectionOptions, ServerboundKeyPacket, ServerboundLoginAcknowledgedPacket,
    ServerboundOptionsAppliedPacket,
};
use crate::registry::MinecraftPacket;
use crate::state::ProtocolState;

pub struct ClientLogin {
    /// The name that the client has sent to the server
    name: String,
    pending_encryption: Option<Encryption>,
    pending_compression: Option<i32>,
}

/// An answer that changes the connection
pub struct SettingsAnswer {
    /// Everything after this packet is already sent with the settings
    pub packet: RawPacket,
    /// The settings for everything that is received from now on
    pub settings: ConnectionSettings,
}

pub struct KeyAnswer {
    pub packet: RawPacket,
    /// The session server must know that the player joins this server before the answer is sent
    pub session_server_id: Option<String>,
}

impl ClientLogin {
    pub fn new(name: String) -> Self {
        Self { name, pending_encryption: None, pending_compression: None }
    }

    pub fn key(&mut self, packet: ClientboundKeyPacket) -> Result<KeyAnswer> {
        let common_info = SessionCommonInfo {
            protocol_version: PROTOCOL_VERSION,
            salt: packet.salt,
            authentication_requested: packet.should_authenticate,
        };
        let server = PublicPeerInfo { public_key: packet.public_key, name: packet.server_id };
        let keys = SessionKeyExchange::new(self.name.clone(), common_info).create_session_keys(server)?;
        self.pending_encryption = Some(keys.encryption());
        Ok(KeyAnswer {
            packet: login_packet(&ServerboundKeyPacket {
                client_key: keys.client_key(),
                signature: keys.integrity_digest(),
            }),
            session_server_id: packet.should_authenticate.then(|| keys.keys_authentication_digest()),
        })
    }

    pub fn setup_compression(&mut self, threshold: i32) {
        if threshold >= 0 {
            self.pending_compression = Some(threshold);
        }
    }

    pub fn apply_options(&mut self, options: ConnectionOptions) -> Result<SettingsAnswer> {
        if options.compression() && self.pending_compression.is_none() {
            return Err(JavaProtocolError::Protocol(
                "Compression was requested but no threshold was received".to_string(),
            ));
        }
        self.answer(&ServerboundOptionsAppliedPacket {}, options)
    }

    pub fn finished(&mut self, options: ConnectionOptions) -> Result<SettingsAnswer> {
        self.answer(&ServerboundLoginAcknowledgedPacket, options)
    }

    fn answer<T: MinecraftPacket>(&mut self, packet: &T, options: ConnectionOptions) -> Result<SettingsAnswer> {
        if options.encryption() && self.pending_encryption.is_none() {
            return Err(JavaProtocolError::Protocol(
                "Encryption was requested but no key was received".to_string(),
            ));
        }
        let settings = ConnectionSettings {
            encryption: self.pending_encryption.take_if(|_| options.encryption()),
            // Without a threshold there is no compression from now on
            compression: options
                .compression()
                .then(|| self.pending_compression.take().unwrap_or(-1)),
        };
        Ok(SettingsAnswer {
            packet: login_packet(packet).with_settings_after(settings.clone()),
            settings,
        })
    }
}

fn login_packet<T: MinecraftPacket>(packet: &T) -> RawPacket {
    let id = MINECRAFT_CODEC
        .get_registry(ProtocolState::Login)
        .and_then(super::registry::PacketRegistry::get_serverbound_id::<T>)
        .expect("the packets of the login are registered");
    let mut data = BytesMut::new();
    packet.serialize(&mut data);
    RawPacket::new(id, data.freeze())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENCRYPTION: ConnectionOptions = ConnectionOptions(ConnectionOptions::ENCRYPTION);
    const COMPRESSION: ConnectionOptions = ConnectionOptions(ConnectionOptions::COMPRESSION);

    fn key(should_authenticate: bool) -> ClientboundKeyPacket {
        ClientboundKeyPacket {
            salt: 5,
            server_id: "server".to_string(),
            public_key: [9; 32],
            should_authenticate,
        }
    }

    #[test]
    fn options_need_what_they_ask_for() {
        let mut login = ClientLogin::new("Steve".to_string());
        assert!(login.apply_options(ENCRYPTION).is_err() && login.finished(ENCRYPTION).is_err());
        assert!(login.apply_options(COMPRESSION).is_err());
        assert_eq!(login.finished(COMPRESSION).unwrap().settings.compression, Some(-1));
        login.setup_compression(-1);
        assert!(login.apply_options(COMPRESSION).is_err());

        let nothing = login.finished(ConnectionOptions::default()).unwrap();
        assert_eq!(nothing.settings, ConnectionSettings::default());
        assert_eq!(nothing.packet.id, 3);
    }

    #[test]
    fn options_are_applied_once() {
        let mut login = ClientLogin::new("Steve".to_string());
        login.setup_compression(256);
        let answer = login.key(key(false)).unwrap();
        assert_eq!((answer.packet.id, answer.packet.data.len()), (1, 1 + 44 + 32));
        assert_eq!(answer.session_server_id, None);
        assert_eq!(answer.packet.settings_after(), None);

        let compressed = login.apply_options(COMPRESSION).unwrap();
        assert_eq!((compressed.packet.id, compressed.packet.data.len()), (5, 0));
        assert_eq!(
            compressed.settings,
            ConnectionSettings { encryption: None, compression: Some(256) }
        );
        assert!(login.apply_options(COMPRESSION).is_err());

        let encrypted = login.finished(ENCRYPTION).unwrap();
        assert!(encrypted.settings.encryption.is_some() && encrypted.settings.compression.is_none());
        assert_eq!(encrypted.packet.settings_after(), Some(&encrypted.settings));
        assert!(login.finished(ENCRYPTION).is_err());
    }

    #[test]
    fn the_session_server_gets_an_id_with_40_characters() {
        let answer = ClientLogin::new("Steve".to_string()).key(key(true)).unwrap();
        assert_eq!(answer.session_server_id.unwrap().len(), 40);
    }
}
