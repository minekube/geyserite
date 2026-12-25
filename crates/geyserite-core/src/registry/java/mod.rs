//! The registries of Java, which give a number and a name to everything that the server can mean
//!
//! Some are the same on every server, like the blocks. The server sends the others.

mod built_in_java_registries;
mod java_registries;
mod java_registry;
mod java_registry_provider;
pub mod reader;

pub use built_in_java_registries::BuiltInJavaRegistries;
pub use java_registries::{JavaRegistries, NetworkedRegistries};
pub use java_registry::{JavaRegistry, Keys, RegistryUnit};
pub use java_registry_provider::{JavaRegistryKey, JavaRegistryProvider};
