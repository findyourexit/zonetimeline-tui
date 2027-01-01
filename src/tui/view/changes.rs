//! The list of clock changes ahead, and what they do to each gap to home.

use jiff::SignedDuration;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Widget};

use super::dialogs::centered_rect;
use super::{fit, format_gap, width};
use crate::core::model::ResolvedZone;
use crate::core::timezones::format_utc_offset_short;
use crate::tui::palette::{Palette, Role};
use crate::tui::state::AppState;

/// Changes this close stand out.
const SOON_DAYS: i32 = 30;
/// Width of `▸● ` before the name.
const MARKERS: u16 = 3;
const LONGEST_NAME: u16 = 18;
const SHORTEST_NAME: u16 = 7;

/// A column after the name. Those listed first are kept longest in a narrow window.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Column {
    Change,
    Gap,
    Days,
    Offset,
}

impl Column {
    const BY_IMPORTANCE: [Self; 4] = [Self::Change, Self::Gap, Self::Days, Self::Offset];
    /// Left-to-right order on screen.
    const ON_SCREEN: [Self; 4] = [Self::Offset, Self::Change, Self::Days, Self::Gap];

    fn heading(self) -> &'static str {
        match self {
            Self::Change => "Next clock change",
            Self::Gap => "From Home",
            Self::Days => "",
            Self::Offset => "Now",
        }
    }

    /// Column width, including the gap after it.
    fn width(self, state: &AppState) -> u16 {
        match self {
            // `Sun 28 Mar 2027 01:00 +1h`
            Self::Change => 22 + state.session.clock.time_width(),
            // `+5h30m → +4h30m 28 Mar`
            Self::Gap => 24,
            Self::Days => 13,
            Self::Offset => 11,
        }
    }
}

pub(super) fn render(buffer: &mut Buffer, area: Rect, state: &AppState, palette: &Palette) {
    let places = state.display_order.len() as u16;
    let popup = centered_rect(area, 102, places.saturating_add(4));
    Clear.render(popup, buffer);
    let muted = palette.style(Role::Muted);
    let block = Block::bordered()
        .border_style(palette.style(Role::Border))
        .title(Span::styled(
            " Clock changes ",
            palette.style(Role::Heading),
        ))
        .title_bottom(Line::from(Span::styled(" Esc or D to close ", muted)).right_aligned());
    let inner = block.inner(popup);
    block.render(popup, buffer);

    let longest = state.model.zones.iter().map(|zone| width(&zone.label));
    let longest = longest.max().unwrap_or(0) as u16;
    let room = inner.width.saturating_sub(MARKERS + 1);
    let for_name = room.saturating_sub(Column::Change.width(state));
    let name = longest.clamp(SHORTEST_NAME, LONGEST_NAME.min(for_name.max(SHORTEST_NAME)));
    let mut used = MARKERS + name + 1;
    let mut kept = Vec::new();
    for column in Column::BY_IMPORTANCE {
        // The last column needs no gap after it, and one that is cut beats none.
        if !kept.is_empty() && used + column.width(state) > inner.width + 1 {
            break;
        }
        used += column.width(state);
        kept.push(column);
    }
    let mut x = MARKERS + name + 1;
    let mut columns = Vec::with_capacity(kept.len());
    for column in Column::ON_SCREEN {
        if kept.contains(&column) {
            columns.push((column, x));
            x += column.width(state);
        }
    }

    let mut put = |x: u16, y: u16, text: &str, style: Style| {
        let room = usize::from(inner.width.saturating_sub(x));
        buffer.set_stringn(inner.x + x, y, text, room, style);
    };
    put(MARKERS, inner.y, "Place", muted);
    for (column, x) in &columns {
        put(*x, inner.y, column.heading(), muted);
    }

    let shown = places.min(inner.height.saturating_sub(1));
    let selected = state.selected_zone as u16;
    let first = selected
        .saturating_sub(shown / 2)
        .min(places.saturating_sub(shown));
    for (y, row) in (inner.y + 1..).zip(first..first + shown) {
        let zone = &state.model.zones[state.display_order[usize::from(row)]];
        let city = palette.city(zone.color());
        let (background, city) = if row == selected {
            let background = palette.style(Role::Selected).fg(Color::Reset);
            (background, city.add_modifier(Modifier::BOLD))
        } else {
            (Style::new(), city)
        };
        put(0, y, &" ".repeat(inner.width.into()), background);
        put(0, y, if row == selected { "▸●" } else { " ●" }, city);
        put(MARKERS, y, &fit(&zone.label, name.into()), city);
        for (column, x) in &columns {
            let (text, role) = describe(*column, zone, state);
            let style = match role {
                // Muted text would fade into the background of the selected row.
                Some(Role::Muted) if row == selected => Style::new(),
                Some(role) => palette.style(role),
                None => Style::new(),
            };
            put(*x, y, &text, style);
        }
    }
}

/// What a column says about a place, and how it is coloured if not plainly.
fn describe(column: Column, zone: &ResolvedZone, state: &AppState) -> (String, Option<Role>) {
    let instant = state.instant();
    let handle = &zone.handle;
    let offset = handle.utc_offset_seconds(instant);
    let change = handle.next_change(instant).map(|(when, after)| {
        // What the clocks say as they change, such as 01:00 rather than 02:00.
        let minute = SignedDuration::from_mins(1);
        let local = handle.local_time(when - minute) + minute;
        let days = (local.date() - handle.local_time(instant).date()).get_days();
        (local, after - offset, days)
    });
    let soon = |days: i32| (days <= SOON_DAYS).then_some(Role::Caution);
    match column {
        Column::Offset => (format_utc_offset_short(offset), None),
        Column::Change => match change {
            Some((local, shift, days)) => {
                let date = local.strftime("%a %d %b %Y");
                let time = state.session.clock.time(local.time());
                (format!("{date} {time} {}", format_gap(shift)), soon(days))
            }
            None => ("none ahead".to_string(), Some(Role::Muted)),
        },
        Column::Days => match change {
            Some((_, _, 0)) => ("today".to_string(), soon(0)),
            Some((_, _, 1)) => ("tomorrow".to_string(), soon(1)),
            Some((_, _, days)) => (format!("in {days} days"), soon(days)),
            None => (String::new(), None),
        },
        Column::Gap if state.is_home(zone) => ("home".to_string(), Some(Role::Muted)),
        Column::Gap => {
            let home = &state.model.home;
            let word = |gap| match gap {
                0 => "same".to_string(),
                gap => format_gap(gap),
            };
            let gap = word(offset - home.utc_offset_seconds(instant));
            match handle.next_gap_change(home, instant) {
                Some((when, after)) => {
                    let date = home.local_time(when).strftime("%d %b");
                    let text = format!("{gap} → {} {date}", word(after));
                    (text, Some(Role::Caution))
                }
                None => (format!("{gap}, steady"), Some(Role::Muted)),
            }
        }
    }
}
