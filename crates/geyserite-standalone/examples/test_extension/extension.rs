//! `/exttest <case>`: every case does something with the API, and says in the chat what the player
//! should see.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use anyhow::{anyhow, bail, ensure, Error, Result};
use geyserite_api::geyser_entity_data_types::{HITBOXES, VERTICAL_OFFSET, WIDTH};
use geyserite_api::{
    CameraEaseType, CameraFade, CameraPosition, CameraShake, Cape, EventRegistrar, Form, FormValues, GeyserConnection,
    GeyserEntity, GeyserEntityExt, GuiElement, Hitbox, Identifier, OrbitPreset, ServerSpawnEntityEvent,
    SessionDefineCameraPresetsEvent, SessionDisconnectEvent, Skin, SkinData, SkinGeometry, TriState, Vector3f,
};
use geyserite_core::command::{Argument, ArgumentKind, Arguments};
use geyserite_core::event::{GeyserDefineCommandsEvent, GeyserEventBus};
use geyserite_core::extension::command::extension_command;
use geyserite_core::extension::{Extension, ExtensionDescription};
use parking_lot::Mutex;
use uuid::Uuid;

const COW: &str = "minecraft:cow";
const MANNEQUIN: &str = "minecraft:mannequin";

const PICTURE: &str = "https://avatars.githubusercontent.com/u/52673035?s=64";
/// The emote "Wave", which every client has
const WAVE: &str = "4c8ae710-df2e-47cd-814d-cc7bf21a3d67";
const FOG: &str = "minecraft:fog_crimson_forest";
const HIDDEN: [GuiElement; 5] =
    [GuiElement::HOTBAR, GuiElement::HEALTH, GuiElement::FOOD_BAR, GuiElement::PROGRESS_BAR, GuiElement::CROSSHAIR];

type Connection = Arc<dyn GeyserConnection>;

/// Gets what was typed after the case. The answer and the error are for the chat.
type Case = fn(&TestExtension, &Connection, &str) -> Result<String>;

const CASES: [(&str, &str, Arguments, Case); 12] = [
    ("form", "Forms with pictures and every kind of field", Arguments::None, form),
    ("toast", "A message at the top of the screen", Arguments::None, toast),
    ("entity", "Changes the nearest cow, and changes it back", Arguments::None, entity),
    ("skin", "Another skin for you and the nearest mannequin", Arguments::None, skin),
    ("emote", "You and the nearest mannequin wave", optional("emote id"), emote),
    ("camera", "Moves the camera", one_of(&["preset", "fade", "shake", "position", "clear"]), camera),
    ("fog", "Red fog", one_of(&["add", "remove"]), fog),
    ("gui", "Hides parts of the screen", one_of(&["hide", "reset"]), gui),
    ("offhand", "Swaps the items of your hands", Arguments::None, offhand),
    ("dialog", "The dialogs of the Java server", one_of(&["pause", "quick"]), dialog),
    ("transfer", "Sends you to another Bedrock server", required("address and port"), transfer),
    ("info", "What Geyser knows about you", Arguments::None, info),
];

const fn one_of(words: &'static [&'static str]) -> Arguments {
    Arguments::One(Argument { name: "what", required: true, kind: ArgumentKind::Words(words) })
}

const fn required(name: &'static str) -> Arguments {
    Arguments::One(Argument { name, required: true, kind: ArgumentKind::Text })
}

const fn optional(name: &'static str) -> Arguments {
    Arguments::One(Argument { name, required: false, kind: ArgumentKind::Word })
}

type Spawned = HashMap<Uuid, Vec<(&'static str, Uuid)>>;

#[derive(Clone)]
pub struct TestExtension {
    description: ExtensionDescription,
    /// The cows and mannequins that were spawned for each player, as the API only finds entities by
    /// their id
    spawned: Arc<Mutex<Spawned>>,
    skins: Arc<AtomicUsize>,
}

impl Default for TestExtension {
    fn default() -> Self {
        Self {
            description: ExtensionDescription::new("exttest", "1.0.0", "Extension test"),
            spawned: Arc::default(),
            skins: Arc::default(),
        }
    }
}

impl Extension for TestExtension {
    fn description(&self) -> &ExtensionDescription {
        &self.description
    }

    fn enable(&self, events: &GeyserEventBus) -> Result<()> {
        let extension = self.clone();
        events.subscribe(move |event: &mut GeyserDefineCommandsEvent| extension.register_commands(event));

        let spawned = self.spawned.clone();
        events.subscribe(move |event: &mut ServerSpawnEntityEvent| {
            let name = event.entity_type().identifier().to_string();
            if let Some(kind) = [COW, MANNEQUIN].into_iter().find(|kind| *kind == name) {
                spawned.lock().entry(event.connection().uuid()).or_default().push((kind, event.uuid()));
            }
        });
        let spawned = self.spawned.clone();
        events.subscribe(move |event: &mut SessionDisconnectEvent| {
            spawned.lock().remove(&event.connection().uuid());
        });

        // The client only knows the presets that it gets when the player joins
        let preset = far_preset()?;
        events.subscribe(move |event: &mut SessionDefineCameraPresetsEvent| {
            if let Err(error) = event.register(preset.clone()) {
                event.connection().send_message(&error.to_string());
            }
        });
        Ok(())
    }
}

impl TestExtension {
    fn register_commands(&self, event: &mut GeyserDefineCommandsEvent) {
        for (name, description, arguments, case) in CASES {
            let extension = self.clone();
            let permission = format!("exttest.{name}");
            let command =
                extension_command(self, name, description, &permission, Some(TriState::True), move |context| {
                    let Some(connection) = context.source.connection() else { return };
                    let answer = case(&extension, &connection, context.argument);
                    connection.send_message(&answer.unwrap_or_else(|error| format!("§c{error}")));
                });
            event.register(command.arguments(arguments).bedrock_only());
        }
    }

    fn nearest(&self, connection: &Connection, kind: &str) -> Option<Arc<dyn GeyserEntity>> {
        let known = self.spawned.lock().get(&connection.uuid()).cloned().unwrap_or_default();
        let (mut there, mut entities) = (Vec::new(), Vec::new());
        for spawned in known {
            // The others are out of sight by now
            if let Some(entity) = connection.entities().by_uuid(spawned.1) {
                there.push(spawned);
                if spawned.0 == kind {
                    entities.push(entity);
                }
            }
        }
        self.spawned.lock().insert(connection.uuid(), there);

        let player = connection.player_entity().position();
        entities.into_iter().min_by(|one, other| {
            let [one, other] = [one, other].map(|entity| distance_squared(entity.position(), player));
            one.total_cmp(&other)
        })
    }
}

fn distance_squared(one: Vector3f, other: Vector3f) -> f32 {
    (one.x - other.x).powi(2) + (one.y - other.y).powi(2) + (one.z - other.z).powi(2)
}

fn above(position: Vector3f, height: f32) -> Vector3f {
    Vector3f::new(position.x, position.y + height, position.z)
}

fn form(_: &TestExtension, connection: &Connection, _: &str) -> Result<String> {
    let form = Form::simple("Extension test")
        .content("The first button has a picture from the internet, the second one of the game.")
        .image_url_button("Every kind of field", PICTURE)
        .image_button("A question", "textures/items/apple")
        .button("Nothing");
    connection.send_form(form.on_button(|connection, button| match button {
        Some(0) => connection.send_form(fields()),
        Some(1) => connection.send_form(question()),
        Some(_) => connection.send_message("You chose nothing."),
        None => connection.send_message("You closed the form."),
    }));
    Ok("A form with three buttons is open: a blue geyser on a block, an apple, and one without a picture.".to_owned())
}

fn question() -> Form {
    Form::modal("A question", "Do you see two buttons below this?", "Yes", "No").on_choice(|connection, choice| {
        connection.send_message(match choice {
            Some(true) => "You answered: Yes",
            Some(false) => "You answered: No",
            None => "You closed the question.",
        });
    })
}

fn fields() -> Form {
    const COLORS: [&str; 3] = ["Red", "Green", "Blue"];
    const SIZES: [&str; 3] = ["Small", "Medium", "Large"];
    let answer = |mut values: FormValues| {
        format!(
            "You answered: toggle {}, input \"{}\", dropdown {}, step slider {}, slider {}",
            values.next_toggle(),
            values.next_text(),
            COLORS[values.next_index()],
            SIZES[values.next_index()],
            values.next_number(),
        )
    };
    Form::custom("Every kind of field")
        .label("The toggle is on, the input says \"Text\", then Green, Large and 7.5.")
        .toggle("Toggle", true)
        .input("Input", "Shown while it is empty", "Text")
        .dropdown("Dropdown", &COLORS, 1)
        .step_slider("Step slider", &SIZES, 2)
        .slider("Slider", 0.0, 10.0, 0.5, 7.5)
        .on_values(move |connection, values| {
            connection.send_message(&values.map_or_else(|| "You closed the fields.".to_owned(), answer));
        })
}

fn toast(_: &TestExtension, connection: &Connection, _: &str) -> Result<String> {
    connection.send_toast("Extension test", "This is the text of the toast");
    Ok("A message with the title \"Extension test\" is at the top of the screen for a few seconds.".to_owned())
}

fn entity(extension: &TestExtension, connection: &Connection, _: &str) -> Result<String> {
    let cow = extension.nearest(connection, COW).ok_or_else(|| anyhow!("There is no cow near you."))?;
    let is_changed = cow.override_of(&WIDTH).map_err(Error::msg)?.is_some();
    let (width, hitboxes, offset, look) = if is_changed {
        (None, None, None, "The nearest cow is back on the ground, and is hit where it looks like it.")
    } else {
        let position = cow.position();
        let hitbox = Hitbox::builder()
            .min(Vector3f::new(position.x - 2.0, position.y, position.z - 2.0))
            .max(Vector3f::new(position.x + 2.0, position.y + 4.0, position.z + 2.0))
            .build();
        let look = "The nearest cow floats 1.5 blocks above the ground. You can hit it up to two blocks next to it.";
        (Some(4.0), Some(vec![hitbox]), Some(1.5), look)
    };
    cow.set_override(&WIDTH, width).map_err(Error::msg)?;
    cow.set_override(&HITBOXES, hitboxes).map_err(Error::msg)?;
    cow.set_override(&VERTICAL_OFFSET, offset).map_err(Error::msg)?;
    Ok(look.to_owned())
}

fn skin(extension: &TestExtension, connection: &Connection, _: &str) -> Result<String> {
    // The client keeps a skin by its name, so every color has its own
    const COLORS: [(&str, [u8; 3]); 3] = [("red", [220, 30, 30]), ("green", [30, 170, 30]), ("blue", [30, 60, 220])];
    let (name, color) = COLORS[extension.skins.fetch_add(1, Ordering::Relaxed) % COLORS.len()];
    let skin = SkinData::new(
        Skin::from_data(format!("exttest:{name}"), checkered(color)),
        Cape::from_data(String::new(), String::new(), Vec::new()),
        SkinGeometry::wide().clone(),
    );
    connection.send_skin(connection.uuid(), &skin).map_err(Error::msg)?;
    let mannequin = extension.nearest(connection, MANNEQUIN).and_then(|mannequin| mannequin.uuid());
    let who = match mannequin {
        Some(mannequin) => {
            connection.send_skin(mannequin, &skin).map_err(Error::msg)?;
            "You and the nearest mannequin are"
        }
        None => "There is no mannequin near you. You are",
    };
    Ok(format!("{who} checkered in {name} and white, look at yourself from behind."))
}

/// A skin of 64x64 pixels with squares of four pixels
fn checkered(color: [u8; 3]) -> Vec<u8> {
    let pixel = |index: usize| {
        let (x, y) = (index % 64, index / 64);
        let [red, green, blue] = if (x / 4 + y / 4) % 2 == 0 { color } else { [255; 3] };
        [red, green, blue, 255]
    };
    (0..64 * 64).flat_map(pixel).collect()
}

fn emote(extension: &TestExtension, connection: &Connection, id: &str) -> Result<String> {
    let id = if id.is_empty() { WAVE } else { id };
    connection.player_entity().show_emote(id, false);
    let mannequin = extension.nearest(connection, MANNEQUIN);
    let who = match mannequin.as_ref().and_then(|mannequin| mannequin.as_avatar()) {
        Some(mannequin) => {
            mannequin.show_emote(id, false);
            "You and the nearest mannequin wave"
        }
        None => "There is no mannequin near you. You wave",
    };
    Ok(format!("{who}, or do the emote you gave. Look at yourself from behind."))
}

/// A camera that is further away than the one of the game
fn far_preset() -> Result<OrbitPreset> {
    Ok(OrbitPreset::new(Identifier::parse("exttest:far")?)?.with_radius(12.0)?)
}

fn camera(_: &TestExtension, connection: &Connection, what: &str) -> Result<String> {
    let camera = connection.camera();
    let look = match what {
        "preset" => {
            camera.set_camera(far_preset()?.into())?;
            "You see yourself from 12 blocks away, and can turn the camera around you."
        }
        "fade" => {
            camera.send_camera_fade(&CameraFade::new([200, 0, 0], 1.0, 1.0, 1.0)?);
            "The screen turns red within a second, stays red for one, and clears up within another."
        }
        "shake" => {
            camera.shake_camera(1.0, 3.0, CameraShake::Positional);
            "The screen shakes for three seconds."
        }
        "position" => {
            let player = connection.player_entity().position();
            let start = Vector3f::new(player.x + 6.0, player.y + 5.0, player.z + 6.0);
            let position = CameraPosition::new(start)
                .with_ease(Some(CameraEaseType::EaseInOutSine), 3.0)?
                .with_facing_position(above(player, 1.0));
            camera.send_camera_position(&position)?;
            "The camera flies to a spot above and next to you within three seconds, and looks at you from there."
        }
        "clear" => {
            camera.clear_camera_instructions();
            camera.stop_camera_shake();
            "You have your normal camera again, and nothing shakes."
        }
        _ => bail!("There is no camera case \"{what}\"."),
    };
    Ok(look.to_owned())
}

fn fog(_: &TestExtension, connection: &Connection, what: &str) -> Result<String> {
    let camera = connection.camera();
    match what {
        "add" => camera.send_fog(&[FOG]),
        "remove" => camera.remove_fog(&[FOG]),
        _ => bail!("There is no fog case \"{what}\"."),
    }
    let look =
        if camera.fog_effects().contains(FOG) { "The distance is in dark red fog." } else { "The red fog is gone." };
    Ok(look.to_owned())
}

fn gui(_: &TestExtension, connection: &Connection, what: &str) -> Result<String> {
    let camera = connection.camera();
    match what {
        "hide" => camera.hide_elements(&HIDDEN),
        "reset" => camera.reset_elements(&[]),
        _ => bail!("There is no GUI case \"{what}\"."),
    }
    Ok(if camera.is_hud_element_hidden(GuiElement::HOTBAR) {
        "The hotbar, the hearts, the food, the experience bar and the crosshair are gone.".to_owned()
    } else {
        "The whole GUI is there again.".to_owned()
    })
}

fn offhand(_: &TestExtension, connection: &Connection, _: &str) -> Result<String> {
    connection.request_offhand_swap();
    Ok("The items of your hands swapped their places.".to_owned())
}

fn dialog(_: &TestExtension, connection: &Connection, what: &str) -> Result<String> {
    match what {
        "pause" => connection.open_pause_screen_additions(),
        "quick" => connection.open_quick_actions(),
        _ => bail!("There is no dialog case \"{what}\"."),
    }
    ensure!(connection.has_form_open(), "The Java server has no such dialog.");
    Ok("A dialog of the Java server is open.".to_owned())
}

fn transfer(_: &TestExtension, connection: &Connection, target: &str) -> Result<String> {
    let mut words = target.split_whitespace();
    let address = words.next().unwrap_or_default();
    let port =
        words.next().map_or(Ok(19132), str::parse).map_err(|_| anyhow!("The port isn't a number up to 65535."))?;
    connection.transfer(address, port).map_err(Error::msg)?;
    Ok(format!("You leave this server and join {address} on port {port}."))
}

fn info(_: &TestExtension, connection: &Connection, _: &str) -> Result<String> {
    let unknown = || "unknown".to_owned();
    let joined = connection.join_address().zip(connection.join_port());
    let lines = [
        format!(
            "Names: {} on Bedrock, {} on Java",
            connection.bedrock_username(),
            connection.java_username().unwrap_or_else(unknown)
        ),
        format!("UUID on Java: {}, XUID: {}", connection.uuid(), connection.xuid().unwrap_or_else(unknown)),
        format!(
            "Client: {} on {}, protocol {}",
            connection.version(),
            connection.platform(),
            connection.protocol_version()
        ),
        format!("Input mode: {:?}, UI profile: {:?}", connection.input_mode(), connection.ui_profile()),
        format!("Language: {}, ping: {} ms", connection.language_code(), connection.ping()),
        format!("Joined with: {}", joined.map_or_else(unknown, |(address, port)| format!("{address} on port {port}"))),
    ];
    Ok(lines.join("\n"))
}
