//! The dialog tags of vanilla
//!
//! Ported from: org/geysermc/geyser/session/cache/tags/DialogTag.java

use std::sync::Arc;

use crate::registry::java::JavaRegistries;
use crate::session::dialog::Dialog;

tags! {
    DialogTag: Arc<Dialog>, DIALOG;
    PAUSE_SCREEN_ADDITIONS = "pause_screen_additions",
    QUICK_ACTIONS = "quick_actions",
}
