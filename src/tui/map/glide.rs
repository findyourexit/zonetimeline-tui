//! Easing the map over to a new place.

use jiff::Timestamp;

use super::locations::wrap_lon;

/// How hard the map is pulled to where it should be: most of the way in half a
/// second, and there in about one.
const PULL: f64 = 7.0;
/// Close enough to have arrived, in degrees and degrees per second.
const ARRIVED: (f64, f64) = (0.05, 0.5);

/// A map on its way somewhere, pulled as if by a spring that never overshoots.
///
/// It keeps its speed when the goal changes, so going quickly through a list of
/// places is one movement and not a series of starts and stops.
#[derive(Debug, Clone, Copy)]
pub struct Glide {
    /// Latitude and longitude in the middle of the map.
    pub at: (f64, f64),
    speed: (f64, f64),
    /// When it was last moved. `None` until its first frame.
    moved: Option<Timestamp>,
}

impl Glide {
    pub fn from(at: (f64, f64)) -> Self {
        Self {
            at,
            speed: (0.0, 0.0),
            moved: None,
        }
    }

    /// Move towards `goal`, the short way round. Returns whether it has arrived.
    pub fn advance(&mut self, now: Timestamp, goal: (f64, f64)) -> bool {
        let moved = self.moved.replace(now).unwrap_or(now);
        let seconds = now.duration_since(moved).as_secs_f64().max(0.0);
        let (up, up_speed) = pull(self.at.0 - goal.0, self.speed.0, seconds);
        let (across, across_speed) = pull(wrap_lon(self.at.1 - goal.1), self.speed.1, seconds);
        self.at = (goal.0 + up, wrap_lon(goal.1 + across));
        self.speed = (up_speed, across_speed);
        up.hypot(across) < ARRIVED.0 && up_speed.hypot(across_speed) < ARRIVED.1
    }
}

/// Distance left and speed of a critically damped spring after some time.
fn pull(distance: f64, speed: f64, seconds: f64) -> (f64, f64) {
    let push = speed + PULL * distance;
    let fade = (-PULL * seconds).exp();
    (
        (distance + push * seconds) * fade,
        (speed - PULL * push * seconds) * fade,
    )
}
