//! Keys and the mouse, driven through [`Input`] against a drawn screen.

mod support;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use jiff::{SignedDuration, Timestamp};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use zonetimeline_tui::core::model::{ThemeName, ViewMode};
use zonetimeline_tui::tui::input::Input;
use zonetimeline_tui::tui::palette::{Capability, Palette};
use zonetimeline_tui::tui::state::AppState;
use zonetimeline_tui::tui::view::{Targets, render_to_buffer_with_palette};

/// The app as a user has it: every event is followed by a new frame.
struct App {
    state: AppState,
    input: Input,
    size: (u16, u16),
    screen: Vec<String>,
}

impl App {
    fn new(zones: &[&str]) -> Self {
        let state = support::state_at(support::session_with(zones), support::fixed_now());
        let mut app = Self {
            state,
            input: Input::default(),
            size: (120, 40),
            screen: Vec::new(),
        };
        app.draw();
        app
    }

    fn world() -> Self {
        Self::new(&[
            "America/New_York",
            "Europe/London",
            "Asia/Kolkata",
            "Asia/Tokyo",
            "Australia/Sydney",
        ])
    }

    fn draw(&mut self) {
        let (w, h) = self.size;
        let area = Rect::new(0, 0, w, h);
        let mut buffer = Buffer::empty(area);
        let palette = Palette::new(Capability::Monochrome);
        self.input.targets =
            render_to_buffer_with_palette(&mut buffer, area, &self.state, &palette);
        let rows = buffer.content.chunks(w.into());
        self.screen = rows
            .map(|row| row.iter().map(|cell| cell.symbol()).collect())
            .collect();
    }

    fn press(&mut self, code: KeyCode, modifiers: KeyModifiers) -> bool {
        let quit = self
            .input
            .key(&mut self.state, KeyEvent::new(code, modifiers));
        self.draw();
        quit
    }

    fn keys(&mut self, keys: &str) {
        for key in keys.chars() {
            assert!(!self.press(KeyCode::Char(key), KeyModifiers::NONE));
        }
    }

    fn mouse(&mut self, kind: MouseEventKind, (column, row): (u16, u16)) -> bool {
        let event = MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        };
        let changed = self.input.mouse(&mut self.state, event);
        self.draw();
        changed
    }

    fn click(&mut self, at: (u16, u16)) {
        self.mouse(MouseEventKind::Down(MouseButton::Left), at);
        self.mouse(MouseEventKind::Up(MouseButton::Left), at);
    }

    fn drag(&mut self, from: (u16, u16), to: &[(u16, u16)]) {
        self.mouse(MouseEventKind::Down(MouseButton::Left), from);
        for at in to {
            self.mouse(MouseEventKind::Drag(MouseButton::Left), *at);
        }
        self.mouse(MouseEventKind::Up(MouseButton::Left), to[to.len() - 1]);
    }

    fn targets(&self) -> Targets {
        self.input.targets.clone()
    }

    fn text(&self) -> String {
        self.screen.join("\n")
    }

    fn selected(&self) -> &str {
        &self.state.selected_place().unwrap().label
    }

    /// Centre of the map in view.
    fn center(&self) -> (f64, f64) {
        let area = self.input.targets.map.expect("the map is on screen");
        self.state.map_viewport(area).unwrap().center()
    }

    /// Where a place's dot is.
    fn dot(&self, name: &str) -> Option<(u16, u16)> {
        let order = &self.state.display_order;
        let row = order
            .iter()
            .position(|&index| self.state.model.zones[index].label == name)?;
        let marks = &self.input.targets.marks;
        let (area, _) = marks
            .iter()
            .find(|(area, at)| *at == row && area.width == 1)?;
        Some((area.x, area.y))
    }
}

fn utc(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn clicking_a_row_selects_it() {
    let mut app = App::world();
    for (line, row) in app.targets().rows {
        app.click((10, line));
        assert_eq!(app.state.selected_zone, row);
        assert_eq!(app.state.pinned, None, "names don't move the time");
    }
}

#[test]
fn clicking_a_dot_or_label_selects_its_place() {
    let mut app = App::world();
    let marks = app.targets().marks;
    assert!(marks.len() > app.state.display_order.len(), "labels too");
    for row in 0..app.state.display_order.len() {
        for is_label in [false, true] {
            // The map turns to each place, so look for the mark again every time.
            app.state.select((row + 1) % 5);
            app.draw();
            let mut marks = app.targets().marks.into_iter();
            let (area, _) = marks
                .find(|(area, at)| *at == row && (area.width > 1) == is_label)
                .expect("every place is in view");
            app.click((area.x, area.y));
            assert_eq!(app.state.selected_zone, row);
        }
    }
}

#[test]
fn clicking_and_dragging_the_bars_moves_through_the_day() {
    let mut app = App::world(); // home is UTC, so the bars cover 1 April
    let bars = app.targets().bars;
    let line = app.targets().rows[2].0;
    let marker = |app: &App| {
        let heading = &app.screen[usize::from(bars.y)];
        heading.chars().position(|c| c == '◆').unwrap() as u16
    };
    for column in [0, 1, bars.width / 2, bars.width - 1] {
        app.click((bars.x + column, line));
        assert_eq!(marker(&app), bars.x + column, "the mark is where I clicked");
        assert_eq!(app.state.selected_zone, 2);
        let second = app.state.instant().as_second();
        assert_eq!(second % (15 * 60), 0, "a round time");
    }

    let middle = bars.x + bars.width / 2;
    app.drag((middle, line), &[(middle + 5, line), (middle - 9, 0)]);
    assert_eq!(marker(&app), middle - 9);
    // Past either end stays on the day.
    app.drag((middle, line), &[(0, line)]);
    assert_eq!(app.state.instant(), utc("2026-04-01T00:15:00Z"));
    app.drag((middle, line), &[(119, line)]);
    assert_eq!(app.state.instant(), utc("2026-04-01T23:45:00Z"));
}

#[test]
fn a_zoomed_timeline_is_pulled_along_and_clicks_still_go_to_a_time() {
    let mut app = App::world();
    app.keys("]]"); // six hours
    let bars = app.targets().bars;
    let line = app.targets().rows[0].0;
    let start = app.state.instant();
    let middle = bars.x + bars.width / 2;
    let columns = bars.width / 6; // an hour
    app.drag(
        (middle, line),
        &[(middle - 2, line), (middle - columns, line)],
    );
    let moved = app.state.instant().duration_since(start).as_mins();
    assert!((50..=65).contains(&moved), "pulled left an hour: {moved}");

    let before = app.state.instant();
    app.click((middle + columns, line));
    let moved = app.state.instant().duration_since(before).as_mins();
    assert!((50..=70).contains(&moved), "clicked an hour on: {moved}");
}

#[test]
fn clicking_the_clock_returns_to_live() {
    let mut app = App::world();
    app.keys("lll");
    assert!(app.state.pinned.is_some());
    let chip = app.targets().chip;
    app.click((chip.x + 2, chip.y));
    assert_eq!(app.state.pinned, None);
}

#[test]
fn the_wheel_zooms_the_map_around_the_pointer() {
    let mut app = App::world();
    let area = app.targets().map.unwrap();
    let at = app.dot("Tokyo").unwrap();
    let under = |app: &App| {
        let view = app.state.map_viewport(area).unwrap();
        view.point_at(at.0, at.1)
    };
    let before = under(&app);
    for _ in 0..3 {
        app.mouse(MouseEventKind::ScrollUp, at);
        let after = under(&app);
        assert!((after.0 - before.0).abs() < 1.0 && (after.1 - before.1).abs() < 1.0);
    }
    assert!(app.screen[0].contains("Map 4×"), "{}", app.screen[0]);
    assert!(app.dot("New York").is_none(), "out of view");
    for _ in 0..9 {
        app.mouse(MouseEventKind::ScrollDown, at);
    }
    assert_eq!((app.state.map_zoom, app.state.map_center), (0, None));
}

#[test]
fn the_wheel_zooms_the_bars_and_elsewhere_moves_the_selection() {
    let mut app = App::world();
    let targets = app.targets();
    let over_bars = (targets.bars.x + 4, targets.rows[0].0);
    app.mouse(MouseEventKind::ScrollUp, over_bars);
    assert_eq!(app.state.timeline_hours, Some(12));
    app.mouse(MouseEventKind::ScrollDown, over_bars);
    assert_eq!(app.state.timeline_hours, None);

    let over_names = (5, targets.rows[0].0);
    app.mouse(MouseEventKind::ScrollDown, over_names);
    assert_eq!(app.state.selected_zone, 1);
    app.mouse(MouseEventKind::ScrollUp, over_names);
    assert_eq!(app.state.selected_zone, 0);
}

#[test]
fn the_map_follows_the_drag_and_stops_at_the_poles() {
    let mut app = App::world();
    let area = app.targets().map.unwrap();
    let middle = (area.x + area.width / 2, area.y + area.height / 2);
    app.drag(middle, &[(middle.0 + 9, middle.1)]);
    assert!(app.center().1 < -74.0 - 20.0, "pulling right looks west");
    let level = app.center().0;
    app.drag(middle, &[(middle.0, middle.1 + 5)]);
    assert!((app.center().0 - level).abs() < 1e-6, "at its full height");

    app.keys("0+++");
    let before = app.center();
    app.drag(
        middle,
        &[(middle.0 - 4, middle.1), (middle.0 - 10, middle.1)],
    );
    assert!(app.center().1 > before.1 + 3.0, "pulling left looks east");
    assert_eq!(app.selected(), "New York");

    // Dragging far beyond the edge leaves nothing to undo.
    for _ in 0..10 {
        app.drag((middle.0, area.y), &[(middle.0, area.bottom() - 1)]);
    }
    let top = app.center().0;
    app.drag((middle.0, middle.1), &[(middle.0, middle.1 - 2)]);
    assert!(app.center().0 < top);
}

#[test]
fn keys_move_the_map_like_the_mouse() {
    let mut app = App::world();
    app.press(KeyCode::Down, KeyModifiers::CONTROL);
    assert!(app.text().contains("Zoom in with +"));
    app.keys("+++");
    for (code, modifiers) in [
        (KeyCode::Right, KeyModifiers::CONTROL),
        (KeyCode::Right, KeyModifiers::ALT),
        (KeyCode::Char('f'), KeyModifiers::ALT), // as macOS Terminal sends it
    ] {
        let before = app.center();
        app.press(code, modifiers);
        assert!(app.center().1 != before.1, "{code:?}");
        assert_eq!(app.state.pinned, None, "the time stays");
    }
    app.press(KeyCode::Char('b'), KeyModifiers::ALT);
    assert_eq!(app.state.pinned, None, "not a jump to the best time");
    let before = app.center();
    app.press(KeyCode::Down, KeyModifiers::CONTROL);
    assert!(app.center().0 < before.0);

    app.keys("0");
    assert_eq!((app.state.map_zoom, app.state.map_center), (0, None));
}

#[test]
fn the_selected_place_is_in_the_middle_however_it_is_picked() {
    for size in [(120, 40), (90, 70), (200, 24), (80, 24)] {
        for zoom in ["", "-", "++", "+++++"] {
            let mut app = App::world();
            app.size = size;
            app.draw();
            app.keys(zoom);
            let area = app.targets().map.unwrap();
            let middle = area.x + area.width / 2;
            let is_central = |app: &App| {
                let name = app.selected().to_string();
                let (x, _) = app.dot(&name).expect("the selected place is in view");
                assert!(
                    x.abs_diff(middle) <= 1,
                    "{name} at {x} of {size:?} {zoom:?}"
                );
            };
            is_central(&app);
            for _ in 0..4 {
                app.press(KeyCode::Down, KeyModifiers::NONE);
                is_central(&app);
            }
            let other = app.targets().marks.into_iter().find(|(_, row)| *row != 4);
            if let Some((mark, row)) = other {
                app.click((mark.x, mark.y));
                assert_eq!(app.state.selected_zone, row);
                is_central(&app);
            }
        }
    }
}

#[test]
fn panning_goes_round_the_world_in_every_window_and_zoom() {
    for (size, zoom) in [
        ((120, 40), ""),
        ((200, 24), ""),
        ((90, 70), ""),
        ((90, 70), "-"),
        ((90, 40), "++"),
    ] {
        for (code, direction) in [(KeyCode::Right, 1.0), (KeyCode::Left, -1.0)] {
            let mut app = App::world();
            app.size = size;
            app.draw();
            app.keys(zoom);
            let level = app.center().0;
            let mut turned = 0.0;
            let mut seen = std::collections::BTreeSet::new();
            while f64::abs(turned) < 400.0 {
                let before = app.center().1;
                app.press(code, KeyModifiers::ALT);
                let step = (app.center().1 - before + 540.0).rem_euclid(360.0) - 180.0;
                let forward = step * direction;
                assert!(
                    (1.0..100.0).contains(&forward),
                    "{step} in {size:?} {zoom:?}"
                );
                assert!((app.center().0 - level).abs() < 1e-6, "level");
                turned += step;
                for name in ["New York", "London", "Kolkata", "Tokyo", "Sydney"] {
                    if app.dot(name).is_some() {
                        seen.insert(name);
                    }
                }
            }
            assert!(seen.len() >= 4, "{seen:?} came by in {size:?} {zoom:?}");
            assert_eq!(app.selected(), "New York", "the selection stays");
            assert_eq!(app.state.pinned, None, "and so does the time");
        }
    }
}

#[test]
fn the_map_eases_to_the_selected_place_and_panning_takes_over() {
    let mut app = App::world();
    let start = support::fixed_now();
    let mut frame = 0;
    let mut tick = |app: &mut App| {
        frame += 1;
        let now = start + SignedDuration::from_millis(frame * 40);
        let moved = app.state.tick_map(now, app.input.targets.map);
        app.draw();
        moved
    };
    let apart = |from: f64, to: f64| ((to - from + 540.0).rem_euclid(360.0) - 180.0).abs();
    assert!(!tick(&mut app), "at rest from the start");

    // New York to Sydney is shorter over the Pacific.
    let goal = 151.2;
    app.press(KeyCode::Up, KeyModifiers::NONE);
    for _ in 0..4 {
        app.press(KeyCode::Down, KeyModifiers::NONE);
    }
    assert_eq!(app.selected(), "Sydney");
    let first = app.center().1;
    assert!(apart(first, -74.0) < 1.0, "sets off from {first}");
    let mut left = apart(first, goal);
    let mut steps = Vec::new();
    while tick(&mut app) {
        let now_left = apart(app.center().1, goal);
        assert!(now_left <= left + 1e-9, "never turns back or overshoots");
        steps.push(left - now_left);
        left = now_left;
        assert!(steps.len() < 60, "arrives within a few seconds");
    }
    assert!(left < 0.5, "{left} short of Sydney");
    let most = steps.iter().copied().fold(0.0, f64::max);
    assert!(most < 25.0 && steps[1] < most, "a gentle start: {steps:?}");
    assert!(!app.state.map_is_gliding());

    // Moving the map by hand stops it where it is.
    app.press(KeyCode::Up, KeyModifiers::NONE);
    for _ in 0..4 {
        tick(&mut app);
    }
    assert!(app.state.map_is_gliding());
    let before = app.center().1;
    app.press(KeyCode::Right, KeyModifiers::CONTROL);
    assert!(!app.state.map_is_gliding());
    assert!(apart(before, app.center().1) < 60.0);
    let rest = app.center();
    assert!(!tick(&mut app));
    assert_eq!(app.center(), rest);

    // Focusing, or resetting the zoom, brings it back.
    for key in [KeyCode::Enter, KeyCode::Char('0')] {
        app.press(KeyCode::Right, KeyModifiers::CONTROL);
        app.press(key, KeyModifiers::NONE);
        assert!(app.state.map_is_gliding(), "{key:?}");
        while tick(&mut app) {}
        assert!(apart(app.center().1, 139.7) < 0.5, "{key:?}");
    }
}

#[test]
fn map_keys_say_when_there_is_no_map() {
    let mut app = App::world();
    app.state.view = ViewMode::Table;
    app.draw();
    app.keys("+");
    assert!(app.text().contains("The map isn't on screen"));
    assert_eq!(app.state.map_zoom, 0);
}

#[test]
fn the_timeline_zooms_to_single_hours_and_labels_minutes() {
    let mut app = App::world(); // live at 12:30 UTC
    let mut hours = vec![];
    for _ in 0..5 {
        app.keys("]");
        hours.push(app.state.timeline_hours);
    }
    assert_eq!(hours, [Some(12), Some(6), Some(3), Some(1), Some(1)]);
    let border = &app.screen[usize::from(app.targets().bars.y)];
    let hours_row = &app.screen[usize::from(app.targets().bars.y + 1)];
    assert!(border.contains('▼'), "{border}");
    assert!(hours_row.contains("12:10"), "{hours_row}");
    assert!(
        app.text().contains("Best times to meet") && !app.text().contains("No shared hours"),
        "best times still cover the day"
    );
    app.keys("[[[[");
    assert_eq!(app.state.timeline_hours, None);

    // With a short range from the command line, only closer zooms make sense.
    app.state.session.nhours = Some(6);
    app.keys("n]");
    assert_eq!(app.state.timeline_hours, Some(3));
    app.keys("[");
    assert_eq!(app.state.timeline_hours, None);
}

#[test]
fn overlays_keep_the_mouse_from_what_is_behind_them() {
    let mut app = App::world();
    let line = app.targets().rows[3].0;
    for open in ["?", "D", "g", "e"] {
        app.keys(open);
        app.click((10, line));
        assert_eq!(app.state.selected_zone, 0, "{open}");
        app.press(KeyCode::Esc, KeyModifiers::NONE);
    }
    app.click((10, line));
    assert_eq!(app.state.selected_zone, 3);

    app.keys("a");
    app.mouse(MouseEventKind::ScrollDown, (60, 20));
    app.press(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(app.state.display_order.len(), 6, "added the second result");
}

#[test]
fn moving_the_pointer_changes_nothing() {
    let mut app = App::world();
    let bars = app.targets().bars;
    assert!(!app.mouse(MouseEventKind::Moved, (bars.x + 3, bars.y + 1)));
    let drag = MouseEventKind::Drag(MouseButton::Left);
    assert!(
        !app.mouse(drag, (bars.x + 3, bars.y + 1)),
        "not pressed here"
    );
    let right = MouseEventKind::Down(MouseButton::Right);
    assert!(!app.mouse(right, (bars.x + 3, bars.y + 1)));
    assert_eq!(app.state.pinned, None);
}

#[test]
fn every_gesture_is_safe_at_every_size() {
    for size in [(1, 1), (24, 4), (41, 9), (80, 24)] {
        for view in [ViewMode::Both, ViewMode::Map, ViewMode::Table] {
            let mut app = App::world();
            app.size = size;
            app.state.view = view;
            app.draw();
            let (right, bottom) = (size.0 - 1, size.1 - 1);
            for keys in ["", "]", "++++++++", "0"] {
                app.keys(keys);
                for at in [(0, 0), (right / 2, bottom / 3), (right, bottom * 3 / 4)] {
                    app.mouse(MouseEventKind::ScrollUp, at);
                    app.drag(at, &[(right, 0), (0, bottom)]);
                    app.mouse(MouseEventKind::ScrollDown, at);
                }
            }
        }
    }
}

#[test]
fn best_time_keys_cross_days_and_weekends() {
    // Everyone is at work 13:00 to 16:00 UTC, Monday to Friday.
    let mut app = App::new(&["America/New_York", "Europe/London"]);
    let mut visit = |key: &str| {
        app.keys(key);
        app.state.instant()
    };
    // Wednesday 12:30, then Thursday, Friday and Monday.
    assert_eq!(visit("b"), utc("2026-04-01T13:00:00Z"));
    assert_eq!(visit("b"), utc("2026-04-02T13:00:00Z"));
    assert_eq!(visit("bb"), utc("2026-04-06T13:00:00Z"));
    assert_eq!(visit("B"), utc("2026-04-03T13:00:00Z"));
    // Back to the start of the one under way.
    assert_eq!(visit("llB"), utc("2026-04-03T13:00:00Z"));
    assert!(
        app.text()
            .contains("Fri 03 Apr 13:00–16:00 UTC · all 2 · ideal"),
        "{}",
        app.text()
    );
}

#[test]
fn clock_changes_open_scroll_and_close() {
    let mut app = App::world();
    app.keys("D");
    let text = app.text();
    for line in [
        "Sun 01 Nov 2026 02:00 -1h", // New York
        "Sun 25 Oct 2026 02:00 -1h", // London
        "Sun 05 Apr 2026 03:00 -1h", // Sydney
        "none ahead",
        "in 4 days",
        "+11h → +10h 04 Apr",
        "+9h, steady",
    ] {
        assert!(text.contains(line), "{line:?} in\n{text}");
    }
    app.press(KeyCode::Down, KeyModifiers::NONE);
    assert_eq!(app.state.selected_zone, 1);
    app.keys("D");
    assert!(!app.text().contains("Clock changes"));

    // Every size shows at least the change itself, and the selected place.
    app.keys("D");
    for size in [(100, 30), (80, 24), (60, 16), (40, 8)] {
        app.size = size;
        app.draw();
        let text = app.text();
        assert!(
            text.contains("London") && text.contains("Sun 25 Oct"),
            "{text}"
        );
    }
}

#[test]
fn themes_switch_only_where_they_can_be_seen() {
    let mut app = App::world();
    app.keys("T");
    assert_eq!(app.state.session.theme, ThemeName::Midnight);
    assert!(app.text().contains("24-bit colour"), "{}", app.text());

    for expected in ThemeName::ALL.iter().cycle().skip(1).take(7) {
        app.input.targets.themed = true;
        app.keys("T");
        assert_eq!(app.state.session.theme, *expected);
    }
}

#[test]
fn a_tall_window_crops_the_map_by_default_and_minus_shows_the_whole_world() {
    let mut app = App::world();
    app.size = (90, 70);
    app.draw();
    let area = app.targets().map.unwrap();
    assert!(app.state.map_viewport(area).unwrap().lon_span < 360.0);
    assert!(!app.state.map_whole);

    for _ in 0..app.state.display_order.len() {
        let name = app.selected().to_string();
        assert!(app.dot(&name).is_some(), "{name} is in view");
        app.press(KeyCode::Down, KeyModifiers::NONE);
    }

    app.keys("-");
    assert!(app.state.map_whole);
    assert!((app.state.map_viewport(area).unwrap().lon_span - 360.0).abs() < 1e-6);
    assert!(app.screen[0].contains("Whole map"), "{}", app.screen[0]);
    for name in ["New York", "London", "Kolkata", "Tokyo", "Sydney"] {
        assert!(app.dot(name).is_some(), "{name} in whole world");
    }

    app.keys("+");
    assert!(!app.state.map_whole);
    assert!(app.state.map_viewport(area).unwrap().lon_span < 360.0);

    app.keys("-0");
    assert!(!app.state.map_whole);
    assert_eq!(app.state.map_zoom, 0);
    assert!(app.state.map_viewport(area).unwrap().lon_span < 360.0);

    let mut wide = App::world();
    wide.keys("-");
    assert!(!wide.state.map_whole);
}

#[test]
fn clicking_the_top_border_above_an_hour_goes_to_that_time() {
    let mut app = App::world();
    let bars = app.targets().bars;
    let column = bars.width / 4;
    let expected = app.state.time_at_column(column, bars.width);
    assert_ne!(expected, app.state.instant());

    app.click((bars.x + column, bars.y));
    assert_eq!(app.state.pinned, Some(expected));
    assert_eq!(app.state.selected_zone, 0, "border does not change the row");
    let border = &app.screen[usize::from(bars.y)];
    assert_eq!(
        border.chars().position(|c| c == '◆'),
        Some(usize::from(bars.x + column))
    );
}

#[test]
fn clicking_the_header_chip_returns_to_now_with_states_at_80_columns() {
    let mut app = App::world();
    app.size = (80, 24);
    app.draw();
    app.keys("+++M");
    app.press(KeyCode::Enter, KeyModifiers::NONE);
    app.keys("]]lll");
    assert!(app.state.pinned.is_some());

    let chip = app.targets().chip;
    assert!(chip.width > 0 && chip.y == 0);
    let chip_text: String = app.screen[0]
        .chars()
        .skip(usize::from(chip.x))
        .take(usize::from(chip.width))
        .collect();
    assert!(
        chip_text.starts_with('◆'),
        "{chip_text:?} in {:?}",
        app.screen[0]
    );

    app.click((chip.x + chip.width / 2, chip.y));
    assert_eq!(app.state.pinned, None);
}
