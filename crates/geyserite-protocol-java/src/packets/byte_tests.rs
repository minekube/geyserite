//! The big packets, with bytes that were written by hand from the constructors of the Java packets

use super::exact::{fails, packet, POS, TEXT};
use super::*;
use crate::data::{EntityType, Particle, ParticleData, ParticleType, Sound, SoundCategory};

const UUID: [u8; 16] = [7; 16];

/// Joins the fields of a packet
macro_rules! bytes {
    ($($field:expr),* $(,)?) => {{
        let mut bytes = Vec::new();
        $(bytes.extend_from_slice(&$field);)*
        bytes
    }};
}

/// A short string with its length
fn text(value: &str) -> Vec<u8> {
    bytes![[value.len() as u8], *value.as_bytes()]
}

/// `MinecraftTypes.readPlayerSpawnInfo`: a flat creative world after a death in "m:b"
fn spawn_info() -> Vec<u8> {
    bytes![
        [3],
        text("m:w"),
        [1, 0], // the modes
        [1],    // flat
        [1],
        text("m:b"),
        POS,     // last death
        [4, 63], // portal cooldown, sea level
    ]
}

fn assert_spawn_info(info: &PlayerSpawnInfo) {
    assert_eq!(
        (info.dimension, info.world_name.as_str()),
        (3, "m:w")
    );
    assert_eq!(
        (info.game_mode, info.previous_gamemode),
        (GameMode::Creative, Some(GameMode::Survival))
    );
    assert!(info.is_flat);
    let death = info.last_death_pos.as_ref().unwrap();
    assert_eq!(
        (death.dimension.as_str(), death.position),
        ("m:b", BlockPos::new(1, 2, 3))
    );
    assert_eq!((info.portal_cooldown, info.sea_level), (4, 63));
}

#[test]
fn respawn() {
    let respawn: ClientboundRespawnPacket = packet(&bytes![spawn_info(), [1]]);
    assert_spawn_info(&respawn.spawn_info);
    assert!(respawn.keep_attribute_modifiers && !respawn.keep_metadata);
    let respawn: ClientboundRespawnPacket = packet(&bytes![spawn_info(), [2]]);
    assert!(!respawn.keep_attribute_modifiers && respawn.keep_metadata);
}

#[test]
fn login() {
    let login: ClientboundLoginPacket = packet(&bytes![
        9i32.to_be_bytes(),
        [1],
        [2],
        text("m:a"),
        text("m:b"),   // entity, hardcore, worlds
        [20, 10, 8], // players, view distance, simulation distance
        [0, 1, 0],   // reduced debug info, respawn screen, limited crafting
        spawn_info(),
        [1, 0], // online mode, secure chat
    ]);
    assert_eq!((login.entity_id, login.is_hardcore), (9, true));
    assert_eq!(login.world_names, ["m:a", "m:b"]);
    assert_eq!(
        (
            login.max_players,
            login.view_distance,
            login.simulation_distance
        ),
        (20, 10, 8)
    );
    assert!(login.enable_respawn_screen && login.online_mode && !login.enforces_secure_chat);
    assert_spawn_info(&login.spawn_info);
}

fn add_entity(entity_type: i32, data: &[u8]) -> Vec<u8> {
    let mut type_id = Vec::new();
    crate::packet::write_varint(&mut type_id, entity_type);
    bytes![
        [5],
        UUID,
        type_id,
        1f64.to_be_bytes(),
        2f64.to_be_bytes(),
        3f64.to_be_bytes(),
        [0],           // no movement
        [64, 128, 32], // pitch, yaw, head yaw
        *data,
    ]
}

#[test]
fn entities_appear_with_the_data_of_their_type() {
    let arrow: ClientboundAddEntityPacket = packet(&add_entity(EntityType::Arrow as i32, &[8]));
    assert_eq!((arrow.x, arrow.y, arrow.z), (1.0, 2.0, 3.0));
    assert_eq!(
        (arrow.pitch, arrow.yaw, arrow.head_yaw),
        (90.0, -180.0, 45.0)
    );
    assert!(matches!(arrow.data, ObjectData::Projectile { owner_id: 8 }));

    let block: ClientboundAddEntityPacket = packet(&add_entity(EntityType::FallingBlock as i32, &[0x81, 0x80, 0x08]));
    assert!(matches!(
        block.data,
        ObjectData::FallingBlock {
            block_state: 1,
            metadata: 2
        }
    ));
    let warden: ClientboundAddEntityPacket = packet(&add_entity(EntityType::Warden as i32, &[1]));
    assert!(matches!(warden.data, ObjectData::Warden { emerging: true }));
    let pig: ClientboundAddEntityPacket = packet(&add_entity(EntityType::Pig as i32, &[0]));
    assert!(matches!(pig.data, ObjectData::None));

    fails::<ClientboundAddEntityPacket>(&add_entity(EntityType::ItemFrame as i32, &[6])); // no such direction
    fails::<ClientboundAddEntityPacket>(&add_entity(EntityType::VALUES.len() as i32, &[0])); // no such entity
}

#[test]
fn entity_metadata() {
    let metadata: ClientboundSetEntityDataPacket = packet(&bytes![
        [5],
        [0, 0, 0x21],    // byte
        [1, 1, 0xAC, 2], // int
        [2, 2, 0x80, 1], // long
        [3, 3],
        1.5f32.to_be_bytes(),
        [4, 4],
        text("s"),
        [5, 5],
        TEXT,
        [6, 6, 1],
        TEXT,
        [7, 6, 0],
        [8, 7, 2, 40, 0, 0], // two of item 40
        [9, 7, 0],           // no item
        [10, 8, 1],
        [11, 10],
        POS,
        [12, 11, 0],
        [13, 12, 3], // south
        [14, 13, 1],
        UUID,
        [15, 14, 9],       // block state
        [16, 16, 39],      // flame particle
        [17, 17, 1, 1, 9], // block particle of state 9
        [18, 18, 1, 2, 3], // villager
        [19, 19, 0],
        [20, 19, 6], // the number five
        [21, 20, 5], // pose
        [22, 25, 3], // wolf variant
        [23, 33, 1],
        text("m:w"),
        POS,         // global position
        [24, 34, 2], // painting 1
        [25, 40],
        1f32.to_be_bytes(),
        2f32.to_be_bytes(),
        3f32.to_be_bytes(),
        4f32.to_be_bytes(),
        [26, 42, 1], // main hand
        [255],
    ]);
    use EntityMetadataValue as Value;
    let value = |id: usize| &metadata.metadata[id].value;
    assert_eq!(metadata.metadata.len(), 27);
    assert!(metadata
        .metadata
        .iter()
        .enumerate()
        .all(|(index, entry)| usize::from(entry.id) == index));
    assert!(matches!(value(1), Value::Int(300)));
    assert!(matches!(value(2), Value::Long(128)));
    assert!(matches!(value(8), Value::ItemStack(item) if (item.item_id, item.count) == (40, 2)));
    assert!(matches!(
        value(11),
        Value::BlockPos(BlockPos { x: 1, y: 2, z: 3 })
    ));
    assert!(matches!(value(17), Value::Particles(particles)
        if matches!(particles[..], [Particle { data: ParticleData::Block(9), .. }])));
    assert!(matches!(
        value(18),
        Value::VillagerData {
            villager_type: 1,
            profession: 2,
            level: 3
        }
    ));
    assert!(matches!(value(20), Value::OptionalUnsignedInt(Some(5))));
    assert!(matches!(
        value(22),
        Value::Variant {
            type_id: 25,
            variant: 3
        }
    ));
    assert_eq!(*value(24), Value::PaintingVariant(Box::new(PaintingVariantHolder::Id(1))));
    fails::<ClientboundSetEntityDataPacket>(&[5, 0, 44, 0, 255]); // no such type
}

#[test]
fn player_list() {
    let info: ClientboundPlayerInfoUpdatePacket = packet(&bytes![
        [0xFF],
        [1],
        UUID,
        text("Steve"),
        [1],
        text("textures"),
        text("v"),
        [1],
        text("s"),
        [0],        // no chat session
        [1, 1, 42], // creative, listed, latency
        [1],
        TEXT,   // display name
        [2, 1], // order, hat
    ]);
    let entry = &info.entries[0];
    assert_eq!(
        (entry.name.as_deref(), entry.properties.len()),
        (Some("Steve"), 1)
    );
    assert!(entry.chat_session.is_none() && entry.listed && entry.show_hat);
    assert_eq!(
        (entry.game_mode, entry.latency, entry.list_order),
        (GameMode::Creative, 42, 2)
    );
    assert_eq!(entry.display_name.as_deref(), Some("\"a\""));

    // Only what the actions name is sent
    let latency: ClientboundPlayerInfoUpdatePacket = packet(&bytes![[0x10], [1], UUID, [7]]);
    assert_eq!(latency.entries[0].latency, 7);
}

#[test]
fn stop_sound() {
    let stop: ClientboundStopSoundPacket = packet(&bytes![[3, 4], text("minecraft:x")]);
    assert_eq!(stop.category, Some(SoundCategory::Block));
    assert!(stop.sound.is_some());
    assert!(packet::<ClientboundStopSoundPacket>(&[1, 0])
        .sound
        .is_none());
    assert!(
        packet::<ClientboundStopSoundPacket>(&bytes![[2], text("minecraft:x")])
            .category
            .is_none()
    );
    packet::<ClientboundStopSoundPacket>(&[0]);
    fails::<ClientboundStopSoundPacket>(&[1, 11]);
}

#[test]
fn teams() {
    let parameters = bytes![TEXT, TEXT, TEXT, [2, 1], [1, 12], [3]];
    let team: ClientboundSetPlayerTeamPacket = packet(&bytes![
        text("t"),
        [0],
        parameters,
        [2],
        text("a"),
        text("b")
    ]);
    assert_eq!(
        team.name_tag_visibility,
        Some(NameTagVisibility::HideForOtherTeams)
    );
    assert_eq!(team.collision_rule, Some(CollisionRule::Never));
    assert_eq!(team.color, Some(TeamColor::Red));
    assert!(team.friendly_fire && team.see_friendly_invisibles);
    assert_eq!(team.players, ["a", "b"]);

    let update: ClientboundSetPlayerTeamPacket =
        packet(&bytes![text("t"), [2], TEXT, TEXT, TEXT, [0, 0], [0], [2]]);
    assert_eq!((update.color, update.friendly_fire), (None, false));
    packet::<ClientboundSetPlayerTeamPacket>(&bytes![text("t"), [1]]);
    packet::<ClientboundSetPlayerTeamPacket>(&bytes![text("t"), [3, 1], text("a")]);
    packet::<ClientboundSetPlayerTeamPacket>(&bytes![text("t"), [4, 1], text("a")]);
    fails::<ClientboundSetPlayerTeamPacket>(&bytes![text("t"), [5]]);
}

#[test]
fn objectives_and_scores() {
    let objective: ClientboundSetObjectivePacket =
        packet(&bytes![text("o"), [0], TEXT, [1], [1, 2], TEXT]);
    assert_eq!(objective.score_type, Some(ScoreType::Hearts));
    assert_eq!(
        objective.number_format,
        Some(NumberFormat::Fixed("\"a\"".to_string()))
    );
    packet::<ClientboundSetObjectivePacket>(&bytes![text("o"), [1]]);

    let score: ClientboundSetScorePacket =
        packet(&bytes![text("Steve"), text("o"), [7], [1], TEXT, [1, 0]]);
    assert_eq!(
        (score.owner.as_str(), score.objective.as_str(), score.value),
        ("Steve", "o", 7)
    );
    assert_eq!(score.number_format, Some(NumberFormat::Blank));
}

#[test]
fn mount_screen() {
    let screen: ClientboundMountScreenOpenPacket = packet(&bytes![[2, 5], 9i32.to_be_bytes()]);
    assert_eq!(
        (
            screen.container_id,
            screen.inventory_columns,
            screen.entity_id
        ),
        (2, 5, 9)
    );
}

#[test]
fn attributes() {
    let update: ClientboundUpdateAttributesPacket = packet(&bytes![
        [5, 1, 23],
        20f64.to_be_bytes(),
        [1],
        text("minecraft:m"),
        0.5f64.to_be_bytes(),
        [2],
    ]);
    assert_eq!(
        (
            update.attributes[0].attribute_id,
            update.attributes[0].value
        ),
        (23, 20.0)
    );
    assert_eq!(update.attributes[0].modifiers.len(), 1);
    fails::<ClientboundUpdateAttributesPacket>(&bytes![[5, 1, 40], 20f64.to_be_bytes(), [0]]);
}

#[test]
fn trades() {
    let offers: ClientboundMerchantOffersPacket = packet(&bytes![
        [3, 1],
        [40, 2, 1, 3, 7], // costs two of item 40 with a damage of 7
        [1, 41, 0, 0],    // the result: count, item, components
        [1, 42, 3, 0],    // second cost
        [1],
        1i32.to_be_bytes(),
        2i32.to_be_bytes(),
        3i32.to_be_bytes(),
        (-4i32).to_be_bytes(),
        0.5f32.to_be_bytes(),
        6i32.to_be_bytes(),
        [5, 100, 1, 0], // level, experience, progress, restock
    ]);
    let offer = &offers.offers[0];
    assert_eq!((offer.cost_a.item_id, offer.cost_a.count), (40, 2));
    assert_eq!(
        offer
            .cost_a
            .components
            .get_int(crate::data::DataComponentType::Damage),
        Some(7)
    );
    assert_eq!((offer.result.item_id, offer.result.count), (41, 1));
    assert_eq!(
        offer.cost_b.as_ref().map(|cost| (cost.item_id, cost.count)),
        Some((42, 3))
    );
    assert_eq!(
        (
            offer.uses,
            offer.max_uses,
            offer.xp,
            offer.special_price_diff
        ),
        (1, 2, 3, -4)
    );
    assert_eq!(
        (offer.price_multiplier, offer.demand, offer.out_of_stock),
        (0.5, 6, true)
    );
    assert_eq!((offers.villager_level, offers.villager_xp), (5, 100));
    assert!(offers.show_progress && !offers.can_restock);
}

#[test]
fn advancements() {
    let update: ClientboundUpdateAdvancementsPacket = packet(&bytes![
        [1, 1],
        text("x"),
        [1],
        text("p"),
        [1],
        TEXT,
        TEXT,
        [40, 1, 0, 0],
        [1],
        3i32.to_be_bytes(),
        text("bg"), // a challenge with a toast
        [1, 2],
        text("a"),
        text("b"),
        [1], // requirements, telemetry
        1f32.to_be_bytes(),
        2f32.to_be_bytes(),
        [1],
        text("old"),
        [1],
        text("x"),
        [1],
        text("a"),
        [1],
        8i64.to_be_bytes(),
        [1],
    ]);
    let advancement = &update.advancements[0];
    assert_eq!(
        (advancement.id.as_str(), advancement.parent.as_deref()),
        ("x", Some("p"))
    );
    let display = advancement.display.as_ref().unwrap();
    assert_eq!(
        (display.icon.item_id, display.frame_type, display.flags),
        (40, 1, 3)
    );
    assert_eq!(
        (display.background.as_deref(), advancement.x, advancement.y),
        (Some("bg"), 1.0, 2.0)
    );
    assert_eq!(advancement.requirements, [["a", "b"]]);
    assert_eq!(update.removed, ["old"]);
    assert_eq!(update.progress[0].1[0].achieved, Some(8));
    assert!(update.reset && update.show_advancements);
}

#[test]
fn registry_data() {
    let data: ClientboundRegistryDataPacket = packet(&bytes![
        text("m:r"),
        [2],
        text("m:a"),
        [0],
        text("m:b"),
        [1],
        [10, 1, 0, 1, b'k', 5, 0],
    ]);
    assert_eq!(data.registry_id, "m:r");
    assert!(data.entries[0].data.is_none() && data.entries[1].data.is_some());
}

#[test]
fn server_links() {
    let links: ClientboundServerLinksPacket =
        packet(&bytes![[2], [1, 9], text("u"), [0], TEXT, text("v")]);
    assert!(matches!(
        links.links[0].link_type,
        ServerLinkType::BuiltIn(9)
    ));
    assert!(matches!(&links.links[1].link_type, ServerLinkType::Custom(text) if text == "\"a\""));
    assert_eq!(links.links[1].url, "v");
    fails::<ClientboundServerLinksPacket>(&bytes![[1], [1, 10], text("u")]);
}

#[test]
fn chunks() {
    let chunk: ClientboundLevelChunkWithLightPacket = packet(&bytes![
        1i32.to_be_bytes(),
        (-2i32).to_be_bytes(),
        [1, 4, 1],
        6i64.to_be_bytes(), // the height map for motion blocking
        [3, 1, 2, 3],       // sections
        [1, 0x5A],
        (-3i16).to_be_bytes(),
        [1, 10, 0], // a chest at 5, -3, 10
        [1, 2],
        [0, 0, 0], // light masks
        [1, 2, 8, 9],
        [0],
    ]);
    assert_eq!((chunk.x, chunk.z), (1, -2));
    assert_eq!(chunk.heightmaps.values().next(), Some(&vec![6]));
    assert_eq!(chunk.chunk_data, [1, 2, 3]);
    let chest = &chunk.block_entities[0];
    assert_eq!((chest.x, chest.y, chest.z), (5, -3, 10));
}

/// Java forgets to write the properties, so there is no vector for this packet
#[test]
fn transfer() {
    let transfer: ClientboundTransferPacket = packet(&bytes![
        text("h"),
        [0xDD, 0xC7, 1],
        [1],
        text("k"),
        text("v")
    ]);
    assert_eq!((transfer.host.as_str(), transfer.port), ("h", 25565));
    let property = &transfer.properties[0];
    assert_eq!((property.name.as_str(), property.value.as_str()), ("k", "v"));
}

#[test]
fn entities_move_in_steps() {
    let step = bytes![[3], 4096i16.to_be_bytes(), 0i16.to_be_bytes(), (-1i16).to_be_bytes()];
    // Two steps on the ground, which start immediately
    let moved: ClientboundMoveEntityPosPacket = packet(&bytes![[9, 0b101, 1], step, step]);
    assert!(moved.on_ground);
    assert_eq!(moved.delta.total(), [8192.0, 0.0, -2.0]);
    let once: ClientboundMoveEntityPosPacket = packet(&bytes![[9, 0], step[1..]]);
    assert_eq!(once.delta, EntityDelta::Move([4096, 0, -1]));
    assert!(!once.on_ground);
}

#[test]
fn entities_sync_to_the_last_step() {
    let step = |x: f64| bytes![x.to_be_bytes(), 2f64.to_be_bytes(), 3f64.to_be_bytes()];
    let rotation = bytes![1f32.to_be_bytes(), 2f32.to_be_bytes(), 3f32.to_be_bytes(), [1]];
    let end: ClientboundEntityPositionSyncPacket = packet(&bytes![[9, 0], step(1.0), rotation]);
    assert_eq!(end.position.end(), Some([1.0, 2.0, 3.0]));
    assert_eq!((end.yaw, end.pitch, end.head_yaw, end.on_ground), (1.0, 2.0, 3.0, true));
    let steps: ClientboundEntityPositionSyncPacket =
        packet(&bytes![[9, 1, 2], step(5.0), [1], step(6.0), [2], [0], rotation]);
    assert_eq!(steps.position.end(), Some([6.0, 2.0, 3.0]));
}

#[test]
fn explosion() {
    const PARTICLE: u8 = ParticleType::Explosion as u8;
    const FLAME: u8 = ParticleType::Flame as u8;
    const BLOCK: u8 = ParticleType::Block as u8;
    let explode: ClientboundExplodePacket = packet(&bytes![
        1f64.to_be_bytes(),
        2f64.to_be_bytes(),
        3f64.to_be_bytes(),
        4f32.to_be_bytes(),
        5i32.to_be_bytes(),
        [1, PARTICLE],
        [1, 0],
        text("minecraft:boom"),
        [1],
        16f32.to_be_bytes(), // a sound that is no builtin one
        [2],
        [BLOCK, 0xC2, 0x1A],
        0.5f32.to_be_bytes(),
        1f32.to_be_bytes(),
        [7], // the block 3394 with weight 7
        [FLAME],
        1f32.to_be_bytes(),
        2f32.to_be_bytes(),
        [6], // a flame with weight 6
    ]);
    assert_eq!(
        (explode.center_x, explode.center_y, explode.center_z),
        (1.0, 2.0, 3.0)
    );
    assert_eq!((explode.radius, explode.block_count), (4.0, 5));
    assert_eq!(
        explode.explosion_particle.map(|particle| particle.particle_type),
        Some(ParticleType::Explosion)
    );
    assert!(
        matches!(&explode.explosion_sound, Some(Sound::Custom { name, range: Some(16.0) }) if name == "minecraft:boom")
    );
    let blocks = explode.block_particles.entries.iter();
    let blocks: Vec<_> = blocks.map(|it| (it.data.particle.clone(), it.data.scaling, it.data.speed, it.weight)).collect();
    let block = Particle::with_data(ParticleType::Block, ParticleData::Block(3394));
    assert_eq!(blocks, [(block, 0.5, 1.0, 7), (Particle::new(ParticleType::Flame), 1.0, 2.0, 6)]);
}

#[test]
fn player_chat() {
    let chat: ClientboundPlayerChatPacket = packet(&bytes![
        [1],
        UUID,
        [2],
        [1],
        [9; 256],
        text("hi"),
        3i64.to_be_bytes(),
        4i64.to_be_bytes(),
        [2, 5, 0],
        [8; 256], // a signature from the cache and a new one
        [1],
        TEXT,
        [0],
        [2],
        TEXT,
        [0],
    ]);
    assert_eq!(
        (chat.global_index, chat.index, chat.content.as_str()),
        (1, 2, "hi")
    );
    assert_eq!(
        (chat.timestamp, chat.salt, chat.last_seen_messages.len()),
        (3, 4, 2)
    );
    assert!(matches!(chat.chat_type, ChatTypeHolder::Id(1)));
}

#[test]
fn signed_command() {
    let command: ServerboundChatCommandSignedPacket = packet(&bytes![
        text("say hi"),
        3i64.to_be_bytes(),
        4i64.to_be_bytes(),
        [1],
        text("message"),
        [9; 256],
        [2],
        [1, 0, 8],
        [6],
    ]);
    assert_eq!(command.signatures[0].name, "message");
    assert_eq!(
        (command.offset, command.acknowledged, command.checksum),
        (2, [1, 0, 8], 6)
    );
}

#[test]
fn structure_block() {
    let block: ServerboundSetStructureBlockPacket = packet(&bytes![
        POS,
        [2, 1],
        text("n"),
        [0xFF, 0, 1],
        [48, 1, 2],
        [1, 3],
        text("m"),
        0.5f32.to_be_bytes(),
        [0x80, 1],
        [0b1010],
    ]);
    assert_eq!((block.x, block.y, block.z), (1, 2, 3));
    assert_eq!((block.offset_x, block.offset_y, block.offset_z), (-1, 0, 1));
    assert_eq!((block.size_x, block.size_y, block.size_z), (48, 1, 2));
    assert_eq!((block.integrity, block.seed), (0.5, 128));
    assert!(block.show_air && block.strict && !block.ignore_entities && !block.show_bounding_box);
}

#[test]
fn use_item_on() {
    let used: ServerboundUseItemOnPacket = packet(&bytes![
        [1],
        POS,
        [1],
        0.5f32.to_be_bytes(),
        1f32.to_be_bytes(),
        0.25f32.to_be_bytes(),
        [0, 1, 7],
    ]);
    assert_eq!((used.x, used.y, used.z), (1, 2, 3));
    assert_eq!(
        (used.cursor_x, used.cursor_y, used.cursor_z),
        (0.5, 1.0, 0.25)
    );
    assert!(!used.inside_block && used.world_border_hit);
    assert_eq!(used.sequence, 7);
}

#[test]
fn custom_click_action() {
    let click = |payload| ServerboundCustomClickActionPacket { id: "a:b".to_string(), payload };
    let value = nbtx::Value::Compound([("k".to_string(), nbtx::Value::Byte(5))].into());
    // After the length comes the type of the tag, 10 is a compound. The 0 at the end closes it.
    let tag = bytes![[7, 10, 1, 0, 1], *b"k", [5, 0]];
    for (packet, payload) in [(click(Some(value)), tag), (click(None), vec![1, 0])] {
        let expected = bytes![text("a:b"), payload];
        let mut written = bytes::BytesMut::new();
        packet.encode(&mut written);
        assert_eq!(written.to_vec(), expected);
        assert_eq!(ServerboundCustomClickActionPacket::decode(&mut expected.into()).unwrap(), packet);
    }
}

/// Its angles are rounded down, unlike those of all other packets
#[test]
fn move_minecart_angles() {
    use super::clientbound::{ClientboundMoveMinecartPacket, MinecartStep};
    let step = MinecartStep { y_rot: 200.0, x_rot: -10.0, weight: 1.0, ..Default::default() };
    let mut written = bytes::BytesMut::new();
    let packet = ClientboundMoveMinecartPacket { entity_id: 1, lerp_steps: vec![step] };
    crate::registry::MinecraftPacket::serialize(&packet, &mut written);
    assert_eq!(written[written.len() - 6..], bytes![[-114i8 as u8, -8i8 as u8], 1f32.to_be_bytes()]);
}
