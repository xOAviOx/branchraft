//! Provider integration. Only reviewed synthetic executables are admitted.
pub mod fixture;
mod profile;
pub use profile::{Compatibility, Detected, Profile, Provider};
mod stream;
pub use stream::Decoder;
mod claude;
mod codex;
