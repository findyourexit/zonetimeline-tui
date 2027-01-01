//! World map data: where land, time zones and places are, and where the sun is.
//!
//! - [`zone_grid`]: the time zone of every piece of land.
//! - [`zone_coords`]: a representative point for each time zone (generated).
//! - [`locations`]: where to draw a place.
//! - [`solar`]: daylight, sunrise and sunset.
//! - [`viewport`]: the part of the world on screen.
//! - [`glide`]: how it moves to another place.

pub mod glide;
pub mod locations;
pub mod solar;
pub mod viewport;
pub mod zone_coords;
pub mod zone_grid;
