//! The table of places, with each one's day as a bar beside it.

use jiff::{SignedDuration, Timestamp};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, BorderType, Widget};

use super::{fit, format_gap, weather_text, width};
use crate::core::model::{BarColor, MinuteClass, ResolvedZone, reach_counts};
use crate::core::timezones::format_utc_offset_short;
use crate::core::windows::Availability;
use crate::tui::map::locations::locate_place;
use crate::tui::map::solar;
use crate::tui::palette::{Capability, FADED, Palette, Role, mix, rgb};
use crate::tui::ribbon;
use crate::tui::state::AppState;
use crate::tui::weather::spot;

/// Rows of the framed table that are neither places nor the overlap row: the frame
/// and the heading.
pub(super) const FRAMED_EXTRA_ROWS: u16 = 3;

/// Narrowest bar worth drawing.
const MIN_BAR: u16 = 12;
/// Least share of the table, in percent, that optional columns leave for the bar.
const BAR_SHARE: u16 = 44;
/// Width of `▸● ` before the name.
const MARKERS: u16 = 3;
/// How bright a place's bar is in each state, as a share of its colour.
const CORE_LEVEL: f64 = 1.0;
const SHOULDER_LEVEL: f64 = 0.42;
const OFF_LEVEL: f64 = 0.13;

/// An optional column. Those listed first are kept longest as the table narrows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Extra {
    Gap,
    /// Only when it is turned on.
    Weather,
    Abbreviation,
    Offset,
    Status,
}

impl Extra {
    const BY_IMPORTANCE: [Self; 5] = [
        Self::Gap,
        Self::Weather,
        Self::Abbreviation,
        Self::Offset,
        Self::Status,
    ];
    /// Left-to-right order on screen.
    const ON_SCREEN: [Self; 5] = [
        Self::Weather,
        Self::Abbreviation,
        Self::Offset,
        Self::Gap,
        Self::Status,
    ];

    fn heading(self) -> &'static str {
        match self {
            Self::Gap => "vs home",
            Self::Weather => "Weather",
            Self::Abbreviation => "Zone",
            Self::Offset => "Offset",
            Self::Status => "Status",
        }
    }

    /// Column width, including the gap after it.
    fn width(self) -> u16 {
        match self {
            Self::Gap => 8,
            Self::Weather => 14,
            Self::Abbreviation => 6,
            Self::Offset | Self::Status => 10,
        }
    }
}

/// Column positions, counted from the left edge of the table.
struct Columns {
    name: u16,
    time: u16,
    sky: u16,
    extras: Vec<(Extra, u16)>,
    bar: u16,
    /// 0 when there is no room for a bar.
    bar_width: u16,
}

impl Columns {
    fn fit(table_width: u16, state: &AppState, framed: bool) -> Self {
        let longest = state
            .model
            .zones
            .iter()
            .map(|zone| width(&zone.label) + if state.is_home(zone) { 2 } else { 0 })
            .max()
            .unwrap_or(0) as u16;
        let clock_width = state.session.clock.time_width();
        // A narrow table gives up some of the name before any of the time.
        let most = if framed {
            18
        } else {
            let room = table_width.saturating_sub(MARKERS + 1 + clock_width);
            room.clamp(7, 14)
        };
        let name_width = longest.clamp(7, most);
        let time = MARKERS + name_width + 1;
        // `Fri 10:30`, or `10:30 +1` where space is short.
        let sky = time + clock_width + if framed { 5 } else { 4 };
        let mut used = sky + 2;
        let wanted_bar = (table_width * BAR_SHARE / 100).max(MIN_BAR);
        let mut kept = Vec::new();
        for extra in Extra::BY_IMPORTANCE {
            if extra == Extra::Weather && state.shown_weather().is_none() {
                continue;
            }
            if used + extra.width() + wanted_bar > table_width {
                // The weather is wide, and the details line has it too.
                if extra == Extra::Weather {
                    continue;
                }
                break;
            }
            used += extra.width();
            kept.push(extra);
        }
        let mut x = sky + 2;
        let mut extras = Vec::with_capacity(kept.len());
        for extra in Extra::ON_SCREEN {
            if kept.contains(&extra) {
                extras.push((extra, x));
                x += extra.width();
            }
        }
        let bar_width = table_width.saturating_sub(x);
        Self {
            name: name_width,
            time,
            sky,
            extras,
            bar: x,
            bar_width: if bar_width < MIN_BAR { 0 } else { bar_width },
        }
    }
}

/// Whether the overlap row is wanted. It says nothing about a single place.
pub(super) fn has_overlap_row(state: &AppState) -> bool {
    state.session.overlap_row && state.display_order.len() > 1
}

/// Draw the table. `framed` adds a border and a heading; without it the table takes
/// one line per place, below a line of hours if there is room. Returns the area of
/// the bars, and the screen line of each row in view.
pub(super) fn render(
    buffer: &mut Buffer,
    area: Rect,
    state: &AppState,
    palette: &Palette,
    framed: bool,
) -> (Rect, Vec<(u16, usize)>) {
    let places = state.display_order.len() as u16;
    let inner = if framed {
        Rect::new(
            area.x + 1,
            area.y + 1,
            area.width.saturating_sub(3),
            area.height.saturating_sub(2),
        )
    } else {
        area
    };
    let heading = framed || inner.height > 3;
    let overlap = has_overlap_row(state) && inner.height > 3;
    let body = Rect {
        y: inner.y + u16::from(heading),
        height: inner
            .height
            .saturating_sub(u16::from(heading) + u16::from(overlap)),
        ..inner
    };
    let shown = places.min(body.height);
    let selected = state.selected_zone as u16;
    let first = selected
        .saturating_sub(shown / 2)
        .min(places.saturating_sub(shown));

    if framed {
        let mut block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(palette.style(Role::Muted));
        if shown < places {
            block = block.title(format!(" {}–{} of {places} ", first + 1, first + shown));
        }
        block.render(area, buffer);
    }

    let columns = Columns::fit(inner.width, state, framed);
    let axis = Axis::new(state, inner.x + columns.bar, columns.bar_width);
    if heading {
        draw_heading(buffer, inner, state, palette, &columns, framed);
        axis.draw_hours(buffer, inner.y, state, palette);
    }
    for (y, row) in (body.y..).zip(first..first + shown) {
        let line = Rect::new(inner.x, y, inner.width, 1);
        let zone = &state.model.zones[state.display_order[usize::from(row)]];
        let selected = row == selected;
        draw_place(
            buffer, line, state, palette, &columns, zone, selected, framed,
        );
        let faded = state.focus && !selected;
        draw_bar(buffer, line.y, state, palette, &axis, zone, faded);
    }
    let overlap_y = body.y + shown;
    if overlap {
        draw_overlap(buffer, inner.x, overlap_y, state, palette, &columns, &axis);
    }
    let end = overlap_y + u16::from(overlap);
    axis.draw_markers(buffer, heading.then_some(inner.y), body.y..end, palette);
    let bars = Rect::new(axis.x, inner.y, axis.width, end - inner.y);
    let rows = (body.y..).zip((first..first + shown).map(usize::from));
    (bars, rows.collect())
}

fn draw_heading(
    buffer: &mut Buffer,
    line: Rect,
    state: &AppState,
    palette: &Palette,
    columns: &Columns,
    framed: bool,
) {
    let style = palette.style(Role::Muted);
    if framed {
        buffer.set_string(line.x + MARKERS, line.y, "Place", style);
        buffer.set_string(line.x + columns.time, line.y, "Time", style);
        for (extra, x) in &columns.extras {
            let heading = match extra {
                // It does not move with the time being looked at.
                Extra::Weather if state.pinned.is_some() => "Now",
                extra => extra.heading(),
            };
            buffer.set_string(line.x + x, line.y, heading, style);
        }
    } else {
        // The hours are home time, so home names them.
        let home = fit(&state.model.home_label, usize::from(columns.name));
        buffer.set_string(line.x + MARKERS, line.y, home, style);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_place(
    buffer: &mut Buffer,
    line: Rect,
    state: &AppState,
    palette: &Palette,
    columns: &Columns,
    zone: &ResolvedZone,
    selected: bool,
    framed: bool,
) {
    let instant = state.instant();
    let home = &state.model.home;
    let local = zone.handle.local_time(instant);
    let today = home.local_time(instant).date();
    // Muted text would fade into the background of the selected row.
    let muted = if selected {
        Style::new()
    } else {
        palette.style(Role::Muted)
    };
    // While another place has the focus, nothing here stands out.
    let faded = state.focus && !selected;
    let tone = |style: Style| if faded { muted } else { style };
    let strong = tone(Style::new().add_modifier(Modifier::BOLD));
    let caution = tone(palette.style(Role::Caution));
    let city = if faded {
        palette.faded_city(zone.color())
    } else {
        palette.city(zone.color())
    };
    if selected {
        let row = Rect {
            width: columns.bar.saturating_sub(1),
            ..line
        };
        let style = palette.style(Role::Selected);
        buffer.set_style(row, style.fg(Color::Reset));
        buffer.set_string(line.x, line.y, "▸", city.add_modifier(Modifier::BOLD));
    }
    let mut put = |x: u16, text: &str, style: Style| {
        buffer.set_stringn(
            line.x + x,
            line.y,
            text,
            usize::from(line.width.saturating_sub(x)),
            style,
        );
    };

    put(1, "●", city);
    let name_style = if selected {
        city.add_modifier(Modifier::BOLD)
    } else {
        city
    };
    put(
        MARKERS,
        &row_label(state, zone, usize::from(columns.name)),
        name_style,
    );

    let days_apart = (local.date() - today).get_days();
    let day_style = if days_apart == 0 { muted } else { caution };
    let clock = state.session.clock;
    let clock_width = clock.time_width();
    let time = clock.time(local.time());
    let time = format!("{time:>0$}", usize::from(clock_width));
    if framed {
        put(columns.time, &local.strftime("%a").to_string(), day_style);
        put(columns.time + 4, &time, strong);
    } else {
        put(columns.time, &time, strong);
        if days_apart != 0 {
            let days = format!("{days_apart:+}");
            put(columns.time + clock_width + 1, &days, day_style);
        }
    }

    let location = locate_place(zone, instant);
    let sun = solar::subsolar(instant);
    if solar::is_night(&sun, location.lat, location.lon) {
        put(columns.sky, "☾", muted);
    } else {
        put(columns.sky, "☼", caution);
    }

    let offset = zone.handle.utc_offset_seconds(instant);
    for (extra, x) in &columns.extras {
        let (text, style) = match extra {
            Extra::Abbreviation => (
                zone.handle.abbreviation(instant).unwrap_or_default(),
                Style::new(),
            ),
            Extra::Offset => (format_utc_offset_short(offset), Style::new()),
            Extra::Weather => {
                let (text, is_current) =
                    weather_text(state, spot(&location), false).unwrap_or_default();
                (text, if is_current { Style::new() } else { muted })
            }
            Extra::Gap if state.is_home(zone) => ("home".to_string(), caution),
            Extra::Gap => match offset - home.utc_offset_seconds(instant) {
                0 => ("same".to_string(), muted),
                gap => (format_gap(gap), Style::new()),
            },
            Extra::Status => {
                let (text, role) =
                    status(zone.availability(instant, state.shoulder_minutes()), state);
                (text.to_string(), palette.style(role))
            }
        };
        put(*x, &text, tone(style));
    }
}

/// How a place's availability is worded and coloured. Exchanges are open or closed.
pub(super) fn status(availability: Availability, state: &AppState) -> (&'static str, Role) {
    let role = match availability {
        Availability::Core => Role::Good,
        Availability::Shoulder => Role::Caution,
        Availability::Off => Role::Muted,
    };
    let word = match availability {
        Availability::Core if state.shows_exchanges() => "open",
        Availability::Off if state.shows_exchanges() => "closed",
        availability => availability.name(),
    };
    (word, role)
}

/// The visible time range laid out over the bar's columns.
struct Axis {
    x: u16,
    width: u16,
    start: Timestamp,
    minutes: i64,
    now: Option<u16>,
    /// The instant being looked at, when it is not now.
    pinned: Option<u16>,
}

impl Axis {
    fn new(state: &AppState, x: u16, width: u16) -> Self {
        let (start, minutes) = state.timeline();
        let column = |instant: Timestamp| {
            let minute = instant.duration_since(start).as_secs().div_euclid(60);
            let in_range = width > 0 && (0..minutes).contains(&minute);
            in_range.then(|| (minute * i64::from(width) / minutes) as u16)
        };
        Self {
            x,
            width,
            start,
            minutes,
            now: column(state.now_utc),
            pinned: state.pinned.and_then(column),
        }
    }

    fn instant(&self, minute: i64) -> Timestamp {
        self.start + SignedDuration::from_mins(minute)
    }

    /// Times at home, as often as fits, leaving gaps for the markers.
    fn draw_hours(&self, buffer: &mut Buffer, y: u16, state: &AppState, palette: &Palette) {
        if self.width == 0 || self.minutes == 0 {
            return;
        }
        let columns_per_minute = f64::from(self.width) / self.minutes as f64;
        let format = state.session.clock;
        // Steps that divide the day evenly. Less than an hour apart, they need minutes.
        let every = [5, 10, 15, 30, 60, 120, 180, 240, 360, 720]
            .into_iter()
            .find(|every| {
                let label = if *every < 60 {
                    format.time_width()
                } else {
                    format.hour_width()
                };
                f64::from(*every) * columns_per_minute >= f64::from(label + 2)
            })
            .unwrap_or(1440);
        let clock = |minute| state.model.home.local_time(self.instant(minute)).time();
        for (minute, time) in ribbon::ticks(self.minutes, every, clock) {
            let column = (minute * i64::from(self.width) / self.minutes) as u16;
            let label = if every < 60 {
                format.time(time)
            } else {
                format.hour(time.hour())
            };
            let end = column + label.len() as u16;
            let hidden = [self.now, self.pinned]
                .into_iter()
                .flatten()
                .any(|marker| (column..end).contains(&marker) || marker + 1 == column);
            if !hidden && end <= self.width {
                let style = palette.style(Role::Muted);
                buffer.set_string(self.x + column, y, label, style);
            }
        }
    }

    /// Mark now, and the time being looked at if that is different, across `rows`.
    fn draw_markers(
        &self,
        buffer: &mut Buffer,
        heading: Option<u16>,
        rows: std::ops::Range<u16>,
        palette: &Palette,
    ) {
        for (column, role, caret) in [
            (self.now, Role::MarkerNow, "▼"),
            (self.pinned, Role::MarkerCursor, "◆"),
        ] {
            let Some(column) = column else {
                continue;
            };
            let x = self.x + column;
            let style = palette.style(role);
            if let Some(y) = heading {
                buffer.set_string(x, y, caret, style);
            }
            for y in rows.clone() {
                // Keeps the background, so the bar shows through.
                buffer.set_string(x, y, "│", style);
            }
        }
    }
}

fn draw_bar(
    buffer: &mut Buffer,
    y: u16,
    state: &AppState,
    palette: &Palette,
    axis: &Axis,
    zone: &ResolvedZone,
    faded: bool,
) {
    let shoulder = state.shoulder_minutes();
    let coverage = ribbon::column_coverage(
        usize::from(axis.width),
        axis.minutes,
        RIBBON_BLUR_CELLS,
        |minute| zone.availability(axis.instant(minute), shoulder),
    );
    let by_city =
        state.session.bar_color == BarColor::City && palette.capability() == Capability::Truecolor;
    for (x, counts) in (axis.x..).zip(coverage) {
        if by_city {
            let theme = palette.theme();
            let [core, shoulder, off] = counts.map(f64::from);
            let level = (core * CORE_LEVEL + shoulder * SHOULDER_LEVEL + off * OFF_LEVEL)
                / (core + shoulder + off)
                * if faded { FADED } else { 1.0 };
            let fill = mix(theme.bar, theme.city(zone.color()), level);
            buffer[(x, y)]
                .set_char(' ')
                .set_style(Style::new().bg(rgb(fill)));
        } else if faded {
            draw_faded_ribbon_cell(buffer, x, y, counts, palette);
        } else {
            draw_ribbon_cell(buffer, x, y, counts, palette);
        }
    }
}

/// A ribbon cell of a place that is out of focus. Sixteen colours have no dimmer
/// green or amber, so there it turns to grey shades.
fn draw_faded_ribbon_cell(
    buffer: &mut Buffer,
    x: u16,
    y: u16,
    counts: [u16; 3],
    palette: &Palette,
) {
    let (symbol, style) = match palette.capability() {
        Capability::Truecolor => {
            let fill = mix(palette.theme().bar, blend_counts(counts, palette), FADED);
            (' ', Style::new().bg(rgb(fill)))
        }
        Capability::Ansi16 | Capability::Monochrome => {
            (mono_shade(counts), palette.style(Role::Muted))
        }
    };
    buffer[(x, y)].set_char(symbol).set_style(style);
}

/// How many places can be reached through the day, and how many are at work now.
fn draw_overlap(
    buffer: &mut Buffer,
    x: u16,
    y: u16,
    state: &AppState,
    palette: &Palette,
    columns: &Columns,
    axis: &Axis,
) {
    let zones = &state.model.zones;
    let shoulder = state.shoulder_minutes();
    let (at_work, _) = reach_counts(zones, state.instant(), shoulder);
    let muted = palette.style(Role::Muted);
    buffer.set_string(x + MARKERS, y, "Overlap", muted);
    let word = if state.shows_exchanges() {
        "open"
    } else {
        "core"
    };
    let count = format!("{at_work}/{} {word}", zones.len());
    let room = usize::from(columns.sky - columns.time);
    buffer.set_stringn(x + columns.time, y, count, room, muted);
    for column in 0..axis.width {
        let minute = (i64::from(column) * 2 + 1) * axis.minutes / (i64::from(axis.width) * 2);
        let (core, reachable) = reach_counts(zones, axis.instant(minute), shoulder);
        let class = ribbon::overlap_class(core, reachable, zones.len());
        draw_overlap_cell(
            buffer,
            axis.x + column,
            y,
            class,
            reachable,
            zones.len(),
            palette,
        );
    }
}

/// A place's row label, marked when it is home.
fn row_label(state: &AppState, zone: &ResolvedZone, columns: usize) -> String {
    if state.is_home(zone) {
        format!("{} ⌂", fit(&zone.label, columns.saturating_sub(2)))
    } else {
        fit(&zone.label, columns)
    }
}

/// Map a [`Availability`] to its palette [`Role`].
fn role_for(state: Availability) -> Role {
    match state {
        Availability::Core => Role::Core,
        Availability::Shoulder => Role::Shoulder,
        Availability::Off => Role::Off,
    }
}

/// Blur radius, in ribbon columns, applied when sampling state coverage: a
/// work-window boundary ramps over roughly `2 * this + 1` columns.
const RIBBON_BLUR_CELLS: f64 = 0.75;

/// Paint one ribbon cell from its per-state coverage counts (Core=0,
/// Shoulder=1, Off=2).
///
/// Truecolor blends the state colours by coverage, so a boundary reads as a
/// smooth multi-cell gradient. Ansi16 can't blend 16 colours, so it fills with
/// the dominant state; monochrome maps the mix onto a shade ramp (`░▒▓█`).
fn draw_ribbon_cell(buffer: &mut Buffer, x: u16, y: u16, counts: [u16; 3], palette: &Palette) {
    let Some(target) = buffer.cell_mut((x, y)) else {
        return;
    };
    match palette.capability() {
        Capability::Monochrome => {
            target.set_char(mono_shade(counts));
            target.set_style(Style::reset());
        }
        Capability::Truecolor => {
            let (r, g, b) = blend_counts(counts, palette);
            target.set_char(' ');
            target.set_style(Style::new().bg(Color::Rgb(r, g, b)));
        }
        Capability::Ansi16 => {
            let st = dominant_state(counts);
            let named = palette.style(role_for(st)).bg.unwrap_or(Color::Reset);
            target.set_char(' ');
            target.set_style(Style::new().bg(named));
        }
    }
}

/// Blend a column's per-state coverage counts into one RGB fill (truecolor).
fn blend_counts(counts: [u16; 3], palette: &Palette) -> (u8, u8, u8) {
    let total: f32 = counts.iter().map(|c| f32::from(*c)).sum();
    if total == 0.0 {
        return (0, 0, 0);
    }
    let mut acc = (0.0f32, 0.0f32, 0.0f32);
    for st in [
        Availability::Core,
        Availability::Shoulder,
        Availability::Off,
    ] {
        let w = f32::from(counts[st.index()]) / total;
        let (r, g, b) = palette.role_rgb(role_for(st)).unwrap_or((0, 0, 0));
        acc.0 += f32::from(r) * w;
        acc.1 += f32::from(g) * w;
        acc.2 += f32::from(b) * w;
    }
    (acc.0 as u8, acc.1 as u8, acc.2 as u8)
}

/// The state holding the most coverage (ties resolve Core > Shoulder > Off).
fn dominant_state(counts: [u16; 3]) -> Availability {
    [
        Availability::Core,
        Availability::Shoulder,
        Availability::Off,
    ]
    .into_iter()
    .max_by_key(|st| counts[st.index()])
    .unwrap_or(Availability::Off)
}

/// Monochrome shade for a column: pure states map to `░`/`▓`/`█`, mixes fall on
/// the ramp (weighting Off=0, Shoulder=1, Core=2) with `▒` as the light step.
fn mono_shade(counts: [u16; 3]) -> char {
    let total = f32::from(counts[0] + counts[1] + counts[2]).max(1.0);
    let level = (f32::from(counts[Availability::Shoulder.index()])
        + f32::from(counts[Availability::Core.index()]) * 2.0)
        / total;
    if level < 0.34 {
        '░'
    } else if level < 0.9 {
        '▒'
    } else if level < 1.5 {
        '▓'
    } else {
        '█'
    }
}

/// Braille dot height (0..=4) for a column's reach fraction; any reach shows at
/// least one dot row so the strip never reads empty where a slot is reachable.
fn braille_height(reach: usize, total: usize) -> u8 {
    if total == 0 || reach == 0 {
        return 0;
    }
    (reach * 4).div_ceil(total).clamp(1, 4) as u8
}

/// A braille glyph filled from the bottom up to `height` rows (both dot cols).
fn braille_bar(height: u8) -> char {
    let bits: u32 = match height {
        0 => 0x00,
        1 => 0xC0,
        2 => 0xE4,
        3 => 0xF6,
        _ => 0xFF,
    };
    char::from_u32(0x2800 + bits).unwrap_or(' ')
}

/// Paint one OVERLAP strip cell as a braille reach-histogram column: dot height
/// encodes how many zones are reachable, colour encodes the meeting tier.
fn draw_overlap_cell(
    buffer: &mut Buffer,
    x: u16,
    y: u16,
    class: MinuteClass,
    reach_count: usize,
    total: usize,
    palette: &Palette,
) {
    let Some(target) = buffer.cell_mut((x, y)) else {
        return;
    };
    let height = braille_height(reach_count, total);
    target.set_char(braille_bar(height));
    match palette.capability() {
        Capability::Monochrome => {
            // No colour: dot height alone carries reach; dim the empty baseline.
            let style = if height == 0 {
                Style::new().add_modifier(Modifier::DIM)
            } else {
                Style::reset()
            };
            target.set_style(style);
        }
        _ => {
            target.set_style(palette.overlap_fg(class, total));
        }
    }
}
