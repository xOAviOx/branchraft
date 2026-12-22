//! Values used in storage, transport and scheduling. No I/O or provider logic.
mod lifecycle;
mod scope;
pub use scope::Scope;
mod values;

pub use lifecycle::*;
pub use values::*;
