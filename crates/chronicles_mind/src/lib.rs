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
mod anew;
pub mod army;
pub mod body;
pub mod bond;
pub mod childhood;
pub mod regard;
pub mod conscience;
pub mod courtesy;
pub mod crime;
pub mod culture;
pub mod deed;
pub mod dialogue;
pub mod era;
pub mod family;
pub mod favour;
pub mod foreign;
pub mod hire;
pub mod lang;
mod life;
pub use life::VillageDay;
pub mod lore;
pub mod memory;
pub mod mend;
pub mod nature;
pub mod outlaw;
pub mod person;
pub mod personality;
pub mod politics;
pub mod rand;
pub mod rules;
pub mod society;
pub mod soul;
pub mod standing;
pub mod tie;
pub mod wits;
pub mod work;

pub use society::{DayReport, Event, Society, Witnesses};
