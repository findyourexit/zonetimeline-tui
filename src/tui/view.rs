//! Drawing the main screen: a header bar, the map, the table of places, the info
//! panel, and the keys.
//!
//! All drawing goes through [`render_to_buffer`]. [`Screen`] decides what fits;
//! each part is then drawn into its own area.

mod ambient;
mod changes;
mod dialogs;
mod header;
mod panel;
mod table;
mod world;

use jiff::Timestamp;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use crate::core::alerts::format_length;
use crate::core::model::ViewMode;
use crate::core::timezones::ZoneHandle;
use crate::core::weather::Spot;
use crate::tui::map::viewport::whole_rows;
use crate::tui::palette::{Capability, Palette, Role};
use crate::tui::state::AppState;

/// Smallest terminal that anything is drawn in.
const MIN_WIDTH: u16 = 24;
const MIN_HEIGHT: u16 = 4;
/// Below this size the screen turns compact: no frame, and one line per place.
const FULL_WIDTH: u16 = 76;
const FULL_HEIGHT: u16 = 13;
/// Fewest rows in which the map is worth drawing.
const MIN_MAP_ROWS: u16 = 8;
/// Fewest columns in which a compact screen draws the map.
const MIN_COMPACT_MAP_WIDTH: u16 = 40;
/// Places that stay in view when the map takes space from the table.
const MIN_PLACES_WITH_MAP: u16 = 4;
/// Most best windows listed at once.
const MAX_BEST_ROWS: u16 = 5;
/// Base height of the info panel (frame included) before it grows into spare rows.
const BASE_PANEL_ROWS: u16 = 5;

/// What goes where. Parts without an area do not fit.
#[derive(Debug, PartialEq, Eq)]
struct Screen {
    top: Rect,
    map: Option<Rect>,
    table: Option<Rect>,
    panel: Option<Rect>,
    best: Option<Rect>,
    details: Option<Rect>,
    keys: Option<Rect>,
    compact: bool,
}

impl Screen {
    fn plan(
        area: Rect,
        view: ViewMode,
        places: u16,
        overlap: bool,
        windows: u16,
        panel_wanted: u16,
        show_keys: bool,
    ) -> Self {
        let Rect { width, height, .. } = area;
        let small = width < FULL_WIDTH || height < FULL_HEIGHT;
        let map_only = view == ViewMode::Map
            && height >= MIN_MAP_ROWS + 3
            && whole_rows(width) >= MIN_MAP_ROWS;
        let compact = small && !map_only;

        let top_rows = height.min(1);
        let keys_rows = u16::from(show_keys && height >= 8);
        let details_rows = u16::from((map_only || compact) && height >= 6);
        let body = height.saturating_sub(top_rows + keys_rows + details_rows);

        let (map_rows, table_rows, panel_rows, best_rows) = if map_only {
            (body, 0, 0, 0)
        } else if compact {
            let wanted_table = places.saturating_add(1 + u16::from(overlap));
            let wanted_best = windows.clamp(1, MAX_BEST_ROWS);
            let needed = wanted_table.saturating_add(wanted_best);
            if view == ViewMode::Both
                && width >= MIN_COMPACT_MAP_WIDTH
                && body >= needed.saturating_add(MIN_MAP_ROWS)
            {
                (body - needed, wanted_table, 0, wanted_best)
            } else {
                let table = wanted_table.min(body.saturating_sub(u16::from(height >= 10)));
                let best = wanted_best.min(body.saturating_sub(table));
                (0, table, 0, best)
            }
        } else {
            let panel_want = panel_wanted.max(panel::MIN_ROWS);
            let base_panel = BASE_PANEL_ROWS.min(panel_want);
            let base_table = places.saturating_add(table::FRAMED_EXTRA_ROWS);
            let min_overlap = u16::from(overlap);
            let least_table = places
                .min(MIN_PLACES_WITH_MAP)
                .saturating_add(table::FRAMED_EXTRA_ROWS + min_overlap);
            let can_show_map = view == ViewMode::Both
                && body >= MIN_MAP_ROWS.saturating_add(least_table + panel::MIN_ROWS);
            if can_show_map {
                let min_full_table = base_table.saturating_add(min_overlap);
                if body >= min_full_table.saturating_add(base_panel + MIN_MAP_ROWS) {
                    let map_after_base = body - min_full_table - base_panel;
                    let extra_panel = map_after_base
                        .saturating_sub(14)
                        .min(panel_want.saturating_sub(base_panel));
                    let panel = base_panel + extra_panel;
                    let spare = body.saturating_sub(base_table.saturating_add(panel));
                    let full_table = base_table.saturating_add(overlap_rows(overlap, spare, true));
                    (body - full_table - panel, full_table, panel, 0)
                } else if body >= min_full_table.saturating_add(panel::MIN_ROWS + MIN_MAP_ROWS) {
                    (
                        MIN_MAP_ROWS,
                        min_full_table,
                        body - min_full_table - MIN_MAP_ROWS,
                        0,
                    )
                } else {
                    (
                        MIN_MAP_ROWS,
                        body - MIN_MAP_ROWS - panel::MIN_ROWS,
                        panel::MIN_ROWS,
                        0,
                    )
                }
            } else {
                let spare = body.saturating_sub(base_table.saturating_add(panel_want));
                let full_table = base_table.saturating_add(overlap_rows(overlap, spare, false));
                let table = full_table.min(body.saturating_sub(panel::MIN_ROWS));
                let panel = panel_want.min(body.saturating_sub(table));
                (0, table, panel, 0)
            }
        };

        let mut y = area.y;
        let mut take = |rows: u16| {
            let part = Rect::new(area.x, y, width, rows);
            y += rows;
            (rows > 0).then_some(part)
        };
        let top = take(top_rows).unwrap_or(area);
        let (map, table, panel, best) = (
            take(map_rows),
            take(table_rows),
            take(panel_rows),
            take(best_rows),
        );
        // The last lines stay at the bottom; any spare rows are above them. Without
        // the keys the screen is a printout, which needs no spare rows.
        if show_keys {
            y = area.bottom().saturating_sub(keys_rows + details_rows);
        }
        let mut take = |rows: u16| {
            let part = Rect::new(area.x, y, width, rows);
            y += rows;
            (rows > 0).then_some(part)
        };
        Self {
            top,
            map,
            table,
            panel,
            best,
            details: take(details_rows),
            keys: take(keys_rows),
            compact,
        }
    }
}

/// Overlap chart rows that fit within `spare` rows left after places and panel.
fn overlap_rows(overlap: bool, spare: u16, with_map: bool) -> u16 {
    if !overlap {
        return 0;
    }
    let (for_three, for_two) = if with_map {
        (table::MAX_OVERLAP_ROWS + 16, 2 + 14)
    } else {
        (table::MAX_OVERLAP_ROWS, 2)
    };
    if spare >= for_three {
        table::MAX_OVERLAP_ROWS
    } else if spare >= for_two {
        2
    } else {
        1
    }
}

/// Where things were drawn, for the mouse to find them.
#[derive(Debug, Clone, Default)]
pub struct Targets {
    /// The live/pinned chip in the header bar.
    pub chip: Rect,
    pub map: Option<Rect>,
    /// Dots and labels on the map, with the row of their place.
    pub marks: Vec<(Rect, usize)>,
    /// The bars, with the hours above them, including both borders when framed.
    pub bars: Rect,
    /// Screen line and row of each place in the table.
    pub rows: Vec<(u16, usize)>,
    /// Whether the terminal has the colours to show themes.
    pub themed: bool,
}

/// Render the entire UI into `buffer`, with colours suited to the terminal.
pub fn render_to_buffer(buffer: &mut Buffer, area: Rect, state: &AppState) -> Targets {
    render_to_buffer_with_palette(buffer, area, state, &Palette::from_env(state.session.theme))
}

/// Render the entire UI using an explicit [`Palette`].
pub fn render_to_buffer_with_palette(
    buffer: &mut Buffer,
    area: Rect,
    state: &AppState,
    palette: &Palette,
) -> Targets {
    let targets = draw(buffer, area, state, palette);
    if let Some((text, background)) = palette.base() {
        for position in area.positions() {
            let cell = &mut buffer[position];
            if cell.fg == Color::Reset {
                cell.fg = text;
            }
            if cell.bg == Color::Reset {
                cell.bg = background;
            }
        }
    }
    targets
}

fn draw(buffer: &mut Buffer, area: Rect, state: &AppState, palette: &Palette) -> Targets {
    let mut targets = Targets {
        themed: palette.capability() == Capability::Truecolor,
        ..Targets::default()
    };
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        Paragraph::new("Window too small").render(area, buffer);
        return targets;
    }
    if let Some(ambient) = &state.ambient {
        ambient::render(buffer, area, ambient, state, palette);
        dialogs::render_modal(buffer, area, state, palette);
        draw_ringing(buffer, area, state, palette);
        return targets;
    }
    let places = state.display_order.len() as u16;
    let windows = if state.shows_exchanges() {
        1
    } else {
        state.model.classified_windows().len() as u16
    };
    let overlap = table::has_overlap_row(state);
    let panel_wanted = panel::wanted_rows(area.width, state);
    let screen = Screen::plan(
        area,
        state.view,
        places,
        overlap,
        windows,
        panel_wanted,
        state.show_keys,
    );

    targets.chip = header::render(buffer, screen.top, state, palette, screen.map);
    targets.map = screen.map;
    if let Some(area) = screen.map
        && let Some(map) = state.map_viewport(area)
    {
        let marked = Some(state.selected_zone);
        let map = map.snapped();
        targets.marks = world::render(buffer, area, &map, marked, state, palette);
    }
    if let Some(area) = screen.table {
        (targets.bars, targets.rows) = table::render(buffer, area, state, palette, !screen.compact);
    }
    if let Some(area) = screen.panel {
        panel::render(buffer, area, state, palette);
    }
    if let Some(area) = screen.best {
        panel::draw_best(buffer, area, state, palette);
    }
    let status_area = state.status.as_ref().map(|_| {
        screen
            .keys
            .or(screen.details)
            .or(screen.best)
            .unwrap_or(screen.top)
    });
    if let Some(area) = screen.details
        && status_area != Some(area)
    {
        panel::draw_details(buffer, area, state, palette);
    }
    if let Some(area) = screen.keys
        && status_area != Some(area)
    {
        draw_keys(buffer, area, state, palette);
    }
    if let (Some(status), Some(area)) = (&state.status, status_area) {
        let line = Rect::new(area.x, area.y, area.width, 1);
        buffer.set_string(
            line.x,
            line.y,
            " ".repeat(line.width.into()),
            Style::reset(),
        );
        let style = palette.style(Role::Caution);
        Paragraph::new(Span::styled(format!(" {status}"), style)).render(line, buffer);
    }

    dialogs::render_modal(buffer, area, state, palette);
    if state.show_clock_changes {
        changes::render(buffer, area, state, palette);
    }
    if state.show_help {
        dialogs::render_help(buffer, area, state, palette);
    }
    draw_ringing(buffer, area, state, palette);
    targets
}

/// Alerts that went off, over everything else until a key is pressed.
fn draw_ringing(buffer: &mut Buffer, area: Rect, state: &AppState, palette: &Palette) {
    /// Most alerts shown at once; the latest are at the end.
    const MOST: usize = 4;
    if state.ringing.is_empty() {
        return;
    }
    let latest = &state.ringing[state.ringing.len().saturating_sub(MOST)..];
    let longest = latest.iter().map(|text| width(text)).max().unwrap_or(0);
    let columns = (longest as u16 + 6).min(area.width);
    let rows = (latest.len() as u16 + 2).min(area.height);
    let spot = Rect::new(
        area.x + (area.width - columns) / 2,
        area.y + u16::from(area.height > rows),
        columns,
        rows,
    );
    let style = palette
        .style(Role::SelectedActive)
        .add_modifier(Modifier::BOLD);
    for y in spot.rows() {
        buffer.set_string(
            y.x,
            y.y,
            " ".repeat(y.width.into()),
            Style::reset().patch(style),
        );
    }
    for (y, text) in (spot.y + 1..spot.bottom()).zip(latest) {
        let text = fit(text, usize::from(columns).saturating_sub(5));
        buffer.set_stringn(spot.x + 2, y, format!("♪ {text}"), columns.into(), style);
    }
}

/// Columns `text` takes up on screen.
fn width(text: &str) -> usize {
    Span::raw(text).width()
}

/// Cut `text` to `columns`, ending in `…` if anything was lost.
fn fit(text: &str, columns: usize) -> String {
    if width(text) <= columns {
        return text.to_string();
    }
    let mut cut = text.to_string();
    while !cut.is_empty() && width(&cut) + 1 > columns {
        cut.pop();
    }
    cut.push('…');
    cut
}

/// The weather at `spot` as it is now, and whether to make it stand out. `None` if it
/// is not shown, or there is no such place. In full it has the unit, and says why there
/// is no weather or how old it is.
fn weather_text(state: &AppState, spot: Option<Spot>, in_full: bool) -> Option<(String, bool)> {
    let (setting, spot) = (state.shown_weather()?, spot?);
    let Some(report) = state.weather_at(spot) else {
        let text = match state.weather_problem() {
            Some(problem) if in_full => format!("no weather: {problem}"),
            Some(_) => "–".to_string(),
            None if in_full => "getting the weather…".to_string(),
            None => "…".to_string(),
        };
        return Some((text, false));
    };
    let weather = report.weather;
    let unit = if in_full { setting.unit() } else { "°" };
    let mut text = format!("{}{unit} {}", weather.degrees(setting), weather.word());
    if in_full {
        if let Some(age) = report.age {
            text.push_str(&format!(" {} ago", format_length(age.as_mins())));
        } else if state.pinned.is_some() {
            text.push_str(" now");
        }
    }
    Some((text, report.age.is_none() && state.pinned.is_none()))
}

/// Keys, most useful first. Those before the last two go when space runs out.
fn draw_keys(buffer: &mut Buffer, area: Rect, state: &AppState, palette: &Palette) {
    let sort = format!("sort:{}", state.session.sort_mode.label());
    let mut keys = vec![
        ("←→", "time"),
        ("↑↓", "select"),
        ("a", "add"),
        ("m", "view"),
        ("g", "go to"),
        ("n", "now"),
        ("b", "best"),
        ("e", "edit"),
        ("*", "home"),
        ("o", sort.as_str()),
        ("Enter", "focus"),
        ("x", "remove"),
        ("J/K", "move"),
        ("?", "help"),
        ("q", "quit"),
    ];
    if state.shows_exchanges() {
        keys.retain(|(key, _)| !matches!(*key, "a" | "e" | "*" | "x" | "J/K"));
        keys.insert(2, ("M", "your places"));
    }
    let length = |keys: &[(&str, &str)]| -> usize {
        keys.iter().map(|(k, d)| width(k) + width(d) + 3).sum()
    };
    while keys.len() > 2 && length(&keys) > usize::from(area.width) + 1 {
        keys.remove(keys.len() - 3);
    }
    let mut spans = vec![Span::raw(" ")];
    for (key, description) in keys {
        spans.push(Span::styled(key.to_string(), palette.style(Role::KeyHint)));
        let description = format!(" {description}  ");
        spans.push(Span::styled(description, palette.style(Role::Muted)));
    }
    buffer.set_line(area.x, area.y, &Line::from(spans), area.width);
}

/// The time in `zone`, with the day if it is not the same day at home.
fn day_and_time(state: &AppState, zone: &ZoneHandle) -> String {
    day_and_time_at(state, zone, state.instant())
}

/// The same at some `instant`, against the day at home then.
fn day_and_time_at(state: &AppState, zone: &ZoneHandle, instant: Timestamp) -> String {
    let local = zone.local_time(instant);
    let time = state.session.clock.time(local.time());
    if local.date() == state.model.home.local_time(instant).date() {
        time
    } else {
        format!("{} {time}", local.strftime("%a"))
    }
}

/// Signed distance from now, e.g. `+2h15m`, `-3d`, `now`.
fn format_delta(minutes: i64) -> String {
    if minutes == 0 {
        return "now".to_string();
    }
    let sign = if minutes < 0 { '-' } else { '+' };
    format!("{sign}{}", format_length(minutes.abs()))
}

/// A signed time difference in seconds, e.g. `+5h30m`.
fn format_gap(seconds: i32) -> String {
    format_delta(i64::from(seconds) / 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(screen: &Screen) -> Vec<Rect> {
        [
            Some(screen.top),
            screen.map,
            screen.table,
            screen.panel,
            screen.best,
            screen.details,
            screen.keys,
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    #[test]
    fn screen_plan_never_overflows_area() {
        for width in [MIN_WIDTH, 40, 50, 60, 75, 76, 80, 120, 200] {
            for height in [MIN_HEIGHT, 6, 8, 10, 12, 13, 16, 20, 24, 40, 50, 60, 90] {
                let area = Rect::new(2, 1, width, height);
                for view in [ViewMode::Both, ViewMode::Map, ViewMode::Table] {
                    for places in [0, 1, 4, 6, 20] {
                        for overlap in [false, true] {
                            for show_keys in [false, true] {
                                for panel_wanted in [5, 8] {
                                    let screen = Screen::plan(
                                        area,
                                        view,
                                        places,
                                        overlap,
                                        5,
                                        panel_wanted,
                                        show_keys,
                                    );
                                    let mut prev_bottom = area.y;
                                    for part in parts(&screen) {
                                        assert!(part.x == area.x && part.width == area.width);
                                        assert!(part.y >= prev_bottom);
                                        assert!(part.bottom() <= area.bottom());
                                        prev_bottom = part.bottom();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn standard_terminal_shows_all_five_parts() {
        let area = Rect::new(0, 0, 80, 24);
        let screen = Screen::plan(area, ViewMode::Both, 6, true, 3, 7, true);
        assert!(!screen.compact);
        assert_eq!(screen.map.unwrap().height, 8);
        assert_eq!(screen.table.unwrap().height, 10);
        assert_eq!(screen.panel.unwrap().height, 4);
        assert!(screen.keys.is_some());
        assert!(screen.details.is_none());
        assert!(screen.best.is_none());
    }

    #[test]
    fn panel_grows_with_room_in_both_and_table_views() {
        let area = Rect::new(0, 0, 80, 40);
        let both = Screen::plan(area, ViewMode::Both, 6, true, 5, 8, true);
        assert_eq!(both.panel.unwrap().height, 8);
        assert_eq!(both.table.unwrap().height, 12);
        assert_eq!(both.map.unwrap().height, 18);

        // Panel growth takes precedence over the 2nd overlap row while map stays >= 14.
        let tight = Screen::plan(Rect::new(0, 0, 80, 33), ViewMode::Both, 6, true, 5, 7, true);
        assert_eq!(tight.panel.unwrap().height, 7);
        assert_eq!(tight.table.unwrap().height, 10);
        assert_eq!(tight.map.unwrap().height, 14);

        let table = Screen::plan(area, ViewMode::Table, 6, true, 5, 8, true);
        assert!(table.map.is_none());
        assert_eq!(table.table.unwrap().height, 12);
        assert_eq!(table.panel.unwrap().height, 8);
    }

    #[test]
    fn tall_full_screens_have_no_void_between_parts() {
        for (width, height) in [(80, 60), (100, 70), (200, 60)] {
            let area = Rect::new(0, 0, width, height);
            let screen = Screen::plan(area, ViewMode::Both, 6, true, 3, 7, true);
            let map = screen.map.unwrap();
            let table = screen.table.unwrap();
            let panel = screen.panel.unwrap();
            let keys = screen.keys.unwrap();
            assert_eq!(screen.top.bottom(), map.y);
            assert_eq!(map.bottom(), table.y);
            assert_eq!(table.bottom(), panel.y);
            assert_eq!(panel.bottom(), keys.y);
            assert_eq!(keys.bottom(), area.bottom());
        }
    }

    #[test]
    fn tall_slim_compact_screens_show_map_without_void() {
        for (width, height) in [(75, 90), (60, 50), (50, 40)] {
            let area = Rect::new(0, 0, width, height);
            let screen = Screen::plan(area, ViewMode::Both, 6, true, 3, 7, true);
            assert!(screen.compact);
            let map = screen.map.unwrap();
            let table = screen.table.unwrap();
            let best = screen.best.unwrap();
            let details = screen.details.unwrap();
            let keys = screen.keys.unwrap();
            assert!(screen.panel.is_none());
            assert_eq!(screen.top.bottom(), map.y);
            assert_eq!(map.bottom(), table.y);
            assert_eq!(table.bottom(), best.y);
            assert_eq!(best.bottom(), details.y);
            assert_eq!(details.bottom(), keys.y);
            assert_eq!(keys.bottom(), area.bottom());

            let table_only = Screen::plan(area, ViewMode::Table, 6, true, 3, 7, true);
            assert!(table_only.map.is_none());
        }

        let short = Screen::plan(Rect::new(0, 0, 60, 16), ViewMode::Both, 6, true, 3, 7, true);
        assert!(short.compact);
        assert!(short.map.is_none());
    }
}
