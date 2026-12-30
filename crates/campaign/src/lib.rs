//! Deterministic campaign rules: galaxy map, fleets, supply, officers. No engine here.
//! See docs/campaign.md for the turn flow.
mod battles;
mod orbit;
mod compact;
mod homefront;
mod campaign;
pub mod content;
mod council;
mod debates;
mod dilemmas;
mod industry;
mod intelligence;
mod people;
mod planner;
pub mod rules;
mod save;
mod stories;
#[cfg(test)]
mod tests;
mod theatre;
mod turn;
mod types;
mod worlds;

pub use campaign::Campaign;
pub use orbit::*;
pub use compact::*;
pub use homefront::*;
pub use council::*;
pub use industry::*;
pub use intelligence::*;
pub use save::LoadError;
pub use sim::{Choice, Mark, Situation};
pub use stories::*;
pub use types::*;
