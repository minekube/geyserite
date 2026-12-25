//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerAuthInputPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerAuthInputPacket.java

use crate::wire::prelude::*;
use std::collections::BTreeSet;

use bytes::{BufMut, Bytes, BytesMut};

use super::inventory_transaction::{read_legacy_request, write_legacy_request, Actions, ItemUseSince};
use super::{InventoryActionData, ItemStackRequest, ItemUse, LegacySetItemSlotData, PlayerActionType};
use crate::types::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{check_len, read_entries, Codec, Own, TwiceOpt, VarInt, VarLong, VarUint, WireInt};

wire_enum! {
    pub enum PlayerAuthInputData {
        Ascend = 0,
        Descend = 1,
        NorthJump = 2,
        JumpDown = 3,
        SprintDown = 4,
        ChangeHeight = 5,
        Jumping = 6,
        AutoJumpingInWater = 7,
        Sneaking = 8,
        SneakDown = 9,
        Up = 10,
        Down = 11,
        Left = 12,
        Right = 13,
        UpLeft = 14,
        UpRight = 15,
        WantUp = 16,
        WantDown = 17,
        WantDownSlow = 18,
        WantUpSlow = 19,
        Sprinting = 20,
        AscendBlock = 21,
        DescendBlock = 22,
        SneakToggleDown = 23,
        PersistSneak = 24,
        StartSprinting = 25,
        StopSprinting = 26,
        StartSneaking = 27,
        StopSneaking = 28,
        StartSwimming = 29,
        StopSwimming = 30,
        StartJumping = 31,
        StartGliding = 32,
        StopGliding = 33,
        PerformItemInteraction = 34,
        PerformBlockActions = 35,
        PerformItemStackRequest = 36,
        HandleTeleport = 37,
        Emoting = 38,
        MissedSwing = 39,
        StartCrawling = 40,
        StopCrawling = 41,
        StartFlying = 42,
        StopFlying = 43,
        ReceivedServerData = 44,
        InClientPredictedInVehicle = 45,
        PaddleLeft = 46,
        PaddleRight = 47,
        BlockBreakingDelayEnabled = 48,
        HorizontalCollision = 49,
        VerticalCollision = 50,
        DownLeft = 51,
        DownRight = 52,
        StartUsingItem = 53,
        CameraRelativeMovementEnabled = 54,
        RotControlledByMoveDirection = 55,
        StartSpinAttack = 56,
        StopSpinAttack = 57,
        HotbarOnlyTouch = 58,
        JumpReleasedRaw = 59,
        JumpPressedRaw = 60,
        JumpCurrentRaw = 61,
        SneakReleasedRaw = 62,
        SneakPressedRaw = 63,
        SneakCurrentRaw = 64,
        SwapOffhand = 65,
    }
}

wire_enum! {
    pub enum InputMode {
        Undefined = 0,
        Mouse = 1,
        Touch = 2,
        Gamepad = 3,
        MotionController = 4,
        GamePadAndMouse = 5,
        Count = 6,
    }
}

wire_enum! {
    pub enum ClientPlayMode {
        Normal = 0,
        Teaser = 1,
        Screen = 2,
        Viewer = 3,
        Reality = 4,
        Placement = 5,
        LivingRoom = 6,
        ExitLevel = 7,
        ExitLevelLivingRoom = 8,
    }
}

wire_enum! {
    pub enum InputInteractionModel {
        Touch = 0,
        Crosshair = 1,
        Classic = 2,
        Count = 3,
    }
}


/// The number of input flags
const FLAGS: usize = PlayerAuthInputData::SwapOffhand as usize + 1;

/// A list since 2168, one big VarInt with a bit for each flag before
struct InputFlags;
impl Codec<BTreeSet<PlayerAuthInputData>> for InputFlags {
    fn write(flags: &BTreeSet<PlayerAuthInputData>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 2168 {
            buf.write_unsigned_var_int(flags.len() as u32);
            return flags.iter().try_for_each(|flag| VarInt::write(flag, buf, version));
        }
        let mut bits = flags.iter().fold(0u128, |bits, flag| bits | 1 << *flag as u32);
        while bits > 0x7f {
            buf.put_u8(bits as u8 | 0x80);
            bits >>= 7;
        }
        buf.put_u8(bits as u8);
        Ok(())
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<BTreeSet<PlayerAuthInputData>> {
        if version >= 2168 {
            let len = check_len(buf.read_unsigned_var_int()? as usize, FLAGS)?;
            return (0..len).map(|_| VarInt::read(buf, version)).collect();
        }
        let (mut bits, mut shift) = (0u128, 0);
        loop {
            if shift >= FLAGS {
                return Err(ProtocolError::VarIntTooLarge);
            }
            let byte = buf.read_u8()?;
            bits |= u128::from(byte & 0x7f) << shift;
            shift += 7;
            if byte & 0x80 == 0 {
                break;
            }
        }
        (0..FLAGS).filter(|flag| bits >> flag & 1 == 1).map(|flag| WireInt::from_wire(flag as i64)).collect()
    }
}

/// A step of breaking a block
#[derive(Debug, Clone, Default)]
pub struct PlayerBlockActionData {
    pub action: PlayerActionType,
    pub block_position: (i32, i32, i32),
    pub face: i32,
}

impl PlayerBlockActionData {
    /// Before 2168 only these actions have a position
    fn has_position(&self, version: i32) -> bool {
        use PlayerActionType::*;
        version >= 2168 || matches!(self.action, StartBreak | AbortBreak | ContinueBreak | BlockPredictDestroy | BlockContinueDestroy)
    }
}

/// `writePlayerBlockActionData`
impl Wire for PlayerBlockActionData {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        VarInt::write(&self.action, buf, version)?;
        if self.has_position(version) {
            let (x, y, z) = self.block_position;
            [x, y, z, self.face].into_iter().for_each(|value| buf.write_var_int(value));
        }
        Ok(())
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let mut data = Self { action: VarInt::read(buf, version)?, ..Self::default() };
        if data.has_position(version) {
            data.block_position = (buf.read_var_int()?, buf.read_var_int()?, buf.read_var_int()?);
            data.face = buf.read_var_int()?;
        }
        Ok(data)
    }
}

/// The same as an `InventoryTransactionPacket` of the type `ItemUse`
#[derive(Debug, Clone, Default)]
pub struct ItemUseTransaction {
    pub legacy_request_id: i32,
    pub legacy_slots: Vec<LegacySetItemSlotData>,
    pub actions: Vec<InventoryActionData>,
    pub item_use: ItemUse,
}

/// `writeItemUseTransaction`
impl Wire for ItemUseTransaction {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        write_legacy_request::<2168>(self.legacy_request_id, &self.legacy_slots, buf, version)?;
        if (2168..2193).contains(&version) {
            buf.put_slice(&[1, 1]);
        }
        Actions::<2168>::write(&self.actions, buf, version)?;
        ItemUseSince::<2168>::write(&self.item_use, buf, version)
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let (legacy_request_id, legacy_slots) = read_legacy_request::<2168>(buf, version)?;
        let has_actions = !(2168..2193).contains(&version) || buf.read_bool()? && buf.read_bool()?;
        let actions = if has_actions { Actions::<2168>::read(buf, version)? } else { Vec::new() };
        Ok(Self { legacy_request_id, legacy_slots, actions, item_use: ItemUseSince::<2168>::read(buf, version)? })
    }
}

/// `writeArray(buffer, actions, function, 100)`
struct BlockActions;
impl Codec<Vec<PlayerBlockActionData>> for BlockActions {
    fn write(actions: &Vec<PlayerBlockActionData>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        let len = actions.len() as u32;
        if version >= 2168 { buf.write_unsigned_var_int(len) } else { buf.write_var_int(len as i32) }
        actions.iter().try_for_each(|action| action.write(buf, version))
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Vec<PlayerBlockActionData>> {
        let len = if version >= 2168 { check_len(buf.read_unsigned_var_int()? as usize, 100)? } else { check_len(buf.read_var_int()? as usize, 32)? };
        read_entries(buf, len, |buf| Wire::read(buf, version))
    }
}

/// The movement and the actions of a player in one tick
#[derive(Debug, Clone, Default)]
pub struct PlayerAuthInputPacket {
    /// Pitch, yaw and the yaw of the head
    pub rotation: (f32, f32, f32),
    pub position: (f32, f32, f32),
    pub motion: (f32, f32),
    pub input_data: BTreeSet<PlayerAuthInputData>,
    pub input_mode: InputMode,
    pub play_mode: ClientPlayMode,
    pub input_interaction_model: InputInteractionModel,
    pub interact_rotation: (f32, f32),
    pub tick: u64,
    pub delta: (f32, f32, f32),
    /// With [`PlayerAuthInputData::PerformItemInteraction`]
    pub item_use_transaction: Option<ItemUseTransaction>,
    /// With [`PlayerAuthInputData::PerformItemStackRequest`]
    pub item_stack_request: Option<ItemStackRequest>,
    /// With [`PlayerAuthInputData::PerformBlockActions`]
    pub player_actions: Vec<PlayerBlockActionData>,
    /// With [`PlayerAuthInputData::InClientPredictedInVehicle`]
    pub vehicle_rotation: (f32, f32),
    /// With [`PlayerAuthInputData::InClientPredictedInVehicle`]
    pub predicted_vehicle: i64,
    pub analog_move_vector: (f32, f32),
    pub camera_orientation: (f32, f32, f32),
    pub raw_move_vector: (f32, f32),
}

/// A part that only follows if its flag is set. Since 2168 it is an optional value instead.
fn write_part<C: Codec<T>, T: Clone>(value: Option<&T>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
    match value {
        _ if version >= 2168 => TwiceOpt::<C>::write(&value.cloned(), buf, version),
        Some(value) => C::write(value, buf, version),
        None => Ok(()),
    }
}

fn read_part<C: Codec<T>, T>(flag: bool, buf: &mut Bytes, version: i32) -> ProtocolResult<Option<T>> {
    if version >= 2168 {
        TwiceOpt::<C>::read(buf, version)
    } else if flag {
        C::read(buf, version).map(Some)
    } else {
        Ok(None)
    }
}

impl PlayerAuthInputPacket {
    pub const PACKET_ID: u32 = 144;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn has_flag(&self, flag: PlayerAuthInputData) -> bool {
        self.input_data.contains(&flag)
    }

    pub fn set_flag(&mut self, flag: PlayerAuthInputData) {
        self.input_data.insert(flag);
    }
}

impl super::VersionedPacket for PlayerAuthInputPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        use PlayerAuthInputData::*;
        buf.put_f32_le(self.rotation.0);
        buf.put_f32_le(self.rotation.1);
        self.position.write(buf, version)?;
        self.motion.write(buf, version)?;
        buf.put_f32_le(self.rotation.2);
        if (2168..2193).contains(&version) {
            buf.write_bool(true);
        }
        InputFlags::write(&self.input_data, buf, version)?;
        VarUint::write(&self.input_mode, buf, version)?;
        VarUint::write(&self.play_mode, buf, version)?;
        if version >= 2168 {
            VarInt::write(&self.input_interaction_model, buf, version)?;
        } else {
            VarUint::write(&self.input_interaction_model, buf, version)?;
        }
        self.interact_rotation.write(buf, version)?;
        buf.write_unsigned_var_long(self.tick);
        self.delta.write(buf, version)?;

        let missing = |part| ProtocolError::SerializeError(format!("The flag says that there is a {part}, but there is none"));
        let item_use = self.has_flag(PerformItemInteraction).then(|| self.item_use_transaction.as_ref().ok_or_else(|| missing("transaction"))).transpose()?;
        write_part::<Own, _>(item_use, buf, version)?;
        let request = self.has_flag(PerformItemStackRequest).then(|| self.item_stack_request.as_ref().ok_or_else(|| missing("request"))).transpose()?;
        write_part::<Own, _>(request, buf, version)?;
        write_part::<BlockActions, _>(self.has_flag(PerformBlockActions).then_some(&self.player_actions), buf, version)?;
        let in_vehicle = self.has_flag(InClientPredictedInVehicle);
        write_part::<Own, _>(in_vehicle.then_some(&self.vehicle_rotation), buf, version)?;
        write_part::<VarLong, _>(in_vehicle.then_some(&self.predicted_vehicle), buf, version)?;

        self.analog_move_vector.write(buf, version)?;
        self.camera_orientation.write(buf, version)?;
        self.raw_move_vector.write(buf, version)
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        use PlayerAuthInputData::*;
        let (pitch, yaw) = Wire::read(buf, version)?;
        let mut packet = Self { position: Wire::read(buf, version)?, motion: Wire::read(buf, version)?, ..Self::default() };
        packet.rotation = (pitch, yaw, buf.read_float_le()?);
        if !(2168..2193).contains(&version) || buf.read_bool()? {
            packet.input_data = InputFlags::read(buf, version)?;
        }
        packet.input_mode = VarUint::read(buf, version)?;
        packet.play_mode = VarUint::read(buf, version)?;
        packet.input_interaction_model = if version >= 2168 { VarInt::read(buf, version)? } else { VarUint::read(buf, version)? };
        packet.interact_rotation = Wire::read(buf, version)?;
        packet.tick = buf.read_unsigned_var_long()?;
        packet.delta = Wire::read(buf, version)?;
        packet.item_use_transaction = read_part::<Own, _>(packet.has_flag(PerformItemInteraction), buf, version)?;
        packet.item_stack_request = read_part::<Own, _>(packet.has_flag(PerformItemStackRequest), buf, version)?;
        packet.player_actions = read_part::<BlockActions, _>(packet.has_flag(PerformBlockActions), buf, version)?.unwrap_or_default();
        let in_vehicle = packet.has_flag(InClientPredictedInVehicle);
        packet.vehicle_rotation = read_part::<Own, _>(in_vehicle, buf, version)?.unwrap_or_default();
        packet.predicted_vehicle = read_part::<VarLong, _>(in_vehicle, buf, version)?.unwrap_or_default();
        packet.analog_move_vector = Wire::read(buf, version)?;
        packet.camera_orientation = Wire::read(buf, version)?;
        packet.raw_move_vector = Wire::read(buf, version)?;
        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v388() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.rotation = (10.0, 20.0, 30.0);
        packet.position = (100.0, 64.0, 200.0);
        packet.motion = (0.1, 0.2);
        packet.input_mode = InputMode::Mouse;
        packet.play_mode = ClientPlayMode::Normal;
        packet.set_flag(PlayerAuthInputData::Jumping);
        packet.set_flag(PlayerAuthInputData::Sprinting);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 388).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 388).unwrap();

        assert_eq!(decoded.rotation, (10.0, 20.0, 30.0));
        assert_eq!(decoded.position, (100.0, 64.0, 200.0));
        assert!((decoded.motion.0 - 0.1).abs() < 0.001);
        assert!(decoded.has_flag(PlayerAuthInputData::Jumping));
        assert!(decoded.has_flag(PlayerAuthInputData::Sprinting));
    }

    #[test]
    fn test_roundtrip_v419() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.tick = 12345;
        packet.delta = (1.0, 2.0, 3.0);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.tick, 12345);
        assert_eq!(decoded.delta, (1.0, 2.0, 3.0));
    }

    #[test]
    fn test_roundtrip_v527() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.input_interaction_model = InputInteractionModel::Crosshair;

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 527).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 527).unwrap();

        assert_eq!(decoded.input_interaction_model, InputInteractionModel::Crosshair);
    }

    #[test]
    fn test_roundtrip_v575() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.analog_move_vector = (0.5, -0.5);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 575).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 575).unwrap();

        assert!((decoded.analog_move_vector.0 - 0.5).abs() < 0.001);
        assert!((decoded.analog_move_vector.1 - (-0.5)).abs() < 0.001);
    }

    #[test]
    fn test_roundtrip_v748() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.interact_rotation = (45.0, 90.0);
        packet.camera_orientation = (1.0, 2.0, 3.0);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 748).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 748).unwrap();

        assert_eq!(decoded.interact_rotation, (45.0, 90.0));
        assert_eq!(decoded.camera_orientation, (1.0, 2.0, 3.0));
    }

    #[test]
    fn test_roundtrip_v766() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.raw_move_vector = (0.25, 0.75);
        packet.set_flag(PlayerAuthInputData::JumpPressedRaw);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 766).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 766).unwrap();

        assert!((decoded.raw_move_vector.0 - 0.25).abs() < 0.001);
        assert!(decoded.has_flag(PlayerAuthInputData::JumpPressedRaw));
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(PlayerAuthInputPacket::PACKET_ID, 144);
        assert_eq!(PlayerAuthInputPacket::packet_id(), 144);
    }

    #[test]
    fn test_roundtrip_v944_client_cooldown_state() {
        // v944 (PlayerAuthInputSerializer_v944) appends a single clientCooldownState
        // byte after the item use transaction's existing v712+ fields.
        let mut packet = PlayerAuthInputPacket::new();
        packet.set_flag(PlayerAuthInputData::PerformItemInteraction);
        packet.item_use_transaction = Some(ItemUseTransaction {
            action_type: 2,
            block_position: (12, -64, -9),
            client_cooldown_state: 7,
            ..Default::default()
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 944).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 944).unwrap();

        let txn = decoded.item_use_transaction.expect("item_use_transaction");
        assert_eq!(txn.action_type, 2);
        assert_eq!(txn.block_position, (12, -64, -9));
        assert_eq!(txn.client_cooldown_state, 7);
    }

    #[test]
    fn test_roundtrip_pre_v944_no_client_cooldown_state_on_wire() {
        // Regression guard: v766 (just below the v944 boundary) must not read/write
        // the extra byte at all - the transaction only has the v712+ fields.
        let mut packet = PlayerAuthInputPacket::new();
        packet.set_flag(PlayerAuthInputData::PerformItemInteraction);
        packet.item_use_transaction = Some(ItemUseTransaction {
            action_type: 1,
            client_cooldown_state: 9, // must be ignored on the wire below v944
            ..Default::default()
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 766).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 766).unwrap();

        let txn = decoded.item_use_transaction.expect("item_use_transaction");
        assert_eq!(txn.action_type, 1);
        assert_eq!(txn.client_cooldown_state, 0, "no cooldown byte on the wire below v944");
    }

    /// A standing player as `PlayerAuthInputSerializer_v2168` writes it, byte by byte.
    fn v2168_bytes(version: i32) -> BytesMut {
        let two = version < 2193;
        let mut buf = BytesMut::new();
        for value in [10.0f32, 20.0, 1.5, 65.62, -2.5, 0.0, 1.0, 30.0] {
            buf.put_f32_le(value);
        }
        if two {
            buf.put_u8(1);
        }
        // three flags as zigzag VarInts: Up (10), VerticalCollision (50), SneakCurrentRaw (64)
        buf.extend_from_slice(&[3, 20, 100, 128, 1]);
        buf.extend_from_slice(&[1, 0]); // mouse, normal
        buf.put_u8(2); // crosshair, zigzag
        buf.put_f32_le(5.0);
        buf.put_f32_le(6.0);
        buf.extend_from_slice(&[0xAC, 0x02]); // tick 300
        for value in [0.0f32, -0.0784, 0.0] {
            buf.put_f32_le(value);
        }
        for _ in 0..5 {
            if two {
                buf.put_u8(1);
            }
            buf.put_u8(0);
        }
        for value in [0.0f32, 1.0, 0.1, 0.2, 0.3, 0.0, 1.0] {
            buf.put_f32_le(value);
        }
        buf
    }

    #[test]
    fn test_v2168_and_v2193_exact_bytes() {
        for version in [2168, 2169, 2193, 2225, 2259] {
            let bytes = v2168_bytes(version);
            let mut read_buf = bytes.clone().freeze();
            let packet = PlayerAuthInputPacket::deserialize(&mut read_buf, version).unwrap();
            assert!(read_buf.is_empty(), "v{version} leaves {} bytes", read_buf.len());
            assert_eq!(packet.rotation, (10.0, 20.0, 30.0));
            assert_eq!(packet.position, (1.5, 65.62, -2.5));
            assert_eq!(packet.tick, 300);
            assert_eq!(packet.input_interaction_model, InputInteractionModel::Crosshair);
            assert_eq!(packet.input_data.len(), 3);
            assert!(packet.has_flag(PlayerAuthInputData::Up));
            assert!(packet.has_flag(PlayerAuthInputData::VerticalCollision));
            assert!(packet.has_flag(PlayerAuthInputData::SneakCurrentRaw));
            assert_eq!(packet.raw_move_vector, (0.0, 1.0));

            let mut written = BytesMut::new();
            packet.serialize(&mut written, version).unwrap();
            assert_eq!(written, bytes, "v{version}");
        }
    }

    #[test]
    fn test_v2168_all_optional_parts() {
        for version in [2168, 2193] {
            let mut packet = PlayerAuthInputPacket::new();
            packet.set_flag(PlayerAuthInputData::PerformItemInteraction);
            packet.set_flag(PlayerAuthInputData::PerformItemStackRequest);
            packet.set_flag(PlayerAuthInputData::PerformBlockActions);
            packet.set_flag(PlayerAuthInputData::InClientPredictedInVehicle);
            packet.item_use_transaction = Some(ItemUseTransaction {
                legacy_request_id: -4,
                legacy_slots: vec![LegacySetItemSlotData { container_id: 28, slots: vec![3, 4] }],
                action_type: 1,
                trigger_type: ItemUseTriggerType::PlayerInput,
                block_position: (12, -61, -9),
                block_face: 255,
                hotbar_slot: 3,
                item_in_hand: ItemData { runtime_id: 7, count: 2, using_net_id: true, net_id: 11, ..Default::default() },
                block_runtime_id: 900,
                client_interact_prediction: PredictedResult::Success,
                client_cooldown_state: 7,
                hand: 1,
                ..Default::default()
            });
            packet.item_stack_request = Some(ItemStackRequest::new(-3, Vec::new()));
            // Unlike older versions, every action carries its position and face.
            packet.player_actions.push(PlayerBlockActionData {
                action: PlayerActionType::StopBreak,
                block_position: (10, 20, -30),
                face: 1,
            });
            packet.vehicle_rotation = (1.0, 2.0);
            packet.predicted_vehicle = -99;
            packet.raw_move_vector = (0.25, 0.75);

            let mut buf = BytesMut::new();
            packet.serialize(&mut buf, version).unwrap();
            let mut read_buf = buf.freeze();
            let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, version).unwrap();

            assert!(read_buf.is_empty());
            let transaction = decoded.item_use_transaction.expect("item_use_transaction");
            assert_eq!(transaction.legacy_slots[0].slots, vec![3, 4]);
            assert_eq!(transaction.block_position, (12, -61, -9));
            assert_eq!(transaction.block_face, 255);
            assert_eq!(transaction.item_in_hand.net_id, 11);
            assert_eq!(transaction.block_runtime_id, 900);
            assert_eq!(transaction.client_cooldown_state, 7);
            assert_eq!(transaction.hand, if version >= 2193 { 1 } else { 0 });
            assert_eq!(decoded.item_stack_request.expect("item_stack_request").request_id, -3);
            assert_eq!(decoded.player_actions[0].action, PlayerActionType::StopBreak);
            assert_eq!(decoded.player_actions[0].block_position, (10, 20, -30));
            assert_eq!(decoded.vehicle_rotation, (1.0, 2.0));
            assert_eq!(decoded.predicted_vehicle, -99);
            assert_eq!(decoded.raw_move_vector, (0.25, 0.75));
        }
    }

    #[test]
    fn test_v2168_refuses_unknown_flags() {
        let mut bytes = v2168_bytes(2168);
        bytes[34] = 130; // zigzag of 65
        bytes[35] = 1;
        assert!(PlayerAuthInputPacket::deserialize(&mut bytes.freeze(), 2168).is_err());
    }

    #[test]
    fn test_block_actions_v428() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.set_flag(PlayerAuthInputData::PerformBlockActions);
        packet.player_actions.push(PlayerBlockActionData {
            action: PlayerActionType::StartBreak,
            block_position: (10, 20, 30),
            face: 1,
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 428).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 428).unwrap();

        assert!(decoded.has_flag(PlayerAuthInputData::PerformBlockActions));
        assert_eq!(decoded.player_actions.len(), 1);
        assert_eq!(decoded.player_actions[0].block_position, (10, 20, 30));
        assert_eq!(decoded.player_actions[0].face, 1);
    }
}
