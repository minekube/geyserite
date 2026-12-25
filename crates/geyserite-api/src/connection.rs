//! The connection of a Bedrock player
//!
//! Ported from: org/geysermc/geyser/api/connection/GeyserConnection.java
//! Ported from: org/geysermc/api/connection/Connection.java
//! Link: https://github.com/GeyserMC/Geyser/blob/c1372cfba/api/src/main/java/org/geysermc/geyser/api/connection/GeyserConnection.java

use std::sync::Arc;

use uuid::Uuid;

use crate::command::CommandSource;
use crate::form::Form;
use crate::network::Network;
use crate::skin::SkinData;
use crate::util::{BedrockPlatform, InputMode, UiProfile};
use crate::{CameraData, EntityData, GeyserPlayerEntity};

/// A Bedrock player that joined through Geyser.
///
/// The name of the [`CommandSource`] is the one on Java, or the one on Bedrock until the player is
/// logged in there.
pub trait GeyserConnection: CommandSource {
    /// The UUID on the Java server, nil before the player is logged in there
    fn uuid(&self) -> Uuid;

    /// The id of the Xbox account
    fn xuid(&self) -> Option<String>;

    /// The name of the Xbox account
    fn bedrock_username(&self) -> String;

    /// The name on the Java server, `None` before the player is logged in there
    fn java_username(&self) -> Option<String>;

    /// The version of the game, like `1.21.130`
    fn version(&self) -> String;

    /// The protocol version of the Bedrock client
    fn protocol_version(&self) -> i32;

    fn platform(&self) -> BedrockPlatform;

    /// The language the player set, like `en_us`
    fn language_code(&self) -> String;

    fn ui_profile(&self) -> UiProfile;

    fn input_mode(&self) -> InputMode;

    /// Whether the Bedrock account is linked with a Java one. Only Floodgate knows that, so it is
    /// always `false` here.
    fn is_linked(&self) -> bool;

    /// Whether the player is still there
    fn is_connected(&self) -> bool;

    fn disconnect(&self, reason: &str);

    /// The camera, the fog and the HUD of the player
    fn camera(&self) -> &dyn CameraData;

    /// The entities around the player, and whether the player can move
    fn entities(&self) -> &dyn EntityData;

    /// The network of this connection, to send packets and plugin messages
    fn network(&self) -> &dyn Network;

    /// The time in milliseconds to the player and back
    fn ping(&self) -> i32;

    /// Shows a window to the player, after the one that is open now.
    fn send_form(&self, form: Form);

    fn has_form_open(&self) -> bool;

    fn close_form(&self);

    /// Opens the dialogs that the server adds to the pause menu, like Java does it: the only one,
    /// the choice between several, or else the links of the server.
    /// [`has_form_open`](Self::has_form_open) tells whether there was something to open.
    fn open_pause_screen_additions(&self);

    /// Opens the quick actions of the server: the only one or the choice between several.
    /// [`has_form_open`](Self::has_form_open) tells whether there was something to open.
    fn open_quick_actions(&self);

    /// Runs a command as if the player typed it, without the slash.
    fn send_command(&self, command: &str);

    /// The host name or IP address that the player typed in, `None` before they sent their login
    fn join_address(&self) -> Option<String>;

    /// The port that the player typed in, `None` before they sent their login
    fn join_port(&self) -> Option<u16>;

    /// Shows a player or mannequin with another skin, or this player with their own UUID. Nothing
    /// happens if the player doesn't know the entity. Fails if the image isn't one of a skin.
    fn send_skin(&self, player: Uuid, skin: &SkinData) -> Result<(), String>;

    #[deprecated = "use GeyserAvatarEntity::show_emote instead"]
    fn show_emote(&self, emoter: &dyn GeyserPlayerEntity, emote_id: &str) {
        emoter.show_emote(emote_id, false);
    }

    /// The entity of the player themselves
    fn player_entity(&self) -> Arc<dyn GeyserPlayerEntity>;

    /// Asks the Java server to swap the items of both hands. It may refuse that.
    fn request_offhand_swap(&self);

    /// The id of the player at PlayFab, empty if the client sent none
    fn play_fab_id(&self) -> String;

    /// Shows a message at the top of the screen for a moment.
    fn send_toast(&self, title: &str, content: &str);

    /// Sends the player to another Bedrock server. Fails if the address is empty.
    fn transfer(&self, address: &str, port: u16) -> Result<(), String>;
}

impl<T: CommandSource + ?Sized> CommandSource for Arc<T> {
    fn name(&self) -> String {
        (**self).name()
    }

    fn send_message(&self, message: &str) {
        (**self).send_message(message);
    }

    fn is_console(&self) -> bool {
        (**self).is_console()
    }

    fn player_uuid(&self) -> Option<Uuid> {
        (**self).player_uuid()
    }

    fn connection(&self) -> Option<Arc<dyn GeyserConnection>> {
        (**self).connection()
    }

    fn locale(&self) -> String {
        (**self).locale()
    }

    fn has_permission(&self, permission: &str) -> bool {
        (**self).has_permission(permission)
    }
}

/// Lets events hold a connection that Geyser keeps as well.
impl<T: GeyserConnection + ?Sized> GeyserConnection for Arc<T> {
    fn uuid(&self) -> Uuid {
        (**self).uuid()
    }

    fn xuid(&self) -> Option<String> {
        (**self).xuid()
    }

    fn bedrock_username(&self) -> String {
        (**self).bedrock_username()
    }

    fn java_username(&self) -> Option<String> {
        (**self).java_username()
    }

    fn version(&self) -> String {
        (**self).version()
    }

    fn protocol_version(&self) -> i32 {
        (**self).protocol_version()
    }

    fn platform(&self) -> BedrockPlatform {
        (**self).platform()
    }

    fn language_code(&self) -> String {
        (**self).language_code()
    }

    fn ui_profile(&self) -> UiProfile {
        (**self).ui_profile()
    }

    fn input_mode(&self) -> InputMode {
        (**self).input_mode()
    }

    fn is_linked(&self) -> bool {
        (**self).is_linked()
    }

    fn is_connected(&self) -> bool {
        (**self).is_connected()
    }

    fn disconnect(&self, reason: &str) {
        (**self).disconnect(reason);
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

    fn ping(&self) -> i32 {
        (**self).ping()
    }

    fn send_form(&self, form: Form) {
        (**self).send_form(form);
    }

    fn has_form_open(&self) -> bool {
        (**self).has_form_open()
    }

    fn close_form(&self) {
        (**self).close_form();
    }

    fn open_pause_screen_additions(&self) {
        (**self).open_pause_screen_additions();
    }

    fn open_quick_actions(&self) {
        (**self).open_quick_actions();
    }

    fn send_command(&self, command: &str) {
        (**self).send_command(command);
    }

    fn join_address(&self) -> Option<String> {
        (**self).join_address()
    }

    fn join_port(&self) -> Option<u16> {
        (**self).join_port()
    }

    fn send_skin(&self, player: Uuid, skin: &SkinData) -> Result<(), String> {
        (**self).send_skin(player, skin)
    }

    fn player_entity(&self) -> Arc<dyn GeyserPlayerEntity> {
        (**self).player_entity()
    }

    fn request_offhand_swap(&self) {
        (**self).request_offhand_swap();
    }

    fn play_fab_id(&self) -> String {
        (**self).play_fab_id()
    }

    fn send_toast(&self, title: &str, content: &str) {
        (**self).send_toast(title, content);
    }

    fn transfer(&self, address: &str, port: u16) -> Result<(), String> {
        (**self).transfer(address, port)
    }
}
