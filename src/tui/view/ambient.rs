//! Drawing the ambient view: the map, a big clock, and every place on one line.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::{weather_text, width, world};
use crate::core::model::{AmbientMap, ClockFormat};
use crate::core::timezones::format_utc_offset_short;
use crate::tui::ambient::{Ambient, Entry, entries};
use crate::tui::map::locations::locate_place;
use crate::tui::map::solar;
use crate::tui::map::viewport::{Viewport, whole_rows};
use crate::tui::palette::{Palette, Role};
use crate::tui::state::AppState;

/// The place, the clock and the strip of times, with a row clear between them.
const CLOCK_ROWS: u16 = 10;
/// Fewest rows in which the map is worth drawing.
const MIN_MAP_ROWS: u16 = 6;
/// Columns from which digits are twice as wide.
const WIDE_COLUMNS: u16 = 66;

/// Digits of three columns by five rows, one bit per column.
const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b001, 0b001, 0b001],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

pub(super) fn render(
    buffer: &mut Buffer,
    area: Rect,
    ambient: &Ambient,
    state: &AppState,
    palette: &Palette,
) {
    let entries = entries(state);
    let featured = ambient.featured(entries.len());
    let entry = &entries[featured];
    let color = entry
        .row
        .map(|row| state.model.zones[state.display_order[row]].color());
    let strong = color
        .map_or_else(|| palette.style(Role::Heading), |color| palette.city(color))
        .add_modifier(Modifier::BOLD);
    let soft = color.map_or_else(
        || palette.style(Role::Muted),
        |color| palette.faded_city(color),
    );

    let clock_rows = if area.height < CLOCK_ROWS {
        3
    } else {
        CLOCK_ROWS
    };
    let map_rows = whole_rows(area.width).min(area.height.saturating_sub(clock_rows + 1));
    let map_rows = if map_rows < MIN_MAP_ROWS { 0 } else { map_rows };
    let gap = u16::from(map_rows > 0);
    let mut y = area.y + area.height.saturating_sub(map_rows + gap + clock_rows) / 2;
    if map_rows > 0 {
        let map_area = Rect::new(area.x, y, area.width, map_rows);
        let middle = ambient.middle(state, &entries);
        if let Some(map) = Viewport::whole(map_area, middle) {
            let map = map.snapped();
            world::render(buffer, map_area, &map, entry.row, state, palette);
        }
        y += map_rows + gap;
    }

    let bottom = area.bottom();
    let mut line = |y: u16, spans: Vec<Span>| {
        let line = Line::from(spans);
        let x = area.x + area.width.saturating_sub(line.width() as u16) / 2;
        if y < bottom {
            buffer.set_line(x, y, &line, area.width);
        }
    };
    line(
        y,
        headline(entry, ambient, state, palette, area.width, strong),
    );
    let last = y + clock_rows - 1;
    line(
        last,
        strip(&entries, featured, ambient, state, palette, area.width),
    );
    if ambient.shows_keys() && clock_rows == CLOCK_ROWS {
        line(last - 1, keys(ambient, state, palette, area.width));
    }

    let local = entry.zone.local_time(ambient.now());
    let (hour, half) = match state.session.clock {
        ClockFormat::H24 => (format!("{:02}", local.hour()), ""),
        ClockFormat::H12 => (
            ((local.hour() + 11) % 12 + 1).to_string(),
            if local.hour() < 12 { "am" } else { "pm" },
        ),
    };
    let minutes = format!("{hour}:{:02}", local.minute());
    let seconds = format!(":{:02}", local.second());
    if clock_rows < CLOCK_ROWS {
        let mut text = vec![Span::styled(minutes, strong), Span::styled(seconds, soft)];
        if !half.is_empty() {
            text.push(Span::styled(format!(" {half}"), soft));
        }
        line(y + 1, text);
        return;
    }
    let dot = if area.width >= WIDE_COLUMNS { 2 } else { 1 };
    let glyph_width = |glyph: char| if glyph == ':' { dot } else { 3 * dot };
    let text = || {
        let minutes = minutes.chars().map(|glyph| (glyph, strong));
        minutes.chain(seconds.chars().map(|glyph| (glyph, soft)))
    };
    let total: u16 = text().map(|(glyph, _)| glyph_width(glyph) + 1).sum();
    let suffix = if half.is_empty() { 0 } else { 3 };
    let mut x = area.x + area.width.saturating_sub(total - 1 + suffix) / 2;
    for (glyph, style) in text() {
        big_glyph(buffer, area, (x, y + 2), glyph, dot, style);
        x += glyph_width(glyph) + 1;
    }
    buffer.set_stringn(
        x,
        y + 6,
        half,
        usize::from(area.right().saturating_sub(x)),
        soft,
    );
}

fn big_glyph(
    buffer: &mut Buffer,
    area: Rect,
    (x, y): (u16, u16),
    glyph: char,
    dot: u16,
    style: Style,
) {
    let (columns, rows) = match glyph.to_digit(10) {
        Some(digit) => (3, DIGITS[digit as usize]),
        None => (1, [0, 1, 0, 1, 0]),
    };
    for (y, bits) in (y..).zip(rows) {
        for column in 0..columns * dot {
            let is_on = bits >> (columns - 1 - column / dot) & 1 == 1;
            if is_on && area.contains((x + column, y).into()) {
                buffer[(x + column, y)].set_char('█').set_style(style);
            }
        }
    }
}

/// The featured place, its time zone and the date there, as much as fits.
fn headline(
    entry: &Entry,
    ambient: &Ambient,
    state: &AppState,
    palette: &Palette,
    columns: u16,
    strong: Style,
) -> Vec<Span<'static>> {
    let now = ambient.now();
    let offset = format_utc_offset_short(entry.zone.utc_offset_seconds(now));
    let zone = match entry.zone.abbreviation(now) {
        Some(name) if name != "UTC" => format!("{name} {offset}"),
        _ => offset,
    };
    let date = entry.zone.local_time(now).strftime("%a %d %b").to_string();
    let muted = palette.style(Role::Muted);
    let sky = entry.row.map(|row| {
        let zone = &state.model.zones[state.display_order[row]];
        let location = locate_place(zone, now);
        let sun = solar::subsolar(now);
        if solar::is_night(&sun, location.lat, location.lon) {
            "☾ "
        } else {
            "☼ "
        }
    });
    let mut spans = vec![
        Span::styled(sky.unwrap_or_default(), strong),
        Span::styled(entry.label.clone(), strong),
        Span::styled(format!("  {date}"), muted),
        Span::styled(format!("  {zone}"), muted),
    ];
    if let Some((weather, is_current)) = weather_text(state, entry.spot, true) {
        let style = if is_current { Style::new() } else { muted };
        spans.insert(2, Span::styled(format!("  {weather}"), style));
    }
    while spans.len() > 2 && spans.iter().map(Span::width).sum::<usize>() > columns.into() {
        spans.pop();
    }
    spans
}

/// Every place with its time, the featured one first, as many as fit.
fn strip(
    entries: &[Entry],
    featured: usize,
    ambient: &Ambient,
    state: &AppState,
    palette: &Palette,
    columns: u16,
) -> Vec<Span<'static>> {
    const GAP: &str = "   ";
    let mut spans: Vec<Span> = Vec::new();
    let mut room = usize::from(columns).saturating_sub(2);
    for entry in entries[featured..].iter().chain(&entries[..featured]) {
        let local = entry.zone.local_time(ambient.now());
        let time = format!(" {}", state.session.clock.time(local.time()));
        let gap = if spans.is_empty() { "" } else { GAP };
        let needed = gap.len() + width(&entry.label) + width(&time);
        if needed > room {
            break;
        }
        room -= needed;
        let style = entry.row.map_or_else(
            || palette.style(Role::Heading),
            |row| palette.city(state.model.zones[state.display_order[row]].color()),
        );
        spans.push(Span::raw(gap));
        spans.push(Span::styled(entry.label.clone(), style));
        spans.push(Span::raw(time));
    }
    spans
}

fn keys(
    ambient: &Ambient,
    state: &AppState,
    palette: &Palette,
    columns: u16,
) -> Vec<Span<'static>> {
    let map = match state.session.ambient_map {
        AmbientMap::Drift => "map: drift".to_string(),
        AmbientMap::Still => "map: still".to_string(),
        AmbientMap::Follow => {
            let time = state.session.clock.time(state.session.ambient_follow);
            format!("map: {time} in the middle")
        }
    };
    let cycle = if ambient.is_cycling() {
        "cycling"
    } else {
        "cycle"
    };
    let mut keys = vec![
        ("V", "exit"),
        ("←→", "hold a place"),
        ("Space", cycle),
        ("m", map.as_str()),
        ("g", "follow a time"),
        ("q", "quit"),
    ];
    let length = |keys: &[(&str, &str)]| -> usize {
        keys.iter().map(|(k, d)| width(k) + width(d) + 3).sum()
    };
    while keys.len() > 1 && length(&keys) > usize::from(columns) {
        keys.pop();
    }
    keys.into_iter()
        .flat_map(|(key, description)| {
            [
                Span::styled(key.to_string(), palette.style(Role::KeyHint)),
                Span::styled(format!(" {description}  "), palette.style(Role::Muted)),
            ]
        })
        .collect()
}
