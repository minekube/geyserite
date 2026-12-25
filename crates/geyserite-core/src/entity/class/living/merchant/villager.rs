//! Ported from: org/geysermc/geyser/entity/type/living/merchant/VillagerEntity.java

use bedrock_protocol_rs::packet::MoveEntityAbsolutePacket;
use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::{Cx, EntityClass, Field, Rotation};
use super::AbstractMerchantEntity;
use crate::entity::metadata::VillagerData;
use crate::entity::{EntityFlag, Vec3f};
use crate::level::block::java_block::BlockClass;
use crate::level::block::BlockState;
use crate::level::physics::Direction;

/// What Bedrock numbers the professions, by their Java id
const PROFESSIONS: [i32; 15] = [
    NO_PROFESSION,
    8,  // armorer
    11, // butcher
    6,  // cartographer
    7,  // cleric
    1,  // farmer
    2,  // fisherman
    4,  // fletcher
    12, // leatherworker
    5,  // librarian
    13, // mason
    NITWIT,
    3,  // shepherd
    10, // toolsmith
    9,  // weaponsmith
];
const NO_PROFESSION: i32 = 0;
const NITWIT: i32 = 14;

/// What Bedrock numbers the clothes of a biome, by their Java id
const REGIONS: [i32; 7] = [
    1, // desert
    2, // jungle
    0, // plains
    3, // savanna
    4, // snow
    5, // swamp
    6, // taiga
];

#[derive(Default)]
pub struct VillagerEntity {
    parent: AbstractMerchantEntity,
    bed_position: Field<Option<(i32, i32, i32)>>,
    can_trade_with: Field<bool>,
}

impl EntityClass for VillagerEntity {
    inherit!();

    fn set_bed_position(&self, cx: Cx, position: Option<(i32, i32, i32)>) {
        self.parent.set_bed_position(cx, position);
        self.bed_position.set(position);
    }

    fn move_relative_raw(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        let bed = self.bed_position.get().filter(|_| cx.flag(EntityFlag::Sleeping));
        let Some((x, y, z)) = bed else {
            self.parent.move_relative_raw(cx, delta, rotation, on_ground);
            return;
        };
        let bed = BlockState::from_java_id(cx.session.chunk_cache().read().get_block_at(x, y, z));
        let facing = bed.facing().filter(|_| bed.block().is_some_and(|block| block.class() == BlockClass::BedBlock));
        // Bedrock villagers don't turn to their bed by themselves
        let (bed_rotation, offset_x, offset_z) = match facing {
            Some(Direction::North) => (0.0, 0.0, 0.5),
            Some(Direction::East) => (90.0, -0.5, 0.0),
            Some(Direction::South) => (180.0, 0.0, -0.5),
            Some(Direction::West) => (270.0, 0.5, 0.0),
            _ => (0.0, 0.0, 0.0),
        };
        cx.class().set_yaw(cx, rotation.yaw);
        cx.class().set_pitch(cx, rotation.pitch);
        cx.class().set_head_yaw(cx, rotation.head_yaw);
        cx.base().set_on_ground(on_ground);
        cx.base().set_position(cx.base().position().add(delta));
        if cx.base().is_valid() {
            let position = cx.entity.bedrock_position().add(Vec3f::new(offset_x, 0.0, offset_z));
            cx.session.send_packet(&MoveEntityAbsolutePacket {
                runtime_entity_id: cx.entity.geyser_id(),
                position: position.into(),
                rotation: Vec3f::new(0.0, 0.0, bed_rotation).into(),
                on_ground,
                teleported: false,
                force_move: false,
                force_completion: false,
            });
        }
    }
}

impl VillagerEntity {
    pub fn set_villager_data(&self, cx: Cx, data: VillagerData) {
        let profession = show_villager_data(cx, data);
        self.can_trade_with.set(![NO_PROFESSION, NITWIT].contains(&profession));
    }

    pub fn can_trade_with(&self) -> bool {
        self.can_trade_with.get()
    }
}

/// Returns the profession on Bedrock.
pub fn show_villager_data(cx: Cx, data: VillagerData) -> i32 {
    let bedrock_id =
        |ids: &[i32], id: i32| usize::try_from(id).ok().and_then(|id| ids.get(id)).copied().unwrap_or(0);
    let profession = bedrock_id(&PROFESSIONS, data.profession);
    cx.put_int(entity_data_id::VARIANT, profession);
    cx.put_int(entity_data_id::MARK_VARIANT, bedrock_id(&REGIONS, data.region));
    // Bedrock counts the tiers from zero
    cx.put_int(entity_data_id::TRADE_TIER, data.level - 1);
    profession
}
