//! Moving single positions and packets, and where the 0/0 goes

use super::super::choice::{choose, distance, is_too_far, is_worth_it, LIMIT, NEAR, SEPARATION};
use super::*;

#[test]
fn a_shift_can_be_taken_back() {
    let by = Shift::of_chunks(-62_500, 125_000).with_sections(-91);
    let [point, moved] = [[1_000_008.5, 1520.0, -2_000_007.25], [8.5, 64.0, -7.25]];
    assert_eq!((by.point(point), by.inverse().point(moved)), (moved, point));
    let [block, moved] = [(1_000_008, 1520, -2_000_008), (8, 64, -8)];
    assert_eq!((by.block(block), by.inverse().block(moved)), (moved, block));
    assert_eq!((by.chunk((62_500, -125_001)), by.inverse().chunk((0, -1))), ((0, -1), (62_500, -125_001)));
    assert_eq!(by.section((62_500, 95, -125_001)), (0, 4, -1));
    assert_eq!(by.vec(Vec3f::new(1_000_008.5, 1520.0, -2_000_007.0)), Vec3f::new(8.5, 64.0, -7.0));

    let other = Shift::of_chunks(3, -4);
    assert_eq!(by.then(other).block(block), other.block(by.block(block)));
    assert_eq!(by.then(by.inverse()), Shift::NONE);
}

/// A server can send any number.
#[test]
fn numbers_without_a_place_do_no_harm() {
    let by = Shift::of_chunks(i32::MAX, i32::MIN);
    for block in [(i32::MAX, 0, i32::MIN), (i32::MIN, 0, i32::MAX)] {
        assert_eq!(by.inverse().block(by.block(block)), block);
        assert_eq!(by.inverse().chunk(by.chunk((block.0, block.2))), (block.0, block.2));
    }
    assert!(by.point([f64::NAN, 0.0, f64::INFINITY])[0].is_nan());
    for wrong in [[f64::NAN, 0.0], [0.0, f64::NEG_INFINITY]] {
        assert_eq!(choose(wrong, &[]), None);
    }
    let end = choose([1e300, 0.0], &[]).unwrap();
    assert_eq!(end.chunks(), (30_000_000 / 16, 0));
}

/// Where the client is with this offset
fn seen(offset: Shift, [x, z]: [f64; 2]) -> [f64; 2] {
    let [x, _, z] = offset.inverse().point([x, 0.0, z]);
    [x, z]
}

#[test]
fn the_origin_only_moves_if_it_helps() {
    assert_eq!(choose([NEAR, -NEAR], &[]), Some(Shift::NONE), "the real 0/0 is near enough");
    for real in [[1_000_000.5, -2_000_000.5], [NEAR + 1.0, 0.0], [-29_999_984.0, 29_999_984.0]] {
        let offset = choose(real, &[]).unwrap();
        let [x, z] = seen(offset, real);
        assert!((0.0..16.0).contains(&x) && (0.0..16.0).contains(&z), "{real:?} is at {x} {z}");
    }

    assert!(!is_too_far([LIMIT, -LIMIT]));
    assert!(is_too_far([0.0, -LIMIT - 0.1]));
    // Whoever got there has a long way back until it moves again
    let real = [LIMIT + 0.1, 0.0];
    let offset = choose(real, &[seen(Shift::NONE, real)]).unwrap();
    assert!(LIMIT - distance(seen(offset, real), [0.0, 0.0]) > LIMIT - NEAR);

    let far = Shift::of_chunks(1000, 0);
    assert!(!is_worth_it(far, [0.0, 0.0], [SEPARATION - 1.0, 0.0]), "the chunks are nearly the same");
    assert!(!is_worth_it(far, [0.0, 0.0], [SEPARATION, 0.0]), "it is still near");
    assert!(is_worth_it(far, [0.0, 0.0], [NEAR + 1.0, 0.0]));
    assert!(is_worth_it(far, [0.0, 0.0], [-16_000.0, 0.0]), "it is home again");
    assert!(!is_worth_it(Shift::NONE, [0.0, 0.0], [NEAR, 0.0]));
}

/// What the client sent before a move and after it must not be mixed up.
#[test]
fn another_place_is_far_from_the_ones_before() {
    let real = [500_000.0, 700_000.0];
    let mut taken = Vec::new();
    while let Some(offset) = choose(real, &taken) {
        let place = seen(offset, real);
        assert!(taken.iter().all(|other| distance(*other, place) >= SEPARATION), "{place:?} is near {taken:?}");
        assert!(!is_too_far(place));
        taken.push(place);
    }
    assert_eq!(taken.len(), 5, "that many moves can be on their way to the client");
}

/// The bytes of every packet in `places!`: one that has the position of the client must become the one with the real one.
#[test]
fn packets_for_the_server_are_moved() {
    let mut tested = BTreeSet::new();
    let mut check = |id: i32, packet: &dyn Fn([f64; 3]) -> BytesMut| {
        let far = FAR.with_sections(91);
        let (near, real) = ([8.25, 64.5, -7.75], far.point([8.25, 64.5, -7.75]));
        let mut moved = RawPacket::new(id, packet(near).freeze());
        serverbound::shift(&mut moved, far);
        assert_eq!(moved.data, packet(real), "packet {id}");
        assert!(tested.insert(id));
    };
    macro_rules! check {
        ($($packet:ident |$x:ident, $y:ident, $z:ident| { $($fields:tt)* }),* $(,)?) => {$(
            check(serverbound_id::<$packet>(), &|[$x, $y, $z]| {
                let mut data = BytesMut::new();
                $packet { $($fields)* }.serialize(&mut data);
                data
            });
        )*};
    }
    let block = |x: f64, y: f64, z: f64| BlockPos::new(x.floor() as i32, y.floor() as i32, z.floor() as i32);
    let text = || "text".to_owned();
    check! {
        ServerboundAcceptTeleportationPacket |x, y, z| { teleport_id: 300, x, y, z, yaw: 1.0, pitch: 2.0 },
        ServerboundMovePlayerPosPacket |x, y, z| { x, y, z, flags: 1 },
        ServerboundMovePlayerPosRotPacket |x, y, z| { x, y, z, yaw: 1.0, pitch: 2.0, flags: 1 },
        ServerboundMoveVehiclePacket |x, y, z| { x, y, z, yaw: 1.0, pitch: 2.0, on_ground: true },
        ServerboundPlayerActionPacket |x, y, z| {
            status: PlayerActionStatus::FinishedDigging,
            x: block(x, y, z).x,
            y: block(x, y, z).y,
            z: block(x, y, z).z,
            face: Direction::East,
            sequence: 5,
        },
        ServerboundUseItemOnPacket |x, y, z| {
            hand: Hand::OffHand,
            x: block(x, y, z).x,
            y: block(x, y, z).y,
            z: block(x, y, z).z,
            face: Direction::Up,
            cursor_x: 0.5,
            cursor_y: 1.0,
            cursor_z: 0.25,
            inside_block: false,
            world_border_hit: false,
            sequence: 6,
        },
        ServerboundBlockEntityTagQueryPacket |x, y, z| { transaction_id: 300, position: block(x, y, z) },
        ServerboundPickItemFromBlockPacket |x, y, z| {
            x: block(x, y, z).x,
            y: block(x, y, z).y,
            z: block(x, y, z).z,
            include_data: true,
        },
        ServerboundSignUpdatePacket |x, y, z| {
            x: block(x, y, z).x,
            y: block(x, y, z).y,
            z: block(x, y, z).z,
            is_front_text: true,
            lines: [(); 4].map(|()| text()),
        },
        ServerboundSetCommandBlockPacket |x, y, z| {
            x: block(x, y, z).x,
            y: block(x, y, z).y,
            z: block(x, y, z).z,
            command: text(),
            mode: CommandBlockMode::Auto,
            track_output: true,
            conditional: false,
            automatic: true,
        },
        ServerboundSetStructureBlockPacket |x, y, z| {
            x: block(x, y, z).x,
            y: block(x, y, z).y,
            z: block(x, y, z).z,
            action: UpdateStructureBlockAction::UpdateData,
            mode: UpdateStructureBlockMode::Save,
            name: text(),
            offset_x: 1,
            offset_y: 2,
            offset_z: 3,
            size_x: 4,
            size_y: 5,
            size_z: 6,
            mirror: JavaStructureMirror::None,
            rotation: JavaStructureRotation::None,
            metadata: text(),
            integrity: 1.0,
            seed: 7,
            ignore_entities: true,
            show_air: false,
            show_bounding_box: true,
            strict: false,
        },
        ServerboundSetJigsawBlockPacket |x, y, z| {
            x: block(x, y, z).x,
            y: block(x, y, z).y,
            z: block(x, y, z).z,
            name: text(),
            target: text(),
            pool: text(),
            final_state: text(),
            joint_type: "aligned".to_owned(),
            selection_priority: 1,
            placement_priority: 2,
        },
        ServerboundJigsawGeneratePacket |x, y, z| { position: block(x, y, z), levels: 3, keep_jigsaws: true },
        ServerboundSetTestBlockPacket |x, y, z| { position: block(x, y, z), mode: 1, message: text() },
        ServerboundTestInstanceBlockActionPacket |x, y, z| {
            pos: block(x, y, z),
            action: 1,
            data: TestInstanceBlockEntity {
                test: None,
                size: [1, 2, 3],
                rotation: 0,
                ignore_entities: false,
                status: 0,
                error_message: None,
            },
        },
    }
    let moved: BTreeSet<i32> = (0..512).filter(|id| serverbound::place(*id).is_some()).collect();
    assert_eq!(tested, moved);
}

/// These actions have no block, and Java sends 0 0 0. A server could think that somebody cheats.
#[test]
fn actions_without_a_block_stay_as_they_are() {
    for status in [PlayerActionStatus::DropItem, PlayerActionStatus::ReleaseUseItem, PlayerActionStatus::SwapItemInHand]
    {
        let mut data = BytesMut::new();
        ServerboundPlayerActionPacket { status, x: 0, y: 0, z: 0, face: Direction::Down, sequence: 0 }
            .serialize(&mut data);
        let mut packet = RawPacket::new(serverbound_id::<ServerboundPlayerActionPacket>(), data.freeze());
        let before = packet.data.clone();
        serverbound::shift(&mut packet, FAR);
        assert_eq!(packet.data, before, "{status:?}");
    }
}

/// Broken packets of an extension go on as they are.
#[test]
fn packets_that_are_too_short_stay_as_they_are() {
    for id in (0..512).filter(|id| serverbound::place(*id).is_some()) {
        for length in 0..8 {
            let mut packet = RawPacket::new(id, vec![0; length].into());
            serverbound::shift(&mut packet, FAR);
            assert_eq!(packet.data, vec![0; length], "packet {id}");
        }
    }
}
