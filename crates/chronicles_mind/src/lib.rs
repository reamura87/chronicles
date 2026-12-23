//! # chronicles_mind
//!
//! Deterministic NPC souls for The Chronicles. Engine independent, free of
//! networking and Bevy. Every NPC has temperament, values, needs, feelings,
//! a family and its lore, work and money, faith and culture, bonds with
//! everyone they know, a memory with provenance, and a conscience that
//! deliberates before acting on a grievance.
//!
//! Dialogue is judged here, deterministically. An optional voice (see the
//! `chronicles_voice` crate) may phrase replies and propose readings of the
//! player's words, but only this crate changes state.
pub mod act;
pub mod body;
pub mod bond;
pub mod conscience;
pub mod culture;
pub mod deed;
pub mod dialogue;
pub mod era;
pub mod family;
pub mod favour;
pub mod lang;
mod life;
pub mod memory;
pub mod nature;
pub mod person;
pub mod personality;
pub mod politics;
pub mod rand;
pub mod rules;
pub mod society;
pub mod soul;
pub mod wits;
pub mod work;

pub use society::{DayReport, Event, Society, Witnesses};
