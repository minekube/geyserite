//! Everything that has a position goes through a whole session, near 0/0 without the option and far away with it. The
//! client has to get the same bytes, and the server the same positions with the offset.

use super::*;

fn tick(session: &GeyserSession) {
    session.tick();
    end_step(session);
}

/// How many sections the chunks have besides those of [`chunk`]
#[derive(Clone, Copy)]
struct More {
    /// Too low for the client
    hidden: usize,
    below: usize,
    above: usize,
}

impl More {
    const NONE: Self = Self { hidden: 0, below: 0, above: 0 };

    /// The hidden sections have something in them that the client would get if somebody mixed up the heights.
    fn add_to(
        self,
        mut chunk: ClientboundLevelChunkWithLightPacket,
        at: Shift,
    ) -> ClientboundLevelChunkWithLightPacket {
        let furnished = super::chunk((0, 0), true);
        // After eight sections of stone with 8 bytes each, and before 15 of air
        let furniture = &furnished.chunk_data[8 * 8..furnished.chunk_data.len() - 15 * 8];
        let uniform = |blocks: i16, state: u8| [&blocks.to_be_bytes()[..], &[0, 0, 0, state, 0, 1]].concat();
        let sections = [
            furniture.repeat(self.hidden),
            uniform(4096, 1).repeat(self.below),
            chunk.chunk_data,
            uniform(0, 0).repeat(self.above),
        ];
        chunk.chunk_data = sections.concat();
        chunk.block_entities.iter_mut().for_each(|it| java::shift_height(at, &mut it.y));
        let lowest = at.sections() - 4 - (self.hidden + self.below) as i32;
        for section_y in (lowest..).take(self.hidden) {
            let hidden =
                furnished.block_entities.iter().map(|it| BlockEntityInfo { y: (section_y * 16) as i16, ..it.clone() });
            chunk.block_entities.extend(hidden);
        }
        chunk
    }
}

/// Plays the game at this place, where the client thinks it is at `seen_at`. Tells which packets of the server there were.
fn play(session: &Arc<GeyserSession>, at: Shift, seen_at: Shift, more: More) -> BTreeSet<&'static str> {
    let mut seen = BTreeSet::new();
    macro_rules! server {
        ($($packet:expr),* $(,)?) => {$(
            let packet = $packet;
            seen.insert(std::any::type_name_of_val(&packet).rsplit("::").next().unwrap());
            from_server(session, &packet);
        )*};
    }
    let block = |x, y, z| {
        let (x, y, z) = at.block((x, y, z));
        BlockPos::new(x, y, z)
    };
    let point = |x, y, z| at.point([x, y, z]);
    let input = |position| input(seen_at.point(position).map(|it| it as f32));

    server![login(Some(block(20, 70, -30)))];
    session.set_spawned(false);
    server![teleport_to(point(8.5, 64.0, 8.5), &[])];
    confirm(session);
    let (chunk_x, chunk_z) = at.chunks();
    server![ClientboundSetChunkCacheCenterPacket { chunk_x, chunk_z }];
    for position in (-4..=4).flat_map(|x| (-4..=4).map(move |z| (x, z))) {
        server![more.add_to(chunk(at.chunk(position), position == (0, 0)), at)];
    }
    let (x, z) = at.chunk((-4, -4));
    let [border_x, _, border_z] = point(4.0, 0.0, -4.0);
    server![
        ClientboundForgetLevelChunkPacket { x, z },
        ClientboundSetDefaultSpawnPositionPacket {
            global_pos: GlobalPos { dimension: "minecraft:overworld".to_owned(), position: block(100, 65, -100) },
            yaw: 0.0,
            pitch: 0.0,
        },
        ClientboundInitializeBorderPacket {
            new_center_x: border_x,
            new_center_z: border_z,
            old_size: 40.0,
            new_size: 40.0,
            lerp_time: 0,
            new_absolute_max_size: 29_999_984,
            warning_blocks: 20,
            warning_time: 15,
        },
        ClientboundSetBorderCenterPacket { new_center_x: border_x + 2.0, new_center_z: border_z + 2.0 },
    ];
    tick(session);

    // Blocks
    let (section_x, section_y, section_z) = at.section((1, 4, 0));
    server![
        ClientboundBlockUpdatePacket {
            entry: BlockChangeEntry { position: block(5, 64, 9), block: state("minecraft:chest") }
        },
        ClientboundSectionBlocksUpdatePacket {
            section_x,
            section_y,
            section_z,
            entries: vec![
                BlockChangeEntry { position: block(17, 65, 2), block: state("minecraft:oak_sign") },
                BlockChangeEntry { position: block(18, 65, 2), block: state("minecraft:bell") },
            ],
        },
        ClientboundBlockEntityDataPacket {
            position: block(17, 65, 2),
            block_entity_type: BlockEntityType::Sign as i32,
            nbt: Some(nbtx::Value::Compound([("is_waxed".to_owned(), nbtx::Value::Byte(1))].into())),
        },
        ClientboundBlockEventPacket {
            position: block(5, 64, 9),
            raw_type: 1,
            raw_value: 1,
            block_id: JavaBlock::by_identifier("minecraft:chest").unwrap().registry_id(),
        },
        ClientboundBlockDestructionPacket { entity_id: 50, position: block(5, 63, 9), stage: BlockBreakStage::Stage4 },
        ClientboundOpenSignEditorPacket { position: block(17, 65, 2), is_front_text: true },
        ClientboundLevelEventPacket {
            event_id: 2001,
            x: block(5, 63, 9).x,
            y: block(5, 63, 9).y,
            z: block(5, 63, 9).z,
            data: 1,
            broadcast: false,
        },
    ];

    // Entities
    let kinds = [
        EntityType::Zombie,
        EntityType::OakBoat,
        EntityType::Minecart,
        EntityType::Item,
        EntityType::Arrow,
        EntityType::Painting,
        EntityType::ItemFrame,
        EntityType::EndCrystal,
        EntityType::Squid,
        EntityType::TextDisplay,
        EntityType::EnderDragon,
        EntityType::Villager,
    ];
    for (id, kind) in (100..).zip(kinds) {
        server![add_entity(id, kind, point(10.5, 65.0, f64::from(id - 100) - 5.5))];
    }
    let steps = vec![MinecartStep {
        x: point(11.5, 65.0, 0.0)[0],
        y: point(11.5, 65.0, 0.0)[1],
        z: point(11.5, 65.0, -3.5)[2],
        mov_x: 1.0,
        mov_y: 0.0,
        mov_z: 0.0,
        y_rot: 0.0,
        x_rot: 0.0,
        weight: 1.0,
    }];
    let [x, y, z] = point(12.25, 66.5, -4.75);
    let metadata = |id, value| vec![EntityMetadataEntry { id, value }];
    server![
        ClientboundTeleportEntityPacket {
            id: 100,
            x,
            y,
            z: 0.25,
            delta_x: 0.0,
            delta_y: 0.0,
            delta_z: 0.0,
            y_rot: 30.0,
            x_rot: 0.0,
            relatives: PositionElement::Z.bit() as i32,
            on_ground: true,
        },
        ClientboundEntityPositionSyncPacket {
            id: 101,
            position: SyncedPosition::End([x, y, z]),
            yaw: 0.0,
            pitch: 0.0,
            head_yaw: 0.0,
            on_ground: true,
        },
        ClientboundEntityPositionSyncPacket {
            id: 111,
            position: SyncedPosition::Steps {
                steps: vec![PositionStep { x, y, z, tick_offset: 1 }],
                start_immediately: true,
            },
            yaw: 0.0,
            pitch: 0.0,
            head_yaw: 0.0,
            on_ground: true,
        },
        ClientboundMoveMinecartPacket { entity_id: 102, lerp_steps: steps },
        ClientboundSetEntityDataPacket { entity_id: 103, metadata: item() },
        ClientboundSetEntityDataPacket { entity_id: 105, metadata: painting() },
        ClientboundSetEntityDataPacket {
            entity_id: 107,
            metadata: metadata(8, EntityMetadataValue::OptionalBlockPos(Some(block(0, 80, 0)))),
        },
        ClientboundSetEntityDataPacket {
            entity_id: 111,
            metadata: metadata(14, EntityMetadataValue::OptionalBlockPos(Some(block(12, 64, 5)))),
        },
        ClientboundDamageEventPacket {
            entity_id: 100,
            source_type_id: 0,
            source_cause_id: 0,
            source_direct_id: 0,
            source_position: Some((x, y, z)),
        },
        ClientboundTrackedWaypointPacket {
            operation: WaypointOperation::Track,
            uuid: Some(Uuid::from_u128(6)),
            id: None,
            icon: WaypointIcon { style: "minecraft:default".to_owned(), color: Some(0xFF_00_00) },
            data: WaypointData::Vec3i { x: block(500, 0, 0).x, y: block(0, 70, 0).y, z: block(0, 0, -500).z },
        },
        ClientboundTrackedWaypointPacket {
            operation: WaypointOperation::Track,
            uuid: Some(Uuid::from_u128(5)),
            id: None,
            icon: WaypointIcon { style: "minecraft:default".to_owned(), color: None },
            data: WaypointData::Chunk { chunk_x: at.chunk((90, 0)).0, chunk_z: at.chunk((0, -90)).1 },
        },
    ];
    for _ in 0..12 {
        tick(session);
    }

    // What is over at once
    let particles = [
        (ParticleType::Flame, ParticleData::None),
        (ParticleType::FallingDust, ParticleData::Block(1)),
        (ParticleType::Trail, ParticleData::Trail { target_x: x, target_y: y, target_z: z, color: 0xFF, duration: 20 }),
        (
            ParticleType::Vibration,
            ParticleData::Vibration { source: PositionSource::Block(block(3, 64, 5)), arrival_ticks: 10 },
        ),
    ];
    for (particle_type, data) in particles {
        server![ClientboundLevelParticlesPacket {
            particle: Particle { particle_type, data },
            long_distance: false,
            always_show: false,
            x,
            y,
            z,
            offset_x: 0.0,
            offset_y: 0.0,
            offset_z: 0.0,
            max_speed_x: 0.0,
            max_speed_y: 0.0,
            max_speed_z: 0.0,
            amount: 0,
            randomization: ParticleRandomization::Default,
        }];
    }
    let block_particle = BlockParticleInfo { particle: Particle::new(ParticleType::Poof), scaling: 1.0, speed: 1.0 };
    server![
        ClientboundSoundPacket {
            sound: Sound::Custom { name: "minecraft:block.anvil.land".to_owned(), range: None },
            category: SoundCategory::Block,
            x,
            y,
            z,
            volume: 1.0,
            pitch: 1.0,
            seed: 0,
        },
        ClientboundExplodePacket {
            center_x: x,
            center_y: y,
            center_z: z,
            radius: 4.0,
            block_count: 0,
            explosion_particle: Some(Particle::new(ParticleType::Explosion)),
            explosion_sound: Some(Sound::Custom { name: "minecraft:entity.generic.explode".to_owned(), range: None }),
            block_particles: WeightedList { entries: vec![WeightedEntry { data: block_particle, weight: 1 }] },
        },
        ClientboundPlayerLookAtPacket {
            origin: RotationOrigin::Eyes,
            x,
            y,
            z,
            target_entity_id: None,
            target_entity_origin: None,
        },
    ];

    client_plays(session, seen_at);

    // Other places
    server![teleport_to(point(5.5, 64.0, 6.5), &[])];
    answer(session);
    from_client(session, &input([5.5, 64.0, 6.5]));
    server![teleport_to([1.0, 0.0, point(0.0, 0.0, 9.5)[2]], &[PositionElement::X, PositionElement::Y])];
    answer(session);
    from_client(session, &input([6.5, 64.0, 9.5]));

    server![ClientboundSetPassengersPacket { entity_id: 101, passenger_ids: vec![1] }];
    let [x, y, z] = point(12.75, 66.0, -4.25);
    server![ClientboundMoveVehiclePacket { x, y, z, y_rot: 10.0, x_rot: 0.0 }];
    tick(session);
    server![
        ClientboundRemoveEntitiesPacket { entity_ids: vec![101, 100] },
        ClientboundRespawnPacket {
            spawn_info: spawn_info("minecraft:overworld", Some(block(7, 64, 7))),
            keep_metadata: true,
            keep_attribute_modifiers: true,
        },
    ];
    seen
}

fn client_plays(session: &Arc<GeyserSession>, at: Shift) {
    let input = |position| input(at.point(position).map(|it| it as f32));
    let on = |x, y, z| {
        let (x, y, z) = at.block((x, y, z));
        Vector3i { x, y, z }
    };
    let [x, y, z] = at.point([7.25, 65.62, 8.5]).map(|it| it as f32);
    let eyes = Vector3f::new(x, y, z);
    for step in 1..=5 {
        from_client(session, &input([8.5 - f64::from(step) * 0.25, 64.0, 8.5]));
    }
    let start =
        PlayerBlockActionData { action: PlayerActionType::StartBreak, block_position: at.block((7, 63, 9)), face: 1 };
    let mut digging = input([7.25, 64.0, 8.5]);
    digging.input_data.insert(PlayerAuthInputData::PerformBlockActions);
    digging.player_actions = vec![start];
    from_client(session, &digging);
    for _ in 0..3 {
        tick(session);
    }
    let click = |x, z| InventoryTransactionPacket {
        transaction_type: InventoryTransactionType::ItemUse,
        block_position: on(x, 63, z),
        block_face: 1,
        player_position: eyes,
        click_position: Vector3f::new(0.5, 1.0, 0.5),
        ..Default::default()
    };
    from_client(session, &click(6, 8));
    from_client(
        session,
        &PlayerActionPacket {
            runtime_entity_id: session.player_entity().geyser_id(),
            action: PlayerActionType::AbortBreak,
            block_position: on(7, 63, 9),
            ..Default::default()
        },
    );
    from_client(
        session,
        &BlockPickRequestPacket { block_position: on(7, 63, 9), add_user_data: false, hotbar_slot: 0 },
    );
    from_client(
        session,
        &LecternUpdatePacket { page: 1, total_pages: 3, block_position: on(4, 64, 4), ..Default::default() },
    );
    let text = nbtx::Value::Compound([("Text".to_owned(), nbtx::Value::String("Hi".to_owned()))].into());
    let position = on(17, 65, 2);
    let sign = [
        ("id", nbtx::Value::String("Sign".to_owned())),
        ("x", nbtx::Value::Int(position.x)),
        ("y", nbtx::Value::Int(position.y)),
        ("z", nbtx::Value::Int(position.z)),
        ("FrontText", text),
    ];
    let sign = nbtx::Value::Compound(sign.map(|(key, value)| (key.to_owned(), value)).into());
    let data = nbtx::to_net_bytes(&sign).unwrap();
    from_client(session, &BlockEntityDataPacket { block_position: position, data });
}

#[tokio::test]
async fn far_away_is_as_near_the_origin() {
    let near = new_session(Client::AsUsual).await;
    let far = new_session(Client::NearOrigin).await;
    assert_same_game((near, More::NONE), (far, More::NONE), Shift::NONE, FAR);
}

/// The highest world that the client can show, and one that goes on below it. The player is near its upper end, so the
/// client sees the highest heights and nothing of the lowest ones.
const SHOWN: Size = (-512, 1024);
const TALL: Size = (-512, 1024 + 95 * 16);
/// Where the client is then. The spawn and the real place stay free for when they come down again.
const HIGH_UP: Shift = Shift::of_chunks(256, 0);
const IN_SHOWN: More = More { hidden: 0, below: 28, above: 12 };
const IN_TALL: More = More { hidden: 95, ..IN_SHOWN };

#[tokio::test]
async fn high_up_is_as_on_the_ground() {
    let low = new_session_in(Client::AsUsual, SHOWN).await;
    let high = new_session_in(Client::Tall, TALL).await;
    assert_same_game((low, IN_SHOWN), (high, IN_TALL), HIGH_UP, HIGH_UP.inverse().with_sections(95));
}

#[tokio::test]
async fn high_up_and_far_away_is_as_near_the_origin() {
    let near = new_session_in(Client::AsUsual, SHOWN).await;
    let far = new_session_in(Client::NearOriginAndTall, TALL).await;
    assert_same_game((near, IN_SHOWN), (far, IN_TALL), HIGH_UP, FAR.then(HIGH_UP.inverse()).with_sections(95));
}

/// Plays the game at a place without an option, and with one where the client only thinks that it is there.
#[track_caller]
fn assert_same_game(usual: (Arc<GeyserSession>, More), moved: (Arc<GeyserSession>, More), place: Shift, at: Shift) {
    let ((near, near_more), (far, far_more)) = (usual, moved);
    // As after the first teleport, because the login itself comes before it
    far.origin().unwrap().set_offset(at);
    let mut packets = play(&near, place, place, near_more);
    play(&far, place.then(at), place, far_more);
    assert_eq!(far.origin().unwrap().offset(), at);

    let ((near_start, near_got), (far_start, far_got)) = (take_all(&near), take_all(&far));
    assert!(far_start == near_start);
    assert_same_packets(&far_got, &near_got);
    assert!(near_got.len() > 150, "only {} packets", near_got.len());

    let mut expected = near.sent_java_packets.lock().clone();
    for (id, data) in &mut expected {
        let mut packet = RawPacket::new(*id, data.clone());
        serverbound::shift(&mut packet, at);
        *data = packet.data;
    }
    assert_eq!(*far.sent_java_packets.lock(), expected);
    let kinds: BTreeSet<_> =
        expected.iter().map(|(id, _)| *id).filter(|id| serverbound::place(*id).is_some()).collect();
    let expected = [
        serverbound_id::<ServerboundAcceptTeleportationPacket>(),
        serverbound_id::<ServerboundMovePlayerPosPacket>(),
        serverbound_id::<ServerboundPlayerActionPacket>(),
        serverbound_id::<ServerboundUseItemOnPacket>(),
        serverbound_id::<ServerboundPickItemFromBlockPacket>(),
        serverbound_id::<ServerboundSignUpdatePacket>(),
    ];
    for id in expected {
        assert!(kinds.contains(&id), "the client did not cause the packet {id}, only {kinds:?}");
    }

    // Nobody forgets to try a packet here
    packets.retain(|name| WITH_POSITIONS.contains(name));
    assert_eq!(packets, WITH_POSITIONS.iter().copied().collect());
}

/// The option alone changes nothing as long as the player is near the real 0/0.
#[tokio::test]
async fn near_the_origin_the_option_changes_nothing() {
    let with = new_session(Client::NearOrigin).await;
    assert_no_difference([new_session(Client::AsUsual).await, with], Shift::of_chunks(500, -500), More::NONE);
}

/// Neither does the other one in a world that the client can show, or as long as nobody goes up.
#[tokio::test]
async fn in_most_worlds_the_heights_change_nothing() {
    for (size, more) in [(USUAL, More::NONE), (SHOWN, IN_SHOWN), ((-64, 2032), More { above: 103, ..More::NONE })] {
        let sessions = [new_session_in(Client::AsUsual, size).await, new_session_in(Client::Tall, size).await];
        let with = sessions[1].clone();
        assert_no_difference(sessions, FAR, more);
        let is_tall = size.1 > 1024;
        let state = with.origin().unwrap().state.lock();
        assert_eq!((state.heights.is_some(), state.world.has_chunks()), (is_tall, is_tall), "{size:?}");
        assert_eq!(!state.entities.is_empty(), is_tall, "{size:?}");
    }
}

#[track_caller]
fn assert_no_difference(sessions: [Arc<GeyserSession>; 2], at: Shift, more: More) {
    for session in &sessions {
        play(session, at, at, more);
    }
    let [without, with] = &sessions;
    assert!(with.origin().unwrap().offset().is_none());
    let ((with_start, with_got), (without_start, without_got)) = (take_all(with), take_all(without));
    assert!(with_start == without_start);
    assert_same_packets(&with_got, &without_got);
    assert_eq!(*with.sent_java_packets.lock(), *without.sent_java_packets.lock());
}
