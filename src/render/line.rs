//! The time in every place on one line, for status bars.

use ratatui::style::{Color, Style};
use ratatui::text::Span;

use super::ansi;
use crate::core::cities::short_name;
use crate::core::model::ComparisonModel;
use crate::core::windows::Availability;
use crate::tui::palette::Palette;

/// What goes between places.
const GAP: &str = "  ";

/// How to write colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Markup {
    None,
    /// Terminal escape codes.
    Ansi,
    /// `#[fg=...]`, as tmux has it.
    Tmux,
}

/// One place on the line.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Name and time, with the day if it is not the same day at home.
    pub text: String,
    /// The place's colour, faded outside its working hours.
    pub style: Style,
}

/// An entry for every place, in `display_order`.
pub fn entries(model: &ComparisonModel, display_order: &[usize], palette: &Palette) -> Vec<Entry> {
    let instant = model.instant;
    let today = model.home.local_time(instant).date();
    let zones: Vec<_> = display_order
        .iter()
        .map(|&index| &model.zones[index])
        .collect();
    let names: Vec<String> = zones.iter().map(|zone| short_name(&zone.place)).collect();
    zones
        .iter()
        .zip(&names)
        .map(|(zone, name)| {
            // Two places with one short name need their full ones.
            let is_shared = names.iter().filter(|other| *other == name).count() > 1;
            let name = if is_shared { &zone.label } else { name };
            let local = zone.handle.local_time(instant);
            let time = model.session().clock.time(local.time());
            let text = if local.date() == today {
                format!("{name} {time}")
            } else {
                format!("{name} {} {time}", local.strftime("%a"))
            };
            let style = match zone.availability(instant, 0) {
                Availability::Core => palette.city(zone.color()),
                _ => palette.faded_city(zone.color()),
            };
            Entry { text, style }
        })
        .collect()
}

/// Write `entries` on one line. Those that do not fit in `columns` are counted at
/// the end instead.
pub fn write(entries: &[Entry], markup: Markup, columns: Option<usize>) -> String {
    let more = |shown: usize| match entries.len() - shown {
        0 => String::new(),
        left => format!("{GAP}+{left}"),
    };
    let width = |shown: usize| -> usize {
        let text: usize = entries[..shown]
            .iter()
            .map(|entry| Span::raw(entry.text.as_str()).width())
            .sum();
        text + GAP.len() * shown.saturating_sub(1) + more(shown).len()
    };
    let shown = (1..=entries.len())
        .rev()
        .find(|&shown| columns.is_none_or(|columns| width(shown) <= columns))
        .unwrap_or(0);
    let parts: Vec<String> = entries[..shown]
        .iter()
        .map(|entry| mark(entry, markup))
        .collect();
    format!("{}{}", parts.join(GAP), more(shown))
}

fn mark(Entry { text, style }: &Entry, markup: Markup) -> String {
    match (markup, style.fg) {
        (Markup::None, _) => text.clone(),
        (Markup::Ansi, _) => format!("{}{text}{}", ansi::code(*style), ansi::RESET),
        // A lone # would start a tmux format.
        (Markup::Tmux, Some(Color::Rgb(r, g, b))) => {
            let text = text.replace('#', "##");
            format!("#[fg=#{r:02x}{g:02x}{b:02x}]{text}#[default]")
        }
        (Markup::Tmux, _) => text.replace('#', "##"),
    }
}
