mod abstract_horse;
mod camel;
mod chested_horse;
#[allow(clippy::module_inception)]
mod horse;
mod llama;
mod undead_horse;

pub use abstract_horse::AbstractHorseEntity;
pub use camel::{CamelEntity, CamelHuskEntity};
pub use chested_horse::ChestedHorseEntity;
pub use horse::HorseEntity;
pub use llama::{LlamaEntity, TraderLlamaEntity};
pub use undead_horse::{SkeletonHorseEntity, ZombieHorseEntity};
