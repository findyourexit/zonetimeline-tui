//! The bottom panel: selected-place facts on the left, best meeting times on the right.
//!
//! Full screens draw both inside one rounded frame. Compact screens and the
//! map-only view use [`draw_best`] and [`draw_details`] without a frame.

use jiff::civil::Time;
use jiff::{SignedDuration, Timestamp};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use crate::core::alerts::format_length;
use crate::core::model::{ClassifiedWindow, ResolvedZone, WindowTier};
use crate::core::timezones::{ZoneHandle, format_utc_offset_short};
use crate::core::windows::Availability;
use crate::tui::map::locations::{Placement, locate_place};
use crate::tui::map::solar::{self, SunDay};
use crate::tui::palette::{Palette, Role};
use crate::tui::state::AppState;
use crate::tui::weather::spot;

use super::table;
use super::{fit, format_gap, weather_text, width};

/// Fewest rows in which the framed panel can be drawn.
pub(super) const MIN_ROWS: u16 = 3;

/// Rows wanted for the framed panel at `width`, border included.
///
/// Sized to fit every fact the current settings can produce and up to five best
/// meeting times, clamped to `5..=8`. Depends only on `width`, settings, and the
/// day's window list so browsing places or moving the clock does not resize it.
pub(super) fn wanted_rows(width: u16, state: &AppState) -> u16 {
    let (left_inner, _) = section_widths(width);
    let usable = usize::from(left_inner.saturating_sub(2));
    let (max_fit_cols, _) = fact_columns_that_fit(usable, state);
    let max_facts: usize = if state.shown_weather().is_some() {
        6
    } else {
        5
    };
    let fact_rows = max_facts.div_ceil(max_fit_cols);
    let best_rows = if state.shows_exchanges() {
        1
    } else {
        state.model.classified_windows().len().clamp(1, 5)
    };
    let body_rows = fact_rows.max(best_rows);
    ((body_rows + 2) as u16).clamp(5, 8)
}

/// Interior widths `(left, right)` of the two framed sections.
fn section_widths(width: u16) -> (u16, u16) {
    let interior = width.saturating_sub(3);
    let right_inner = if interior >= MIN_RIGHT_INNER + 2 {
        (interior * 42 / 100).max(MIN_RIGHT_INNER)
    } else {
        interior / 2
    };
    let left_inner = interior.saturating_sub(right_inner);
    (left_inner, right_inner)
}

/// How many fact columns (1..=3) fit in `usable` width, and the minimum width per column.
fn fact_columns_that_fit(usable: usize, state: &AppState) -> (usize, usize) {
    let clock_extra = usize::from(state.session.clock.time_width().saturating_sub(5)) * 2;
    let min_col_w = 24 + clock_extra;
    let max_fit_cols = (1..=3)
        .rev()
        .find(|&cols| cols * min_col_w + (cols - 1) * FACT_COL_GAP <= usable)
        .unwrap_or(1);
    (max_fit_cols, min_col_w)
}

/// How far ahead a change in the time difference to home is mentioned.
const GAP_NOTICE: SignedDuration = SignedDuration::from_hours(60 * 24);
/// Minimum interior width for the right section so a full window line fits at 76 columns.
const MIN_RIGHT_INNER: u16 = 38;
/// Gap in columns between fact columns on the left.
const FACT_COL_GAP: usize = 2;

/// One labelled piece of information about the selected place.
struct Fact {
    label: &'static str,
    spans: Vec<Span<'static>>,
}

/// Draw the framed two-section panel. Needs at least [`MIN_ROWS`] rows.
pub(super) fn render(buffer: &mut Buffer, area: Rect, state: &AppState, palette: &Palette) {
    if area.height < MIN_ROWS || area.width < 4 {
        return;
    }

    let (left_inner, right_inner) = section_widths(area.width);
    let divider_x = area.x + 1 + left_inner;

    draw_frame(buffer, area, divider_x, palette);

    if let Some(zone) = state.selected_place() {
        let title = format!("▸ {}", zone.label);
        let style = palette.city(zone.color()).add_modifier(Modifier::BOLD);
        draw_title(
            buffer,
            Rect::new(area.x + 1, area.y, left_inner, 1),
            &title,
            style,
            palette,
        );
        draw_facts_grid(
            buffer,
            Rect::new(
                area.x + 2,
                area.y + 1,
                left_inner.saturating_sub(2),
                area.height.saturating_sub(2),
            ),
            zone,
            state,
            palette,
        );
    }

    let right_title = if state.shows_exchanges() {
        "Regular hours"
    } else {
        "Best times to meet"
    };
    draw_title(
        buffer,
        Rect::new(divider_x + 1, area.y, right_inner, 1),
        right_title,
        Style::new().add_modifier(Modifier::BOLD),
        palette,
    );
    draw_best_panel(
        buffer,
        Rect::new(
            divider_x + 2,
            area.y + 1,
            right_inner.saturating_sub(2),
            area.height.saturating_sub(2),
        ),
        state,
        palette,
    );
}

/// The best times to meet, in home time, one per line, without a frame.
pub(super) fn draw_best(buffer: &mut Buffer, area: Rect, state: &AppState, palette: &Palette) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let windows = state.model.classified_windows();
    let muted = palette.style(Role::Muted);
    if state.shows_exchanges() {
        let note = [
            "Regular hours",
            "public holidays and half days not included",
            "M your places",
        ];
        let mut shown = note.len();
        while shown > 2 && width(&note[..shown].join(" · ")) + 1 > usize::from(area.width) {
            shown -= 1;
        }
        let room = usize::from(area.width.saturating_sub(1));
        if room > 0 {
            let text = fit(&note[..shown].join(" · "), room);
            buffer.set_stringn(area.x + 1, area.y, text, room, palette.style(Role::Caution));
        }
        return;
    }
    if windows.is_empty() {
        let room = usize::from(area.width.saturating_sub(1));
        if room > 0 {
            buffer.set_stringn(area.x + 1, area.y, "Best  no shared hours", room, muted);
        }
        return;
    }
    let shown = windows.len().min(usize::from(area.height));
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

/// One line about the selected place, without a frame. The least important facts go
/// first when it does not fit.
pub(super) fn draw_details(buffer: &mut Buffer, area: Rect, state: &AppState, palette: &Palette) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let Some(zone) = state.selected_place() else {
        return;
    };
    let name = palette.city(zone.color()).add_modifier(Modifier::BOLD);
    let mut parts = vec![vec![
        Span::styled("▸ ", name),
        Span::styled(zone.label.clone(), name),
    ]];
    parts.extend(
        build_facts(zone, state, palette, false)
            .into_iter()
            .map(|fact| fact.spans),
    );
    let length = |parts: &[Vec<Span>]| {
        let text: usize = parts.iter().flatten().map(Span::width).sum();
        1 + text + 3 * parts.len().saturating_sub(1)
    };
    while parts.len() > 1 && length(&parts) > usize::from(area.width) {
        parts.pop();
    }
    let mut spans = vec![Span::raw(" ")];
    for (index, part) in parts.into_iter().enumerate() {
        if index > 0 {
            spans.push(Span::styled(" · ", palette.style(Role::Muted)));
        }
        spans.extend(part);
    }
    buffer.set_line(area.x, area.y, &Line::from(spans), area.width);
}

/// Draw the outer rounded border and the vertical divider joining it with `┬` and `┴`.
fn draw_frame(buffer: &mut Buffer, area: Rect, divider_x: u16, palette: &Palette) {
    let style = palette.style(Role::Border);
    let right_x = area.x + area.width - 1;
    let bottom_y = area.y + area.height - 1;

    for x in area.x..=right_x {
        let top = if x == area.x {
            "╭"
        } else if x == right_x {
            "╮"
        } else if x == divider_x {
            "┬"
        } else {
            "─"
        };
        let bottom = if x == area.x {
            "╰"
        } else if x == right_x {
            "╯"
        } else if x == divider_x {
            "┴"
        } else {
            "─"
        };
        buffer.set_stringn(x, area.y, top, 1, style);
        buffer.set_stringn(x, bottom_y, bottom, 1, style);
    }
    for y in (area.y + 1)..bottom_y {
        buffer.set_stringn(area.x, y, "│", 1, style);
        buffer.set_stringn(divider_x, y, "│", 1, style);
        buffer.set_stringn(right_x, y, "│", 1, style);
    }
}

/// Draw a section title on the top border, padded with one space on each side.
fn draw_title(buffer: &mut Buffer, area: Rect, text: &str, style: Style, palette: &Palette) {
    let avail = usize::from(area.width);
    if avail < 3 {
        return;
    }
    let shown = fit(text, avail - 2);
    let shown_w = width(&shown);
    let base = Style::new().fg(palette.base().map_or(Color::Reset, |(fg, _)| fg));
    buffer.set_stringn(area.x, area.y, " ", 1, base);
    buffer.set_stringn(area.x + 1, area.y, &shown, shown_w, base.patch(style));
    buffer.set_stringn(area.x + 1 + shown_w as u16, area.y, " ", 1, base);
}

/// Lay out the selected place's facts in 1 to 3 columns, top to bottom.
fn draw_facts_grid(
    buffer: &mut Buffer,
    area: Rect,
    zone: &ResolvedZone,
    state: &AppState,
    palette: &Palette,
) {
    let rows = usize::from(area.height);
    let usable = usize::from(area.width);
    if rows == 0 || usable == 0 {
        return;
    }

    let facts = build_facts(zone, state, palette, true);
    if facts.is_empty() {
        return;
    }

    let (max_fit_cols, min_col_w) = fact_columns_that_fit(usable, state);
    let needed_cols = facts.len().div_ceil(rows).clamp(1, 3);
    let cols = max_fit_cols.min(needed_cols);
    let col_widths = fact_column_widths(cols, usable, min_col_w);

    let muted = palette.style(Role::Muted);
    let mut col_x = area.x;
    for (col_index, col_w) in col_widths.into_iter().enumerate() {
        let start = col_index * rows;
        if start >= facts.len() {
            break;
        }
        let end = (start + rows).min(facts.len());
        let slice = &facts[start..end];
        let label_w = slice
            .iter()
            .map(|fact| width(fact.label))
            .max()
            .unwrap_or(0);
        let label_gap = if label_w <= 6 && col_w >= label_w + 14 {
            2
        } else {
            1
        };
        let val_offset = label_w + label_gap;

        for (row, fact) in slice.iter().enumerate() {
            let y = area.y + row as u16;
            buffer.set_stringn(col_x, y, fact.label, col_w, muted);
            if col_w > val_offset {
                draw_spans_fit(
                    buffer,
                    col_x + val_offset as u16,
                    y,
                    &fact.spans,
                    col_w - val_offset,
                );
            }
        }
        col_x = col_x.saturating_add((col_w + FACT_COL_GAP) as u16);
    }
}

/// Column widths for `cols` (1..=3) fact columns inside `usable` width.
fn fact_column_widths(cols: usize, usable: usize, min_col_w: usize) -> Vec<usize> {
    match cols {
        1 => vec![usable],
        2 => {
            let inner = usable.saturating_sub(FACT_COL_GAP);
            // Column 2 carries Clocks and Zone, which run longer than Work and Sun.
            let first = (inner * 44 / 100).max(min_col_w).min(38).min(inner);
            vec![first, inner.saturating_sub(first)]
        }
        _ => {
            let inner = usable.saturating_sub(FACT_COL_GAP * 2);
            let base = inner / 3;
            let rem = inner % 3;
            vec![base, base, base + rem]
        }
    }
}

/// Draw the right section of the framed panel: ranked meeting windows or exchange notice.
fn draw_best_panel(buffer: &mut Buffer, area: Rect, state: &AppState, palette: &Palette) {
    let rows = usize::from(area.height);
    let room = usize::from(area.width);
    if rows == 0 || room == 0 {
        return;
    }

    let muted = palette.style(Role::Muted);
    if state.shows_exchanges() {
        let caution = palette.style(Role::Caution);
        let notice = "Public holidays and half days not included";
        let hint = "M for your places";
        if rows >= 2 {
            buffer.set_stringn(area.x, area.y, fit(notice, room), room, caution);
            buffer.set_stringn(area.x, area.y + 1, fit(hint, room), room, muted);
        } else {
            let spans = [
                Span::styled(notice, caution),
                Span::styled(" · ", muted),
                Span::styled(hint, muted),
            ];
            let full_w: usize = spans.iter().map(Span::width).sum();
            if full_w <= room {
                draw_spans_fit(buffer, area.x, area.y, &spans, room);
            } else {
                buffer.set_stringn(area.x, area.y, fit(notice, room), room, caution);
            }
        }
        return;
    }

    let windows = state.model.classified_windows();
    if windows.is_empty() {
        buffer.set_stringn(area.x, area.y, fit("No shared hours", room), room, muted);
        return;
    }

    let shown = windows.len().min(rows);
    let overflow = windows.len().saturating_sub(shown);
    let instant = state.instant();
    let holds = |window: &ClassifiedWindow| instant >= window.start_utc && instant < window.end_utc;
    let mut visible: Vec<&ClassifiedWindow> = windows[..shown].iter().collect();
    if let Some(active) = windows[shown..].iter().find(|window| holds(window))
        && let Some(last) = visible.last_mut()
    {
        *last = active;
    }

    let range_w = usize::from(state.session.clock.time_width()) * 2 + 1;
    let home_label = &state.model.home_label;
    let home_label_w = width(home_label);
    let len_w = visible
        .iter()
        .map(|window| width(&format_length(window.duration_minutes)))
        .max()
        .unwrap_or(0);
    let reach_w = visible
        .iter()
        .map(|window| width(&window.reach()))
        .max()
        .unwrap_or(0);
    let tier_w = visible
        .iter()
        .map(|window| width(window.tier_name()))
        .max()
        .unwrap_or(0);

    let single_more_w = if shown == 1 && overflow > 0 {
        width(&format!("  +{overflow} more"))
    } else {
        0
    };
    let with_home = 2 + range_w + 1 + home_label_w + 2 + len_w + 2 + reach_w + 2 + tier_w;
    let without_home = 2 + range_w + 2 + len_w + 2 + reach_w + 2 + tier_w;
    let show_home = !home_label.is_empty() && with_home + single_more_w <= room;
    let core_w = if show_home { with_home } else { without_home };
    let gap = if core_w <= room { "  " } else { " " };

    let bold = Style::new().add_modifier(Modifier::BOLD);
    let cursor_style = palette.style(Role::MarkerCursor);

    for (index, &window) in visible.iter().enumerate() {
        let y = area.y + index as u16;
        let more = if index + 1 == shown && overflow > 0 {
            format!("  +{overflow} more")
        } else {
            String::new()
        };
        let more_w = width(&more);
        let row_room = room.saturating_sub(more_w);

        let holds_cursor = holds(window);
        let marker = if holds_cursor {
            Span::styled("◆ ", cursor_style)
        } else {
            Span::raw("  ")
        };

        let home_times = format_range(&state.model.home, window, state);
        let mut spans = vec![
            marker,
            Span::styled(format!("{home_times:<range_w$}"), bold),
        ];
        if show_home {
            spans.push(Span::raw(format!(" {home_label}")));
        }
        spans.push(Span::raw(format!(
            "{gap}{:<len_w$}{gap}{:<reach_w$}{gap}",
            format_length(window.duration_minutes),
            window.reach(),
        )));
        spans.push(Span::styled(
            format!("{:<tier_w$}", window.tier_name()),
            palette.style(tier_role(window.tier)),
        ));

        if let Some(zone) = state.selected_place() {
            let there = format_range(&zone.handle, window, state);
            if there != home_times {
                let used: usize = spans.iter().map(Span::width).sum();
                let avail = row_room.saturating_sub(used + 2);
                let there_w = width(&there);
                if avail >= there_w {
                    let full = format!("{there} {}", zone.label);
                    let text = if width(&full) <= avail {
                        full
                    } else if avail >= there_w + 2 {
                        fit(&full, avail)
                    } else {
                        there
                    };
                    spans.push(Span::styled(format!("  {text}"), muted));
                }
            }
        }

        let written = draw_spans_fit(buffer, area.x, y, &spans, row_room);
        if !more.is_empty() && written < room {
            buffer.set_stringn(
                area.x + written as u16,
                y,
                &more,
                room.saturating_sub(written),
                muted,
            );
        }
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
    let role = tier_role(window.tier);
    let reach = window.reach();
    let home = &state.model.home;
    let home_times = format_range(home, window, state);
    let mut spans = vec![
        Span::styled(
            home_times.clone(),
            Style::new().add_modifier(Modifier::BOLD),
        ),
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
        let there = format_range(&zone.handle, window, state);
        if there != home_times {
            let text = format!("   {there} {}", zone.label);
            if used(&spans) + width(&text) <= room {
                spans.push(Span::styled(text, palette.style(Role::Muted)));
            }
        }
    }
    spans
}

/// What there is to say about a place, most important first.
///
/// `framed` selects the concise wording used beside labels in the framed panel;
/// `false` keeps the self-contained phrasing for the single unframed line.
fn build_facts(
    zone: &ResolvedZone,
    state: &AppState,
    palette: &Palette,
    framed: bool,
) -> Vec<Fact> {
    let instant = state.instant();
    let muted = palette.style(Role::Muted);
    let caution = palette.style(Role::Caution);
    let value_style = if framed { Style::new() } else { muted };
    let clock = |at| {
        let local = zone.handle.local_time(at);
        state.session.clock.time(local.time())
    };

    let mut facts = Vec::with_capacity(6);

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
    facts.push(Fact {
        label: "Work",
        spans: vec![
            Span::styled(word, palette.style(role)),
            Span::styled(next, value_style),
        ],
    });

    let location = locate_place(zone, instant);
    if let Some((weather, is_current)) = weather_text(state, spot(&location), true) {
        let style = if is_current { Style::new() } else { muted };
        facts.push(Fact {
            label: "Weather",
            spans: vec![Span::styled(weather, style)],
        });
    }

    if location.placement == Placement::Geographic {
        let today = zone.handle.local_time(instant).date();
        let noon = zone
            .handle
            .instant_at(today.to_datetime(Time::midnight() + SignedDuration::from_hours(12)))
            .unwrap_or(instant);
        let spans = match solar::sun_day(noon, location.lat, location.lon) {
            SunDay::RisesAndSets(rise, set) => vec![
                Span::styled("☼ ", caution),
                Span::raw(clock(rise)),
                Span::styled("  ☾ ", muted),
                Span::raw(clock(set)),
            ],
            SunDay::AlwaysUp => vec![Span::styled("☼ up all day", caution)],
            SunDay::AlwaysDown => vec![Span::styled("☾ down all day", muted)],
        };
        facts.push(Fact {
            label: "Sun",
            spans,
        });
    }

    let home = &state.model.home;
    if state.is_home(zone) {
        if framed {
            facts.push(Fact {
                label: "Home",
                spans: vec![Span::raw("this is home")],
            });
        }
    } else {
        let gap = zone.handle.utc_offset_seconds(instant) - home.utc_offset_seconds(instant);
        let base = match (gap, framed) {
            (0, true) => "same time".to_string(),
            (0, false) => "same time as home".to_string(),
            (gap, true) => format_gap(gap),
            (gap, false) => format!("{} from home", format_gap(gap)),
        };
        let mut spans = vec![Span::styled(base, value_style)];
        let next_gap = zone.handle.next_gap_change(home, instant);
        let soon = next_gap.filter(|(when, _)| when.duration_since(instant) < GAP_NOTICE);
        if let Some((when, next)) = soon {
            let date = home.local_time(when).strftime("%d %b");
            let text = format!(", {} from {date}", format_gap(next));
            spans.push(Span::styled(text, caution));
        }
        facts.push(Fact {
            label: "Home",
            spans,
        });
    }

    if let Some((when, offset)) = zone.handle.next_change(instant) {
        let shift = offset - zone.handle.utc_offset_seconds(instant);
        let date = zone.handle.local_time(when).strftime("%a %d %b %Y");
        let text = if framed {
            format!("{} on {date}", format_gap(shift))
        } else {
            format!("clocks {} {date}", format_gap(shift))
        };
        facts.push(Fact {
            label: "Clocks",
            spans: vec![Span::styled(text, value_style)],
        });
    } else if framed {
        facts.push(Fact {
            label: "Clocks",
            spans: vec![Span::raw("no changes ahead")],
        });
    }

    if framed {
        let zone_info = format_zone_info(&zone.handle, instant);
        if !zone_info.is_empty() {
            facts.push(Fact {
                label: "Zone",
                spans: vec![Span::raw(zone_info)],
            });
        }
    } else if let Some(iana) = zone.handle.name() {
        facts.push(Fact {
            label: "Zone",
            spans: vec![Span::styled(iana.to_string(), muted)],
        });
    }

    facts
}

/// Abbreviation, short UTC offset, and IANA name, skipping anything missing or repeated.
fn format_zone_info(handle: &ZoneHandle, instant: Timestamp) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(3);
    if let Some(abbr) = handle.abbreviation(instant) {
        parts.push(abbr);
    }
    let offset = format_utc_offset_short(handle.utc_offset_seconds(instant));
    if !parts.iter().any(|existing| existing == &offset) {
        parts.push(offset);
    }
    if let Some(iana) = handle.name()
        && !parts.iter().any(|existing| existing == iana)
    {
        parts.push(iana.to_string());
    }
    parts.join(" · ")
}

/// Start and end of `window` formatted in `zone`.
fn format_range(zone: &ZoneHandle, window: &ClassifiedWindow, state: &AppState) -> String {
    let start = state
        .session
        .clock
        .time(zone.local_time(window.start_utc).time());
    let end = state
        .session
        .clock
        .time(zone.local_time(window.end_utc).time());
    format!("{start}–{end}")
}

/// Palette role for a meeting window's quality tier.
fn tier_role(tier: WindowTier) -> Role {
    match tier {
        WindowTier::Ideal => Role::Good,
        WindowTier::Feasible => Role::Caution,
        WindowTier::LeastBad => Role::Muted,
    }
}

/// When work next starts at a place, or ends if someone is at work. `None` if that
/// is more than a week away.
fn next_change_of_work(zone: &ResolvedZone, instant: Timestamp) -> Option<Timestamp> {
    let at_work = |at| zone.availability(at, 0) == Availability::Core;
    let now = at_work(instant);
    let minute = Timestamp::from_second(instant.as_second().div_euclid(60) * 60).ok()?;
    (1..=8 * 24 * 60)
        .map(|ahead| minute + SignedDuration::from_mins(ahead))
        .find(|later| at_work(*later) != now)
}

/// Draw `spans` at `(x, y)`, cutting with `…` to stay within `max_width` columns.
/// Returns the number of columns written.
fn draw_spans_fit(
    buffer: &mut Buffer,
    x: u16,
    y: u16,
    spans: &[Span<'_>],
    max_width: usize,
) -> usize {
    if max_width == 0 {
        return 0;
    }
    let total: usize = spans.iter().map(Span::width).sum();
    if total <= max_width {
        let mut offset = 0usize;
        for span in spans {
            let w = span.width();
            if w == 0 {
                continue;
            }
            buffer.set_stringn(
                x + offset as u16,
                y,
                span.content.as_ref(),
                max_width.saturating_sub(offset),
                span.style,
            );
            offset += w;
        }
        return offset;
    }

    if max_width == 1 {
        let style = spans.first().map_or(Style::new(), |span| span.style);
        buffer.set_stringn(x, y, "…", 1, style);
        return 1;
    }

    let mut budget = max_width - 1;
    let mut offset = 0usize;
    let mut last_style = Style::new();
    for span in spans {
        let w = span.width();
        if w == 0 {
            continue;
        }
        last_style = span.style;
        if w <= budget {
            buffer.set_stringn(
                x + offset as u16,
                y,
                span.content.as_ref(),
                budget,
                span.style,
            );
            offset += w;
            budget -= w;
            if budget == 0 {
                break;
            }
        } else {
            let mut prefix = String::new();
            let mut used = 0usize;
            for ch in span.content.chars() {
                let mut encoded = [0u8; 4];
                let cw = width(ch.encode_utf8(&mut encoded));
                if used + cw > budget {
                    break;
                }
                prefix.push(ch);
                used += cw;
            }
            if !prefix.is_empty() {
                buffer.set_stringn(x + offset as u16, y, &prefix, budget, span.style);
                offset += used;
            }
            break;
        }
    }
    buffer.set_stringn(x + offset as u16, y, "…", 1, last_style);
    offset + 1
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::style::Color;

    use super::*;
    use crate::core::model::{ClockFormat, ComparisonModel, SessionConfig};
    use crate::core::place::Place;
    use crate::tui::palette::Capability;

    fn fixed_now() -> Timestamp {
        "2026-04-01T12:30:00Z".parse().unwrap()
    }

    fn state_with(places: Vec<Place>, clock: ClockFormat) -> AppState {
        let session = SessionConfig {
            places,
            home: Some(Place::new("UTC")),
            clock,
            ..Default::default()
        };
        let now = fixed_now();
        AppState::new(ComparisonModel::build(session, now).unwrap(), now)
    }

    fn sample_places() -> Vec<Place> {
        let mut tokyo = Place::new("Asia/Tokyo");
        tokyo.name = Some("東京 (Tokyo)".to_string());
        vec![
            Place::new("America/Los_Angeles"),
            Place::new("America/New_York"),
            Place::new("Europe/London"),
            tokyo,
        ]
    }

    fn row_text(buffer: &Buffer, y: u16, width: u16) -> String {
        (0..width)
            .map(|x| buffer[(x, y)].symbol())
            .collect::<String>()
    }

    fn assert_frame_intact(buffer: &Buffer, area: Rect) {
        let right = area.x + area.width - 1;
        let bottom = area.y + area.height - 1;

        assert_eq!(buffer[(area.x, area.y)].symbol(), "╭");
        assert_eq!(buffer[(right, area.y)].symbol(), "╮");
        assert_eq!(buffer[(area.x, bottom)].symbol(), "╰");
        assert_eq!(buffer[(right, bottom)].symbol(), "╯");

        let divider_x = ((area.x + 1)..right)
            .find(|&x| buffer[(x, area.y)].symbol() == "┬")
            .expect("top border has divider ┬");
        assert_eq!(buffer[(divider_x, bottom)].symbol(), "┴");

        for x in (area.x + 1)..right {
            if x != divider_x {
                assert_eq!(
                    buffer[(x, bottom)].symbol(),
                    "─",
                    "bottom border broken at x={x} for {area:?}"
                );
            }
        }

        for y in (area.y + 1)..bottom {
            assert_eq!(buffer[(area.x, y)].symbol(), "│");
            assert_eq!(
                buffer[(divider_x, y)].symbol(),
                "│",
                "divider broken at ({divider_x}, {y}) for {area:?}"
            );
            assert_eq!(
                buffer[(divider_x - 1, y)].symbol(),
                " ",
                "fact ran into divider at ({}, {y}) for {area:?}",
                divider_x - 1
            );
            assert_eq!(buffer[(right, y)].symbol(), "│");
            assert_eq!(
                buffer[(right - 1, y)].symbol(),
                " ",
                "right body ran into border at ({}, {y}) for {area:?}",
                right - 1
            );
        }
    }

    #[test]
    fn frame_is_intact_across_widths_heights_cjk_and_12h() {
        let palette = Palette::new(Capability::Truecolor);
        let cases = [
            (ClockFormat::H24, "America/Los_Angeles"),
            (ClockFormat::H12, "America/Los_Angeles"),
            (ClockFormat::H24, "Asia/Tokyo"),
            (ClockFormat::H12, "Asia/Tokyo"),
        ];

        for (clock, target_zone) in cases {
            let mut state = state_with(sample_places(), clock);
            state.selected_zone = state
                .display_order
                .iter()
                .position(|&index| state.model.zones[index].place.zone == target_zone)
                .unwrap();

            for height in 3..=8 {
                for width in 76..=220 {
                    let area = Rect::new(0, 0, width, height);
                    let mut buffer = Buffer::empty(area);
                    render(&mut buffer, area, &state, &palette);
                    assert_frame_intact(&buffer, area);
                }
            }
        }
    }

    #[test]
    fn tiny_areas_never_panic() {
        let state = state_with(sample_places(), ClockFormat::H24);
        let palette = Palette::new(Capability::Truecolor);
        for height in 0..=4 {
            for width in 0..=12 {
                let area = Rect::new(0, 0, width, height);
                let mut buffer = Buffer::empty(area);
                render(&mut buffer, area, &state, &palette);
                draw_best(&mut buffer, area, &state, &palette);
                draw_details(&mut buffer, area, &state, &palette);
            }
        }
    }

    #[test]
    fn monochrome_sets_no_colors() {
        let state = state_with(sample_places(), ClockFormat::H24);
        let palette = Palette::new(Capability::Monochrome);
        let area = Rect::new(0, 0, 120, wanted_rows(120, &state));
        let mut buffer = Buffer::empty(area);
        render(&mut buffer, area, &state, &palette);
        for cell in &buffer.content {
            assert_eq!(cell.fg, Color::Reset);
            assert_eq!(cell.bg, Color::Reset);
        }
    }

    #[test]
    fn right_title_does_not_inherit_border_fg() {
        let state = state_with(sample_places(), ClockFormat::H24);
        let palette = Palette::new(Capability::Truecolor);
        let area = Rect::new(0, 0, 120, wanted_rows(120, &state));
        let mut buffer = Buffer::empty(area);
        render(&mut buffer, area, &state, &palette);

        let border_fg = palette.style(Role::Border).fg.expect("truecolor border fg");
        let divider_x = (1..area.width - 1)
            .find(|&x| buffer[(x, 0)].symbol() == "┬")
            .unwrap();
        let title_start = divider_x + 2;
        let title_len = "Best times to meet".len() as u16;
        for x in title_start..title_start + title_len {
            assert_ne!(
                buffer[(x, 0)].fg,
                border_fg,
                "right title cell at x={x} kept border fg"
            );
        }
    }

    #[test]
    fn exchanges_mode_shows_regular_hours_notice() {
        let mut state = state_with(sample_places(), ClockFormat::H24);
        state.toggle_exchanges();
        let palette = Palette::new(Capability::Truecolor);
        let height = wanted_rows(120, &state);
        let area = Rect::new(0, 0, 120, height);
        let mut buffer = Buffer::empty(area);
        render(&mut buffer, area, &state, &palette);
        let all: String = (0..height)
            .map(|y| row_text(&buffer, y, area.width))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(all.contains("Regular hours"));
        assert!(all.contains("Public holidays and half days not included"));
        assert!(all.contains("M for your places"));
    }

    #[test]
    fn wanted_rows_shows_all_facts_at_80_and_120() {
        let mut state = state_with(sample_places(), ClockFormat::H24);
        state.selected_zone = state
            .display_order
            .iter()
            .position(|&index| state.model.zones[index].place.zone == "America/Los_Angeles")
            .unwrap();
        let palette = Palette::new(Capability::Truecolor);

        for width in [80, 120] {
            let height = wanted_rows(width, &state);
            assert!((5..=8).contains(&height), "width={width} height={height}");
            let area = Rect::new(0, 0, width, height);
            let mut buffer = Buffer::empty(area);
            render(&mut buffer, area, &state, &palette);
            assert_frame_intact(&buffer, area);

            let divider_x = (1..width - 1)
                .find(|&x| buffer[(x, 0)].symbol() == "┬")
                .unwrap();
            let left_body: String = (1..height - 1)
                .map(|y| {
                    (1..divider_x)
                        .map(|x| buffer[(x, y)].symbol())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n");
            for label in ["Work", "Sun", "Home", "Clocks", "Zone"] {
                assert!(
                    left_body.contains(label),
                    "missing {label:?} at width={width}:\n{left_body}"
                );
            }
        }
    }

    #[test]
    fn active_window_past_visible_rows_shows_in_last_row() {
        let mut state = state_with(
            vec![Place::new("Europe/London"), Place::new("America/New_York")],
            ClockFormat::H24,
        );
        let windows = state.model.classified_windows();
        assert!(
            windows.len() >= 3,
            "expected at least 3 windows, got {}",
            windows.len()
        );
        let third = windows[2].clone();
        let hidden = windows.len() - 2;
        state.pinned = Some(third.start_utc);

        let palette = Palette::new(Capability::Truecolor);
        let area = Rect::new(0, 0, 120, 4); // 2 body rows
        let mut buffer = Buffer::empty(area);
        render(&mut buffer, area, &state, &palette);
        assert_frame_intact(&buffer, area);

        let divider_x = (1..area.width - 1)
            .find(|&x| buffer[(x, 0)].symbol() == "┬")
            .unwrap();
        let right_row = |y: u16| -> String {
            ((divider_x + 1)..(area.width - 1))
                .map(|x| buffer[(x, y)].symbol())
                .collect()
        };
        let first_row = right_row(1);
        let last_row = right_row(2);
        let expected_start = state
            .session
            .clock
            .time(state.model.home.local_time(third.start_utc).time());

        assert!(
            !first_row.contains('◆'),
            "first row should not be marked: {first_row:?}"
        );
        assert!(
            last_row.contains('◆'),
            "last row should show ◆: {last_row:?}"
        );
        assert!(
            last_row.contains(&expected_start),
            "last row should show active window starting {expected_start}: {last_row:?}"
        );
        assert!(
            last_row.contains(&format!("+{hidden} more")),
            "last row should keep overflow count: {last_row:?}"
        );
    }

    #[test]
    fn unframed_details_and_best_keep_compact_wording() {
        let mut state = state_with(
            vec![
                Place::new("America/Los_Angeles"),
                Place::new("America/New_York"),
                Place::new("Europe/London"),
            ],
            ClockFormat::H24,
        );
        state.selected_zone = state
            .display_order
            .iter()
            .position(|&index| state.model.zones[index].label == "London")
            .unwrap();
        let palette = Palette::new(Capability::Truecolor);

        let line = Rect::new(0, 0, 160, 1);
        let mut details_buf = Buffer::empty(line);
        draw_details(&mut details_buf, line, &state, &palette);
        let details = row_text(&details_buf, 0, line.width);
        assert!(details.contains("▸ London · core until 17:00"), "{details}");
        assert!(details.contains("+1h from home"), "{details}");
        assert!(details.contains("clocks -1h Sun 25 Oct 2026"), "{details}");

        let mut best_buf = Buffer::empty(line);
        draw_best(&mut best_buf, line, &state, &palette);
        let best = row_text(&best_buf, 0, line.width);
        assert!(best.contains(" Best  "), "{best}");
    }
}
