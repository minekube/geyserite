//! A player of the player list, who often is nowhere near
//!
//! Ported from: org/geysermc/geyser/entity/type/player/PlayerEntity.java
//! Ported from: org/geysermc/geyser/entity/type/player/AvatarEntity.java
//!
//! Java has a whole entity for each of them from the start. Here the entity only comes once the
//! player is spawned, see `EntityCache::spawnable_player`. It keeps the listing then.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};

use uuid::Uuid;

use crate::skin::Textures;
use crate::util::interner::Interner;

/// Who is on the same server sees the same players
static PROFILES: LazyLock<Interner<Profile>> = LazyLock::new(Interner::default);

/// See [`Interner::clean`]
pub(crate) fn clean_shared() {
    PROFILES.clean();
}

#[derive(PartialEq, Eq, Hash)]
struct Profile {
    uuid: Uuid,
    username: Option<Box<str>>,
    /// `None` if the server gave none that could be used
    textures: Option<Arc<Textures>>,
}

pub struct PlayerListing {
    /// The entity has it too
    geyser_id: u64,
    profile: Arc<Profile>,
    listed: AtomicBool,
}

impl PlayerListing {
    pub fn new(geyser_id: u64, uuid: Uuid, username: Option<String>, textures: Option<Arc<Textures>>) -> Self {
        let profile = PROFILES.intern(Profile { uuid, username: username.map(Into::into), textures });
        Self { geyser_id, profile, listed: AtomicBool::new(false) }
    }

    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }

    pub fn uuid(&self) -> Uuid {
        self.profile.uuid
    }

    /// The UUID in the player list of the client
    pub fn tab_list_uuid(&self) -> Uuid {
        self.profile.uuid
    }

    pub fn username(&self) -> Option<&str> {
        self.profile.username.as_deref()
    }

    pub fn textures(&self) -> Option<Arc<Textures>> {
        self.profile.textures.clone()
    }

    /// Whether the player is in the player list of the client
    pub fn is_listed(&self) -> bool {
        self.listed.load(Ordering::Acquire)
    }

    pub fn set_listed(&self, listed: bool) {
        self.listed.store(listed, Ordering::Release);
    }
}
