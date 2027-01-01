//! The help overlay and the dialogs drawn over the main screen.

use jiff::Timestamp;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, Clear, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, StatefulWidget,
    Widget,
};

use super::{day_and_time_at, fit};
use crate::core::alerts::format_length;
use crate::core::cities::Candidate;
use crate::core::model::ClockFormat;
use crate::core::windows::{WEEK, Weekdays, day_name};
use crate::tui::forms::{CandidateText, Modal, OnlineSearch, describe};
use crate::tui::palette::{Palette, Role};
use crate::tui::state::AppState;
use crate::updates;

pub(super) fn render_help(buffer: &mut Buffer, area: Rect, state: &AppState, palette: &Palette) {
    let key_style = palette.style(Role::KeyHint);
    let desc_style = palette.style(Role::Label);

    let news: (&str, &[(&str, &str)]) = ("What's new", &[("", updates::WHATS_NEW)]);
    let mut sections: Vec<(&str, &[(&str, &str)])> = vec![
        (
            "Time",
            &[
                ("\u{2190}/\u{2192}  h/l", "Earlier / later by one step"),
                ("Shift \u{2190}/\u{2192}", "One hour"),
                ("PgUp / PgDn", "One day"),
                ("b / B", "Next / previous best time"),
                ("g", "Go to a time or date"),
                ("n", "Back to now"),
                ("[ / ]", "Zoom the timeline out / in"),
                ("t", "12-hour or 24-hour clock"),
            ],
        ),
        (
            "Places",
            &[
                ("\u{2191}/\u{2193}  j/k", "Select"),
                ("Enter", "Focus: fade the other places"),
                ("a / x", "Add / remove"),
                ("e", "Edit working hours and days"),
                ("w", "Next preset of working hours"),
                ("D", "Clock changes ahead"),
                ("A", "Alerts and timers"),
                ("M", "Stock exchanges / your places"),
                ("*", "Set or clear home"),
                ("o", "Cycle sort order"),
                ("J / K", "Move down / up (Manual)"),
            ],
        ),
        (
            "Display",
            &[
                ("m", "Map and table / map / table"),
                ("V", "Ambient view: a big clock"),
                ("W", "Weather: °C, °F or off"),
                ("- / +", "Zoom map out (whole world) / in"),
                ("Ctrl + arrows", "Move the map (or Alt)"),
                ("0", "Reset both zooms"),
                ("T", "Next theme"),
                ("L", "Map labels: time or time zone"),
                ("N", "Night shading on the map"),
                ("O", "Show or hide the overlap row"),
            ],
        ),
        (
            "General",
            &[
                ("Mouse", "Click, drag or scroll"),
                ("s", "Keep this list and view"),
                ("q", "Quit"),
            ],
        ),
    ];
    sections.insert(if state.updated { 0 } else { sections.len() }, news);
    let mut lines: Vec<Line> = Vec::new();
    for (title, keys) in sections {
        if !lines.is_empty() {
            lines.push(Line::from(""));
        }
        lines.push(Line::from(Span::styled(
            format!(" {title}"),
            palette.style(Role::Heading),
        )));
        for (key, description) in keys {
            // A line without a key is a link, and needs the room.
            let key = match key.len() {
                0 => " ".to_string(),
                _ => format!("  {key:<14}"),
            };
            lines.push(Line::from(vec![
                Span::styled(key, key_style),
                Span::styled(*description, desc_style),
            ]));
        }
    }

    // Rows left inside the border, with a row clear above and below it.
    let room = usize::from(area.height.saturating_sub(4)).max(1);
    if lines.len() > room {
        // Only the keys themselves, without headings or gaps.
        lines.retain(|line| line.spans.len() > 1);
    }
    let content_height = lines.len().min(room) as u16 + 2; // +2 for borders
    let pages = lines.len().div_ceil(room);
    let page = state.help_page % pages;
    let hint = if pages > 1 {
        format!(" {}/{pages}  Space more  Esc close ", page + 1)
    } else {
        " Esc or ? to close ".to_string()
    };
    let lines: Vec<Line> = lines.into_iter().skip(page * room).take(room).collect();
    let popup = centered_rect(area, 54, content_height);
    Clear.render(popup, buffer);
    Paragraph::new(lines)
        .block(
            Block::bordered()
                .border_style(palette.style(Role::Border))
                .title(Span::styled(" Help ", palette.style(Role::Heading)))
                .title_bottom(
                    Line::from(Span::styled(hint, palette.style(Role::Muted))).right_aligned(),
                ),
        )
        .render(popup, buffer);
}

pub(super) fn render_modal(buffer: &mut Buffer, area: Rect, state: &AppState, palette: &Palette) {
    let Some(modal) = &state.modal else {
        return;
    };

    match modal {
        Modal::AddZone {
            input,
            results,
            selected,
            scroll_offset,
            online,
        } => render_add_zone_picker(
            buffer,
            area,
            input,
            results,
            state.now_utc,
            state.session.clock,
            *selected,
            *scroll_offset,
            online,
            state.offline.is_none(),
            palette,
        ),
        Modal::EditWindow {
            zone_index,
            active_pane,
            start_selected,
            start_scroll_offset,
            end_selected,
            end_scroll_offset,
            days,
            hours,
        } => render_edit_window(
            buffer,
            area,
            state,
            *zone_index,
            active_pane,
            *start_selected,
            *start_scroll_offset,
            *end_selected,
            *end_scroll_offset,
            *days,
            hours.windows().len() > 1,
            palette,
        ),
        Modal::GoTo { input, error } => {
            let hints = [
                format!(
                    "15:30  3pm  2027-03-28 09:00   time in {}",
                    state.model.home_label
                ),
                "15:30z   UTC      +2h  -45m  +1d   relative".to_string(),
                String::new(),
                "Enter go   empty = back to now   Esc cancel".to_string(),
            ];
            render_text_box(
                buffer,
                area,
                "Go to",
                input,
                error.as_deref(),
                &hints,
                palette,
            );
        }
        Modal::NewAlert { input, error } => {
            let hints = [
                "9am Tokyo       every day at 09:00 in Tokyo",
                "open New York   when working hours start there",
                "close NYSE      when that exchange closes",
                "in 25m          a one-off timer",
                "",
                "Enter add   Esc back",
            ]
            .map(str::to_string);
            let error = error.as_deref();
            render_text_box(buffer, area, "New alert", input, error, &hints, palette);
        }
        Modal::Follow { input, error } => {
            let hints = [
                "09:00 keeps the places where it is 9 in the",
                "morning by the sun in the middle of the map",
                "",
                "Enter follow   Esc cancel",
            ]
            .map(str::to_string);
            let error = error.as_deref();
            render_text_box(buffer, area, "Follow a time", input, error, &hints, palette);
        }
        Modal::Alerts { selected } => render_alerts(buffer, area, state, *selected, palette),
    }
}

/// A box to type one line into, with hints below.
fn render_text_box(
    buffer: &mut Buffer,
    area: Rect,
    title: &str,
    input: &str,
    error: Option<&str>,
    hints: &[String],
    palette: &Palette,
) {
    let popup = centered_rect(area, 60, hints.len() as u16 + 4);
    Clear.render(popup, buffer);
    let muted = palette.style(Role::Muted);
    let mut lines = vec![
        Line::from(vec![
            Span::styled("> ", palette.style(Role::KeyHint)),
            Span::raw(input),
            Span::styled("_", muted),
        ]),
        Line::from(Span::styled(
            error.unwrap_or_default(),
            palette.style(Role::Caution),
        )),
    ];
    lines.extend(
        hints
            .iter()
            .map(|hint| Line::from(Span::styled(hint.as_str(), muted))),
    );
    Paragraph::new(lines)
        .block(
            Block::bordered()
                .border_style(palette.style(Role::Border))
                .title(title),
        )
        .render(popup, buffer);
}

/// The alerts, then the timers with the time they have left.
fn render_alerts(
    buffer: &mut Buffer,
    area: Rect,
    state: &AppState,
    selected: usize,
    palette: &Palette,
) {
    let muted = palette.style(Role::Muted);
    let clock = state.session.clock;
    let alerts = state
        .session
        .alerts
        .iter()
        .map(|alert| alert.describe(clock));
    let timers = state.timers.iter().map(|timer| {
        let seconds = timer.ends.duration_since(Timestamp::now()).as_secs();
        format!(
            "Timer: {} left, until {}",
            format_length((seconds.max(0) + 59) / 60),
            day_and_time_at(state, &state.model.home, timer.ends),
        )
    });
    let items: Vec<String> = alerts.chain(timers).collect();

    let notes = [
        "Alerts only go off while ztl is open.",
        "n new   x delete   \u{2191}\u{2193} select   Esc close",
    ];
    let wanted = items.len().max(1) as u16 + 5;
    let popup = centered_rect(area, 60, wanted);
    Clear.render(popup, buffer);
    let block = Block::bordered()
        .border_style(palette.style(Role::Border))
        .title(" Alerts ");
    let inner = block.inner(popup);
    block.render(popup, buffer);
    let room = usize::from(inner.height).saturating_sub(3).max(1);
    let columns = usize::from(inner.width);
    if items.is_empty() {
        buffer.set_stringn(
            inner.x + 1,
            inner.y,
            "None yet. Press n to add one.",
            columns,
            muted,
        );
    }
    let first = (selected + 1).saturating_sub(room);
    for (y, (index, text)) in (inner.y..).zip(items.iter().enumerate().skip(first).take(room)) {
        let style = if index == selected {
            palette.style(Role::Selected)
        } else {
            Style::new()
        };
        let text = fit(text, columns.saturating_sub(3));
        buffer.set_stringn(
            inner.x,
            y,
            format!(" \u{266a} {text:<columns$}"),
            columns,
            style,
        );
    }
    for (y, note) in (inner.bottom().saturating_sub(2).max(inner.y + 1)..inner.bottom()).zip(notes)
    {
        buffer.set_stringn(inner.x + 1, y, note, columns.saturating_sub(1), muted);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_edit_window(
    buffer: &mut Buffer,
    area: Rect,
    state: &AppState,
    zone_index: usize,
    active_pane: &crate::tui::forms::Pane,
    start_selected: usize,
    start_scroll_offset: usize,
    end_selected: usize,
    end_scroll_offset: usize,
    days: Weekdays,
    has_breaks: bool,
    palette: &Palette,
) {
    use crate::tui::forms::{Pane, TIME_SLOTS, format_time_slot};

    let clock = state.session.clock;
    let popup_width: u16 = 60;
    let list_visible_rows: u16 = 7;
    // height: 1 top border + 1 blank + list_visible_rows + 1 blank + 1 summary + 1 days + 1 hints + 1 bottom border
    let popup_height: u16 = list_visible_rows + 7;
    let popup = centered_rect(area, popup_width, popup_height);
    Clear.render(popup, buffer);

    let title = format!("Working hours: {}", state.model.zones[zone_index].label);

    let block = Block::bordered()
        .border_style(palette.style(Role::Border))
        .title(title);
    let inner = block.inner(popup);
    block.render(popup, buffer);

    if inner.height < 4 || inner.width < 30 {
        return;
    }

    let list_height = list_visible_rows as usize;
    let total_slots = TIME_SLOTS.len();

    // Pane widths: each pane is ~14 chars wide, with gap between
    let pane_width: u16 = 14;
    let gap: u16 = 4;
    let total_pane_width = pane_width * 2 + gap;
    let pane_x_offset = (inner.width.saturating_sub(total_pane_width)) / 2;
    let start_pane_x = pane_x_offset;
    let end_pane_x = start_pane_x + pane_width + gap;

    let (active_border_style, inactive_border_style) =
        (palette.style(Role::Heading), palette.style(Role::Border));
    let (active_highlight, inactive_highlight) = (
        palette.style(Role::SelectedActive),
        palette.style(Role::Selected),
    );

    let is_start_active = *active_pane == Pane::Start;

    // Helper to render one pane
    let render_pane = |buf: &mut Buffer,
                       pane_x: u16,
                       label: &str,
                       selected: usize,
                       mut scroll_off: usize,
                       is_active: bool| {
        let border_style = if is_active {
            active_border_style
        } else {
            inactive_border_style
        };
        let highlight = if is_active {
            active_highlight
        } else {
            inactive_highlight
        };

        // Adjust scroll offset to keep selected centered
        if selected < scroll_off {
            scroll_off = selected;
        }
        if list_height > 0 && selected >= scroll_off + list_height {
            scroll_off = selected - list_height + 1;
        }
        // Try to center
        if list_height > 0 {
            let ideal = selected.saturating_sub(list_height / 2);
            let max_offset = total_slots.saturating_sub(list_height);
            scroll_off = ideal.min(max_offset);
        }

        // Draw pane border using Block
        let pane_rect = Rect::new(
            inner.x + pane_x,
            inner.y,
            pane_width,
            list_height as u16 + 2, // +2 for top/bottom border
        );
        let title_style = if is_active {
            active_border_style
        } else {
            palette.style(Role::Muted)
        };
        let pane_block = Block::bordered()
            .title(Span::styled(format!(" {label} "), title_style))
            .border_style(border_style);
        let pane_inner = pane_block.inner(pane_rect);
        pane_block.render(pane_rect, buf);

        // Draw list items
        for (vis_row, slot_idx) in (scroll_off..total_slots).take(list_height).enumerate() {
            let time_width = usize::from(clock.time_width());
            let time_str = format!("{:>time_width$}", format_time_slot(slot_idx, clock));
            let is_sel = slot_idx == selected;
            let prefix = if is_sel { "\u{25b8} " } else { "  " };
            let text = format!("{prefix}{time_str}");
            let style = if is_sel { highlight } else { Style::new() };

            let row_y = pane_inner.y + vis_row as u16;
            let row_area = Rect::new(pane_inner.x, row_y, pane_inner.width, 1);

            // Fill background for selected row
            if is_sel {
                for x in row_area.x..row_area.x + row_area.width {
                    if let Some(cell) = buf.cell_mut((x, row_y)) {
                        cell.set_style(style);
                    }
                }
            }

            Paragraph::new(Span::styled(text, style)).render(row_area, buf);
        }

        // Scrollbar
        if total_slots > list_height {
            let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None);
            let scrollbar_area = Rect::new(
                pane_rect.x + pane_rect.width - 1,
                pane_inner.y,
                1,
                list_height as u16,
            );
            let mut scrollbar_state = ScrollbarState::new(total_slots)
                .position(selected)
                .viewport_content_length(list_height);
            StatefulWidget::render(scrollbar, scrollbar_area, buf, &mut scrollbar_state);
        }
    };

    render_pane(
        buffer,
        start_pane_x,
        "Start",
        start_selected,
        start_scroll_offset,
        is_start_active,
    );
    render_pane(
        buffer,
        end_pane_x,
        "End",
        end_selected,
        end_scroll_offset,
        !is_start_active,
    );

    // Summary line
    let summary_y = inner.y + list_visible_rows + 2; // after pane borders
    if summary_y < inner.y + inner.height {
        let (sh, sm) = TIME_SLOTS[start_selected.min(total_slots - 1)];
        let (eh, em) = TIME_SLOTS[end_selected.min(total_slots - 1)];
        let start_mins = sh as u16 * 60 + sm as u16;
        let end_mins = eh as u16 * 60 + em as u16;
        let duration_mins = if end_mins > start_mins {
            end_mins - start_mins
        } else {
            (24 * 60 - start_mins) + end_mins
        };
        let dur_h = duration_mins / 60;
        let dur_m = duration_mins % 60;

        let overnight = if end_mins <= start_mins {
            " \u{25d1} overnight"
        } else {
            ""
        };

        let summary = format!(
            "Window: {} \u{2014} {}  ({}h {}m){}{}",
            format_time_slot(start_selected, clock),
            format_time_slot(end_selected, clock),
            dur_h,
            dur_m,
            overnight,
            if has_breaks { " with breaks" } else { "" },
        );
        let summary_area = Rect::new(inner.x + 1, summary_y, inner.width.saturating_sub(2), 1);
        Paragraph::new(Span::styled(summary, palette.style(Role::Caution)))
            .render(summary_area, buffer);
    }

    // Working days, toggled with 1-7
    let days_y = summary_y + 1;
    if days_y < inner.y + inner.height {
        let mut spans = vec![Span::styled("Days:   ", palette.style(Role::Caution))];
        for (index, day) in WEEK.into_iter().enumerate() {
            let name = if days.contains(day) {
                Span::styled(format!("{} ", day_name(day)), palette.style(Role::Good))
            } else {
                Span::styled("\u{b7}\u{b7}\u{b7} ", palette.style(Role::Muted))
            };
            spans.push(Span::styled(
                (index + 1).to_string(),
                palette.style(Role::KeyHint),
            ));
            spans.push(name);
        }
        let days_area = Rect::new(inner.x + 1, days_y, inner.width.saturating_sub(2), 1);
        Paragraph::new(Line::from(spans)).render(days_area, buffer);
    }

    // Hints line
    let hints_y = days_y + 1;
    if hints_y < inner.y + inner.height {
        let hints_area = Rect::new(inner.x + 1, hints_y, inner.width.saturating_sub(2), 1);
        Paragraph::new(Line::from(vec![
            Span::styled("Tab", palette.style(Role::KeyHint)),
            Span::styled(" pane  ", palette.style(Role::Muted)),
            Span::styled("\u{2191}\u{2193}/jk", palette.style(Role::KeyHint)),
            Span::styled(" time  ", palette.style(Role::Muted)),
            Span::styled("1-7", palette.style(Role::KeyHint)),
            Span::styled(" days  ", palette.style(Role::Muted)),
            Span::styled("Enter", palette.style(Role::KeyHint)),
            Span::styled(" save  ", palette.style(Role::Muted)),
            Span::styled("Esc", palette.style(Role::KeyHint)),
            Span::styled(" cancel", palette.style(Role::Muted)),
        ]))
        .render(hints_area, buffer);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_add_zone_picker(
    buffer: &mut Buffer,
    area: Rect,
    input: &str,
    results: &[Candidate],
    now_utc: Timestamp,
    clock: ClockFormat,
    selected: usize,
    mut scroll_offset: usize,
    online: &OnlineSearch,
    can_go_online: bool,
    palette: &Palette,
) {
    let popup_height = (area.height * 70 / 100)
        .max(12)
        .min(area.height.saturating_sub(2));
    let popup = centered_rect(area, 64, popup_height);
    Clear.render(popup, buffer);

    let block = Block::bordered()
        .border_style(palette.style(Role::Border))
        .title("Add Place");
    let inner = block.inner(popup);
    block.render(popup, buffer);

    if inner.height < 4 || inner.width < 10 {
        return;
    }

    // Layout: filter line (1) + separator (1) + list (variable) + hint line (1)
    let list_height = inner.height.saturating_sub(3) as usize;

    // Adjust scroll_offset to keep selected visible
    if selected < scroll_offset {
        scroll_offset = selected;
    }
    if list_height > 0 && selected >= scroll_offset + list_height {
        scroll_offset = selected - list_height + 1;
    }

    // Filter input line
    let filter_area = Rect::new(inner.x, inner.y, inner.width, 1);
    let placeholder = if input.is_empty() {
        "city, country or time zone"
    } else {
        ""
    };
    Paragraph::new(Line::from(vec![
        Span::styled("> ", palette.style(Role::KeyHint)),
        Span::raw(input),
        Span::styled(
            if placeholder.is_empty() {
                "_"
            } else {
                placeholder
            },
            palette.style(Role::Muted),
        ),
    ]))
    .render(filter_area, buffer);

    // Separator line
    let sep_area = Rect::new(inner.x, inner.y + 1, inner.width, 1);
    let sep: String = "─".repeat(inner.width as usize);
    Paragraph::new(Span::styled(&*sep, palette.style(Role::Border))).render(sep_area, buffer);

    // List area
    let list_area_y = inner.y + 2;
    for (visual_row, list_index) in (scroll_offset..results.len()).take(list_height).enumerate() {
        let is_selected = list_index == selected;

        let style = if is_selected {
            palette.style(Role::SelectedActive)
        } else {
            Style::new()
        };

        let prefix = if is_selected { "▸ " } else { "  " };
        let CandidateText { name, detail, time } = describe(&results[list_index], now_utc, clock);
        // The time keeps its column; the name comes next, then where it is.
        let width = inner.width as usize;
        let text_width = width.saturating_sub(prefix.chars().count() + time.chars().count() + 1);
        let name = fit(&name, text_width);
        let detail_width = text_width.saturating_sub(name.chars().count() + 2);
        let detail = if detail_width < 4 || detail.is_empty() {
            String::new()
        } else {
            format!("  {}", fit(&detail, detail_width))
        };
        let gap = text_width.saturating_sub(name.chars().count() + detail.chars().count()) + 1;
        let detail_style = if is_selected {
            style
        } else {
            palette.style(Role::Muted)
        };

        let row_area = Rect::new(inner.x, list_area_y + visual_row as u16, inner.width, 1);

        // Fill background for selected row
        if is_selected {
            for x in row_area.x..row_area.x + row_area.width {
                if let Some(cell) = buffer.cell_mut((x, row_area.y)) {
                    cell.set_style(style);
                }
            }
        }

        Paragraph::new(Line::from(vec![
            Span::styled(format!("{prefix}{name}"), style),
            Span::styled(detail, detail_style),
            Span::styled(format!("{:gap$}{time}", ""), detail_style),
        ]))
        .render(row_area, buffer);
    }

    if results.is_empty() && list_height > 0 {
        let row_area = Rect::new(inner.x, list_area_y, inner.width, 1);
        Paragraph::new(Span::styled(
            match online {
                OnlineSearch::Waiting(_) => "",
                OnlineSearch::Done => "  Nothing online. Try the name alone, or: name, country",
                _ if can_go_online => "  No match. Press Tab to search online, or try UTC+5:30.",
                _ => "  No match. Try a larger city nearby, or UTC+5:30.",
            },
            palette.style(Role::Muted),
        ))
        .render(row_area, buffer);
    }

    // Match count and hint line
    let hint_y = inner.y + 2 + list_height as u16;
    if hint_y < inner.y + inner.height {
        let hint_area = Rect::new(inner.x, hint_y, inner.width, 1);
        let match_count = results.len();
        let (text, role) = match online {
            OnlineSearch::Waiting(_) => ("Searching Open-Meteo.com…".to_string(), Role::Muted),
            OnlineSearch::Failed(reason) => (format!("Can't search: {reason}"), Role::Caution),
            OnlineSearch::Done => (
                format!("{match_count} from Open-Meteo.com  Enter select  Esc cancel"),
                Role::Muted,
            ),
            OnlineSearch::NotAsked => {
                let tab = if can_go_online { "Tab online  " } else { "" };
                let text = format!("{match_count} matches  ↑↓ move  Enter select  {tab}Esc cancel");
                (text, Role::Muted)
            }
        };
        Paragraph::new(Span::styled(text, palette.style(role))).render(hint_area, buffer);
    }

    // Scrollbar (only when content overflows)
    if results.len() > list_height {
        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .begin_symbol(None)
            .end_symbol(None);
        let scrollbar_area = Rect::new(
            popup.x + popup.width - 1,
            inner.y + 2,
            1,
            list_height as u16,
        );
        let mut scrollbar_state = ScrollbarState::new(results.len())
            .position(selected)
            .viewport_content_length(list_height);
        StatefulWidget::render(scrollbar, scrollbar_area, buffer, &mut scrollbar_state);
    }
}

pub(super) fn centered_rect(area: Rect, width: u16, height: u16) -> Rect {
    let popup_width = width.min(area.width.saturating_sub(2)).max(10);
    let popup_height = height.min(area.height.saturating_sub(2)).max(5);
    area.centered(
        Constraint::Length(popup_width),
        Constraint::Length(popup_height),
    )
}
