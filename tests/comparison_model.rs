mod support;

use jiff::Timestamp;
use jiff::civil::time;
use jiff::tz::Offset;
use zonetimeline_tui::core::model::{ComparisonModel, SessionConfig, SortMode};
use zonetimeline_tui::core::place::Place;
use zonetimeline_tui::core::timezones::{ZoneHandle, format_utc_offset, parse_zone};

/// Build at the session's pinned time, or the fixture's fixed "now".
fn build(session: SessionConfig) -> anyhow::Result<ComparisonModel> {
    let now = support::fixed_now();
    let instant = session.pinned_start(now).unwrap_or(now);
    ComparisonModel::build(session, instant)
}

fn utc(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn parse_zone_rejects_non_ascii_input_without_panicking() {
    for input in ["Łódź", "東京都", "éé", "UTC+1é", "UTC+é1", "GMT–4"] {
        assert!(parse_zone(input).is_err(), "{input:?} should be rejected");
    }
}

#[test]
fn parse_zone_accepts_local_utc_offsets_and_iana_names() {
    assert!(parse_zone("local").is_ok());
    assert!(parse_zone("UTC").is_ok());
    assert!(parse_zone("GMT").is_ok());
    assert!(parse_zone("UTC+2").is_ok());
    assert!(parse_zone("GMT-3").is_ok());
    assert!(parse_zone("Europe/London").is_ok());
}

#[test]
fn classified_windows_sort_ideal_first_then_feasible() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let windows = model.classified_windows();

    // Verify Ideal windows come before Feasible windows
    let mut seen_feasible = false;
    for w in windows {
        if w.tier == WindowTier::Feasible {
            seen_feasible = true;
        }
        if w.tier == WindowTier::Ideal && seen_feasible {
            panic!("Ideal window found after Feasible window");
        }
    }
}

#[test]
fn sort_mode_next_cycles_through_all_modes() {
    let mut mode = SortMode::UtcOffsetAsc;
    mode = mode.next();
    assert_eq!(mode, SortMode::UtcOffsetDesc);
    mode = mode.next();
    assert_eq!(mode, SortMode::LabelAsc);
    mode = mode.next();
    assert_eq!(mode, SortMode::LabelDesc);
    mode = mode.next();
    assert_eq!(mode, SortMode::Manual);
    mode = mode.next();
    assert_eq!(mode, SortMode::UtcOffsetAsc);
}

#[test]
fn sort_mode_label_returns_short_display_strings() {
    assert_eq!(SortMode::UtcOffsetAsc.label(), "UTC+");
    assert_eq!(SortMode::UtcOffsetDesc.label(), "UTC-");
    assert_eq!(SortMode::LabelAsc.label(), "A-Z");
    assert_eq!(SortMode::LabelDesc.label(), "Z-A");
    assert_eq!(SortMode::Manual.label(), "Manual");
}

#[test]
fn sort_mode_default_is_utc_offset_asc() {
    assert_eq!(SortMode::default(), SortMode::UtcOffsetAsc);
}

#[test]
fn utc_offset_seconds_returns_zero_for_utc() {
    let handle = ZoneHandle::Fixed(Offset::UTC);
    let now = "2026-04-01T12:00:00Z".parse().unwrap();
    assert_eq!(handle.utc_offset_seconds(now), 0);
}

#[test]
fn utc_offset_seconds_returns_correct_value_for_fixed_offset() {
    let handle = ZoneHandle::Fixed(Offset::from_seconds(5 * 3600 + 30 * 60).unwrap());
    let now = "2026-04-01T12:00:00Z".parse().unwrap();
    assert_eq!(handle.utc_offset_seconds(now), 5 * 3600 + 30 * 60);
}

#[test]
fn utc_offset_seconds_resolves_dst_for_named_timezone() {
    let handle = parse_zone("America/New_York").unwrap();
    // April 1 2026 — EDT is active (UTC-4)
    let summer = "2026-04-01T12:00:00Z".parse().unwrap();
    assert_eq!(handle.utc_offset_seconds(summer), -4 * 3600);

    // January 15 2026 — EST is active (UTC-5)
    let winter = "2026-01-15T12:00:00Z".parse().unwrap();
    assert_eq!(handle.utc_offset_seconds(winter), -5 * 3600);
}

#[test]
fn display_label_for_local_resolves_iana_name_with_suffix() {
    let label = ZoneHandle::display_label("local");
    // Should NOT be the literal string "local"
    assert_ne!(label, "local");
    // Should end with "(Local)"
    assert!(
        label.ends_with("(Local)"),
        "expected label to end with '(Local)', got: {label}"
    );
    // Should contain a slash (IANA names like "Australia/Sydney")
    // OR be a valid timezone name — at minimum, not "local"
    assert!(label.len() > 10, "label too short: {label}");
}

#[test]
fn format_utc_offset_positive() {
    assert_eq!(format_utc_offset(36000), "+10:00");
}

#[test]
fn format_utc_offset_negative() {
    assert_eq!(format_utc_offset(-14400), "-04:00");
}

#[test]
fn format_utc_offset_zero() {
    assert_eq!(format_utc_offset(0), "+00:00");
}

#[test]
fn format_utc_offset_half_hour() {
    assert_eq!(format_utc_offset(19800), "+05:30");
}

use zonetimeline_tui::core::model::{MinuteClass, WindowTier};

#[test]
fn minute_class_variants_are_distinct() {
    assert_ne!(MinuteClass::Ideal, MinuteClass::Feasible);
    assert_ne!(MinuteClass::Feasible, MinuteClass::Partial(2));
    assert_ne!(MinuteClass::Partial(2), MinuteClass::None);
    assert_eq!(MinuteClass::Partial(3), MinuteClass::Partial(3));
}

#[test]
fn window_tier_variants_are_distinct() {
    assert_ne!(WindowTier::Ideal, WindowTier::Feasible);
    assert_ne!(WindowTier::Feasible, WindowTier::LeastBad);
}

#[test]
fn bitmap_all_ideal_when_zones_share_same_window() {
    let mut seed = support::fixture_session();
    seed.places = support::places(&["Europe/London"]);
    seed.nhours = Some(2);
    seed.anchor_time = Some(time(14, 0, 0, 0));
    support::set_hours(&mut seed, "Europe/London", "14:00-16:00");

    let model = build(seed).unwrap();
    let windows = model.classified_windows();

    assert!(windows.iter().any(|w| w.tier == WindowTier::Ideal));
    assert!(!windows.iter().any(|w| w.tier == WindowTier::LeastBad));
}

#[test]
fn bitmap_single_zone_has_ideal_and_feasible() {
    let mut seed = support::fixture_session();
    seed.places = support::places(&["Europe/London"]);
    seed.nhours = Some(6);
    seed.anchor_time = Some(time(14, 0, 0, 0));
    support::set_hours(&mut seed, "Europe/London", "14:00-16:00");
    seed.shoulder_hours = 1;

    let model = build(seed).unwrap();
    let windows = model.classified_windows();

    let has_ideal = windows.iter().any(|w| w.tier == WindowTier::Ideal);
    let has_feasible = windows.iter().any(|w| w.tier == WindowTier::Feasible);
    assert!(has_ideal, "single zone should have Ideal windows");
    assert!(
        has_feasible,
        "single zone with shoulder should have Feasible windows"
    );
    assert!(!windows.iter().any(|w| w.tier == WindowTier::LeastBad));
}

#[test]
fn bitmap_no_overlap_produces_least_bad() {
    let mut seed = support::fixture_session();
    seed.places = support::places(&["Europe/London", "America/New_York"]);
    seed.nhours = Some(6);
    seed.anchor_time = Some(time(12, 0, 0, 0));
    // At 12:00 UTC: London is BST (UTC+1) = 13:00 local, NY is EDT (UTC-4) = 08:00 local
    // Timeline spans 09:00-15:00 UTC
    // London 13:00-14:00 local = 12:00-13:00 UTC (in range, only London active)
    // NY 08:00-09:00 local = 12:00-13:00 UTC... but wait, that overlaps with London!
    // Use non-overlapping windows instead:
    // London 15:00-16:00 local = 14:00-15:00 UTC (in range)
    // NY 05:00-06:00 local = 09:00-10:00 UTC (in range)
    // These don't overlap at all in UTC, so we get Partial (1 zone each) but never 2 zones
    support::set_hours(&mut seed, "Europe/London", "15:00-16:00");
    support::set_hours(&mut seed, "America/New_York", "05:00-06:00");
    seed.shoulder_hours = 0;

    let model = build(seed).unwrap();
    let windows = model.classified_windows();

    assert!(!windows.iter().any(|w| w.tier == WindowTier::Ideal));
    assert!(!windows.iter().any(|w| w.tier == WindowTier::Feasible));
    assert!(windows.iter().any(|w| w.tier == WindowTier::LeastBad));
}

#[test]
fn bitmap_shoulder_creates_feasible_between_zones() {
    let mut seed = support::fixture_session();
    seed.places = support::places(&["Europe/London", "America/New_York"]);
    seed.nhours = Some(24);
    seed.anchor_time = Some(time(12, 0, 0, 0));
    // Default 09:00-17:00 windows with 1hr shoulder
    seed.shoulder_hours = 1;

    let model = build(seed).unwrap();
    let windows = model.classified_windows();

    let has_ideal = windows.iter().any(|w| w.tier == WindowTier::Ideal);
    let has_feasible = windows.iter().any(|w| w.tier == WindowTier::Feasible);
    assert!(has_ideal, "should have ideal overlap");
    assert!(has_feasible, "shoulder should create feasible extensions");
}

#[test]
fn bitmap_feasible_segments_exclude_ideal_minutes() {
    let mut seed = support::fixture_session();
    seed.places = support::places(&["Europe/London", "America/New_York"]);
    seed.nhours = Some(24);
    seed.anchor_time = Some(time(12, 0, 0, 0));
    seed.shoulder_hours = 1;

    let model = build(seed).unwrap();
    let windows = model.classified_windows();

    // Check that no Feasible window overlaps any Ideal window
    let ideal_windows: Vec<_> = windows
        .iter()
        .filter(|w| w.tier == WindowTier::Ideal)
        .collect();
    let feasible_windows: Vec<_> = windows
        .iter()
        .filter(|w| w.tier == WindowTier::Feasible)
        .collect();

    for f in &feasible_windows {
        for i in &ideal_windows {
            let overlaps = f.start_utc < i.end_utc && f.end_utc > i.start_utc;
            assert!(
                !overlaps,
                "Feasible {:?}-{:?} overlaps Ideal {:?}-{:?}",
                f.start_utc, f.end_utc, i.start_utc, i.end_utc
            );
        }
    }
}

#[test]
fn bitmap_empty_zones_produces_no_windows() {
    let mut seed = support::fixture_session();
    seed.places = support::places(&["UTC"]);
    seed.nhours = Some(2);
    support::set_hours(&mut seed, "UTC", "22:00-23:00");

    let model = build(seed).unwrap();
    let windows = model.classified_windows();

    assert!(
        windows.is_empty(),
        "no windows when zone's window is entirely outside visible range"
    );
}

#[test]
fn places_may_share_a_zone_but_exact_duplicates_are_dropped() {
    let mut session = support::session_with(&[
        "America/Los_Angeles",
        "America/Los_Angeles",
        "America/Los_Angeles",
    ]);
    session.places[1].name = Some("San Francisco".to_string());

    let model = build(session).unwrap();

    let labels: Vec<_> = model.zones.iter().map(|z| z.label.as_str()).collect();
    assert_eq!(labels, ["Los Angeles", "San Francisco"]);
    assert_eq!(model.session().places.len(), 2);
}

#[test]
fn default_range_is_the_home_day() {
    let mut session = support::fixture_session();
    session.home = Some(Place::new("Asia/Kolkata"));
    let model = build(session).unwrap();
    // 1 April in India starts at 18:30 UTC on 31 March.
    assert_eq!(model.start_utc, utc("2026-03-31T18:30:00Z"));
    assert_eq!(model.total_minutes, 24 * 60);
}

#[test]
fn home_day_is_shorter_or_longer_when_the_clocks_change() {
    for (home, instant, start, hours) in [
        // Northern hemisphere: spring forward, fall back.
        (
            "Europe/London",
            "2027-03-28T12:00:00Z",
            "2027-03-28T00:00:00Z",
            23,
        ),
        (
            "Europe/London",
            "2027-10-31T12:00:00Z",
            "2027-10-30T23:00:00Z",
            25,
        ),
        // Southern hemisphere, the other way round.
        (
            "Australia/Sydney",
            "2027-04-04T02:00:00Z",
            "2027-04-03T13:00:00Z",
            25,
        ),
        (
            "Australia/Sydney",
            "2027-10-03T02:00:00Z",
            "2027-10-02T14:00:00Z",
            23,
        ),
        // Midnight itself is skipped in Chile, so the day starts at 01:00.
        (
            "America/Santiago",
            "2026-09-06T12:00:00Z",
            "2026-09-06T04:00:00Z",
            23,
        ),
    ] {
        let mut session = support::fixture_session();
        session.home = Some(Place::new(home));
        let model = ComparisonModel::build(session, utc(instant)).unwrap();
        assert_eq!(model.start_utc, utc(start), "{home} {instant}");
        assert_eq!(model.total_minutes, hours * 60, "{home} {instant}");
    }
}

#[test]
fn an_explicit_span_is_centred_on_the_hour() {
    let mut session = support::fixture_session();
    session.nhours = Some(5);
    let model = build(session).unwrap(); // 12:30
    assert_eq!(model.start_utc, utc("2026-04-01T10:00:00Z"));
    assert_eq!(model.total_minutes, 5 * 60);
}

#[test]
fn windows_are_minute_precise_and_clipped_to_the_visible_range() {
    let mut session = support::session_with(&["UTC"]);
    session.nhours = Some(2); // 11:00-13:00
    session.shoulder_hours = 0;
    support::set_hours(&mut session, "UTC", "12:10-15:00");
    let model = build(session.clone()).unwrap();
    let window = &model.classified_windows()[0];
    assert_eq!(window.start_utc, utc("2026-04-01T12:10:00Z"));
    assert_eq!(window.end_utc, utc("2026-04-01T13:00:00Z"));

    support::set_hours(&mut session, "UTC", "22:00-23:00");
    assert!(build(session).unwrap().classified_windows().is_empty());
}

#[test]
fn nobody_is_available_at_the_weekend_unless_they_work_it() {
    let saturday = utc("2026-04-04T12:00:00Z");
    let mut session = support::fixture_session();
    let model = ComparisonModel::build(session.clone(), saturday).unwrap();
    assert!(model.classified_windows().is_empty());

    session.default_days = "daily".parse().unwrap();
    let model = ComparisonModel::build(session, saturday).unwrap();
    assert_eq!(model.classified_windows()[0].tier, WindowTier::Ideal);
}

#[test]
fn pinned_start_uses_todays_utc_date() {
    let mut session = support::fixture_session();
    session.anchor_time = Some(time(8, 15, 0, 0));
    assert_eq!(
        session.pinned_start(support::fixed_now()),
        Some(utc("2026-04-01T08:15:00Z"))
    );
}

#[test]
fn the_widest_range_fits_at_the_last_supported_date() {
    let session = SessionConfig {
        nhours: Some(u16::MAX),
        ..Default::default()
    };
    assert!(ComparisonModel::build(session.clone(), utc("8999-12-31T23:59:59Z")).is_ok());
    assert!(ComparisonModel::build(session, utc("9000-01-01T00:00:00Z")).is_err());
}

/// Start, tier and reach of the nearest best window from `at`.
fn nearest(
    session: &SessionConfig,
    at: &str,
    forward: bool,
) -> Option<(Timestamp, WindowTier, usize)> {
    let model = ComparisonModel::build(session.clone(), utc(at)).unwrap();
    let window = model.nearest_best(forward)?;
    assert!(window.end_utc > window.start_utc);
    Some((window.start_utc, window.tier, window.zones_in_window))
}

#[test]
fn the_nearest_best_window_is_of_the_best_kind_around() {
    // Ideal from 13:00 to 16:00, with feasible hours either side to pass over.
    let session = support::fixture_session();
    let ideal = |start| Some((utc(start), WindowTier::Ideal, 2));
    let from = "2026-04-01T11:30:00Z";
    assert_eq!(nearest(&session, from, true), ideal("2026-04-01T13:00:00Z"));
    assert_eq!(
        nearest(&session, from, false),
        ideal("2026-03-31T13:00:00Z")
    );
    // From a start, on to the next one and back to the last.
    let from = "2026-04-01T13:00:00Z";
    assert_eq!(nearest(&session, from, true), ideal("2026-04-02T13:00:00Z"));
    assert_eq!(
        nearest(&session, from, false),
        ideal("2026-03-31T13:00:00Z")
    );
}

#[test]
fn a_fallback_is_used_only_when_nothing_suits_everyone() {
    let session = support::session_with(&["Europe/London", "Europe/Berlin", "Pacific/Auckland"]);
    let from = "2026-04-04T12:00:00Z"; // Saturday
    let (start, tier, reach) = nearest(&session, from, true).unwrap();
    assert_eq!((tier, reach), (WindowTier::LeastBad, 2));
    assert_eq!(
        start,
        utc("2026-04-06T07:00:00Z"),
        "London and Berlin, Monday"
    );

    let mut never = support::fixture_session();
    never.default_days = "none".parse().unwrap();
    assert_eq!(nearest(&never, from, true), None);
    never.default_days = "daily".parse().unwrap();
    never.default_window = "00:00-00:00".parse().unwrap();
    assert_eq!(nearest(&never, from, true), None, "always on, so no start");
}

#[test]
fn fallback_lists_every_highest_reach_run_longest_first() {
    let session = support::session_with(&["Europe/London", "America/New_York", "Asia/Tokyo"]);
    let model = ComparisonModel::build(session, utc("2026-01-15T06:00:00Z")).unwrap();
    let windows = model.classified_windows();

    let summary: Vec<_> = windows
        .iter()
        .map(|w| (w.tier, w.zones_in_window, w.start_utc, w.end_utc))
        .collect();
    assert_eq!(
        summary,
        [
            (
                WindowTier::LeastBad,
                2,
                utc("2026-01-15T13:00:00Z"),
                utc("2026-01-15T18:00:00Z"),
            ),
            (
                WindowTier::LeastBad,
                2,
                utc("2026-01-15T08:00:00Z"),
                utc("2026-01-15T09:00:00Z"),
            ),
        ]
    );

    let nearest = model.nearest_best(true).unwrap();
    assert!(
        windows.contains(&nearest),
        "nearest fallback {nearest:?} should be listed in {windows:?}"
    );
}

#[test]
fn gap_changes_are_found_in_both_hemispheres() {
    let gap = |a: &str, b: &str, at: &str| {
        let zone = |name| parse_zone(name).unwrap();
        zone(a).next_gap_change(&zone(b), utc(at))
    };
    let january = "2027-01-15T00:00:00Z";
    let hours = |h: i32| h * 3600;
    // New York changes two weeks before London, and Sydney a week after.
    assert_eq!(
        gap("America/New_York", "Europe/London", january),
        Some((utc("2027-03-14T07:00:00Z"), hours(-4)))
    );
    assert_eq!(
        gap("Australia/Sydney", "Europe/London", january),
        Some((utc("2027-03-28T01:00:00Z"), hours(10)))
    );
    assert_eq!(
        gap("Australia/Sydney", "Asia/Tokyo", january),
        Some((utc("2027-04-03T16:00:00Z"), hours(1)))
    );
    // These change together, or not at all.
    assert_eq!(gap("Europe/Berlin", "Europe/London", january), None);
    assert_eq!(gap("Asia/Tokyo", "UTC", january), None);
}
