#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum GeneratorType {
    Legacy = 0,
    #[default]
    Overworld = 1,
    Flat = 2,
    Nether = 3,
    End = 4,
    Void = 5,
}

impl From<i32> for GeneratorType {
    fn from(value: i32) -> Self {
        match value {
            0 => Self::Legacy,
            1 => Self::Overworld,
            2 => Self::Flat,
            3 => Self::Nether,
            4 => Self::End,
            5 => Self::Void,
            _ => Self::Overworld,
        }
    }
}

impl From<GeneratorType> for i32 {
    fn from(value: GeneratorType) -> i32 {
        value as i32
    }
}
