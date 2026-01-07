#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum Gamemode {
    #[default]
    Survival = 0,
    Creative = 1,
    Adventure = 2,
    SurvivalSpectator = 3,
    CreativeSpectator = 4,
    Default = 5,
    Spectator = 6,
}

impl From<i32> for Gamemode {
    fn from(value: i32) -> Self {
        match value {
            0 => Self::Survival,
            1 => Self::Creative,
            2 => Self::Adventure,
            3 => Self::SurvivalSpectator,
            4 => Self::CreativeSpectator,
            5 => Self::Default,
            6 => Self::Spectator,
            _ => Self::Survival,
        }
    }
}

impl From<Gamemode> for i32 {
    fn from(value: Gamemode) -> i32 {
        value as i32
    }
}
