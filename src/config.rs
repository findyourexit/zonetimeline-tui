//! Configuration loading, migration, saving, and merging with CLI overrides.
//!
//! Resolution order (highest priority first):
//!
//! 1. **CLI flags** -- always win when provided
//! 2. **Explicit `--config` path** -- used verbatim for both read and write
//! 3. **New-style path** -- `<config_dir>/zonetimeline-tui/config.toml`
//! 4. **Legacy path** -- `<config_dir>/zonetimeline/config` (read-only fallback)
//! 5. **Built-in defaults**
//!
//! Writes always target the new-style path (or the explicit path). Files written
//! before version 2 are converted on load, and copied to `<name>.bak` before they
//! are first overwritten.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use directories::ProjectDirs;
use jiff::civil::Time;
use serde::{Deserialize, Serialize};

use crate::cli::Cli;
use crate::config_edit;
use crate::core::alerts::Alert;
use crate::core::model::{
    AmbientMap, BarColor, ClockFormat, DEFAULT_STEP_MINUTES, FULL_NIGHT_SHADE, LandColor,
    MAX_SHOULDER_HOURS, MapLabels, SessionConfig, SortMode, ThemeName, ViewMode,
};
use crate::core::place::{COLORS, Place};
use crate::core::timezones::parse_zone;
use crate::core::weather::WeatherSetting;
use crate::core::windows::{Weekdays, WorkHours, default_presets};

/// Format version written to the config file.
pub const CONFIG_VERSION: u32 = 2;
/// Zones shown when neither CLI nor config supplies any.
pub const DEFAULT_ZONES: [&str; 4] = ["UTC", "local", "America/New_York", "Europe/London"];
/// Hours shown by `--plain` unless configured.
pub const DEFAULT_NHOURS: u16 = 24;
/// Longest step accepted for `step_minutes`.
const MAX_STEP_MINUTES: u16 = 12 * 60;

/// Pair of filesystem paths used to locate config files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigRoots {
    /// Canonical path: `<config_dir>/zonetimeline-tui/config.toml`.
    pub new_config_path: PathBuf,
    /// Legacy path: `<config_dir>/zonetimeline/config`.
    pub legacy_config_path: PathBuf,
}

impl ConfigRoots {
    /// Derive config roots from the platform-standard directories.
    pub fn from_project_dirs() -> Result<Self> {
        let dirs = ProjectDirs::from("", "", "zonetimeline-tui")
            .ok_or_else(|| anyhow!("could not determine config directories"))?;
        let config_dir = dirs.config_dir();
        let base_dir = config_dir
            .parent()
            .ok_or_else(|| anyhow!("could not determine legacy config directory"))?;

        Ok(Self {
            new_config_path: config_dir.join("config.toml"),
            legacy_config_path: base_dir.join("zonetimeline").join("config"),
        })
    }

    /// Build config roots under an arbitrary base directory (useful for tests).
    pub fn from_base(base: impl AsRef<Path>) -> Self {
        let base = base.as_ref();
        Self {
            new_config_path: base.join("zonetimeline-tui").join("config.toml"),
            legacy_config_path: base.join("zonetimeline").join("config"),
        }
    }
}

/// Resolved read/write paths for the current session.
///
/// `load_path` may differ from `save_path` when reading from the legacy
/// location -- saves always go to the new-style path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigSource {
    /// Where to read from (`None` when no config file exists yet).
    pub load_path: Option<PathBuf>,
    /// Where to write on save (always the new-style or explicit path).
    pub save_path: PathBuf,
}

impl ConfigSource {
    /// Create a `ConfigSource` with explicit paths.
    pub fn new(load_path: Option<PathBuf>, save_path: PathBuf) -> Self {
        Self {
            load_path,
            save_path,
        }
    }
}

/// On-disk TOML representation of the configuration file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FileConfig {
    /// Format version.
    pub version: u32,
    /// `[general]` table.
    pub general: GeneralConfig,
    /// `[overlap]` table.
    pub overlap: OverlapConfig,
    /// `[alerts]` table.
    #[serde(skip_serializing_if = "AlertsConfig::is_default")]
    pub alerts: AlertsConfig,
    /// `[home]` table: the place times are compared against.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home: Option<Place>,
    /// `[[places]]` in the user's own order. Empty means the built-in defaults.
    pub places: Vec<Place>,
}

impl Default for FileConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            general: GeneralConfig::default(),
            overlap: OverlapConfig::default(),
            alerts: AlertsConfig::default(),
            home: None,
            places: Vec::new(),
        }
    }
}

/// `[general]` section of the config file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    /// Hours visible, centred on the current instant; unset shows the home day.
    pub nhours: Option<u16>,
    /// Minutes moved by one press of left or right.
    pub step_minutes: Option<u16>,
    /// Fixed starting time (`HH:MM` UTC); unset means "now".
    pub anchor_time: Option<String>,
    /// Plain-text output width override.
    pub width: Option<u16>,
    /// If `true`, skip the TUI and use plain-text output.
    pub plain: bool,
    /// Row sort strategy.
    pub sort_mode: Option<SortMode>,
    /// View the TUI opens in (`both`, `map` or `table`).
    pub default_view: Option<ViewMode>,
    /// What bar colours stand for (`city` or `status`).
    pub bar_color: Option<BarColor>,
    /// Colour of land that matches no place (`neutral` or `closest`).
    pub land_color: Option<LandColor>,
    /// How times are written (`24h` or `12h`).
    pub clock: Option<ClockFormat>,
    /// What map labels say below the name (`time` or `zone`).
    pub map_labels: Option<MapLabels>,
    /// How strongly night darkens the map, in percent.
    pub night_shade: Option<u8>,
    /// Whether the overlap row is shown.
    pub overlap_row: Option<bool>,
    /// Whether the TUI responds to the mouse.
    pub mouse: Option<bool>,
    /// Colours of the TUI, by name (`midnight`, `light` and so on).
    pub theme: Option<ThemeName>,
    /// What the map does in the ambient view (`drift`, `still` or `follow`).
    pub ambient_map: Option<AmbientMap>,
    /// Time of day (`HH:MM`) that `follow` keeps in the middle of the map.
    pub ambient_follow: Option<String>,
    /// The weather in each place, from the internet (`off`, `c` or `f`).
    pub weather: Option<WeatherSetting>,
}

/// `[overlap]` section -- working hours for places without their own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlapConfig {
    /// Working hours.
    pub default_window: WorkHours,
    /// Working days.
    pub default_days: Weekdays,
    /// Hours of "shoulder" time around each shift.
    pub shoulder_hours: u16,
    /// Working hours that `w` switches between.
    pub hours_presets: Option<Vec<WorkHours>>,
}

impl Default for OverlapConfig {
    fn default() -> Self {
        Self {
            default_window: WorkHours::default(),
            default_days: Weekdays::default(),
            shoulder_hours: 1,
            hours_presets: None,
        }
    }
}

/// `[alerts]` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AlertsConfig {
    /// Such as `09:00 Tokyo=Asia/Tokyo`, `open London` and `close NYSE`.
    pub list: Vec<Alert>,
    /// Ring the terminal's bell.
    pub bell: bool,
    /// Show a desktop notification.
    pub desktop: bool,
}

impl Default for AlertsConfig {
    fn default() -> Self {
        Self {
            list: Vec::new(),
            bell: true,
            desktop: true,
        }
    }
}

impl AlertsConfig {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The format used before version 2: zones as strings, hours keyed by zone.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct FileConfigV1 {
    general: GeneralConfigV1,
    overlap: OverlapConfigV1,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct GeneralConfigV1 {
    zones: Vec<String>,
    zone: Vec<String>,
    ordered_zones: Vec<String>,
    #[serde(flatten)]
    rest: GeneralConfig,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct OverlapConfigV1 {
    default_window: Option<String>,
    work_hours: BTreeMap<String, String>,
    shoulder_hours: Option<u16>,
}

impl TryFrom<FileConfigV1> for FileConfig {
    type Error = anyhow::Error;

    fn try_from(old: FileConfigV1) -> Result<Self> {
        let GeneralConfigV1 {
            zones,
            zone,
            ordered_zones,
            mut rest,
        } = old.general;
        // Version 1 always wrote its default of 24; version 2 shows the home day.
        rest.nhours = rest.nhours.filter(|&hours| hours != 24);

        let mut listed = if ordered_zones.is_empty() {
            [zones, zone].concat()
        } else {
            ordered_zones
        };
        // The UTC row used to be built in, whatever the list said.
        listed.retain(|zone| !matches!(zone.trim().to_ascii_uppercase().as_str(), "UTC" | "GMT"));
        let mut places = Vec::with_capacity(listed.len() + 1);
        if !listed.is_empty() {
            places.push(Place::new("UTC"));
        }
        for zone in listed {
            let hours = old
                .overlap
                .work_hours
                .get(&zone)
                .map(|hours| hours.parse())
                .transpose()?;
            places.push(Place {
                hours,
                ..Place::new(zone)
            });
        }

        let defaults = OverlapConfig::default();
        Ok(Self {
            general: rest,
            overlap: OverlapConfig {
                default_window: match old.overlap.default_window.as_deref() {
                    None | Some("") => defaults.default_window,
                    Some(window) => window.parse()?,
                },
                default_days: defaults.default_days,
                hours_presets: None,
                shoulder_hours: old
                    .overlap
                    .shoulder_hours
                    .unwrap_or(defaults.shoulder_hours),
            },
            places,
            ..Self::default()
        })
    }
}

/// Determine where to read and write configuration.
///
/// If an explicit path is given (via `--config`), it is used for both read
/// and write. Otherwise the new-style path is preferred for reading, with a
/// fallback to the legacy path.
pub fn locate_config(explicit: Option<PathBuf>, roots: &ConfigRoots) -> ConfigSource {
    if let Some(path) = explicit {
        return ConfigSource::new(Some(path.clone()), path);
    }

    let load_path = if roots.new_config_path.exists() {
        Some(roots.new_config_path.clone())
    } else if roots.legacy_config_path.exists() {
        Some(roots.legacy_config_path.clone())
    } else {
        None
    };

    ConfigSource::new(load_path, roots.new_config_path.clone())
}

/// Read, convert and validate the config file. Returns defaults when there is none.
pub fn load_file_config(source: &ConfigSource) -> Result<FileConfig> {
    load_config(source).map(|(file, _)| file)
}

/// The same, with the settings in the file that mean nothing to this version, such as
/// `thme (general)`. They may be misspelled, or from a newer one.
pub fn load_config(source: &ConfigSource) -> Result<(FileConfig, Vec<String>)> {
    let Some(path) = source.load_path.as_ref().filter(|path| path.exists()) else {
        return Ok(Default::default());
    };
    let raw = fs::read_to_string(path)
        .with_context(|| format!("failed to read config file {}", path.display()))?;
    parse_config(&raw).with_context(|| format!("failed to parse config file {}", path.display()))
}

/// Whether `raw` predates the `version` key.
fn is_version_1(raw: &str) -> bool {
    raw.parse::<toml::Table>()
        .is_ok_and(|table| !table.contains_key("version"))
}

/// The section and name of an unknown setting, from a path such as `places.0.huors`.
fn describe_unknown(path: &str) -> String {
    let is_name = |part: &&str| *part != "?" && part.parse::<usize>().is_err();
    let mut parts: Vec<&str> = path.split('.').filter(is_name).collect();
    let name = parts.pop().unwrap_or(path);
    if parts.is_empty() {
        name.to_string()
    } else {
        format!("{name} ({})", parts.join("."))
    }
}

fn parse_config(raw: &str) -> Result<(FileConfig, Vec<String>)> {
    let mut unknown = Vec::new();
    let file: FileConfig = if is_version_1(raw) {
        toml::from_str::<FileConfigV1>(raw)?.try_into()?
    } else {
        serde_ignored::deserialize(toml::Deserializer::parse(raw)?, |path| {
            let setting = describe_unknown(&path.to_string());
            if !unknown.contains(&setting) {
                unknown.push(setting);
            }
        })?
    };
    if file.version != CONFIG_VERSION {
        bail!(
            "config version {} is not supported by this version of ztl",
            file.version
        );
    }
    if let Some(time) = &file.general.anchor_time {
        Time::strptime("%H:%M", time).with_context(|| format!("invalid anchor_time {time:?}"))?;
    }
    if let Some(time) = &file.general.ambient_follow {
        Time::strptime("%H:%M", time)
            .with_context(|| format!("invalid ambient_follow {time:?}"))?;
    }
    if let Some(step) = file.general.step_minutes
        && !(1..=MAX_STEP_MINUTES).contains(&step)
    {
        bail!("step_minutes must be between 1 and {MAX_STEP_MINUTES}");
    }
    if file
        .general
        .night_shade
        .is_some_and(|shade| shade > FULL_NIGHT_SHADE)
    {
        bail!("night_shade must be between 0 and {FULL_NIGHT_SHADE}");
    }
    if file.overlap.shoulder_hours > MAX_SHOULDER_HOURS {
        bail!("shoulder_hours must be between 0 and {MAX_SHOULDER_HOURS}");
    }
    if file
        .overlap
        .hours_presets
        .as_ref()
        .is_some_and(Vec::is_empty)
    {
        bail!("hours_presets needs at least one entry");
    }
    for place in file.home.iter().chain(&file.places) {
        parse_zone(&place.zone)?;
        if let Some(color) = place.color
            && !(1..=COLORS).contains(&color)
        {
            bail!("color must be between 1 and {COLORS}");
        }
    }
    Ok((file, unknown))
}

/// The config file as last read or written, and whether it may be written.
#[derive(Debug, Clone)]
pub struct Store {
    path: PathBuf,
    file: FileConfig,
    /// The file on disk could not be read, so it must not be overwritten.
    unreadable: bool,
    /// Places came from the command line, so edits stay in this session.
    pub session_only: bool,
}

impl Store {
    /// A store for `file`, as loaded from `source`.
    pub fn new(source: ConfigSource, file: FileConfig, session_only: bool) -> Self {
        Self {
            path: source.save_path,
            file,
            unreadable: false,
            session_only,
        }
    }

    /// A store that refuses every write, for a config file that failed to load.
    pub fn unreadable(source: ConfigSource) -> Self {
        Self {
            unreadable: true,
            ..Self::new(source, FileConfig::default(), false)
        }
    }

    /// Whether the config file failed to load.
    pub fn is_unreadable(&self) -> bool {
        self.unreadable
    }

    /// Apply `change` and write the file if that altered anything. Settings that
    /// came from command-line flags are left as they are on disk, as are comments
    /// and anything else in the file that `change` did not touch.
    pub fn update(&mut self, change: impl FnOnce(&mut FileConfig)) -> Result<()> {
        if self.unreadable {
            bail!("Not saved: fix {} first", self.path.display());
        }
        let mut file = self.file.clone();
        change(&mut file);
        if file != self.file {
            let text = match fs::read_to_string(&self.path) {
                Ok(text) => {
                    // It may have been edited since it was loaded.
                    if parse_config(&text).is_err() {
                        bail!("Not saved: fix {} first", self.path.display());
                    }
                    if is_version_1(&text) {
                        back_up(&self.path)?;
                        config_edit::convert_version_1(&text, &file)?
                    } else {
                        config_edit::apply_changes(&text, &self.file, &file)?
                    }
                }
                Err(error) if error.kind() == ErrorKind::NotFound => toml::to_string(&file)?,
                Err(error) => {
                    return Err(error).with_context(|| {
                        format!("failed to read config file {}", self.path.display())
                    });
                }
            };
            write_config(&self.path, &text)?;
            self.file = file;
        }
        Ok(())
    }
}

/// Replace the saved config with defaults, keeping the old file as a backup.
/// Returns the backup path if there was a file to back up.
pub fn reset_config(source: &ConfigSource) -> Result<Option<PathBuf>> {
    let backup = source
        .save_path
        .exists()
        .then(|| back_up(&source.save_path))
        .transpose()?;
    write_config(&source.save_path, &toml::to_string(&FileConfig::default())?)?;
    Ok(backup)
}

/// `config.toml` -> `config.toml<suffix>`.
fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().map_or_else(OsString::new, OsString::from);
    name.push(suffix);
    path.with_file_name(name)
}

fn back_up(path: &Path) -> Result<PathBuf> {
    let backup = sibling(path, ".bak");
    fs::copy(path, &backup)
        .with_context(|| format!("failed to back up config to {}", backup.display()))?;
    Ok(backup)
}

/// Write `text` to `path` in one step, so an interrupted save cannot leave half
/// a config behind.
fn write_config(path: &Path, text: &str) -> Result<()> {
    // Write through a symlink rather than replacing it.
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let context = || format!("failed to write config file {}", path.display());

    let permissions = match fs::metadata(&target) {
        Ok(metadata) => Some(metadata.permissions()),
        Err(_) => {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).with_context(|| {
                    format!("failed to create config directory {}", parent.display())
                })?;
            }
            None
        }
    };

    let temporary = sibling(&target, &format!(".{}.tmp", std::process::id()));
    let written = fs::write(&temporary, text)
        .and_then(|()| match permissions {
            Some(permissions) => fs::set_permissions(&temporary, permissions),
            None => Ok(()),
        })
        .and_then(|()| fs::rename(&temporary, &target));
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written.with_context(context)
}

/// The built-in list, without a second row for a zone this computer is already in.
fn default_places() -> Vec<Place> {
    let local = parse_zone("local").ok();
    DEFAULT_ZONES
        .into_iter()
        .filter(|&zone| zone == "local" || zone == "UTC" || parse_zone(zone).ok() != local)
        .map(Place::new)
        .collect()
}

/// Merge file-based config with CLI overrides to produce a [`SessionConfig`].
///
/// `--zones` replaces the saved places for this session (and places given as
/// plain arguments) and `--zone` adds to them; file values fill in whatever the CLI didn't specify.
pub fn merge_with_cli(cli: &Cli, file: &FileConfig) -> Result<SessionConfig> {
    let parse = |inputs: &[String]| -> Result<Vec<Place>> {
        Ok(inputs
            .iter()
            .map(|input| Place::parse(input))
            .collect::<Result<_, _>>()?)
    };
    let mut places = if !(cli.zones.is_empty() && cli.places.is_empty()) {
        [parse(&cli.places)?, parse(&cli.zones)?].concat()
    } else if file.places.is_empty() {
        default_places()
    } else {
        file.places.clone()
    };
    places.extend(parse(&cli.zone)?);

    let general = &file.general;
    Ok(SessionConfig {
        places,
        home: file.home.clone(),
        nhours: cli.nhours.or(general.nhours),
        anchor_time: cli.time.or_else(|| {
            let time = general.anchor_time.as_deref()?;
            Time::strptime("%H:%M", time).ok()
        }),
        width: cli.width.or(general.width),
        plain: cli.plain || general.plain,
        default_window: file.overlap.default_window.clone(),
        default_days: file.overlap.default_days,
        hours_presets: file
            .overlap
            .hours_presets
            .clone()
            .unwrap_or_else(default_presets),
        shoulder_hours: cli.shoulder_hours.unwrap_or(file.overlap.shoulder_hours),
        step_minutes: general.step_minutes.unwrap_or(DEFAULT_STEP_MINUTES),
        sort_mode: general.sort_mode.unwrap_or_default(),
        default_view: if cli.map {
            ViewMode::Map
        } else {
            general.default_view.unwrap_or_default()
        },
        bar_color: general.bar_color.unwrap_or_default(),
        land_color: general.land_color.unwrap_or_default(),
        clock: general.clock.unwrap_or_default(),
        map_labels: general.map_labels.unwrap_or_default(),
        night_shade: general.night_shade.unwrap_or(FULL_NIGHT_SHADE),
        overlap_row: general.overlap_row.unwrap_or(true),
        mouse: !cli.no_mouse && general.mouse.unwrap_or(true),
        theme: cli.theme.or(general.theme).unwrap_or_default(),
        ambient_map: general.ambient_map.unwrap_or_default(),
        ambient_follow: general
            .ambient_follow
            .as_deref()
            .and_then(|time| Time::strptime("%H:%M", time).ok())
            .unwrap_or(Time::constant(12, 0, 0, 0)),
        weather: general.weather.unwrap_or_default(),
        alerts: file.alerts.list.clone(),
        alert_bell: file.alerts.bell,
        alert_desktop: file.alerts.desktop,
    })
}
