//! Interactive tags for entity interactions
//!
//! Ported from: org/geysermc/geyser/util/InteractiveTag.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/InteractiveTag.java
//!
//! These tags are displayed to Bedrock clients when looking at an entity,
//! showing what interaction is available (e.g., "Feed", "Ride", "Trade").

/// Interactive tags displayed when looking at entities
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum InteractiveTag {
    /// No interaction available
    #[default]
    None,
    /// Ignite creeper with flint and steel
    IgniteCreeper,
    /// Edit (e.g., sign, book)
    Edit,
    /// Leave boat
    LeaveBoat,
    /// Feed animal
    Feed,
    /// Use fishing rod on entity
    Fish,
    /// Milk cow/mooshroom
    Milk,
    /// Shear mooshroom
    MooshroomShear,
    /// Get stew from mooshroom
    MooshroomMilkStew,
    /// Board boat
    BoardBoat,
    /// Ride minecart
    RideMinecart,
    /// Ride horse
    RideHorse,
    /// Ride strider
    RideStrider,
    /// Shear sheep
    Shear,
    /// Make wolf/cat sit
    Sit,
    /// Make wolf/cat stand
    Stand,
    /// Talk to villager
    Talk,
    /// Tame animal
    Tame,
    /// Dye collar
    Dye,
    /// Cure zombie villager
    Cure,
    /// Open container (chest boat, llama, etc.)
    OpenContainer,
    /// Create map (cartographer)
    CreateMap,
    /// Take picture (deprecated)
    TakePicture,
    /// Put saddle on horse
    Saddle,
    /// Remove saddle from pig
    RemoveSaddle,
    /// Mount entity
    Mount,
    /// Boost pig/strider with carrot on a stick
    Boost,
    /// Write in book
    Write,
    /// Attach lead
    Leash,
    /// Remove lead
    RemoveLeash,
    /// Name with name tag
    Name,
    /// Attach chest to donkey/llama
    AttachChest,
    /// Trade with villager
    Trade,
    /// Change armor stand pose
    PoseArmorStand,
    /// Equip armor stand
    EquipArmorStand,
    /// Read lectern
    Read,
    /// Wake villager
    WakeVillager,
    /// Barter with piglin
    Barter,
    /// Give item to allay
    GiveItemToAllay,
    /// Equip wolf armor
    EquipWolfArmor,
    /// Remove wolf armor
    RemoveWolfArmor,
    /// Repair wolf armor
    RepairWolfArmor,
    /// Equip harness (1.21+)
    EquipHarness,
    /// Remove harness (1.21+)
    RemoveHarness,
    /// Scrape copper
    Scrape,
    /// Wax copper
    WaxOn,
    /// Remove wax from copper
    WaxOff,
    /// Drop item
    DropItem,
    /// Equip nautilus armor (1.21.50+)
    EquipNautilusArmor,
    /// Remove nautilus armor (1.21.50+)
    RemoveNautilusArmor,
}

impl InteractiveTag {
    /// Get the Bedrock translation key for this tag
    pub fn value(&self) -> &'static str {
        match self {
            Self::None => "",
            Self::IgniteCreeper => "action.interact.creeper",
            Self::Edit => "action.interact.edit",
            Self::LeaveBoat => "action.interact.exit.boat",
            Self::Feed => "action.interact.feed",
            Self::Fish => "action.interact.fishing",
            Self::Milk => "action.interact.milk",
            Self::MooshroomShear => "action.interact.mooshear",
            Self::MooshroomMilkStew => "action.interact.moostew",
            Self::BoardBoat => "action.interact.ride.boat",
            Self::RideMinecart => "action.interact.ride.minecart",
            Self::RideHorse => "action.interact.ride.horse",
            Self::RideStrider => "action.interact.ride.strider",
            Self::Shear => "action.interact.shear",
            Self::Sit => "action.interact.sit",
            Self::Stand => "action.interact.stand",
            Self::Talk => "action.interact.talk",
            Self::Tame => "action.interact.tame",
            Self::Dye => "action.interact.dye",
            Self::Cure => "action.interact.cure",
            Self::OpenContainer => "action.interact.opencontainer",
            Self::CreateMap => "action.interact.createMap",
            Self::TakePicture => "action.interact.takepicture",
            Self::Saddle => "action.interact.saddle",
            Self::RemoveSaddle => "action.interact.removesaddle",
            Self::Mount => "action.interact.mount",
            Self::Boost => "action.interact.boost",
            Self::Write => "action.interact.write",
            Self::Leash => "action.interact.leash",
            Self::RemoveLeash => "action.interact.unleash",
            Self::Name => "action.interact.name",
            Self::AttachChest => "action.interact.attachchest",
            Self::Trade => "action.interact.trade",
            Self::PoseArmorStand => "action.interact.armorstand.pose",
            Self::EquipArmorStand => "action.interact.armorstand.equip",
            Self::Read => "action.interact.read",
            Self::WakeVillager => "action.interact.wakevillager",
            Self::Barter => "action.interact.barter",
            Self::GiveItemToAllay => "action.interact.allay",
            Self::EquipWolfArmor => "action.interact.equipwolfarmor",
            Self::RemoveWolfArmor => "action.interact.removewolfarmor",
            Self::RepairWolfArmor => "action.interact.repairwolfarmor",
            Self::EquipHarness => "action.interact.equipharness",
            Self::RemoveHarness => "action.interact.removeharness",
            Self::Scrape => "action.interact.scrape",
            Self::WaxOn => "action.interact.wax_on",
            Self::WaxOff => "action.interact.wax_off",
            Self::DropItem => "action.interact.drop_item",
            Self::EquipNautilusArmor => "action.interact.equipnautilusarmor",
            Self::RemoveNautilusArmor => "action.interact.removenautilusarmor",
        }
    }

    /// Check if this is no interaction
    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_interactive_tag_values() {
        assert_eq!(InteractiveTag::None.value(), "");
        assert_eq!(InteractiveTag::Feed.value(), "action.interact.feed");
        assert_eq!(InteractiveTag::Trade.value(), "action.interact.trade");
        assert_eq!(InteractiveTag::RemoveLeash.value(), "action.interact.unleash");
    }
}
