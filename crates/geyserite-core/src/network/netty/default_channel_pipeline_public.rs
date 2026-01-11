//! Default channel pipeline public interface
//!
//! Ported from: org/geysermc/geyser/network/netty/DefaultChannelPipelinePublic.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/netty/DefaultChannelPipelinePublic.java

/// Default channel pipeline public interface
///
/// Used to expose package-private DefaultChannelPipeline methods
///
/// Ported from: org/geysermc/geyser/network/netty/DefaultChannelPipelinePublic.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/netty/DefaultChannelPipelinePublic.java
pub trait DefaultChannelPipelinePublic {
    fn call_handler_added_for_all_handlers(&self);
}
