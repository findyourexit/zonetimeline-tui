//! Rendering tests for the main screen.
//!
//! Snapshots lock what is drawn and where, in monochrome so they don't depend on
//! the environment. What colours mean is asserted directly.

mod support;

use std::collections::BTreeSet;

use jiff::civil::time;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::Color;
use zonetimeline_tui::core::model::{BarColor, LandColor, ViewMode};
use zonetimeline_tui::core::place::Place;
use zonetimeline_tui::tui::palette::{Capability, Palette, Role, rgb};
use zonetimeline_tui::tui::state::AppState;
use zonetimeline_tui::tui::view::render_to_buffer_with_palette;

const CAPABILITIES: [Capability; 3] = [
    Capability::Truecolor,
    Capability::Ansi16,
    Capability::Monochrome,
];
const VIEWS: [ViewMode; 3] = [ViewMode::Both, ViewMode::Map, ViewMode::Table];

/// Six places around the world at 12:00 UTC on Wednesday 1 April 2026.
fn world_state() -> AppState {
    let mut session = support::session_with(&[
        "America/Los_Angeles",
        "America/New_York",
        "Europe/London",
        "Europe/Berlin",
        "Asia/Kolkata",
        "Australia/Sydney",
    ]);
    session.anchor_time = Some(time(12, 0, 0, 0));
    support::state_at(session, support::fixed_now())
}

fn draw(state: &AppState, w: u16, h: u16, capability: Capability) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buffer = Buffer::empty(area);
    render_to_buffer_with_palette(&mut buffer, area, state, &Palette::new(capability));
    buffer
}

fn rows(buffer: &Buffer) -> Vec<String> {
    buffer
        .content
        .chunks(buffer.area.width.into())
        .map(|row| row.iter().map(Cell::symbol).collect())
        .collect()
}

fn text(state: &AppState, w: u16, h: u16) -> String {
    rows(&draw(state, w, h, Capability::Monochrome)).join("\n")
}

fn is_land(cell: &Cell) -> bool {
    ("\u{2801}"..="\u{28ff}").contains(&cell.symbol())
}

/// Colours of the land on a map-only screen.
fn land_colors(state: &AppState) -> BTreeSet<String> {
    let mut state = state.clone();
    state.view = ViewMode::Map;
    draw(&state, 120, 30, Capability::Ansi16)
        .content
        .iter()
        .filter(|cell| is_land(cell))
        .map(|cell| cell.fg.to_string())
        .collect()
}

#[test]
fn main_screen_snapshot() {
    insta::assert_snapshot!(text(&world_state(), 120, 40));
}

#[test]
fn standard_terminal_snapshot() {
    insta::assert_snapshot!(text(&world_state(), 80, 24));
}

#[test]
fn compact_snapshot() {
    insta::assert_snapshot!(text(&world_state(), 60, 16));
}

#[test]
fn every_size_view_and_palette_renders() {
    let mut crowded = world_state();
    for zone in [
        "Asia/Tokyo",
        "Asia/Dubai",
        "UTC",
        "Pacific/Apia",
        "UTC+5:45",
    ] {
        crowded.add_place(Place::new(zone)).unwrap();
    }
    let alone = support::state_at(support::session_with(&["UTC"]), support::fixed_now());
    for mut state in [crowded, alone] {
        for view in VIEWS {
            state.view = view;
            for w in [1, 24, 41, 75, 76, 200] {
                for h in [1, 4, 5, 6, 8, 10, 13, 17, 24, 60] {
                    for capability in CAPABILITIES {
                        draw(&state, w, h, capability);
                    }
                }
            }
        }
    }
}

#[test]
fn each_view_shows_its_own_parts() {
    let mut state = world_state();
    let mut parts = |view| {
        state.view = view;
        let buffer = draw(&state, 120, 40, Capability::Monochrome);
        let has_map = buffer.content[120..].iter().filter(|c| is_land(c)).count() > 300;
        (has_map, rows(&buffer).join("").contains("vs home"))
    };
    assert_eq!(parts(ViewMode::Both), (true, true));
    assert_eq!(parts(ViewMode::Map), (true, false));
    assert_eq!(parts(ViewMode::Table), (false, true));
}

#[test]
fn the_selected_place_stays_in_view_at_every_size() {
    let zones = [
        "Europe/London",
        "America/New_York",
        "Asia/Tokyo",
        "Australia/Sydney",
        "Europe/Berlin",
        "America/Chicago",
        "Asia/Kolkata",
        "Africa/Cairo",
        "America/Denver",
        "Asia/Singapore",
        "America/Sao_Paulo",
        "Pacific/Auckland",
    ];
    let mut state = support::state_at(support::session_with(&zones), support::fixed_now());
    for row in 0..zones.len() {
        state.selected_zone = row;
        for (w, h) in [(120, 40), (80, 24), (60, 16), (40, 8), (24, 4)] {
            let screen = text(&state, w, h);
            let line = screen.lines().skip(1).find(|line| line.contains('▸'));
            let name = &state.selected_place().unwrap().label;
            let start: String = name.chars().take(6).collect();
            assert!(
                line.is_some_and(|l| l.contains(&start)),
                "{name} at {w}x{h}"
            );
        }
    }
}

#[test]
fn messages_show_in_every_view_and_size() {
    let mut state = world_state();
    state.status = Some("already on the list".to_string());
    for view in VIEWS {
        state.view = view;
        for (w, h) in [(120, 40), (80, 24), (60, 16), (40, 5)] {
            assert!(
                text(&state, w, h).contains("already on the list"),
                "{w}x{h}"
            );
        }
    }
}

#[test]
fn a_different_day_is_marked() {
    let mut state = world_state(); // 23:00 in Sydney
    assert!(text(&state, 120, 40).contains("Wed 23:00"));
    state.shift_hours(2);
    assert!(text(&state, 120, 40).contains("Thu 01:00"));
    assert!(text(&state, 60, 16).contains("01:00 +1"));
}

#[test]
fn live_and_pinned_times_are_marked() {
    let mut state = support::state_at(support::fixture_session(), support::fixed_now());
    let live = text(&state, 120, 40);
    assert!(live.contains("● Live") && live.contains('▼') && !live.contains('◆'));
    state.shift_hours(2);
    let pinned = text(&state, 120, 40);
    assert!(pinned.contains("◆ Pinned +2h") && pinned.contains('▼'));
}

#[test]
fn the_details_line_describes_the_selected_place() {
    let mut state = world_state();
    state.selected_zone = state
        .display_order
        .iter()
        .position(|&index| state.model.zones[index].label == "London")
        .unwrap();
    let screen = text(&state, 160, 40);
    let details = screen.lines().nth(38).unwrap();
    for fact in [
        "▸ London · core until 17:00",
        "+1h from home",
        "clocks -1h Sun 25 Oct 2026",
        "Europe/London",
    ] {
        assert!(details.contains(fact), "{fact:?} in {details:?}");
    }
}

#[test]
fn a_coming_change_in_the_gap_to_home_is_announced() {
    let mut session = support::session_with(&["America/New_York"]);
    session.home = Some(Place::new("Europe/London"));
    // New York changes its clocks two weeks before London.
    let now = "2027-03-01T12:00:00Z".parse().unwrap();
    let screen = text(&support::state_at(session, now), 160, 40);
    assert!(
        screen.contains("-5h from home, -4h from 14 Mar"),
        "{screen}"
    );
}

#[test]
fn bars_take_the_colour_of_their_place_or_of_its_hours() {
    let mut state = world_state();
    let backgrounds = |state: &AppState| -> BTreeSet<String> {
        draw(state, 120, 40, Capability::Truecolor)
            .content
            .iter()
            .map(|cell| cell.bg.to_string())
            .collect()
    };
    let palette = Palette::new(Capability::Truecolor);
    let status = palette.style(Role::Core).bg.unwrap().to_string();
    let london = state.session.places[2].color.unwrap();
    let city = rgb(palette.theme().city(london)).to_string();

    let drawn = backgrounds(&state);
    assert!(drawn.contains(&city) && !drawn.contains(&status));
    state.session.bar_color = BarColor::Status;
    let drawn = backgrounds(&state);
    assert!(drawn.contains(&status) && !drawn.contains(&city));
}

#[test]
fn land_is_coloured_only_where_the_time_matches() {
    let zones = ["Europe/London", "Asia/Tokyo"];
    let state = support::state_at(support::session_with(&zones), support::fixed_now());
    // Two places, and neutral.
    assert_eq!(land_colors(&state).len(), 3);
}

#[test]
fn closest_land_colouring_leaves_nothing_neutral() {
    let mut state = support::state_at(
        support::session_with(&["Europe/London", "Asia/Tokyo"]),
        support::fixed_now(),
    );
    state.view = ViewMode::Map;
    // In daylight, neutral land is this exact colour's share of the background.
    let count = |state: &AppState| {
        draw(state, 120, 30, Capability::Truecolor)
            .content
            .iter()
            .filter(|cell| is_land(cell))
            .filter(|cell| {
                let Color::Rgb(r, g, b) = cell.fg else {
                    return false;
                };
                // Neutral is nearly grey; both places are not.
                r.max(g).max(b) - r.min(g).min(b) < 31
            })
            .count()
    };
    let neutral = count(&state);
    state.session.land_color = LandColor::Closest;
    assert!(count(&state) * 2 < neutral);
}

#[test]
fn the_map_is_darker_at_night() {
    let mut state = world_state();
    state.view = ViewMode::Map;
    let palette = Palette::new(Capability::Truecolor);
    let buffer = draw(&state, 120, 30, Capability::Truecolor);
    for shade in [palette.theme().day, palette.theme().night] {
        assert!(buffer.content.iter().any(|cell| cell.bg == rgb(shade)));
    }
}

#[test]
fn map_labels_never_run_together() {
    // Close neighbours, which cannot all be labelled.
    let zones = [
        "Europe/London",
        "Europe/Paris",
        "Europe/Brussels",
        "Europe/Amsterdam",
        "Europe/Berlin",
        "Europe/Zurich",
    ];
    let mut state = support::state_at(support::session_with(&zones), support::fixed_now());
    state.view = ViewMode::Map;
    let screen = text(&state, 120, 30);
    let map: Vec<&str> = screen.lines().skip(1).take(26).collect();
    let dots: usize = map
        .iter()
        .map(|line| line.matches(['●', '◉']).count())
        .sum();
    assert!(dots >= 3, "nearby places may share a cell, got {dots}");
    for line in map {
        for word in line
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| w.len() > 1)
        {
            let known = zones.iter().any(|zone| zone.ends_with(word));
            assert!(known, "garbled label {word:?} in {line:?}");
        }
    }
}

#[test]
fn places_without_a_location_get_a_hollow_dot() {
    let mut state = support::state_at(
        support::session_with(&["Europe/London", "UTC+5:30"]),
        support::fixed_now(),
    );
    state.view = ViewMode::Map;
    state.selected_zone = 0;
    assert!(text(&state, 120, 30).contains('○'));
}

#[test]
fn long_names_are_cut_with_an_ellipsis() {
    let mut session = support::fixture_session();
    session.places[0].name = Some("Client A/B support desk (London)".to_string());
    session.places[1].name = Some("東京オフィスの同僚たち".to_string());
    let screen = text(&support::state_at(session, support::fixed_now()), 120, 36);
    assert!(screen.contains("Client A/B suppor…"), "{screen}");
    assert!(screen.contains('…'));
}

#[test]
fn monochrome_uses_no_colour() {
    let mut states = vec![];
    for view in VIEWS {
        let mut state = world_state();
        state.view = view;
        states.push(state);
    }
    let mut help = world_state();
    help.show_help = true;
    let mut add = world_state();
    add.open_add_zone();
    let mut edit = world_state();
    edit.open_edit_window();
    let mut goto = world_state();
    goto.open_goto();
    states.extend([help, add, edit, goto]);

    for state in &states {
        for (w, h) in [(120, 40), (60, 16)] {
            for cell in &draw(state, w, h, Capability::Monochrome).content {
                let colors = (cell.fg, cell.bg);
                assert_eq!(colors, (Color::Reset, Color::Reset), "{:?}", cell.symbol());
            }
        }
    }
}

#[test]
fn help_lists_every_key_even_in_a_short_window() {
    let mut state = world_state();
    state.show_help = true;
    for (w, h) in [(120, 40), (80, 24), (60, 18)] {
        let screen = text(&state, w, h);
        for entry in ["Earlier / later", "Set or clear home", "Quit"] {
            assert!(screen.contains(entry), "{entry:?} at {w}x{h}");
        }
    }
}
