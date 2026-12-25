//! Connection traits and types
//!
//! Ported from: org/geysermc/geyser/api/connection/GeyserConnection.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/connection/GeyserConnection.java

use uuid::Uuid;

use crate::network::Network;
use crate::{CameraData, EntityData};

/// Represents a connection to Geyser (a Bedrock client connected through the proxy)
pub trait GeyserConnection: Send + Sync {
    /// Returns the unique identifier of this connection
    fn uuid(&self) -> Uuid;

    /// Returns the Xbox UID (XUID) of the Bedrock player, if available
    fn xuid(&self) -> Option<String>;

    /// Returns the username of the player
    fn name(&self) -> String;

    /// Returns the protocol version of the Bedrock client
    fn protocol_version(&self) -> i32;

    /// Returns whether this connection is still active
    fn is_connected(&self) -> bool;

    /// Disconnects this connection with the given reason
    fn disconnect(&self, reason: &str);

    /// Sends a message to this connection
    fn send_message(&self, message: &str);

    /// The camera, the fog and the HUD of the player
    fn camera(&self) -> &dyn CameraData;

    /// The entities around the player, and whether the player can move
    fn entities(&self) -> &dyn EntityData;

    /// The network of this connection, to send packets and plugin messages
    fn network(&self) -> &dyn Network;
}

/// Lets events hold a connection that Geyser keeps as well.
impl<T: GeyserConnection + ?Sized> GeyserConnection for std::sync::Arc<T> {
    fn uuid(&self) -> Uuid {
        (**self).uuid()
    }

    fn xuid(&self) -> Option<String> {
        (**self).xuid()
    }

    fn name(&self) -> String {
        (**self).name()
    }

    fn protocol_version(&self) -> i32 {
        (**self).protocol_version()
    }

    fn is_connected(&self) -> bool {
        (**self).is_connected()
    }

    fn disconnect(&self, reason: &str) {
        (**self).disconnect(reason);
    }

    fn send_message(&self, message: &str) {
        (**self).send_message(message);
    }

    fn camera(&self) -> &dyn CameraData {
        (**self).camera()
    }

    fn entities(&self) -> &dyn EntityData {
        (**self).entities()
    }

    fn network(&self) -> &dyn Network {
        (**self).network()
    }
}
