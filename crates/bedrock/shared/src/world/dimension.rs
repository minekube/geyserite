#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum Dimension {
    #[default]
    Overworld = 0,
    Nether = 1,
    End = 2,
    Undefined = 3,
}

impl From<i32> for Dimension {
    fn from(value: i32) -> Self {
        match value {
            0 => Self::Overworld,
            1 => Self::Nether,
            2 => Self::End,
            _ => Self::Undefined,
        }
    }
}

impl From<Dimension> for i32 {
    fn from(value: Dimension) -> i32 {
        value as i32
    }
}
