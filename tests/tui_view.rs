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
    BarColor, ClockFormat, LandColor, MapLabels, ThemeName, ViewMode, WindowTier,
};
use zonetimeline_tui::core::place::Place;
use zonetimeline_tui::tui::palette::{Capability, Palette, Role, rgb};
use zonetimeline_tui::tui::state::AppState;
use zonetimeline_tui::tui::view::{Targets, render_to_buffer_with_palette};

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

fn render(state: &AppState, w: u16, h: u16, capability: Capability) -> (Buffer, Targets) {
    let area = Rect::new(0, 0, w, h);
    let mut buffer = Buffer::empty(area);
    let targets =
        render_to_buffer_with_palette(&mut buffer, area, state, &Palette::new(capability));
    (buffer, targets)
}

fn draw(state: &AppState, w: u16, h: u16, capability: Capability) -> Buffer {
    render(state, w, h, capability).0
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
        let (buffer, targets) = render(&state, 120, 40, Capability::Monochrome);
        let has_map = targets
            .map
            .is_some_and(|map| map.positions().filter(|&pos| is_land(&buffer[pos])).count() > 300);
        (has_map, rows(&buffer).join("").contains("From Home"))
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
            let (buffer, targets) = render(&state, w, h, Capability::Monochrome);
            let lines = rows(&buffer);
            let y = targets
                .rows
                .iter()
                .find_map(|&(y, index)| (index == row).then_some(y));
            let name = &state.selected_place().unwrap().label;
            let start: String = name.chars().take(6).collect();
            assert!(
                y.is_some_and(|y| {
                    let line = &lines[usize::from(y)];
                    line.contains('▸') && line.contains(&start)
                }),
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
    let (live_buf, live_targets) = render(&state, 120, 40, Capability::Monochrome);
    let live = rows(&live_buf);
    let live_top = &live[usize::from(live_targets.bars.y)];
    let live_bottom = &live[usize::from(live_targets.bars.bottom() - 1)];
    assert!(live[0].contains("● Now") && !live[0].contains('◆'));
    assert!(live_top.contains('▼') && !live_top.contains('◆'));
    assert!(live_bottom.contains('▲') && live_bottom.contains("· now"));

    state.shift_hours(2);
    let (pinned_buf, pinned_targets) = render(&state, 120, 40, Capability::Monochrome);
    let pinned = rows(&pinned_buf);
    let pinned_top = &pinned[usize::from(pinned_targets.bars.y)];
    let pinned_bottom = &pinned[usize::from(pinned_targets.bars.bottom() - 1)];
    assert!(pinned[0].contains("◆ +2h from now") && !pinned[0].contains("● Now"));
    assert!(pinned_top.contains('▼') && pinned_top.contains('◆'));
    assert!(pinned_bottom.contains('▲') && !pinned_bottom.contains("· now"));
}

#[test]
fn the_details_line_describes_the_selected_place() {
    let mut state = world_state();
    state.selected_zone = state
        .display_order
        .iter()
        .position(|&index| state.model.zones[index].label == "London")
        .unwrap();
    let (buffer, targets) = render(&state, 160, 40, Capability::Monochrome);
    let lines = rows(&buffer);
    let panel = &lines[usize::from(targets.bars.bottom())..39];
    assert!(panel[0].contains("▸ London"), "{:?}", panel[0]);
    let left_rows: Vec<&str> = panel
        .iter()
        .skip(1)
        .filter_map(|line| line.split('│').nth(1))
        .collect();
    for (label, value) in [
        ("Work", "core until 17:00"),
        ("Home", "+1h"),
        ("Clocks", "-1h on Sun 25 Oct 2026"),
        ("Zone", "BST · UTC+1 · Europe/London"),
    ] {
        let found = left_rows.iter().any(|row| {
            row.find(label)
                .zip(row.find(value))
                .is_some_and(|(l, v)| l < v)
        });
        assert!(found, "({label:?}, {value:?}) in {left_rows:?}");
    }
}

#[test]
fn a_coming_change_in_the_gap_to_home_is_announced() {
    let mut session = support::session_with(&["America/New_York"]);
    session.home = Some(Place::new("Europe/London"));
    // New York changes its clocks two weeks before London.
    let now = "2027-03-01T12:00:00Z".parse().unwrap();
    let screen = text(&support::state_at(session, now), 160, 40);
    assert!(screen.contains("-5h, -4h from 14 Mar"), "{screen}");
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
        let (buffer, targets) = render(state, 120, 30, Capability::Truecolor);
        let map = targets.map.unwrap();
        // Skip the softened top row and bottom two rows.
        let inner = Rect::new(map.x, map.y + 1, map.width, map.height.saturating_sub(3));
        let blue = |pos| match buffer[pos].bg {
            Color::Rgb(_, _, blue) => blue,
            other => panic!("unshaded map cell {other}"),
        };
        inner.positions().map(blue).min().unwrap()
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
    for (w, h, marker, expected_rows) in [
        (120, 40, "Best times to meet", 3u16),
        (60, 16, " Best ", 1u16),
    ] {
        state.session.overlap_row = true;
        let (shown_buf, shown_targets) = render(&state, w, h, Capability::Monochrome);
        let shown = rows(&shown_buf).join("\n");
        state.session.overlap_row = false;
        let (hidden_buf, hidden_targets) = render(&state, w, h, Capability::Monochrome);
        let hidden = rows(&hidden_buf).join("\n");
        assert!(shown.contains("Overlap") && !hidden.contains("Overlap"));
        assert_eq!(
            hidden_targets.bars.height + expected_rows,
            shown_targets.bars.height,
            "{w}x{h}"
        );
        let below = |screen: &str| screen.lines().position(|line| line.contains(marker));
        assert_eq!(
            below(&hidden).unwrap() + usize::from(expected_rows),
            below(&shown).unwrap(),
            "{w}x{h}"
        );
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
            let (buffer, targets) = render(state, 120, 40, capability);
            let lines = rows(&buffer);
            let (y, line) = targets
                .rows
                .iter()
                .map(|&(y, _)| (y, &lines[usize::from(y)]))
                .find(|(_, line)| line.contains(name))
                .unwrap();
            let x = line[..line.find(name).unwrap()].chars().count();
            buffer[(x as u16, y)].modifier.contains(Modifier::DIM)
        };
        state.focus = false;
        assert!(!name(&state, "Sydney"));
        state.focus = true;
        assert!(name(&state, "Sydney") && !name(&state, "Los Angeles"));
    }
}

#[test]
fn a_chosen_theme_paints_every_cell() {
    let draw_in = |state: &AppState, (w, h), capability, theme| {
        let area = Rect::new(0, 0, w, h);
        let mut buffer = Buffer::empty(area);
        let palette = Palette::themed(capability, theme);
        render_to_buffer_with_palette(&mut buffer, area, state, &palette);
        buffer
    };
    let mut with_help = world_state();
    with_help.open_help();
    for theme in ThemeName::ALL {
        for state in [&world_state(), &with_help] {
            // The last is too small to show anything but a message.
            for size in [(120, 40), (60, 12), (10, 2)] {
                for capability in CAPABILITIES {
                    let buffer = draw_in(state, size, capability, theme);
                    let unpainted = buffer
                        .content
                        .iter()
                        .filter(|cell| cell.bg == Color::Reset || cell.fg == Color::Reset)
                        .count();
                    assert_eq!(
                        unpainted == 0,
                        capability == Capability::Truecolor,
                        "{theme:?} {capability:?} {size:?}"
                    );
                }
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
fn popup_titles_stand_out_from_their_borders() {
    type Open = fn(&mut AppState);
    let popups: [(&str, Open); 8] = [
        ("Help", AppState::open_help),
        ("Clock changes", |state| state.show_clock_changes = true),
        ("Alerts", AppState::open_alerts),
        ("New alert", AppState::open_new_alert),
        ("Go to", AppState::open_goto),
        ("Follow a time", AppState::open_follow),
        ("Add Place", AppState::open_add_zone),
        ("Working hours: Los Angeles", AppState::open_edit_window),
    ];
    let area = Rect::new(0, 0, 120, 40);
    for (title, open) in popups {
        let mut state = world_state();
        open(&mut state);
        for theme in ThemeName::ALL {
            let palette = Palette::themed(Capability::Truecolor, theme);
            let mut buffer = Buffer::empty(area);
            render_to_buffer_with_palette(&mut buffer, area, &state, &palette);
            let framed = format!("┌ {title} ─");
            let (y, x) = rows(&buffer)
                .iter()
                .enumerate()
                .find_map(|(y, row)| {
                    let at = row.find(&framed)?;
                    Some((y as u16, row[..at].chars().count() as u16))
                })
                .unwrap_or_else(|| panic!("{title:?} is not on a border"));
            let border = buffer[(x, y)].fg;
            for offset in 0..title.len() as u16 {
                let cell = &buffer[(x + 2 + offset, y)];
                assert_ne!(cell.fg, border, "{title:?} in {theme:?}");
            }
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

#[test]
fn map_and_table_leave_no_blank_rows() {
    let state = world_state();
    for (w, h) in [(80, 60), (100, 70), (200, 60), (75, 90), (60, 50)] {
        let (buffer, targets) = render(&state, w, h, Capability::Monochrome);
        let lines = rows(&buffer);
        for y in 1..h - 1 {
            if targets
                .map
                .is_some_and(|map| y >= map.top() && y < map.bottom())
            {
                continue;
            }
            assert!(
                !lines[usize::from(y)].trim().is_empty(),
                "blank row {y} at {w}x{h}"
            );
        }
    }
}

#[test]
fn hour_labels_stay_whole_wherever_the_pinned_marker_is() {
    let mut state = world_state();
    state.session.step_minutes = 15;
    let mut expected_digits: Option<String> = None;
    for step in 0..96 {
        let (buffer, targets) = render(&state, 120, 40, Capability::Monochrome);
        let lines = rows(&buffer);
        let top = &lines[usize::from(targets.bars.y)];
        let hours = &lines[usize::from(targets.bars.y + 1)];
        let bottom = &lines[usize::from(targets.bars.bottom() - 1)];
        let digits: String = hours.chars().filter(char::is_ascii_digit).collect();
        assert!(!digits.is_empty(), "step {step}");
        match &expected_digits {
            Some(expected) => assert_eq!(&digits, expected, "step {step}: {hours:?}"),
            None => expected_digits = Some(digits),
        }
        assert!(top.contains('◆'), "step {step}: {top:?}");
        assert!(bottom.contains('▲'), "step {step}: {bottom:?}");
        state.step(1);
    }
}

#[test]
fn pinned_marker_is_coloured_by_meeting_window_tier() {
    let palette = Palette::new(Capability::Truecolor);
    let marker_fg = |state: &AppState| {
        let (buffer, targets) = render(state, 120, 40, Capability::Truecolor);
        let top = (targets.bars.x..targets.bars.right())
            .map(|x| &buffer[(x, targets.bars.y)])
            .find(|cell| cell.symbol() == "◆")
            .expect("pinned marker on top border");
        let bottom = (targets.bars.x..targets.bars.right())
            .map(|x| &buffer[(x, targets.bars.bottom() - 1)])
            .find(|cell| cell.symbol() == "▲")
            .expect("pinned marker on bottom border");
        assert_eq!(top.fg, bottom.fg);
        top.fg
    };

    let mut ideal = support::state_at(support::fixture_session(), support::fixed_now());
    let ideal_start = ideal
        .model
        .classified_windows()
        .iter()
        .find(|w| w.tier == WindowTier::Ideal)
        .expect("ideal window")
        .start_utc;
    ideal.go_to(ideal_start);
    assert_eq!(marker_fg(&ideal), palette.style(Role::Good).fg.unwrap());

    let outside = "2026-04-01T03:00:00Z".parse().unwrap();
    ideal.go_to(outside);
    assert!(
        ideal
            .model
            .classified_windows()
            .iter()
            .all(|w| !(w.start_utc <= outside && outside < w.end_utc))
    );
    assert_eq!(
        marker_fg(&ideal),
        palette.style(Role::MarkerCursor).fg.unwrap()
    );

    let mut fallback = world_state();
    let fallback_start = fallback
        .model
        .classified_windows()
        .iter()
        .find(|w| w.tier == WindowTier::LeastBad)
        .expect("fallback window")
        .start_utc;
    fallback.go_to(fallback_start);
    assert_eq!(
        marker_fg(&fallback),
        palette.style(Role::Caution).fg.unwrap()
    );
}

#[test]
fn overlap_chart_grows_with_the_window_without_hiding_places() {
    let overlap_height = |state: &AppState, w: u16, h: u16| {
        let (buffer, targets) = render(state, w, h, Capability::Monochrome);
        let lines = rows(&buffer);
        let last_place = targets.rows.last().expect("at least one place").0;
        let overlap_top = last_place + 1;
        let overlap_bottom = targets.bars.bottom() - 1;
        assert!(
            lines[usize::from(overlap_top)].contains("Overlap"),
            "{w}x{h}: {:?}",
            lines[usize::from(overlap_top)]
        );
        (overlap_bottom - overlap_top, targets.rows.len())
    };

    let state = world_state();
    assert_eq!(overlap_height(&state, 80, 24), (1, 6));
    assert_eq!(overlap_height(&state, 120, 50), (3, 6));

    let mut crowded = world_state();
    for zone in [
        "Asia/Tokyo",
        "Asia/Dubai",
        "UTC",
        "Pacific/Apia",
        "America/Chicago",
        "Africa/Cairo",
    ] {
        crowded.add_place(Place::new(zone)).unwrap();
    }
    let (rows_used, shown) = overlap_height(&crowded, 80, 24);
    assert!(shown < crowded.display_order.len());
    assert_eq!(
        rows_used, 1,
        "overlap stays compact when places are clipped"
    );
}

#[test]
fn antarctica_shows_as_neutral_land() {
    let ansi_neutral = Palette::new(Capability::Ansi16)
        .style(Role::Muted)
        .fg
        .unwrap();
    let truecolor_neutral = rgb(Palette::new(Capability::Truecolor).theme().land);

    for land_color in [LandColor::Neutral, LandColor::Closest] {
        let mut state = world_state();
        state.view = ViewMode::Map;
        state.session.land_color = land_color;

        let (buffer, targets) = render(&state, 120, 34, Capability::Ansi16);
        let map = targets.map.unwrap();
        let lowest = Rect::new(map.x, map.bottom() - 3, map.width, 3);
        let land: Vec<_> = lowest
            .positions()
            .map(|pos| &buffer[pos])
            .filter(|cell| is_land(cell))
            .collect();
        assert!(
            land.len() > 20,
            "{land_color:?}: got {} land cells",
            land.len()
        );
        assert!(
            land.iter().all(|cell| cell.fg == ansi_neutral),
            "{land_color:?}: Antarctica took a place's colour"
        );

        state.session.night_shade = 0;
        let (buffer, targets) = render(&state, 120, 34, Capability::Truecolor);
        let map = targets.map.unwrap();
        let row = Rect::new(map.x, map.bottom() - 3, map.width, 1);
        let land: Vec<_> = row
            .positions()
            .map(|pos| &buffer[pos])
            .filter(|cell| is_land(cell))
            .collect();
        assert!(!land.is_empty(), "{land_color:?}: no land on row {}", row.y);
        assert!(
            land.iter().all(|cell| cell.fg == truecolor_neutral),
            "{land_color:?}: Antarctica took a place's colour in truecolor"
        );
    }
}
