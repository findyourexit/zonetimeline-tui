//! Styles and whole screens as terminal escape codes, for printing outside the TUI.

use ratatui::buffer::{Buffer, Cell};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;

/// Back to the terminal's own colours.
pub const RESET: &str = "\x1b[0m";

/// The escape code that switches to `style` from any other.
pub fn code(style: Style) -> String {
    let mut codes = vec!["0".to_string()];
    for (modifier, code) in [
        (Modifier::BOLD, "1"),
        (Modifier::DIM, "2"),
        (Modifier::UNDERLINED, "4"),
        (Modifier::REVERSED, "7"),
    ] {
        if style.add_modifier.contains(modifier) {
            codes.push(code.to_string());
        }
    }
    codes.extend(style.fg.and_then(|color| color_code(color, 30)));
    codes.extend(style.bg.and_then(|color| color_code(color, 40)));
    format!("\x1b[{}m", codes.join(";"))
}

/// A colour as text (`base` 30) or background (`base` 40).
fn color_code(color: Color, base: u8) -> Option<String> {
    let named = match color {
        Color::Reset => return None,
        Color::Rgb(r, g, b) => return Some(format!("{};2;{r};{g};{b}", base + 8)),
        Color::Indexed(index) => return Some(format!("{};5;{index}", base + 8)),
        Color::Black => 0,
        Color::Red => 1,
        Color::Green => 2,
        Color::Yellow => 3,
        Color::Blue => 4,
        Color::Magenta => 5,
        Color::Cyan => 6,
        Color::Gray => 7,
        Color::DarkGray => 60,
        Color::LightRed => 61,
        Color::LightGreen => 62,
        Color::LightYellow => 63,
        Color::LightBlue => 64,
        Color::LightMagenta => 65,
        Color::LightCyan => 66,
        Color::White => 67,
    };
    Some((base + named).to_string())
}

/// A drawn screen as lines of text, without the empty rows at its end. `styled`
/// includes colours and other styles.
pub fn screen(buffer: &Buffer, styled: bool) -> String {
    let is_blank = |cell: &Cell| cell.symbol().trim().is_empty();
    let is_plain = |cell: &Cell| {
        !styled || (cell.bg == Color::Reset && !cell.modifier.contains(Modifier::REVERSED))
    };
    let rows: Vec<&[Cell]> = buffer.content.chunks(buffer.area.width.into()).collect();
    let used = rows
        .iter()
        .rposition(|row| !row.iter().all(is_blank))
        .map_or(0, |last| last + 1);

    let plain = Style::new().fg(Color::Reset).bg(Color::Reset);
    let mut text = String::new();
    for row in &rows[..used] {
        let end = row
            .iter()
            .rposition(|cell| !(is_blank(cell) && is_plain(cell)))
            .map_or(0, |last| last + 1);
        let mut current = plain;
        let mut skip = 0;
        for cell in &row[..end] {
            // A wide character covers the cells after it.
            if skip > 0 {
                skip -= 1;
                continue;
            }
            skip = Span::raw(cell.symbol()).width().saturating_sub(1);
            let style = Style::new()
                .fg(cell.fg)
                .bg(cell.bg)
                .add_modifier(cell.modifier);
            if styled && style != current {
                text.push_str(&code(style));
                current = style;
            }
            text.push_str(cell.symbol());
        }
        if current != plain {
            text.push_str(RESET);
        }
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Rect;

    #[test]
    fn styles_become_escape_codes() {
        let style = Style::new()
            .fg(Color::Rgb(1, 2, 3))
            .bg(Color::DarkGray)
            .add_modifier(Modifier::BOLD | Modifier::DIM);
        assert_eq!(code(style), "\x1b[0;1;2;38;2;1;2;3;100m");
        assert_eq!(code(Style::new().fg(Color::Green)), "\x1b[0;32m");
        assert_eq!(code(Style::reset()), "\x1b[0m");
    }

    #[test]
    fn screens_lose_blank_ends_but_keep_backgrounds_and_wide_characters() {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 8, 4));
        buffer.set_string(0, 0, "東京 x", Style::new());
        buffer.set_string(0, 2, "a", Style::new().fg(Color::Red));
        buffer.set_string(1, 2, " ", Style::new().bg(Color::Blue));
        assert_eq!(screen(&buffer, false), "東京 x\n\na\n");
        assert_eq!(
            screen(&buffer, true),
            "東京 x\n\n\x1b[0;31ma\x1b[0;44m \x1b[0m\n"
        );
    }
}
