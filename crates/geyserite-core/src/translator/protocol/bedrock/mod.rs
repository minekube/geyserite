//! Bedrock → Java packet translators
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock
//!
//! These translators convert packets sent by the Bedrock client
//! into equivalent Java Edition packets to send to the Java server.
//!
//! Total: ~37 translators to port

pub mod text;

pub use text::BedrockTextTranslator;

// TODO: Port remaining Bedrock translators
// mod animate;
// mod block;
// mod entity;
// mod player;
// mod world;
