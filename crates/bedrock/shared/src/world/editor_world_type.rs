#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum EditorWorldType {
    #[default]
    NotEditor = 0,
    Project = 1,
    TestLevel = 2,
}

impl From<i32> for EditorWorldType {
    fn from(value: i32) -> Self {
        match value {
            0 => Self::NotEditor,
            1 => Self::Project,
            2 => Self::TestLevel,
            _ => Self::NotEditor,
        }
    }
}

impl From<EditorWorldType> for i32 {
    fn from(value: EditorWorldType) -> i32 {
        value as i32
    }
}
