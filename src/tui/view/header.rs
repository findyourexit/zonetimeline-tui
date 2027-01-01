//! The top bar: app badge, active modes, current date and time, and the "now" chip.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use crate::core::timezones::ZoneHandle;
use crate::tui::map::viewport::ZOOMS;
use crate::tui::palette::{Palette, Role};
use crate::tui::state::AppState;

use super::{day_and_time, fit, format_delta, width};

/// Minimum empty columns between the left and right sides when both are shown.
const MIN_GAP: usize = 2;
/// Maximum display columns for a place name in a state badge.
const MAX_STATE_LABEL: usize = 20;
/// Maximum display columns for the home label.
const MAX_HOME_LABEL: usize = 24;

/// Optional pieces in the order they are dropped as the row narrows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Optional {
    FromNow,
    Bars,
    Map,
    Utc,
    Focus,
    Exchanges,
    HomeLabel,
    Badge,
    Date,
}

const DROP_ORDER: [Optional; 9] = [
    Optional::FromNow,
    Optional::Bars,
    Optional::Map,
    Optional::Utc,
    Optional::Focus,
    Optional::Exchanges,
    Optional::HomeLabel,
    Optional::Badge,
    Optional::Date,
];

/// One styled run of text on the right side of the bar.
struct Piece {
    text: String,
    style: Style,
    drop: Option<Optional>,
    is_chip: bool,
}

/// Everything the header can show, before dropping pieces to fit the width.
struct Header {
    badge_style: Style,
    normal: Style,
    muted: Style,
    states: Vec<(Optional, String)>,
    right: Vec<Piece>,
}

impl Header {
    fn build(state: &AppState, palette: &Palette, map: Option<Rect>) -> Self {
        let bg = palette.style(Role::Header);
        let normal = bg;
        let bold = bg.add_modifier(Modifier::BOLD);
        let muted = bg.patch(palette.style(Role::Muted));
        let badge_style = bg.patch(
            palette
                .style(Role::SelectedActive)
                .add_modifier(Modifier::BOLD),
        );

        let mut states = Vec::new();
        if state.shows_exchanges() {
            states.push((Optional::Exchanges, "Exchanges".to_string()));
        }
        if state.focus
            && let Some(zone) = state.selected_place()
        {
            states.push((
                Optional::Focus,
                format!("Focus: {}", fit(&zone.label, MAX_STATE_LABEL)),
            ));
        }
        if let Some(map_area) = map {
            if state.map_zoom > 0 {
                let factor = ZOOMS
                    .get(state.map_zoom)
                    .or_else(|| ZOOMS.last())
                    .copied()
                    .unwrap_or(1);
                states.push((Optional::Map, format!("Map {factor}×")));
            } else if state.map_whole && state.default_map_is_cropped(map_area) {
                states.push((Optional::Map, "Whole map".to_string()));
            }
        }
        if let Some(hours) = state.timeline_hours {
            states.push((Optional::Bars, format!("Bars {hours}h")));
        }

        let instant = state.instant();
        let home = state.model.home.local_time(instant);
        let time = state.session.clock.time(home.time());

        let mut right = vec![
            Piece {
                text: format!("{}  ", home.strftime("%a %d %b %Y")),
                style: normal,
                drop: Some(Optional::Date),
                is_chip: false,
            },
            Piece {
                text: time,
                style: bold,
                drop: None,
                is_chip: false,
            },
        ];
        if !state.model.home_label.is_empty() {
            right.push(Piece {
                text: format!(" {}", fit(&state.model.home_label, MAX_HOME_LABEL)),
                style: muted,
                drop: Some(Optional::HomeLabel),
                is_chip: false,
            });
        }
        if state.model.home != ZoneHandle::UTC {
            right.push(Piece {
                text: format!(" · {} UTC", day_and_time(state, &ZoneHandle::UTC)),
                style: muted,
                drop: Some(Optional::Utc),
                is_chip: false,
            });
        }
        right.push(Piece {
            text: "   ".to_string(),
            style: normal,
            drop: None,
            is_chip: false,
        });

        let (chip_head, chip_role, has_from_now) = match state.pinned {
            None => ("● Now".to_string(), Role::Good, false),
            Some(pinned) => {
                let minutes =
                    pinned.as_second().div_euclid(60) - state.now_utc.as_second().div_euclid(60);
                if minutes == 0 {
                    ("◆ Now".to_string(), Role::MarkerCursor, false)
                } else {
                    (
                        format!("◆ {}", format_delta(minutes)),
                        Role::MarkerCursor,
                        true,
                    )
                }
            }
        };
        let chip_style = bg.patch(palette.style(chip_role).add_modifier(Modifier::BOLD));
        right.push(Piece {
            text: chip_head,
            style: chip_style,
            drop: None,
            is_chip: true,
        });
        if has_from_now {
            right.push(Piece {
                text: " from now".to_string(),
                style: chip_style,
                drop: Some(Optional::FromNow),
                is_chip: true,
            });
        }
        right.push(Piece {
            text: " ".to_string(),
            style: normal,
            drop: None,
            is_chip: false,
        });

        Self {
            badge_style,
            normal,
            muted,
            states,
            right,
        }
    }

    fn kept(dropped: usize, piece: Optional) -> bool {
        !DROP_ORDER[..dropped].contains(&piece)
    }

    fn left_spans(&self, dropped: usize) -> Vec<(&str, Style)> {
        let mut spans = Vec::new();
        let has_badge = Self::kept(dropped, Optional::Badge);
        if has_badge {
            spans.push((" ztl ", self.badge_style));
        }
        let mut first_state = true;
        for (opt, text) in &self.states {
            if !Self::kept(dropped, *opt) {
                continue;
            }
            if first_state {
                if has_badge {
                    spans.push(("  ", self.normal));
                }
                first_state = false;
            } else {
                spans.push((" · ", self.muted));
            }
            spans.push((text.as_str(), self.normal));
        }
        spans
    }

    fn right_spans(&self, dropped: usize) -> Vec<(&str, Style, bool)> {
        self.right
            .iter()
            .filter(|piece| piece.drop.is_none_or(|opt| Self::kept(dropped, opt)))
            .map(|piece| (piece.text.as_str(), piece.style, piece.is_chip))
            .collect()
    }
}

fn spans_width(spans: &[(&str, Style)]) -> usize {
    spans.iter().map(|(text, _)| width(text)).sum()
}

fn fits(left_width: usize, right_width: usize, available: usize) -> bool {
    let needed = if left_width == 0 {
        right_width
    } else {
        left_width + MIN_GAP + right_width
    };
    needed <= available
}

fn draw_runs<'a>(
    buffer: &mut Buffer,
    start_x: u16,
    y: u16,
    limit: u16,
    runs: impl IntoIterator<Item = (&'a str, Style)>,
) {
    let mut x = start_x;
    for (text, style) in runs {
        if x >= limit {
            break;
        }
        let remaining = usize::from(limit.saturating_sub(x));
        buffer.set_stringn(x, y, text, remaining, style);
        x = x.saturating_add(width(text) as u16);
    }
}

/// Draw the single-row header bar and return the "now" chip's area, clipped to `area`.
pub(super) fn render(
    buffer: &mut Buffer,
    area: Rect,
    state: &AppState,
    palette: &Palette,
    map: Option<Rect>,
) -> Rect {
    if area.width == 0 || area.height == 0 {
        return Rect::default();
    }

    let bg = palette.style(Role::Header);
    buffer.set_stringn(
        area.x,
        area.y,
        " ".repeat(usize::from(area.width)),
        usize::from(area.width),
        bg,
    );

    let header = Header::build(state, palette, map);
    let available = usize::from(area.width);
    let mut dropped = 0;
    let (left, right) = loop {
        let left = header.left_spans(dropped);
        let right = header.right_spans(dropped);
        let left_width = spans_width(&left);
        let right_width: usize = right.iter().map(|(text, _, _)| width(text)).sum();
        if dropped == DROP_ORDER.len() || fits(left_width, right_width, available) {
            break (left, right);
        }
        dropped += 1;
    };

    draw_runs(buffer, area.x, area.y, area.right(), left);

    let right_width: usize = right.iter().map(|(text, _, _)| width(text)).sum();
    let right_x = area
        .right()
        .saturating_sub(right_width.min(usize::from(u16::MAX)) as u16)
        .max(area.x);

    let mut before_chip = 0usize;
    let mut chip_width = 0usize;
    let mut seen_chip = false;
    for (text, _, is_chip) in &right {
        let w = width(text);
        if *is_chip {
            seen_chip = true;
            chip_width += w;
        } else if !seen_chip {
            before_chip += w;
        }
    }

    draw_runs(
        buffer,
        right_x,
        area.y,
        area.right(),
        right.iter().map(|&(text, style, _)| (text, style)),
    );

    let chip_x = right_x.saturating_add(before_chip.min(usize::from(u16::MAX)) as u16);
    if chip_x >= area.right() || chip_width == 0 {
        Rect::default()
    } else {
        Rect::new(
            chip_x,
            area.y,
            chip_width.min(usize::from(u16::MAX)) as u16,
            1,
        )
        .intersection(area)
    }
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;
    use ratatui::style::Color;

    use super::*;
    use crate::core::model::{ClockFormat, ComparisonModel, SessionConfig};
    use crate::core::place::Place;
    use crate::tui::palette::Capability;

    fn state_for(home: Place, now: &str) -> AppState {
        let now: Timestamp = now.parse().unwrap();
        let session = SessionConfig {
            places: vec![Place::new("Europe/London"), Place::new("America/New_York")],
            home: Some(home),
            ..Default::default()
        };
        AppState::new(ComparisonModel::build(session, now).unwrap(), now)
    }

    fn sydney_home() -> Place {
        Place {
            name: Some("Sydney (Local)".to_string()),
            ..Place::new("Australia/Sydney")
        }
    }

    fn row_text(buffer: &Buffer, area: Rect) -> String {
        (area.x..area.right())
            .map(|x| buffer[(x, area.y)].symbol())
            .collect()
    }

    fn render_row(
        state: &AppState,
        width: u16,
        palette: &Palette,
        map: Option<Rect>,
    ) -> (String, Rect, Buffer) {
        let area = Rect::new(0, 0, width, 1);
        let mut buffer = Buffer::empty(area);
        let chip = render(&mut buffer, area, state, palette, map);
        (row_text(&buffer, area), chip, buffer)
    }

    fn all_states_on() -> AppState {
        // 2027-01-01 11:44 UTC is Fri 01 Jan 2027 22:44 in Sydney (UTC+11).
        let mut state = state_for(sydney_home(), "2027-01-01T09:29:00Z");
        state.toggle_exchanges();
        state.pinned = Some("2027-01-01T11:44:00Z".parse().unwrap());
        state.focus = true;
        state.map_zoom = 3; // ZOOMS[3] == 4
        state.timeline_hours = Some(6);
        state
    }

    #[test]
    fn all_states_shown_at_160_columns() {
        let state = all_states_on();
        let palette = Palette::new(Capability::Truecolor);
        let (text, chip, buffer) = render_row(&state, 160, &palette, Some(Rect::new(0, 1, 80, 30)));
        let focused = format!(
            "Focus: {}",
            fit(&state.selected_place().unwrap().label, MAX_STATE_LABEL)
        );

        assert!(text.starts_with(" ztl   Exchanges · "));
        assert!(text.contains(&focused));
        assert!(text.contains(" · Map 4× · Bars 6h"));
        assert!(
            text.contains("Fri 01 Jan 2027  22:44 Sydney (Local) · 11:44 UTC   ◆ +2h15m from now ")
        );

        let chip_text: String = (chip.x..chip.right())
            .map(|x| buffer[(x, chip.y)].symbol())
            .collect();
        assert_eq!(chip_text, "◆ +2h15m from now");

        let header_bg = palette.style(Role::Header).bg;
        assert!(header_bg.is_some());
        for x in 5..160 {
            assert_eq!(
                buffer[(x, 0)].bg,
                header_bg.unwrap(),
                "cell {x} lost header bg"
            );
        }
    }

    #[test]
    fn drop_order_as_row_narrows() {
        let state = all_states_on();
        let palette = Palette::new(Capability::Truecolor);
        let tokens = [
            " from now",
            "Bars 6h",
            "Map 4×",
            "UTC",
            "Focus:",
            "Exchanges",
            "Sydney (Local)",
            "ztl",
            "Fri 01 Jan 2027",
        ];

        let mut dropped_at = [None::<u16>; 9];
        for w in (24..=160).rev() {
            let (text, _, _) = render_row(&state, w, &palette, Some(Rect::new(0, 1, 80, 30)));
            assert!(
                text.contains("22:44"),
                "time missing at width {w}: {text:?}"
            );
            assert!(
                text.contains("◆ +2h15m"),
                "chip missing at width {w}: {text:?}"
            );
            for (slot, token) in dropped_at.iter_mut().zip(tokens) {
                if slot.is_none() && !text.contains(token) {
                    *slot = Some(w);
                }
            }
        }

        let widths: Vec<u16> = dropped_at
            .iter()
            .zip(tokens)
            .map(|(w, token)| w.unwrap_or_else(|| panic!("{token:?} never dropped")))
            .collect();
        for pair in widths.windows(2) {
            assert!(
                pair[0] > pair[1],
                "drop order violated: {widths:?} for {tokens:?}"
            );
        }
    }

    #[test]
    fn fits_at_80_columns_with_sydney_and_no_states() {
        let state = state_for(sydney_home(), "2027-01-01T11:44:00Z");
        let palette = Palette::new(Capability::Truecolor);
        let (text, chip, buffer) = render_row(&state, 80, &palette, Some(Rect::new(0, 1, 80, 20)));

        assert!(text.starts_with(" ztl "));
        assert!(text.contains("Fri 01 Jan 2027  22:44 Sydney (Local) · 11:44 UTC   ● Now "));
        let chip_text: String = (chip.x..chip.right())
            .map(|x| buffer[(x, chip.y)].symbol())
            .collect();
        assert_eq!(chip_text, "● Now");
    }

    #[test]
    fn time_and_chip_fit_at_24_columns_in_24h_and_12h() {
        let palette = Palette::new(Capability::Truecolor);
        for clock in [ClockFormat::H24, ClockFormat::H12] {
            let mut live = state_for(sydney_home(), "2027-01-01T11:44:00Z");
            live.session.clock = clock;
            let expected_time = if clock == ClockFormat::H24 {
                "22:44"
            } else {
                "10:44pm"
            };
            let (text, chip, buffer) = render_row(&live, 24, &palette, None);
            assert!(text.contains(expected_time), "{clock:?} live: {text:?}");
            assert!(text.contains("● Now"), "{clock:?} live: {text:?}");
            let chip_text: String = (chip.x..chip.right())
                .map(|x| buffer[(x, chip.y)].symbol())
                .collect();
            assert_eq!(chip_text, "● Now");

            let mut pinned = state_for(sydney_home(), "2027-01-01T09:29:00Z");
            pinned.pinned = Some("2027-01-01T11:44:00Z".parse().unwrap());
            pinned.session.clock = clock;
            let (text, chip, buffer) = render_row(&pinned, 24, &palette, None);
            assert!(text.contains(expected_time), "{clock:?} pinned: {text:?}");
            assert!(text.contains("◆ +2h15m"), "{clock:?} pinned: {text:?}");
            let chip_text: String = (chip.x..chip.right())
                .map(|x| buffer[(x, chip.y)].symbol())
                .collect();
            assert_eq!(chip_text, "◆ +2h15m");
        }
    }

    #[test]
    fn whole_map_zero_pin_utc_day_and_monochrome() {
        // 2026-12-31 23:44 UTC is Fri 01 Jan 2027 10:44 in Sydney (different date in UTC).
        let mut state = state_for(sydney_home(), "2026-12-31T23:44:00Z");
        state.pinned = Some("2026-12-31T23:44:00Z".parse().unwrap());
        state.map_whole = true;
        let mono = Palette::new(Capability::Monochrome);
        let (text, _, buffer) = render_row(&state, 120, &mono, Some(Rect::new(0, 1, 80, 30)));

        assert!(text.contains("Whole map"));
        assert!(text.contains("· Thu 23:44 UTC"));
        assert!(text.contains("◆ Now"));
        for x in 0..120 {
            assert_eq!(buffer[(x, 0)].fg, Color::Reset);
            assert_eq!(buffer[(x, 0)].bg, Color::Reset);
        }

        // UTC home omits the UTC clock.
        let utc_state = state_for(Place::new("UTC"), "2027-01-01T11:44:00Z");
        let (utc_text, _, _) = render_row(&utc_state, 100, &mono, None);
        assert!(!utc_text.contains("· "));

        // Tiny areas never panic.
        let tiny = Rect::new(0, 0, 1, 1);
        let mut buf = Buffer::empty(tiny);
        let _ = render(&mut buf, tiny, &state, &mono, None);
    }

    #[test]
    fn map_state_hidden_without_map_or_on_wide_whole_map() {
        let palette = Palette::new(Capability::Truecolor);

        let mut zoomed = all_states_on();
        let (no_map_zoomed, _, _) = render_row(&zoomed, 160, &palette, None);
        assert!(!no_map_zoomed.contains("Map 4×"));
        assert!(no_map_zoomed.contains("Bars 6h"));

        zoomed.map_zoom = 0;
        zoomed.map_whole = true;
        let (no_map_whole, _, _) = render_row(&zoomed, 160, &palette, None);
        assert!(!no_map_whole.contains("Whole map"));

        // Wide map (height <= width / 4) is already uncropped by default.
        let wide_map = Rect::new(0, 1, 120, 20);
        let (wide_whole, _, _) = render_row(&zoomed, 160, &palette, Some(wide_map));
        assert!(!wide_whole.contains("Whole map"));

        // Tall map (height > width / 4) is cropped by default, so Whole map means something.
        let tall_map = Rect::new(0, 1, 80, 30);
        let (tall_whole, _, _) = render_row(&zoomed, 160, &palette, Some(tall_map));
        assert!(tall_whole.contains("Whole map"));
    }
}
