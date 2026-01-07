#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum Difficulty {
    #[default]
    Peaceful = 0,
    Easy = 1,
    Normal = 2,
    Hard = 3,
}

impl From<i32> for Difficulty {
    fn from(value: i32) -> Self {
        match value {
            0 => Self::Peaceful,
            1 => Self::Easy,
            2 => Self::Normal,
            3 => Self::Hard,
            _ => Self::Peaceful,
        }
    }
}

impl From<Difficulty> for i32 {
    fn from(value: Difficulty) -> i32 {
        value as i32
    }
}
