//! How a body stands, breathes, walks and shows what it feels.
//!
//! Everything here is geometry in the figure's own space (see [`bone`]). The
//! game gives it time, where the ground is and what a person feels, and gets
//! back where each joint of the skin goes. Nothing here enters a save.
pub mod act;
pub mod actor;
pub mod ail;
pub mod aim;
pub mod bone;
pub mod breath;
pub mod bvh;
pub mod corpus;
pub mod down;
pub mod fall;
pub mod gait;
pub mod hand;
pub mod ik;
pub mod marks;
pub mod math;
pub mod neural;
pub mod pass;
pub mod person;
pub mod pose;
pub mod rig;
mod run;
pub mod seat;
pub mod skin;
pub mod skirt;
pub mod swivel;
pub mod sword;
pub mod together;
