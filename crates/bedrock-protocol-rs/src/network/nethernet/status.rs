//! The status document a client gets when it pings a server over NetherNet.
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/PongData.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/signaling/PongData.java

use serde::Serialize;

/// What a server says about itself.
#[derive(Debug, Clone)]
pub struct ServerStatus {
    pub motd: String,
    pub sub_motd: String,
    pub protocol: i32,
    pub version: String,
    pub players: u32,
    pub max_players: u32,
    /// Whether players without an Xbox account may join.
    pub self_signed_auth: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Document<'a> {
    data_version: i32,
    name: &'a str,
    protocol: i32,
    version: &'a str,
    level: &'a str,
    players: u32,
    max_players: u32,
    game_type: i32,
    editor: bool,
    hardcore: bool,
    online_auth: bool,
    self_signed_auth: bool,
    nonce: String,
    transport_layer: i32,
    connection: i32,
}

impl ServerStatus {
    /// The document as clients get it.
    pub fn to_json(&self) -> String {
        let document = Document {
            data_version: 7,
            name: &self.motd,
            protocol: self.protocol,
            version: &self.version,
            level: &self.sub_motd,
            players: self.players,
            max_players: self.max_players,
            game_type: 0,
            editor: false,
            hardcore: false,
            online_auth: true,
            self_signed_auth: self.self_signed_auth,
            nonce: format!("{:016x}", rand::random::<u64>()),
            // 2 is NetherNet, 4 is LAN signaling over HTTP
            transport_layer: 2,
            connection: 4,
        };
        serde_json::to_string(&document).expect("strings and numbers serialize")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_fields_and_the_order_of_java() {
        let status = ServerStatus {
            motd: "§aGeyser \"1\"".to_owned(),
            sub_motd: "World".to_owned(),
            protocol: 2169,
            version: "1.26.60".to_owned(),
            players: 3,
            max_players: 100,
            self_signed_auth: true,
        };
        let json = status.to_json();
        let nonce = json.split(r#""nonce":""#).nth(1).unwrap()[..16].to_owned();
        assert!(nonce.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(
            json,
            format!(
                "{{\"dataVersion\":7,\"name\":\"§aGeyser \\\"1\\\"\",\"protocol\":2169,\"version\":\"1.26.60\",\
                 \"level\":\"World\",\"players\":3,\"maxPlayers\":100,\"gameType\":0,\"editor\":false,\
                 \"hardcore\":false,\"onlineAuth\":true,\"selfSignedAuth\":true,\"nonce\":\"{nonce}\",\
                 \"transportLayer\":2,\"connection\":4}}"
            )
        );
        assert_ne!(json, status.to_json(), "the nonce is new each time");
    }
}
