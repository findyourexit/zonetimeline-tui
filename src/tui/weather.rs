//! Keeping the weather up to date: what to ask for and when, and what came back.

use std::collections::HashMap;

use jiff::{SignedDuration, Timestamp};

use crate::core::weather::{Spot, Weather};
use crate::online::Failure;
use crate::tui::map::locations::{Placement, ZoneLocation};

/// How long a report is good for. The service has a new one every 15 minutes.
const FRESH: SignedDuration = SignedDuration::from_mins(15);
/// Age from which a report says how old it is, and at which it is no use any more.
const OLD: SignedDuration = SignedDuration::from_mins(45);
const EXPIRED: SignedDuration = SignedDuration::from_hours(3);
/// Least time between two requests.
const GAP: SignedDuration = SignedDuration::from_secs(10);
/// Wait after a first failure, doubling up to the longest: ordinarily, and when the
/// service is busy.
const RETRY_SECONDS: (i64, i64) = (30, 5 * 60);
const BUSY_SECONDS: (i64, i64) = (2 * 60, 30 * 60);

/// Where to ask about, for a place that is really somewhere.
pub fn spot(location: &ZoneLocation) -> Option<Spot> {
    (location.placement == Placement::Geographic).then(|| Spot::new(location.lat, location.lon))
}

/// The weather somewhere, and how long ago that was if it was a while ago.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Report {
    pub weather: Weather,
    pub age: Option<SignedDuration>,
}

/// The latest weather everywhere it was asked for.
#[derive(Debug, Clone, Default)]
pub struct Reports {
    latest: HashMap<Spot, (Weather, Timestamp)>,
    is_waiting: bool,
    not_before: Option<Timestamp>,
    failures: u32,
    /// Why the last request failed, until one succeeds.
    pub problem: Option<String>,
}

impl Reports {
    /// Which of `spots` to ask for now, if any. The caller has to send the request.
    pub fn wanted(
        &mut self,
        spots: impl Iterator<Item = Spot>,
        now: Timestamp,
    ) -> Option<Vec<Spot>> {
        if self.is_waiting || self.not_before.is_some_and(|time| now < time) {
            return None;
        }
        let mut wanted = Vec::new();
        for spot in spots {
            let is_fresh = self
                .latest
                .get(&spot)
                .is_some_and(|(_, at)| now.duration_since(*at) < FRESH);
            if !is_fresh && !wanted.contains(&spot) {
                wanted.push(spot);
            }
        }
        self.is_waiting = !wanted.is_empty();
        self.is_waiting.then_some(wanted)
    }

    /// Take the answer to a request.
    pub fn receive(
        &mut self,
        spots: &[Spot],
        answer: Result<Vec<Weather>, Failure>,
        now: Timestamp,
    ) {
        self.is_waiting = false;
        let wait = match answer {
            Ok(weather) => {
                let reports = weather.into_iter().map(|weather| (weather, now));
                self.latest.extend(spots.iter().copied().zip(reports));
                self.failures = 0;
                self.problem = None;
                GAP
            }
            // What is already known stays.
            Err(failure) => {
                let (first, longest) = if failure.is_busy {
                    BUSY_SECONDS
                } else {
                    RETRY_SECONDS
                };
                let wait = (first << self.failures.min(8)).min(longest);
                self.failures += 1;
                self.problem = Some(failure.reason);
                SignedDuration::from_secs(wait)
            }
        };
        self.not_before = Some(now + wait);
    }

    /// The weather at `spot`, unless that is not known.
    pub fn at(&self, spot: Spot, now: Timestamp) -> Option<Report> {
        let &(weather, at) = self.latest.get(&spot)?;
        let age = now.duration_since(at);
        (age < EXPIRED).then(|| Report {
            weather,
            age: (age >= OLD).then_some(age),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAR: Weather = Weather {
        celsius: 20.0,
        code: 0,
    };

    fn start() -> Timestamp {
        "2026-04-01T12:00:00Z".parse().unwrap()
    }

    fn after(seconds: i64) -> Timestamp {
        start() + SignedDuration::from_secs(seconds)
    }

    #[test]
    fn asks_once_then_again_when_out_of_date_or_for_somewhere_new() {
        let (a, b) = (Spot::new(1.0, 1.0), Spot::new(2.0, 2.0));
        let mut reports = Reports::default();
        let ask = |reports: &mut Reports, spots: &[Spot], seconds| {
            reports.wanted(spots.iter().copied(), after(seconds))
        };
        assert_eq!(ask(&mut reports, &[a, a], 0), Some(vec![a]));
        assert_eq!(ask(&mut reports, &[a, b], 1), None, "one at a time");
        reports.receive(&[a], Ok(vec![CLEAR]), after(2));
        assert_eq!(ask(&mut reports, &[a, b], 3), None, "not so soon");
        assert_eq!(ask(&mut reports, &[a, b], 12), Some(vec![b]));
        reports.receive(&[b], Ok(vec![CLEAR]), after(13));
        assert_eq!(ask(&mut reports, &[a, b], 800), None);
        assert_eq!(ask(&mut reports, &[a, b], 902), Some(vec![a]));
        assert_eq!(ask(&mut Reports::default(), &[], 0), None);
    }

    #[test]
    fn failures_back_off_and_keep_what_is_known() {
        let spot = Spot::new(1.0, 1.0);
        let waits = |is_busy| {
            let mut reports = Reports::default();
            reports.receive(&[spot], Ok(vec![CLEAR]), start());
            let mut waits = Vec::new();
            for _ in 0..40 {
                let failure = Failure {
                    is_busy,
                    ..Failure::new("no connection")
                };
                reports.receive(&[spot], Err(failure), start());
                let wait = reports.not_before.unwrap().duration_since(start());
                waits.push(wait.as_secs());
            }
            assert_eq!(reports.at(spot, after(60)).unwrap().weather, CLEAR);
            assert_eq!(reports.problem.as_deref(), Some("no connection"));
            reports.receive(&[spot], Ok(vec![CLEAR]), after(90));
            assert_eq!((reports.failures, reports.problem), (0, None));
            (waits[..6].to_vec(), waits[39])
        };
        assert_eq!(waits(false), (vec![30, 60, 120, 240, 300, 300], 300));
        assert_eq!(waits(true), (vec![120, 240, 480, 960, 1800, 1800], 1800));
    }

    #[test]
    fn old_reports_say_so_and_then_go() {
        let spot = Spot::new(1.0, 1.0);
        let mut reports = Reports::default();
        reports.receive(&[spot], Ok(vec![CLEAR]), start());
        let age = |minutes: i64| {
            reports
                .at(spot, after(minutes * 60))
                .map(|report| report.age)
        };
        // The screen's own clock only moves on each minute, so it can be behind.
        assert_eq!(age(-1), Some(None));
        assert_eq!(age(44), Some(None));
        assert_eq!(age(50), Some(Some(SignedDuration::from_mins(50))));
        assert_eq!(age(180), None);
    }
}
