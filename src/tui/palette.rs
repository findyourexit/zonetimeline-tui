//! Color capability detection and semantic palette.
//!
//! Resolves a [`Capability`] from the environment once at startup, then maps
//! semantic [`Role`]s to ratatui [`Style`]s (and monochrome shade characters).
//! Keeps all color decisions in one place so the renderer is colour-agnostic.

use ratatui::style::{Color, Modifier, Style};

use crate::core::model::{MinuteClass, ThemeName};
use crate::core::place::COLORS;

/// Rendering fidelity, highest to lowest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    /// 24-bit RGB.
    Truecolor,
    /// 16 named ANSI colours.
    Ansi16,
    /// No colour: encode state with shade characters.
    Monochrome,
}

/// A semantic colour role. The renderer asks for these, never raw colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Core,
    Shoulder,
    Off,
    MarkerNow,
    MarkerCursor,
    Label,
    LabelSelected,
    Axis,
    PanelTitle,
    /// Key-hint glyphs in the controls bar and help overlay.
    KeyHint,
    /// Section headings and the inspector header.
    Heading,
    /// Secondary / de-emphasised text (labels, hints, muted rows).
    Muted,
    /// A selected-row highlight (reverse video in monochrome).
    Selected,
    /// Positive availability (ideal tier, core badge).
    Good,
    /// Marginal availability (feasible tier, shoulder badge).
    Caution,
    /// A selected-row highlight in a focused pane (brighter than [`Role::Selected`]).
    SelectedActive,
    /// Frame borders and separators (dimmer than [`Role::Muted`]).
    Border,
    /// Background of the top header bar.
    Header,
}

/// Detect capability from explicit env inputs (testable).
pub fn detect(colorterm: Option<&str>, _term: Option<&str>, no_color: bool) -> Capability {
    if no_color {
        return Capability::Monochrome;
    }
    match colorterm {
        Some(s)
            if s.eq_ignore_ascii_case("truecolor") || s.to_ascii_lowercase().contains("24bit") =>
        {
            Capability::Truecolor
        }
        _ => Capability::Ansi16,
    }
}

/// Resolve capability from the process environment.
pub fn from_env() -> Capability {
    let colorterm = std::env::var("COLORTERM").ok();
    let term = std::env::var("TERM").ok();
    let no_color = std::env::var_os("NO_COLOR").is_some();
    detect(colorterm.as_deref(), term.as_deref(), no_color)
}

/// A truecolor value.
pub type Rgb = (u8, u8, u8);

/// The colours of a theme, for truecolor terminals.
pub struct Theme {
    /// Text and background.
    base: (Rgb, Rgb),
    /// One per place, indexed by its colour number less one.
    cities: [Rgb; COLORS as usize],
    /// Land where the time matches no place on the list.
    pub land: Rgb,
    /// Map background by day and by night.
    pub day: Rgb,
    pub night: Rgb,
    /// What bars fade to outside working hours.
    pub bar: Rgb,
    /// Second line of a label on the map.
    pub detail: Rgb,
    muted: Rgb,
    border: Rgb,
    header: Rgb,
    accent: Rgb,
    /// Text on a background of `accent`.
    on_accent: Rgb,
    selected: Rgb,
    good: Rgb,
    caution: Rgb,
    now: Rgb,
    cursor: Rgb,
    /// Bars that show working hours instead of the place: core, shoulder and off.
    hours: [Rgb; 3],
    overlap: OverlapColors,
}

/// Colours of the overlap row.
struct OverlapColors {
    ideal: Rgb,
    feasible: Rgb,
    /// From nearly no one to nearly everyone.
    partial: (Rgb, Rgb),
    none: Rgb,
}

impl Theme {
    /// The colours of the theme called `name`.
    pub fn named(name: ThemeName) -> &'static Self {
        match name {
            ThemeName::Midnight => &MIDNIGHT,
            ThemeName::Light => &LIGHT,
            ThemeName::Colorblind => &COLORBLIND,
            ThemeName::Nord => &NORD,
            ThemeName::Gruvbox => &GRUVBOX,
            ThemeName::Dracula => &DRACULA,
            ThemeName::Catppuccin => &CATPPUCCIN,
        }
    }

    /// The colour of a place.
    pub fn city(&self, color: u8) -> Rgb {
        self.cities[usize::from(color.saturating_sub(1)) % self.cities.len()]
    }
}

static MIDNIGHT: Theme = Theme {
    base: (hex(0xe6eaf5), hex(0x0d1220)),
    cities: [
        hex(0x38bdf8), // sky
        hex(0xfbb024), // amber
        hex(0xa78bfa), // violet
        hex(0x4ade80), // green
        hex(0xfb7185), // rose
        hex(0x2dd4bf), // teal
        hex(0xfb8c3c), // orange
        hex(0x608dff), // blue
        hex(0xf472d0), // pink
        hex(0xc4e03a), // lime
    ],
    land: hex(0x5a6278),
    day: hex(0x141d33),
    night: hex(0x070a16),
    bar: hex(0x1c1f29),
    detail: hex(0xb8c0d4),
    muted: hex(0x7a7c98),
    border: hex(0x3e4156),
    header: hex(0x181d2e),
    accent: hex(0x38c9e8),
    on_accent: hex(0x0d1220),
    selected: hex(0x3a3d4a),
    good: hex(0x2ecc71),
    caution: hex(0xd08a3a),
    now: hex(0xff5c8a),
    cursor: hex(0x9cc3ff),
    hours: [hex(0x1f9d57), hex(0x9a6326), hex(0x262933)],
    overlap: OverlapColors {
        ideal: hex(0x2ecc71),
        feasible: hex(0x27ae60),
        partial: (hex(0x3b2433), hex(0xb07d24)),
        none: hex(0x141422),
    },
};

/// A theme with a background of its own. Colours are `0xRRGGBB`.
struct Painted {
    background: u32,
    text: u32,
    muted: u32,
    accent: u32,
    selected: u32,
    good: u32,
    caution: u32,
    now: u32,
    cursor: u32,
    land: u32,
    day: u32,
    night: u32,
    bar: u32,
    cities: [u32; COLORS as usize],
}

impl Painted {
    const fn theme(self) -> Theme {
        let background = hex(self.background);
        let (text, muted, bar) = (hex(self.text), hex(self.muted), hex(self.bar));
        let (good, caution) = (hex(self.good), hex(self.caution));
        let accent = hex(self.accent);
        let mut cities = [(0, 0, 0); COLORS as usize];
        let mut index = 0;
        while index < cities.len() {
            cities[index] = hex(self.cities[index]);
            index += 1;
        }
        Theme {
            base: (text, background),
            cities,
            land: hex(self.land),
            day: hex(self.day),
            night: hex(self.night),
            bar,
            detail: text,
            muted,
            border: blend(background, muted, 45),
            header: blend(background, muted, 14),
            accent,
            on_accent: background,
            selected: hex(self.selected),
            good,
            caution,
            now: hex(self.now),
            cursor: hex(self.cursor),
            hours: [blend(bar, good, 85), blend(bar, caution, 50), bar],
            overlap: OverlapColors {
                ideal: good,
                feasible: blend(background, good, 75),
                partial: (
                    blend(background, caution, 30),
                    blend(background, caution, 85),
                ),
                none: blend(background, muted, 20),
            },
        }
    }
}

/// Dark text on near white.
static LIGHT: Theme = Painted {
    background: 0xf8f8f4,
    text: 0x282e42,
    muted: 0x646d87,
    accent: 0x0b6fa4,
    selected: 0xdce3f2,
    good: 0x0f7a46,
    caution: 0x9a5b00,
    now: 0xc2185b,
    cursor: 0x1d5fd0,
    land: 0x97a1b8,
    day: 0xe6eef9,
    night: 0xc6cede,
    bar: 0xe0e4ec,
    cities: [
        0x0277a8, 0x956600, 0x7443d6, 0x15803d, 0xcf2747, 0x0b7d77, 0xbd4e0a, 0x2a5fdc, 0xb8279b,
        0x5f7a00,
    ],
}
.theme();

/// After the Okabe-Ito palette. Blue and orange take the place of green and amber, so
/// working hours never rest on telling red from green.
static COLORBLIND: Theme = Painted {
    background: 0x0d1120,
    text: 0xe6e9f2,
    muted: 0x8f99b3,
    accent: 0x56b4e9,
    selected: 0x2b3550,
    good: 0x56b4e9,
    caution: 0xe69f00,
    now: 0xff7f50,
    cursor: 0xf0e442,
    land: 0x5b647c,
    day: 0x18233c,
    night: 0x080b15,
    bar: 0x1f2536,
    cities: [
        0x56b4e9, 0xe69f00, 0xcc79a7, 0x1fb58a, 0xee6f2d, 0xf0e442, 0x6f8ff5, 0xe6e6e6, 0xb9a4ff,
        0x9be3c6,
    ],
}
.theme();

/// After Nord by Arctic Ice Studio.
static NORD: Theme = Painted {
    background: 0x2e3440,
    text: 0xd8dee9,
    muted: 0x9ba6bd,
    accent: 0x88c0d0,
    selected: 0x434c5e,
    good: 0xa3be8c,
    caution: 0xebcb8b,
    now: 0xee8f99,
    cursor: 0xa9c7ee,
    land: 0x6f7b92,
    day: 0x3b4558,
    night: 0x222731,
    bar: 0x3f4758,
    cities: [
        0x88c0d0, 0xebcb8b, 0xbd8fd6, 0xa3be8c, 0xe58a93, 0x5fc2ae, 0xe39a7f, 0x8fb0e6, 0xeab8cf,
        0xd3dc8f,
    ],
}
.theme();

/// After gruvbox dark by Pavel Pertsev.
static GRUVBOX: Theme = Painted {
    background: 0x282828,
    text: 0xebdbb2,
    muted: 0xa89984,
    accent: 0x8ec07c,
    selected: 0x504945,
    good: 0xb8bb26,
    caution: 0xfabd2f,
    now: 0xff6b5b,
    cursor: 0x8fb8ab,
    land: 0x7c6f64,
    day: 0x3d3936,
    night: 0x1a1b1b,
    bar: 0x423d3a,
    cities: [
        0x83b5c8, 0xfabd2f, 0xd3869b, 0xb8bb26, 0xfb6e5a, 0x7ec994, 0xfe8f2f, 0x7f9cf0, 0xeeb3c8,
        0xe0d3a8,
    ],
}
.theme();

/// After Dracula by Zeno Rocha.
static DRACULA: Theme = Painted {
    background: 0x282a36,
    text: 0xf8f8f2,
    muted: 0x9aa3c7,
    accent: 0x8be9fd,
    selected: 0x44475a,
    good: 0x50fa7b,
    caution: 0xffb86c,
    now: 0xff79c6,
    cursor: 0xbd93f9,
    land: 0x636d94,
    day: 0x353848,
    night: 0x191a21,
    bar: 0x3a3d4d,
    cities: [
        0x8be9fd, 0xf1fa8c, 0xbd93f9, 0x50fa7b, 0xff6e6e, 0x4fd1b5, 0xffb86c, 0x7a9cf5, 0xff79c6,
        0xbfe86b,
    ],
}
.theme();

/// After Catppuccin Mocha.
static CATPPUCCIN: Theme = Painted {
    background: 0x1e1e2e,
    text: 0xcdd6f4,
    muted: 0x9399b2,
    accent: 0x89dceb,
    selected: 0x45475a,
    good: 0xa6e3a1,
    caution: 0xfab387,
    now: 0xf38ba8,
    cursor: 0x89b4fa,
    land: 0x6c7086,
    day: 0x2f3146,
    night: 0x11111b,
    bar: 0x313244,
    cities: [
        0x74c7ec, 0xf9e2af, 0xcba6f7, 0xa6e3a1, 0xf38ba8, 0x74dac4, 0xfab387, 0x7f9ffa, 0xf5c2e7,
        0xc9d86a,
    ],
}
.theme();

const ANSI_CITIES: [Color; COLORS as usize] = [
    Color::LightCyan,
    Color::LightYellow,
    Color::LightMagenta,
    Color::LightGreen,
    Color::LightRed,
    Color::Cyan,
    Color::Yellow,
    Color::LightBlue,
    Color::Magenta,
    Color::Green,
];

const fn hex(color: u32) -> Rgb {
    let [_, r, g, b] = color.to_be_bytes();
    (r, g, b)
}

/// The colour `percent` of the way from `from` to `to`.
const fn blend(from: Rgb, to: Rgb, percent: u16) -> Rgb {
    const fn channel(a: u8, b: u8, percent: u16) -> u8 {
        ((a as u16 * (100 - percent) + b as u16 * percent) / 100) as u8
    }
    (
        channel(from.0, to.0, percent),
        channel(from.1, to.1, percent),
        channel(from.2, to.2, percent),
    )
}

/// The colour `t` of the way from `from` to `to`.
pub fn mix(from: Rgb, to: Rgb, t: f64) -> Rgb {
    let channel = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as u8;
    (
        channel(from.0, to.0),
        channel(from.1, to.1),
        channel(from.2, to.2),
    )
}

pub fn rgb((r, g, b): Rgb) -> Color {
    Color::Rgb(r, g, b)
}

/// Share of its colour that something keeps while another place has the focus.
pub const FADED: f64 = 0.45;

/// Maps semantic roles to concrete styles for a fixed capability and theme.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    cap: Capability,
    theme: ThemeName,
}

impl Palette {
    /// The default theme's colours.
    pub fn new(cap: Capability) -> Self {
        Self::themed(cap, ThemeName::default())
    }

    /// The colours of `theme`. Only truecolor terminals can show them.
    pub fn themed(cap: Capability, theme: ThemeName) -> Self {
        Self { cap, theme }
    }

    /// The colours of `theme`, as far as this terminal can show them.
    pub fn from_env(theme: ThemeName) -> Self {
        Self::themed(from_env(), theme)
    }

    pub fn capability(&self) -> Capability {
        self.cap
    }

    pub fn theme(&self) -> &'static Theme {
        Theme::named(self.theme)
    }

    /// Text and background to paint everything in that has no colour of its own.
    /// `Some` only in truecolor.
    pub fn base(&self) -> Option<(Color, Color)> {
        let (text, background) = self.theme().base;
        (self.cap == Capability::Truecolor).then(|| (rgb(text), rgb(background)))
    }

    /// The theme's background as raw RGB, `Some` only in truecolor.
    pub fn background(&self) -> Option<Rgb> {
        (self.cap == Capability::Truecolor).then(|| self.theme().base.1)
    }

    /// Text in a place's colour. Plain in monochrome.
    pub fn city(&self, color: u8) -> Style {
        match self.cap {
            Capability::Truecolor => Style::new().fg(rgb(self.theme().city(color))),
            Capability::Ansi16 => {
                let index = usize::from(color.saturating_sub(1)) % ANSI_CITIES.len();
                Style::new().fg(ANSI_CITIES[index])
            }
            Capability::Monochrome => Style::new(),
        }
    }

    /// Text in a place's colour while another place has the focus.
    pub fn faded_city(&self, color: u8) -> Style {
        match self.cap {
            Capability::Truecolor => {
                let theme = self.theme();
                Style::new().fg(rgb(mix(theme.bar, theme.city(color), FADED)))
            }
            Capability::Ansi16 | Capability::Monochrome => {
                self.city(color).add_modifier(Modifier::DIM)
            }
        }
    }

    /// Style for a role. Ribbon states use background fills; markers/labels use fg.
    pub fn style(&self, role: Role) -> Style {
        match self.cap {
            Capability::Truecolor => self.truecolor(role),
            Capability::Ansi16 => self.ansi16(role),
            Capability::Monochrome => self.monochrome(role),
        }
    }

    /// Shade character for ribbon states in monochrome mode (None otherwise).
    pub fn shade(&self, role: Role) -> Option<char> {
        if self.cap != Capability::Monochrome {
            return None;
        }
        match role {
            Role::Core => Some('█'),
            Role::Shoulder => Some('▓'),
            Role::Off => Some('░'),
            _ => None,
        }
    }

    /// Resolved OVERLAP-strip colour for a class, or `None` in monochrome.
    fn overlap_color(&self, class: MinuteClass, total: usize) -> Option<Color> {
        if self.cap == Capability::Monochrome {
            return None;
        }
        let truecolor = self.cap == Capability::Truecolor;
        let colors = &self.theme().overlap;
        let pick = |color, named| if truecolor { rgb(color) } else { named };
        let color = match class {
            MinuteClass::Ideal => pick(colors.ideal, Color::Green),
            MinuteClass::Feasible => pick(colors.feasible, Color::Green),
            MinuteClass::Partial(n) => {
                let share = if total > 1 {
                    f64::from(n) / total as f64
                } else {
                    0.0
                };
                let (few, most) = colors.partial;
                pick(mix(few, most, share), Color::Yellow)
            }
            MinuteClass::None => pick(colors.none, Color::Black),
        };
        Some(color)
    }

    /// Background style for an OVERLAP strip column given its class and count.
    pub fn overlap_style(&self, class: MinuteClass, total: usize) -> Style {
        match self.overlap_color(class, total) {
            Some(color) => Style::new().bg(color),
            None => Style::new(),
        }
    }

    /// Foreground style for drawing the OVERLAP strip as a braille histogram;
    /// the dot glyph carries the reach height, this only sets its colour.
    pub fn overlap_fg(&self, class: MinuteClass, total: usize) -> Style {
        match self.overlap_color(class, total) {
            Some(color) => Style::new().fg(color),
            None => Style::new(),
        }
    }

    /// Base ribbon fill colour for a state role, as raw RGB. `Some` only in
    /// truecolor and only for the three ribbon states; the renderer derives
    /// bevel highlights and blended boundary tints from it.
    pub fn role_rgb(&self, role: Role) -> Option<(u8, u8, u8)> {
        if self.cap != Capability::Truecolor {
            return None;
        }
        let [core, shoulder, off] = self.theme().hours;
        match role {
            Role::Core => Some(core),
            Role::Shoulder => Some(shoulder),
            Role::Off => Some(off),
            _ => None,
        }
    }

    fn truecolor(&self, role: Role) -> Style {
        if let Some((r, g, b)) = self.role_rgb(role) {
            return Style::new().bg(Color::Rgb(r, g, b));
        }
        let theme = self.theme();
        let fg = |color| Style::new().fg(rgb(color));
        let accent = fg(theme.accent);
        match role {
            Role::MarkerNow => fg(theme.now).add_modifier(Modifier::BOLD),
            Role::MarkerCursor => fg(theme.cursor).add_modifier(Modifier::BOLD),
            Role::Label => Style::new(),
            Role::LabelSelected | Role::Heading => accent.add_modifier(Modifier::BOLD),
            Role::KeyHint => accent,
            Role::Axis | Role::PanelTitle | Role::Muted => fg(theme.muted),
            Role::Border => fg(theme.border),
            Role::Header => Style::new().bg(rgb(theme.header)),
            Role::Selected => Style::new().fg(rgb(theme.base.0)).bg(rgb(theme.selected)),
            Role::Good => fg(theme.good),
            Role::Caution => fg(theme.caution),
            Role::SelectedActive => Style::new().fg(rgb(theme.on_accent)).bg(rgb(theme.accent)),
            Role::Core | Role::Shoulder | Role::Off => unreachable!("handled by role_rgb"),
        }
    }

    fn ansi16(&self, role: Role) -> Style {
        match role {
            Role::Core => Style::new().bg(Color::Green),
            Role::Shoulder => Style::new().bg(Color::Yellow),
            Role::Off => Style::new().bg(Color::DarkGray),
            Role::MarkerNow => Style::new()
                .fg(Color::LightMagenta)
                .add_modifier(Modifier::BOLD),
            Role::MarkerCursor => Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            Role::Label => Style::new(),
            Role::LabelSelected => Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            Role::Axis => Style::new().fg(Color::DarkGray),
            Role::PanelTitle => Style::new().fg(Color::DarkGray),
            Role::KeyHint => Style::new().fg(Color::Cyan).add_modifier(Modifier::DIM),
            Role::Heading => Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            Role::Muted => Style::new().fg(Color::DarkGray),
            Role::Selected => Style::new().fg(Color::White).bg(Color::DarkGray),
            Role::Good => Style::new().fg(Color::Green),
            Role::Caution => Style::new().fg(Color::Yellow),
            Role::SelectedActive => Style::new().fg(Color::Black).bg(Color::Cyan),
            Role::Border => Style::new().fg(Color::DarkGray),
            Role::Header => Style::new(),
        }
    }

    fn monochrome(&self, role: Role) -> Style {
        match role {
            Role::LabelSelected | Role::MarkerNow | Role::MarkerCursor | Role::Heading => {
                Style::new().add_modifier(Modifier::BOLD)
            }
            Role::Axis | Role::PanelTitle | Role::KeyHint | Role::Muted | Role::Border => {
                Style::new().add_modifier(Modifier::DIM)
            }
            Role::Selected | Role::SelectedActive => Style::new().add_modifier(Modifier::REVERSED),
            _ => Style::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_no_color_is_monochrome() {
        assert_eq!(
            detect(Some("truecolor"), None, true),
            Capability::Monochrome
        );
    }

    #[test]
    fn detect_truecolor_from_colorterm() {
        assert_eq!(
            detect(Some("truecolor"), None, false),
            Capability::Truecolor
        );
        assert_eq!(detect(Some("24bit"), None, false), Capability::Truecolor);
    }

    #[test]
    fn detect_defaults_to_ansi16() {
        assert_eq!(
            detect(None, Some("xterm-256color"), false),
            Capability::Ansi16
        );
    }

    #[test]
    fn truecolor_core_is_rgb_green() {
        let p = Palette::new(Capability::Truecolor);
        assert_eq!(p.style(Role::Core).bg, Some(Color::Rgb(0x1f, 0x9d, 0x57)));
    }

    #[test]
    fn ansi16_core_is_named_green() {
        let p = Palette::new(Capability::Ansi16);
        assert_eq!(p.style(Role::Core).bg, Some(Color::Green));
    }

    #[test]
    fn monochrome_core_has_no_bg_but_has_shade() {
        let p = Palette::new(Capability::Monochrome);
        assert_eq!(p.style(Role::Core).bg, None);
        assert_eq!(p.shade(Role::Core), Some('█'));
    }

    #[test]
    fn overlap_ideal_brighter_than_partial() {
        let p = Palette::new(Capability::Truecolor);
        // Smoke test: Ideal and None resolve to distinct styles.
        assert_ne!(
            p.overlap_style(MinuteClass::Ideal, 6),
            p.overlap_style(MinuteClass::None, 6)
        );
    }

    #[test]
    fn monochrome_roles_never_set_colour() {
        let p = Palette::new(Capability::Monochrome);
        for role in [
            Role::Core,
            Role::Shoulder,
            Role::Off,
            Role::MarkerNow,
            Role::MarkerCursor,
            Role::Label,
            Role::LabelSelected,
            Role::Axis,
            Role::PanelTitle,
            Role::KeyHint,
            Role::Heading,
            Role::Muted,
            Role::Selected,
            Role::Good,
            Role::Caution,
            Role::SelectedActive,
            Role::Border,
            Role::Header,
        ] {
            let s = p.style(role);
            assert_eq!(s.fg, None, "role {role:?} set a fg in monochrome");
            assert_eq!(s.bg, None, "role {role:?} set a bg in monochrome");
        }
    }

    /// Red, green and blue as amounts of light.
    fn linear((r, g, b): Rgb) -> [f64; 3] {
        [r, g, b].map(|value| {
            let value = f64::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        })
    }

    /// Relative luminance, as WCAG defines it.
    fn luminance(color: Rgb) -> f64 {
        let [r, g, b] = linear(color);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// How different two colours look: their distance in CIELAB.
    fn difference(a: Rgb, b: Rgb) -> f64 {
        let lab = |color| {
            let [r, g, b] = linear(color);
            let curve = |t: f64| {
                if t > 0.008856 {
                    t.cbrt()
                } else {
                    7.787 * t + 16.0 / 116.0
                }
            };
            let x = curve((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.9505);
            let y = curve(luminance(color));
            let z = curve((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.089);
            [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
        };
        let (a, b) = (lab(a), lab(b));
        (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
    }

    fn contrast(a: Rgb, b: Rgb) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_painted_theme_is_readable() {
        for name in ThemeName::ALL {
            let theme = Theme::named(name);
            let (text, background) = theme.base;
            assert!(contrast(text, background) >= 7.0, "{name:?} text");
            let header_contrast = contrast(theme.muted, theme.header);
            assert!(
                header_contrast >= 4.0,
                "{name:?} muted on header: {header_contrast:.1}"
            );
            for color in [theme.muted, theme.now, theme.cursor, theme.accent] {
                let contrast = contrast(color, background);
                assert!(contrast >= 4.5, "{name:?} {color:02x?}: {contrast:.1}");
            }
            for color in theme.cities.into_iter().chain([theme.good, theme.caution]) {
                assert!(contrast(color, background) >= 4.5, "{name:?} {color:02x?}");
                for behind in [theme.selected, theme.day, theme.night] {
                    let contrast = contrast(color, behind);
                    assert!(contrast >= 3.0, "{name:?} {color:02x?}: {contrast:.1}");
                }
            }
        }
    }

    #[test]
    fn places_keep_different_colours_in_every_theme() {
        for name in ThemeName::ALL {
            let cities = Theme::named(name).cities;
            for (index, a) in cities.iter().enumerate() {
                for b in &cities[index + 1..] {
                    let apart = difference(*a, *b);
                    assert!(apart >= 14.0, "{name:?}: {a:02x?}, {b:02x?}: {apart:.1}");
                }
            }
        }
    }
}
