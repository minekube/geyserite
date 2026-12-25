//! The buttons that touch players see while they look at an entity
//!
//! Ported from: org/geysermc/geyser/util/InteractiveTag.java

macro_rules! interactive_tags {
    ($($tag:ident => $value:literal,)*) => {
        /// What a click on the entity would do. The names are the ones of Bedrock.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub enum InteractiveTag {
            #[default]
            None,
            $($tag,)*
        }

        impl InteractiveTag {
            /// The translation key that Bedrock shows on the button
            pub fn value(&self) -> &'static str {
                match self {
                    Self::None => "",
                    $(Self::$tag => concat!("action.interact.", $value),)*
                }
            }
        }
    };
}

interactive_tags! {
    Read => "read",
    Write => "write",
    Saddle => "saddle",
    Scrape => "scrape",
    RideStrider => "ride.strider",
    EquipNautilusArmor => "equipnautilusarmor",
    EquipWolfArmor => "equipwolfarmor",
    Shear => "shear",
    EquipHarness => "equipharness",
    Feed => "feed",
    RideBoat => "ride.boat",
    WaxOff => "wax_off",
    RepairWolfArmor => "repairwolfarmor",
    ArmorStandEquip => "armorstand.equip",
    RideBoatTouch => "ride.boat.touch",
    RemoveCarpet => "removecarpet",
    Sit => "sit",
    Trade => "trade",
    Use => "use",
    Name => "name",
    RideStriderTouch => "ride.strider.touch",
    WakeVillager => "wakevillager",
    RemoveHarness => "removeharness",
    Give => "give",
    GiveSulfurCube => "give_sulfur_cube",
    Edit => "edit",
    WaxOn => "wax_on",
    MountTouch => "mount.touch",
    Repair => "repair",
    Brush => "brush",
    EquipHorseArmor => "equiphorsearmor",
    ExitRaft => "exit.raft",
    Unleash => "unleash",
    Moostew => "moostew",
    Allay => "allay",
    Retrieve => "retrieve",
    Milk => "milk",
    Boost => "boost",
    DropItem => "drop_item",
    Fishing => "fishing",
    AttachChest => "attachchest",
    Barter => "barter",
    ExitBoat => "exit.boat",
    EquipCarpet => "equipcarpet",
    Cut => "cut",
    RideHorseTouch => "ride.horse.touch",
    Dye => "dye",
    Creeper => "creeper",
    RemoveHorseArmor => "removehorsearmor",
    TakePicture => "takepicture",
    RemoveNautilusArmor => "removenautilusarmor",
    Mount => "mount",
    ArmorStandPose => "armorstand.pose",
    RideMinecartTouch => "ride.minecart.touch",
    CreateMap => "createMap",
    OpenContainer => "opencontainer",
    Cure => "cure",
    Stand => "stand",
    RemoveWolfArmor => "removewolfarmor",
    Mooshear => "mooshear",
    RideHorse => "ride.horse",
    Leash => "leash",
    SpawnEggBaby => "spawn_egg_baby",
    RideMinecart => "ride.minecart",
    RemoveSaddle => "removesaddle",
    RideCushion => "ride.cushion",
    Talk => "talk",
    Tame => "tame",
    TakeSulfurCube => "take_sulfur_cube",
}

impl InteractiveTag {
    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_translation_keys() {
        assert_eq!(InteractiveTag::None.value(), "");
        assert_eq!(InteractiveTag::Feed.value(), "action.interact.feed");
        assert_eq!(InteractiveTag::CreateMap.value(), "action.interact.createMap");
        assert_eq!(InteractiveTag::RideCushion.value(), "action.interact.ride.cushion");
    }
}
