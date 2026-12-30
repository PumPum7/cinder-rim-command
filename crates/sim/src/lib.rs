//! Deterministic battle simulation. No engine, clock, thread or file access here.
pub mod ai;
pub mod api;
pub mod battle;
mod combat;
pub mod data;
mod decisions;
mod descent;
mod field;
mod highwater;
mod kinds;
mod movement;
pub mod rng;
pub mod rules;
pub mod situations;
pub mod types;

pub use api::*;
pub use battle::Battle;
pub use highwater::{GUNSHIP_DURATION, GUNSHIP_IMPACTS, GUNSHIP_RADIUS};
pub use situations::*;
pub use types::*;
