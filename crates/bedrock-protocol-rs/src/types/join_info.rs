//! What a server says about itself when a player joins or is transferred
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/data/ServerConfigurationJoinInfo.java
//! Ported from: org/cloudburstmc/protocol/bedrock/data/GatheringsConfigurationJoinInfo.java
//! Ported from: org/cloudburstmc/protocol/bedrock/data/PresenceConfiguration.java
//! Link: https://github.com/CloudburstMC/Protocol/tree/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data

use uuid::Uuid;

use crate::wire::prelude::*;

/// On the wire since 944
#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct ServerConfigurationJoinInfo {
    pub gatherings_configuration: Option<GatheringsConfigurationJoinInfo>,
    pub client_store_entrypoint_configuration: Option<ClientStoreEntrypointConfiguration>,
    pub presence_configuration: Option<PresenceConfiguration>,
    #[since(2259)]
    pub managed_chat: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct GatheringsConfigurationJoinInfo {
    pub experience_id: Uuid,
    pub experience_name: String,
    #[wire(OptSince<2168>)]
    pub world_id: Option<Uuid>,
    #[wire(OptSince<2168>)]
    pub world_name: Option<String>,
    pub creator_id: String,
    #[wire(OptSince<2168>)]
    pub target_id: Option<Uuid>,
    #[wire(OptSince<2168>)]
    pub scenario_id: Option<String>,
    #[wire(OptSince<2168>)]
    pub server_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct ClientStoreEntrypointConfiguration {
    pub store_id: String,
    pub store_name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct PresenceConfiguration {
    #[until(2168)]
    #[wire(OptSince<1001>)]
    pub experience_name: Option<String>,
    #[until(2168)]
    #[wire(OptSince<1001>)]
    pub world_name: Option<String>,
    #[since(1001)]
    #[wire(OptSince<2168>)]
    pub rich_presence_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::BytesMut;

    fn bytes<T: Wire + PartialEq + std::fmt::Debug>(value: &T, version: i32) -> Vec<u8> {
        let mut buf = BytesMut::new();
        value.write(&mut buf, version).unwrap();
        assert_eq!(&T::read(&mut buf.clone().freeze(), version).unwrap(), value);
        buf.to_vec()
    }

    #[test]
    fn the_presence_got_shorter() {
        let names = PresenceConfiguration {
            experience_name: Some("e".into()),
            world_name: Some("w".into()),
            rich_presence_id: None,
        };
        assert_eq!(bytes(&names, 975), b"\x01e\x01w");
        let all = PresenceConfiguration { rich_presence_id: Some("r".into()), ..names };
        assert_eq!(bytes(&all, 1001), b"\x01\x01e\x01\x01w\x01r");
        let id = PresenceConfiguration { rich_presence_id: Some("r".into()), ..Default::default() };
        assert_eq!(bytes(&id, 2168), b"\x01\x01r");
        assert!(id.write(&mut BytesMut::new(), 975).is_err());
    }

    #[test]
    fn a_gathering_can_miss_values_since_2168() {
        let empty = GatheringsConfigurationJoinInfo {
            experience_name: "e".into(),
            creator_id: "c".into(),
            ..Default::default()
        };
        assert_eq!(bytes(&empty, 2168)[16..], *b"\x01e\0\0\x01c\0\0\0");
        assert!(empty.write(&mut BytesMut::new(), 1001).is_err());
    }
}
