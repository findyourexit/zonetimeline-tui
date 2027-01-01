//! Drawing the main screen: a top bar, the map, the table of places, the best
//! meeting windows, a line about the selected place, and the keys.
//!
//! All drawing goes through [`render_to_buffer`]. [`Screen`] decides what fits;
//! each part is then drawn into its own area.

mod ambient;
mod changes;
mod dialogs;
mod table;
mod world;

use jiff::civil::Time;
use jiff::tz::Offset;
use jiff::{SignedDuration, Timestamp};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use crate::core::alerts::format_length;
use crate::core::model::{ClassifiedWindow, ResolvedZone, ViewMode, WindowTier};
use crate::core::timezones::ZoneHandle;
use crate::core::weather::Spot;
use crate::core::windows::Availability;
use crate::tui::map::locations::{Placement, locate_place};
use crate::tui::map::solar::{self, SunDay};
use crate::tui::map::viewport::rows_for_width;
use crate::tui::palette::{Capability, Palette, Role};
use crate::tui::state::AppState;
use crate::tui::weather::spot;

/// Smallest terminal that anything is drawn in.
const MIN_WIDTH: u16 = 24;
const MIN_HEIGHT: u16 = 4;
/// Below this size the screen turns compact: no frame, and one line per place.
const FULL_WIDTH: u16 = 76;
const FULL_HEIGHT: u16 = 13;
/// Fewest rows in which the map is worth drawing.
const MIN_MAP_ROWS: u16 = 8;
/// Places that stay in view when the map takes space from the table.
const MIN_PLACES_WITH_MAP: u16 = 4;
/// Most best windows listed at once.
const MAX_BEST_ROWS: u16 = 5;
/// How far ahead a change in the time difference is mentioned.
const GAP_NOTICE: SignedDuration = SignedDuration::from_hours(60 * 24);

/// What goes where. Parts without an area do not fit.
#[derive(Debug, PartialEq, Eq)]
struct Screen {
    top: Rect,
    map: Option<Rect>,
    table: Option<Rect>,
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
        show_keys: bool,
    ) -> Self {
        let Rect { width, height, .. } = area;
        let small = width < FULL_WIDTH || height < FULL_HEIGHT;
        let map_only = view == ViewMode::Map
            && height >= MIN_MAP_ROWS + 3
            && rows_for_width(width) >= MIN_MAP_ROWS;
        let compact = small && !map_only;

        // The bottom lines go first on a short screen.
        let keys_rows = u16::from(show_keys && height >= 8);
        let details_rows = u16::from(height >= 6);
        let body = height - 1 - keys_rows - details_rows;
        let best_rows = windows.clamp(1, MAX_BEST_ROWS);
        let (map_rows, table_rows) = if map_only {
            (body, 0)
        } else if compact {
            // A line of hours and the overlap row come with the places.
            let wanted = places.saturating_add(1 + u16::from(overlap));
            (0, wanted.min(body - u16::from(height >= 10)))
        } else {
            let extra = table::FRAMED_EXTRA_ROWS + u16::from(overlap);
            let full = places.saturating_add(extra);
            let least = places.min(MIN_PLACES_WITH_MAP) + extra;
            let room = body - 1;
            let fits = rows_for_width(width);
            let map = if view != ViewMode::Both || room < least + MIN_MAP_ROWS {
                0
            } else {
                room.saturating_sub(full).clamp(MIN_MAP_ROWS, fits)
            };
            (map, full.min(room - map))
        };
        let best_rows = best_rows.min(body - map_rows - table_rows);

        let mut y = area.y;
        let mut take = |rows: u16| {
            let part = Rect::new(area.x, y, width, rows);
            y += rows;
            (rows > 0).then_some(part)
        };
        let top = take(1).unwrap_or(area);
        let (map, table, best) = (take(map_rows), take(table_rows), take(best_rows));
        // The last lines stay at the bottom; any spare rows are above them. Without
        // the keys the screen is a printout, which needs no spare rows.
        if show_keys {
            y = area.bottom() - keys_rows - details_rows;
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
            best,
            details: take(details_rows),
            keys: take(keys_rows),
            compact,
        }
    }
}

/// Where things were drawn, for the mouse to find them.
#[derive(Debug, Clone, Default)]
pub struct Targets {
    /// Whether the clock is live, in the top bar.
    pub chip: Rect,
    pub map: Option<Rect>,
    /// Dots and labels on the map, with the row of their place.
    pub marks: Vec<(Rect, usize)>,
    /// The bars, with the hours above them.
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
    let screen = Screen::plan(area, state.view, places, overlap, windows, state.show_keys);

    targets.chip = draw_top(buffer, screen.top, state, palette);
    targets.map = screen.map;
    if let Some(area) = screen.map
        && let Some(map) = state.map_viewport(area)
    {
        let marked = Some(state.selected_zone);
        targets.marks = world::render(buffer, area, &map, marked, state, palette);
    }
    if let Some(area) = screen.table {
        (targets.bars, targets.rows) = table::render(buffer, area, state, palette, !screen.compact);
    }
    if let Some(area) = screen.best {
        draw_best(buffer, area, state, palette);
    }
    match &state.status {
        // A message stands in for the details, so nothing moves to make room for it.
        Some(status) => {
            let area = screen.details.or(screen.best).unwrap_or(screen.top);
            buffer.set_string(
                area.x,
                area.y,
                " ".repeat(area.width.into()),
                Style::reset(),
            );
            let style = palette.style(Role::Caution);
            Paragraph::new(Span::styled(format!(" {status}"), style)).render(area, buffer);
        }
        None => {
            if let Some(area) = screen.details {
                draw_details(buffer, area, state, palette);
            }
        }
    }
    if let Some(area) = screen.keys {
        draw_keys(buffer, area, state, palette);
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

/// The date and time at home, and whether the clock is live. Returns where the
/// latter is.
fn draw_top(buffer: &mut Buffer, area: Rect, state: &AppState, palette: &Palette) -> Rect {
    let instant = state.instant();
    let (chip, role) = match state.pinned {
        None => ("● Live".to_string(), Role::Good),
        Some(pinned) => {
            let minutes =
                pinned.as_second().div_euclid(60) - state.now_utc.as_second().div_euclid(60);
            (
                format!("◆ Pinned {}", format_delta(minutes)),
                Role::MarkerCursor,
            )
        }
    };
    let chip_width = width(&chip) as u16;
    let style = palette.style(role).add_modifier(Modifier::BOLD);
    let chip_x = area.right().saturating_sub(chip_width + 1).max(area.x);
    buffer.set_stringn(chip_x, area.y, chip, area.width.into(), style);

    let home = state.model.home.local_time(instant);
    let strong = Style::new().add_modifier(Modifier::BOLD);
    let muted = palette.style(Role::Muted);
    let clock = state.session.clock;
    let time = clock.time(home.time());
    let mut parts = vec![
        Span::raw(home.strftime(" %a %d %b %Y ").to_string()),
        Span::styled(time.clone(), strong),
        Span::styled(format!(" {}", state.model.home_label), muted),
    ];
    if state.model.home != ZoneHandle::UTC {
        let utc = clock.time(Offset::UTC.to_datetime(instant).time());
        parts.push(Span::styled(format!(" · {utc} UTC"), muted));
    }
    let room = usize::from(chip_x.saturating_sub(area.x + 1));
    while parts.len() > 2 && parts.iter().map(Span::width).sum::<usize>() > room {
        parts.pop();
    }
    if parts.iter().map(Span::width).sum::<usize>() > room {
        parts[0] = Span::raw(" ");
    }
    buffer.set_line(area.x, area.y, &Line::from(parts), room as u16);
    Rect::new(chip_x, area.y, chip_width, 1).intersection(area)
}

/// The best times to meet, in home time, one per line.
fn draw_best(buffer: &mut Buffer, area: Rect, state: &AppState, palette: &Palette) {
    let windows = state.model.classified_windows();
    let muted = palette.style(Role::Muted);
    if state.shows_exchanges() {
        let note = [
            "Regular hours",
            "public holidays and half days not included",
            "M your places",
        ];
        let mut shown = note.len();
        while shown > 2 && width(&note[..shown].join(" · ")) + 1 > area.width.into() {
            shown -= 1;
        }
        let text = fit(&note[..shown].join(" · "), usize::from(area.width) - 1);
        buffer.set_string(area.x + 1, area.y, text, palette.style(Role::Caution));
        return;
    }
    if windows.is_empty() {
        buffer.set_string(area.x + 1, area.y, "Best  no shared hours", muted);
        return;
    }
    let shown = windows.len().min(area.height.into());
    for (index, (y, window)) in (area.y..).zip(&windows[..shown]).enumerate() {
        let lead = if index == 0 { " Best  " } else { "       " };
        let more = if index + 1 == shown && shown < windows.len() {
            format!("   +{} more", windows.len() - shown)
        } else {
            String::new()
        };
        let room = usize::from(area.width).saturating_sub(width(lead) + width(&more));
        let mut spans = vec![Span::styled(lead, muted)];
        spans.extend(describe_window(window, state, palette, room));
        spans.push(Span::styled(more, muted));
        buffer.set_line(area.x, y, &Line::from(spans), area.width);
    }
}

/// A meeting window in home time, and at the selected place if that fits in `room`.
fn describe_window(
    window: &ClassifiedWindow,
    state: &AppState,
    palette: &Palette,
    room: usize,
) -> Vec<Span<'static>> {
    let tier = window.tier_name();
    let role = match window.tier {
        WindowTier::Ideal => Role::Good,
        WindowTier::Feasible => Role::Caution,
        WindowTier::LeastBad => Role::Muted,
    };
    let reach = window.reach();
    let clock = |zone: &ZoneHandle, instant| {
        let local = zone.local_time(instant);
        state.session.clock.time(local.time())
    };
    let times = |zone: &ZoneHandle| {
        let (start, end) = (window.start_utc, window.end_utc);
        format!("{}–{}", clock(zone, start), clock(zone, end))
    };
    let home = &state.model.home;
    let mut spans = vec![
        Span::styled(times(home), Style::new().add_modifier(Modifier::BOLD)),
        Span::raw(format!(" {}", state.model.home_label)),
        Span::raw(format!(
            " · {} · {reach} · ",
            format_length(window.duration_minutes)
        )),
        Span::styled(tier, palette.style(role)),
    ];
    let used = |spans: &[Span]| spans.iter().map(Span::width).sum::<usize>();
    if used(&spans) > room {
        spans.remove(1); // times elsewhere on screen are home time too
    }
    if let Some(zone) = state.selected_place() {
        let there = times(&zone.handle);
        if there != times(home) {
            let text = format!("   {there} {}", zone.label);
            if used(&spans) + width(&text) <= room {
                spans.push(Span::styled(text, palette.style(Role::Muted)));
            }
        }
    }
    spans
}

/// One line about the selected place. The least important facts go first when it
/// does not fit.
fn draw_details(buffer: &mut Buffer, area: Rect, state: &AppState, palette: &Palette) {
    let Some(zone) = state.selected_place() else {
        return;
    };
    let mut facts = facts(zone, state, palette);
    let length = |facts: &[Vec<Span>]| {
        let text: usize = facts.iter().flatten().map(Span::width).sum();
        1 + text + 3 * (facts.len() - 1)
    };
    while facts.len() > 1 && length(&facts) > area.width.into() {
        facts.pop();
    }
    let mut spans = vec![Span::raw(" ")];
    for (index, fact) in facts.into_iter().enumerate() {
        if index > 0 {
            spans.push(Span::styled(" · ", palette.style(Role::Muted)));
        }
        spans.extend(fact);
    }
    buffer.set_line(area.x, area.y, &Line::from(spans), area.width);
}

/// What there is to say about a place, most important first.
fn facts(zone: &ResolvedZone, state: &AppState, palette: &Palette) -> Vec<Vec<Span<'static>>> {
    let instant = state.instant();
    let muted = palette.style(Role::Muted);
    let caution = palette.style(Role::Caution);
    let clock = |instant| {
        let local = zone.handle.local_time(instant);
        state.session.clock.time(local.time())
    };
    let name = palette.city(zone.color()).add_modifier(Modifier::BOLD);
    let mut facts = vec![vec![
        Span::styled("▸ ", name),
        Span::styled(zone.label.clone(), name),
    ]];

    let availability = zone.availability(instant, state.shoulder_minutes());
    let (word, role) = table::status(availability, state);
    let next = next_change_of_work(zone, instant).map_or_else(String::new, |change| {
        if availability == Availability::Core {
            format!(" until {}", clock(change))
        } else {
            let minutes = change.duration_since(instant).as_mins();
            let verb = if state.shows_exchanges() {
                "opens"
            } else {
                "core"
            };
            format!(", {verb} in {}", format_length(minutes))
        }
    });
    facts.push(vec![
        Span::styled(word, palette.style(role)),
        Span::styled(next, muted),
    ]);

    let location = locate_place(zone, instant);
    if let Some((weather, is_current)) = weather_text(state, spot(&location), true) {
        let style = if is_current { Style::new() } else { muted };
        facts.push(vec![Span::styled(weather, style)]);
    }
    if location.placement == Placement::Geographic {
        let today = zone.handle.local_time(instant).date();
        let noon = zone
            .handle
            .instant_at(today.to_datetime(Time::midnight() + SignedDuration::from_hours(12)))
            .unwrap_or(instant);
        facts.push(match solar::sun_day(noon, location.lat, location.lon) {
            SunDay::RisesAndSets(rise, set) => vec![
                Span::styled("☼ ", caution),
                Span::raw(clock(rise)),
                Span::styled("  ☾ ", muted),
                Span::raw(clock(set)),
            ],
            SunDay::AlwaysUp => vec![Span::styled("☼ up all day", caution)],
            SunDay::AlwaysDown => vec![Span::styled("☾ down all day", muted)],
        });
    }

    let home = &state.model.home;
    if !state.is_home(zone) {
        let gap =
            |instant| zone.handle.utc_offset_seconds(instant) - home.utc_offset_seconds(instant);
        let word = |gap| match gap {
            0 => "same time as home".to_string(),
            gap => format!("{} from home", format_gap(gap)),
        };
        let mut fact = vec![Span::styled(word(gap(instant)), muted)];
        let next_gap = zone.handle.next_gap_change(home, instant);
        let soon = next_gap.filter(|(when, _)| when.duration_since(instant) < GAP_NOTICE);
        if let Some((when, next)) = soon {
            let date = home.local_time(when).strftime("%d %b");
            let text = format!(", {} from {date}", format_gap(next));
            fact.push(Span::styled(text, caution));
        }
        facts.push(fact);
    }

    if let Some((when, offset)) = zone.handle.next_change(instant) {
        let shift = offset - zone.handle.utc_offset_seconds(instant);
        let date = zone.handle.local_time(when).strftime("%a %d %b %Y");
        facts.push(vec![Span::styled(
            format!("clocks {} {date}", format_gap(shift)),
            muted,
        )]);
    }
    if let Some(iana) = zone.handle.name() {
        facts.push(vec![Span::styled(iana.to_string(), muted)]);
    }
    facts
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

/// When work next starts at a place, or ends if someone is at work. `None` if that
/// is more than a week away.
fn next_change_of_work(zone: &ResolvedZone, instant: Timestamp) -> Option<Timestamp> {
    let at_work = |instant| zone.availability(instant, 0) == Availability::Core;
    let now = at_work(instant);
    let minute = Timestamp::from_second(instant.as_second().div_euclid(60) * 60).ok()?;
    (1..=8 * 24 * 60)
        .map(|ahead| minute + SignedDuration::from_mins(ahead))
        .find(|later| at_work(*later) != now)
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
