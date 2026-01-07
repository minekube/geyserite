#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct ActorUniqueID(pub i64);

impl From<i64> for ActorUniqueID {
    fn from(value: i64) -> Self {
        Self(value)
    }
}

impl From<ActorUniqueID> for i64 {
    fn from(value: ActorUniqueID) -> i64 {
        value.0
    }
}
