//! Rendering tests for the main screen.
//!
//! Snapshots lock what is drawn and where, in monochrome so they don't depend on
//! the environment. What colours mean is asserted directly.

mod support;

use std::collections::BTreeSet;

use jiff::civil::time;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use zonetimeline_tui::core::model::{
    BarColor, ClockFormat, LandColor, MapLabels, ThemeName, ViewMode,
};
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
    let mut twelve_hour = crowded.clone();
    twelve_hour.toggle_clock();
    twelve_hour.toggle_focus();
    twelve_hour.toggle_overlap_row();
    twelve_hour.toggle_map_labels();
    twelve_hour.open_help();
    twelve_hour.help_page = 7;
    for mut state in [crowded, alone, twelve_hour] {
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
    for (w, h) in [(120, 40), (80, 24), (60, 18), (60, 10)] {
        state.open_help();
        let mut screens = text(&state, w, h);
        for _ in 0..6 {
            state.help_page += 1;
            screens += &text(&state, w, h);
        }
        for entry in [
            "Earlier / later",
            "Set or clear home",
            "Night shading",
            "Quit",
        ] {
            assert!(screens.contains(entry), "{entry:?} at {w}x{h}");
        }
    }
}

#[test]
fn help_pages_wrap_round() {
    let mut state = world_state();
    state.open_help();
    let first = text(&state, 60, 18);
    assert!(first.contains("1/3"));
    state.help_page = 2;
    assert!(text(&state, 60, 18).contains("3/3"));
    state.help_page = 3;
    assert_eq!(text(&state, 60, 18), first);
}

#[test]
fn the_12_hour_clock_applies_everywhere() {
    let mut state = world_state(); // pinned to 12:00 UTC
    state.toggle_clock();
    let screen = text(&state, 120, 40);
    for time in [
        " 12:00pm UTC",
        "Wed  5:00am",
        "Wed 11:00pm",
        "3:00pm–4:00pm",
        " 3p",
    ] {
        assert!(screen.contains(time), "{time:?} in\n{screen}");
    }
    assert!(!screen.contains("23:00") && !screen.contains("15:00"));

    state.shift_hours(2); // past midnight in Sydney
    assert!(text(&state, 60, 16).contains(" 1:00am +1"));

    state.open_edit_window();
    let editor = text(&state, 120, 40);
    assert!(editor.contains("Window: 9:00am — 5:00pm"), "{editor}");
    state.cancel_modal();
    state.open_add_zone();
    "Tokyo".chars().for_each(|ch| state.push_modal_char(ch));
    assert!(text(&state, 120, 40).contains("9:30pm  UTC+9"));
}

#[test]
fn twelve_hour_labels_start_the_day_and_the_afternoon_at_12() {
    let hours = [0, 1, 11, 12, 13, 23].map(|hour| ClockFormat::H12.hour(hour));
    assert_eq!(hours, ["12a", "1a", "11a", "12p", "1p", "11p"]);
}

#[test]
fn map_labels_show_the_time_or_the_time_zone() {
    let mut state = support::state_at(
        support::session_with(&["America/New_York", "Asia/Dubai", "UTC+5:30", "UTC"]),
        support::fixed_now(),
    );
    state.view = ViewMode::Map;
    assert!(text(&state, 120, 30).contains("08:30"));
    state.session.map_labels = MapLabels::Zone;
    let screen = text(&state, 120, 30);
    for zone in ["EDT UTC-4", "UTC+4", "UTC+0"] {
        assert!(screen.contains(zone), "{zone:?} in\n{screen}");
    }
    // A place named after its offset doesn't say it twice.
    assert_eq!(screen.matches("UTC+5:30").count(), 1, "{screen}");
}

#[test]
fn night_shading_can_be_turned_down_and_off() {
    let mut state = world_state();
    state.view = ViewMode::Map;
    let darkest = |shade: u8, state: &mut AppState| {
        state.session.night_shade = shade;
        let buffer = draw(state, 120, 30, Capability::Truecolor);
        // Row 0 is the top bar; the last two lines are text.
        let map = &buffer.content[120..120 * 28];
        let blue = |cell: &Cell| match cell.bg {
            Color::Rgb(_, _, blue) => blue,
            other => panic!("unshaded map cell {other}"),
        };
        map.iter().map(blue).min().unwrap()
    };
    let levels = [100, 50, 0].map(|shade| darkest(shade, &mut state));
    assert!(levels.is_sorted() && levels[0] < levels[1], "{levels:?}");
    assert_eq!(levels[2], 0x33, "the same as by day");

    let dimmed = |state: &AppState| {
        draw(state, 120, 30, Capability::Ansi16)
            .content
            .iter()
            .any(|cell| is_land(cell) && cell.modifier.contains(Modifier::DIM))
    };
    assert!(!dimmed(&state));
    state.session.night_shade = 25;
    assert!(dimmed(&state), "any shading marks the night in 16 colours");
}

#[test]
fn hiding_the_overlap_row_gives_its_space_back() {
    let mut state = world_state();
    state.view = ViewMode::Table;
    for (w, h) in [(120, 40), (60, 16)] {
        state.session.overlap_row = true;
        let shown = text(&state, w, h);
        state.session.overlap_row = false;
        let hidden = text(&state, w, h);
        assert!(shown.contains("Overlap") && !hidden.contains("Overlap"));
        let best = |screen: &str| screen.lines().position(|line| line.contains(" Best "));
        assert_eq!(best(&hidden).unwrap() + 1, best(&shown).unwrap(), "{w}x{h}");
    }
}

#[test]
fn focus_leaves_only_the_selected_place_at_full_strength() {
    let mut state = world_state();
    let palette = Palette::new(Capability::Truecolor);
    let colors = |state: &AppState| -> BTreeSet<String> {
        draw(state, 120, 40, Capability::Truecolor)
            .content
            .iter()
            .flat_map(|cell| [cell.fg.to_string(), cell.bg.to_string()])
            .collect()
    };
    let full = |index: usize| {
        let color = state.session.places[index].color.unwrap();
        rgb(palette.theme().city(color)).to_string()
    };
    let all: Vec<_> = (0..6).map(full).collect();
    assert!(all.iter().all(|color| colors(&state).contains(color)));

    state.toggle_focus();
    for row in [0, 3] {
        state.selected_zone = row;
        let drawn = colors(&state);
        let strong: Vec<_> = (0..6).filter(|&i| drawn.contains(&all[i])).collect();
        assert_eq!(
            strong,
            [state.selected_index()],
            "focus follows the selection"
        );
    }
    state.toggle_focus();
    assert!(all.iter().all(|color| colors(&state).contains(color)));
}

#[test]
fn land_at_the_same_time_belongs_to_the_place_in_focus() {
    // Both on UTC+2 in April, so they share their land.
    let mut state = support::state_at(
        support::session_with(&["Europe/Berlin", "Europe/Madrid"]),
        support::fixed_now(),
    );
    assert_eq!(land_colors(&state).len(), 3);
    state.toggle_focus();
    assert_eq!(land_colors(&state).len(), 2, "one place, and neutral");
}

#[test]
fn focus_shows_without_24_bit_colour() {
    let mut state = world_state();
    for capability in [Capability::Ansi16, Capability::Monochrome] {
        let name = |state: &AppState, name: &str| {
            let buffer = draw(state, 120, 40, capability);
            let (y, line) = rows(&buffer)
                .into_iter()
                .enumerate()
                .skip(20)
                .find(|(_, line)| line.contains(name))
                .unwrap();
            let x = line[..line.find(name).unwrap()].chars().count();
            buffer[(x as u16, y as u16)]
                .modifier
                .contains(Modifier::DIM)
        };
        state.focus = false;
        assert!(!name(&state, "Sydney"));
        state.focus = true;
        assert!(name(&state, "Sydney") && !name(&state, "Los Angeles"));
    }
}

#[test]
fn a_chosen_theme_paints_every_cell() {
    let draw_in = |state: &AppState, (w, h), theme| {
        let area = Rect::new(0, 0, w, h);
        let mut buffer = Buffer::empty(area);
        let palette = Palette::themed(Capability::Truecolor, theme);
        render_to_buffer_with_palette(&mut buffer, area, state, &palette);
        buffer
    };
    let mut with_help = world_state();
    with_help.open_help();
    for theme in ThemeName::ALL {
        for state in [&world_state(), &with_help] {
            // The last is too small to show anything but a message.
            for size in [(120, 40), (60, 12), (10, 2)] {
                let buffer = draw_in(state, size, theme);
                let unpainted = buffer
                    .content
                    .iter()
                    .filter(|cell| cell.bg == Color::Reset || cell.fg == Color::Reset)
                    .count();
                let keeps_terminal_colours = theme == ThemeName::Midnight;
                assert_eq!(unpainted > 0, keeps_terminal_colours, "{theme:?} {size:?}");
            }
        }
    }
}

#[test]
fn themes_change_nothing_without_24_bit_colour() {
    let state = world_state();
    let area = Rect::new(0, 0, 100, 30);
    for capability in [Capability::Ansi16, Capability::Monochrome] {
        let expected = draw(&state, 100, 30, capability);
        for theme in ThemeName::ALL {
            let mut buffer = Buffer::empty(area);
            let palette = Palette::themed(capability, theme);
            render_to_buffer_with_palette(&mut buffer, area, &state, &palette);
            assert_eq!(buffer, expected, "{theme:?} in {capability:?}");
        }
    }
}

#[test]
fn help_starts_with_the_news_after_an_update() {
    let link = "https://tomlarcher.com/zonetimeline-tui/whats-new";
    for (w, h) in [(120, 40), (80, 24), (60, 10)] {
        let mut state = world_state();
        state.open_help();
        let usual = text(&state, w, h);
        assert_eq!(usual.contains(link), h == 40, "usually last, at {w}x{h}");

        state.updated = true;
        let screen = text(&state, w, h);
        let news = screen.find(link).expect("link is on the first page");
        assert!(news < screen.find("Earlier / later").unwrap());
    }
}
