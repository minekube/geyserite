#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct ActorRuntimeID(pub u64);

impl From<u64> for ActorRuntimeID {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl From<ActorRuntimeID> for u64 {
    fn from(value: ActorRuntimeID) -> u64 {
        value.0
    }
}
