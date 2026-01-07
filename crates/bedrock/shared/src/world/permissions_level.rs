#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum PermissionLevel {
    /// Any/Normal permission
    #[default]
    Default = 0,
    Operator = 1,
    Admin = 2,
    Host = 3,
    Owner = 4,
}

impl From<u32> for PermissionLevel {
    fn from(value: u32) -> Self {
        match value {
            0 => Self::Default,
            1 => Self::Operator,
            2 => Self::Admin,
            3 => Self::Host,
            4 => Self::Owner,
            _ => Self::Default,
        }
    }
}

impl From<PermissionLevel> for u32 {
    fn from(value: PermissionLevel) -> u32 {
        value as u32
    }
}
