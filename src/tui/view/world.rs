//! The world map: land coloured by time, day and night, and a dot per place.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

use jiff::Timestamp;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

use super::{day_and_time, width};
use crate::core::model::{FULL_NIGHT_SHADE, LandColor, MapLabels, ResolvedZone};
use crate::core::timezones::{ZoneHandle, format_utc_offset_short, parse_zone};
use crate::tui::map::locations::{Placement, ZoneLocation, locate, locate_place, wrap_lon};
use crate::tui::map::solar::{self, SunPosition};
use crate::tui::map::viewport::Viewport;
use crate::tui::map::zone_grid::{CELLS_PER_DEGREE, COLUMNS, LAT_MAX, ROWS, ZoneGrid};
use crate::tui::palette::{Capability, FADED, Palette, Role, mix, rgb};
use crate::tui::state::AppState;

/// Map rows from which labels have a second line, with the time or time zone.
const DETAIL_LABEL_ROWS: u16 = 18;
/// Map rows from which every place is named, not only the selected one.
const NAME_LABEL_ROWS: u16 = 8;
/// How much of its colour land keeps at night.
const NIGHT_LAND: f64 = 0.5;
/// How much of its colour land keeps when it only takes that of the closest place.
const CLOSEST_LAND: f64 = 0.45;
/// Share of a dot's area that must be land, in percent.
const LAND_THRESHOLD: usize = 40;
/// Map height from which the top and bottom rows soften into the surface behind it.
const EDGE_FADE_MIN_ROWS: u16 = 12;
/// Blend towards the surface background on the top and second-to-last map rows.
const EDGE_FADE_INNER: f64 = 0.35;
/// Blend towards the surface background on the bottom map row.
const EDGE_FADE_OUTER: f64 = 0.70;

/// Draw `map` in `area`, with the place on the row `marked` standing out. Returns
/// where each place's dot and label are, and its row.
pub(super) fn render(
    buffer: &mut Buffer,
    area: Rect,
    map: &Viewport,
    marked: Option<usize>,
    state: &AppState,
    palette: &Palette,
) -> Vec<(Rect, usize)> {
    let sun = solar::subsolar(state.instant());
    draw_land(buffer, area, map, &sun, state, palette);
    if let Some((x, y)) = map.cell_of(sun.lat, sun.lon) {
        draw_text(buffer, x, y, "☼", palette.style(Role::Caution));
    }
    draw_places(buffer, area, map, marked, state, palette)
}

fn draw_land(
    buffer: &mut Buffer,
    area: Rect,
    map: &Viewport,
    sun: &SunPosition,
    state: &AppState,
    palette: &Palette,
) {
    let land = LandShape::in_view(map);
    let colors = zone_colors(state);
    let theme = palette.theme();
    let surface = palette.background();
    let shade = f64::from(state.session.night_shade) / f64::from(FULL_NIGHT_SHADE);
    for y in area.top()..area.bottom() {
        let fade = edge_fade(y, area);
        for x in area.left()..area.right() {
            let (lat, lon) = map.point_at(x, y);
            let night = 1.0 - solar::daylight(sun, lat, lon);
            let daylight = 1.0 - night * shade;
            let here = map
                .contains(x, y)
                .then(|| land.cell(x - map.cells.x, y - map.cells.y))
                .flatten();
            let glyph = here.map_or(' ', |(dots, _)| braille(dots));
            let color = here.and_then(|(_, zone)| colors[zone]);
            let style = match palette.capability() {
                Capability::Truecolor => {
                    let sky = mix(theme.night, theme.day, daylight);
                    let (land, share) = match color {
                        Some(tint) if tint.exact => (theme.city(tint.color), 1.0),
                        Some(tint) => (theme.city(tint.color), CLOSEST_LAND),
                        None => (theme.land, 1.0),
                    };
                    let in_focus = !state.focus || color.is_some_and(|tint| tint.focused);
                    let share = if in_focus { share } else { share * FADED };
                    let strength = share * (NIGHT_LAND + (1.0 - NIGHT_LAND) * daylight);
                    let mut fg = mix(sky, land, strength);
                    let mut bg = sky;
                    if let Some(surface) = surface.filter(|_| fade > 0.0) {
                        fg = mix(fg, surface, fade);
                        bg = mix(bg, surface, fade);
                    }
                    Style::new().fg(rgb(fg)).bg(rgb(bg))
                }
                Capability::Ansi16 | Capability::Monochrome => {
                    // Dimming means night here, so only an exact match is coloured.
                    let style = match color {
                        Some(tint) if tint.exact && (tint.focused || !state.focus) => {
                            palette.city(tint.color)
                        }
                        _ => palette.style(Role::Muted),
                    };
                    if shade > 0.0 && night > 0.5 {
                        style.add_modifier(Modifier::DIM)
                    } else {
                        style.remove_modifier(Modifier::DIM)
                    }
                }
            };
            if let Some(cell) = buffer.cell_mut((x, y)) {
                cell.set_char(glyph).set_style(style);
            }
        }
    }
}

/// How much a row blends towards the surface background to soften the map's edge.
fn edge_fade(y: u16, area: Rect) -> f64 {
    if area.height < EDGE_FADE_MIN_ROWS {
        0.0
    } else if y == area.bottom() - 1 {
        EDGE_FADE_OUTER
    } else if y == area.top() || y == area.bottom() - 2 {
        EDGE_FADE_INNER
    } else {
        0.0
    }
}

/// The place whose colour a piece of land takes.
#[derive(Clone, Copy)]
struct Tint {
    color: u8,
    /// Clocks show the same time there. Otherwise this is only the closest place.
    exact: bool,
    /// It is the place that has the focus.
    focused: bool,
}

/// The place to colour each of the grid's zones by, or `None` to leave it neutral.
/// Includes a final `None` entry for [`ZoneGrid::no_zone`].
///
/// Among places at the same time, the one in focus wins, then the one in the very
/// same zone, then the nearest.
fn zone_colors(state: &AppState) -> Vec<Option<Tint>> {
    const DAY: i32 = 24 * 60 * 60;
    let instant = state.instant();
    let places: Vec<_> = state
        .model
        .zones
        .iter()
        .enumerate()
        .map(|(index, zone)| {
            (
                zone.handle.name(),
                zone.handle.utc_offset_seconds(instant),
                locate_place(zone, instant),
                zone.color(),
                state.focus && index == state.selected_index(),
            )
        })
        .collect();
    let mut colors: Vec<Option<Tint>> = land_zones()
        .iter()
        .map(|(handle, location)| {
            let offset = handle.utc_offset_seconds(instant);
            let (_, tint) = places
                .iter()
                .map(|(name, theirs, position, color, focused)| {
                    // Clocks go round, so 23 hours apart is as close as one.
                    let gap = (theirs - offset).rem_euclid(DAY);
                    let tint = Tint {
                        color: *color,
                        exact: *theirs == offset,
                        focused: *focused,
                    };
                    let rank = (
                        !tint.exact,
                        gap.min(DAY - gap),
                        !focused,
                        *name != handle.name(),
                    );
                    ((rank, distance(position, location)), tint)
                })
                .min_by(|((a, a_far), _), ((b, b_far), _)| a.cmp(b).then(a_far.total_cmp(b_far)))?;
            (tint.exact || state.session.land_color == LandColor::Closest).then_some(tint)
        })
        .collect();
    // Land where no time is kept stays neutral under both LandColor settings.
    colors.resize(ZoneGrid::get().no_zone() + 1, None);
    colors
}

/// Handle and position of each of the grid's zones.
fn land_zones() -> &'static [(ZoneHandle, ZoneLocation)] {
    static ZONES: OnceLock<Vec<(ZoneHandle, ZoneLocation)>> = OnceLock::new();
    ZONES.get_or_init(|| {
        ZoneGrid::get()
            .names()
            .iter()
            .map(|name| {
                let handle = parse_zone(name).unwrap_or(ZoneHandle::UTC);
                let location = locate(&handle, Timestamp::UNIX_EPOCH);
                (handle, location)
            })
            .collect()
    })
}

/// Rough distance between two points, for comparing only.
fn distance(a: &ZoneLocation, b: &ZoneLocation) -> f64 {
    let narrowing = ((a.lat + b.lat) / 2.0).to_radians().cos();
    (wrap_lon(a.lon - b.lon) * narrowing).hypot(a.lat - b.lat)
}

/// Land in one view: the braille dots of each cell, and the zone most of them are in.
struct LandShape {
    view: Viewport,
    cells: Vec<Option<(u8, usize)>>,
}

impl LandShape {
    /// The land in this view, kept from the last frame when the view is the same.
    fn in_view(view: &Viewport) -> Rc<Self> {
        thread_local! {
            static LAST: RefCell<Option<Rc<LandShape>>> = const { RefCell::new(None) };
        }
        LAST.with_borrow_mut(|last| match last {
            Some(shape) if shape.view == *view => Rc::clone(shape),
            _ => Rc::clone(last.insert(Rc::new(Self::new(view)))),
        })
    }

    fn new(view: &Viewport) -> Self {
        let grid = ZoneGrid::get();
        let (columns, rows) = (view.cells.width, view.cells.height);
        let (dots_across, dots_down) = (usize::from(columns) * 2, usize::from(rows) * 4);
        let west = (view.west + 180.0).rem_euclid(360.0);
        let north = (LAT_MAX - view.north).max(0.0);
        let edge = |dot: usize, dots: usize, from: f64, degrees: f64| {
            (from + (dot as f64 / dots as f64) * degrees) * CELLS_PER_DEGREE
        };
        // The part of the grid that a dot covers, in cells. Never empty.
        let lon_span = |dot: usize| {
            let start = edge(dot, dots_across, west, view.lon_span).floor() as usize;
            let end = (edge(dot + 1, dots_across, west, view.lon_span).ceil() as usize)
                .clamp(start + 1, start + COLUMNS);
            start..end
        };
        let lat_span = |dot: usize| {
            let start = (edge(dot, dots_down, north, view.lat_span).floor() as usize).min(ROWS - 1);
            let end = (edge(dot + 1, dots_down, north, view.lat_span).ceil() as usize)
                .clamp(start + 1, ROWS);
            start..end
        };
        let mut cells = Vec::with_capacity(usize::from(columns) * usize::from(rows));
        for row in 0..usize::from(rows) {
            for column in 0..usize::from(columns) {
                let mut dots = 0u8;
                let mut votes: Vec<(usize, usize)> = Vec::new();
                for (dx, bits) in DOT_BITS.iter().enumerate() {
                    let across = lon_span(column * 2 + dx);
                    for (dy, bit) in bits.iter().enumerate() {
                        let down = lat_span(row * 4 + dy);
                        let area = across.len() * down.len();
                        let mut land = 0;
                        for zone in down
                            .flat_map(|r| across.clone().map(move |c| (r, c)))
                            .filter_map(|(r, c)| grid.zone_of_cell(r, c % COLUMNS))
                        {
                            land += 1;
                            match votes.iter_mut().find(|(voted, _)| *voted == zone) {
                                Some((_, count)) => *count += 1,
                                None => votes.push((zone, 1)),
                            }
                        }
                        if land * 100 >= area * LAND_THRESHOLD {
                            dots |= bit;
                        }
                    }
                }
                let zone = votes.into_iter().max_by_key(|(_, count)| *count);
                cells.push(zone.filter(|_| dots != 0).map(|(zone, _)| (dots, zone)));
            }
        }
        Self { view: *view, cells }
    }

    fn cell(&self, column: u16, row: u16) -> Option<(u8, usize)> {
        let columns = usize::from(self.view.cells.width);
        self.cells[usize::from(row) * columns + usize::from(column)]
    }
}

/// Braille bit of each dot in a cell, by column then row.
const DOT_BITS: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];

fn braille(dots: u8) -> char {
    char::from_u32(0x2800 + u32::from(dots)).unwrap_or(' ')
}

/// The second line of a label: the local time, or the time zone.
fn label_detail(state: &AppState, zone: &ResolvedZone) -> String {
    match state.session.map_labels {
        MapLabels::Time => day_and_time(state, &zone.handle),
        MapLabels::Zone => {
            let instant = state.instant();
            let offset = format_utc_offset_short(zone.handle.utc_offset_seconds(instant));
            match zone.handle.abbreviation(instant) {
                Some(name) if name != "UTC" => format!("{name} {offset}"),
                _ => offset,
            }
        }
    }
}

/// Draw a dot for every place in view, and labels where they fit without
/// overlapping. Returns where they are, dots first, with the row of each.
fn draw_places(
    buffer: &mut Buffer,
    area: Rect,
    map: &Viewport,
    marked: Option<usize>,
    state: &AppState,
    palette: &Palette,
) -> Vec<(Rect, usize)> {
    let instant = state.instant();
    // Selected first, so its label gets the best spot.
    let mut order: Vec<usize> = (0..state.display_order.len()).collect();
    order.sort_by_key(|&row| Some(row) != marked);
    let places: Vec<_> = order
        .into_iter()
        .filter_map(|row| {
            let zone = &state.model.zones[state.display_order[row]];
            let location = locate_place(zone, instant);
            let cell = map.cell_of(location.lat, location.lon)?;
            Some((zone, location, cell, row))
        })
        .collect();

    let mut marks: Vec<(Rect, usize)> = places
        .iter()
        .map(|(_, _, (x, y), row)| (Rect::new(*x, *y, 1, 1), *row))
        .collect();
    let mut taken: Vec<Rect> = marks.iter().map(|(area, _)| *area).collect();
    for (zone, _, cell, row) in &places {
        let selected = Some(*row) == marked;
        let rows = map.cells.height;
        if rows < NAME_LABEL_ROWS && !selected {
            continue;
        }
        let detail = label_detail(state, zone);
        let mut lines = vec![zone.label.as_str()];
        if rows >= DETAIL_LABEL_ROWS && detail != zone.label {
            lines.push(&detail);
        }
        let spot = loop {
            match label_spot(area, *cell, &lines, &taken) {
                None if lines.len() > 1 => lines.truncate(1),
                spot => break spot,
            }
        };
        let Some(spot) = spot else {
            continue;
        };
        taken.push(spot);
        marks.push((spot, *row));
        // Blank the land behind the label, one cell either side.
        for position in spot.positions() {
            buffer[position].set_char(' ');
        }
        let faded = state.focus && !selected;
        let mut name = if faded {
            palette.faded_city(zone.color())
        } else {
            palette.city(zone.color()).add_modifier(Modifier::BOLD)
        };
        if selected {
            name = name.add_modifier(Modifier::UNDERLINED);
        }
        let small = match palette.capability() {
            _ if faded => palette.style(Role::Muted),
            Capability::Truecolor => Style::new().fg(rgb(palette.theme().detail)),
            Capability::Ansi16 | Capability::Monochrome => Style::new(),
        };
        for (y, (line, style)) in (spot.y..).zip(lines.iter().zip([name, small])) {
            draw_text(buffer, spot.x + 1, y, line, style);
        }
    }

    for (zone, location, (x, y), row) in places.iter().rev() {
        let selected = Some(*row) == marked;
        let glyph = match location.placement {
            _ if selected => "◉",
            Placement::Geographic => "●",
            Placement::Offset => "○",
        };
        let style = if state.focus && !selected {
            palette.faded_city(zone.color())
        } else {
            palette.city(zone.color()).add_modifier(Modifier::BOLD)
        };
        draw_text(buffer, *x, *y, glyph, style);
    }
    marks
}

/// Where to put a label for the dot at `(x, y)`, padded by a cell either side.
fn label_spot(area: Rect, (x, y): (u16, u16), lines: &[&str], taken: &[Rect]) -> Option<Rect> {
    let w = lines.iter().map(|line| width(line)).max()? as i32 + 2;
    let h = lines.len() as i32;
    let (x, y) = (i32::from(x), i32::from(y));
    [
        (x + 1, y),         // right
        (x - w, y),         // left
        (x + 1, y - h + 1), // right, ending level with the dot
        (x - w, y - h + 1), // left, ending level with the dot
        (x - w / 2, y + 1), // below
        (x - w / 2, y - h), // above
        (x + 1, y + 1),     // below right
        (x - w, y + 1),     // below left
        (x + 1, y - h),     // above right
        (x - w, y - h),     // above left
    ]
    .into_iter()
    .filter(|&(x, y)| {
        x >= i32::from(area.left())
            && y >= i32::from(area.top())
            && x + w <= i32::from(area.right())
            && y + h <= i32::from(area.bottom())
    })
    .map(|(x, y)| Rect::new(x as u16, y as u16, w as u16, h as u16))
    .find(|spot| !taken.iter().any(|other| other.intersects(*spot)))
}

/// Write over the map, keeping its background and dropping the land's styling.
fn draw_text(buffer: &mut Buffer, x: u16, y: u16, text: &str, style: Style) {
    let style = Style::new()
        .fg(Color::Reset)
        .remove_modifier(Modifier::DIM)
        .patch(style);
    buffer.set_string(x, y, text, style);
}
