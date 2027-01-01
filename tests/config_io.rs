use std::fs;
use std::path::{Path, PathBuf};

use clap::Parser;
use jiff::civil::time;
use tempfile::tempdir;
use zonetimeline_tui::cli::Cli;
use zonetimeline_tui::config::{
    CONFIG_VERSION, ConfigRoots, ConfigSource, FileConfig, Store, load_config, load_file_config,
    locate_config, merge_with_cli, reset_config,
};
use zonetimeline_tui::core::model::{
    BarColor, ClockFormat, LandColor, MapLabels, SessionConfig, SortMode, ThemeName, ViewMode,
};
use zonetimeline_tui::core::place::Place;
use zonetimeline_tui::core::windows::default_presets;

/// A config a 0.4 user would have: every old key, a custom order, and UTC.
const VERSION_1: &str = r#"
[general]
zones = ["UTC", "Europe/London", "America/New_York"]
zone = ["Asia/Tokyo"]
ordered_zones = ["Asia/Tokyo", "Europe/London", "America/New_York"]
nhours = 24
anchor_time = "07:30"
width = 120
plain = false
sort_mode = "manual"
default_view = "map"

[overlap]
default_window = "08:00-16:00"
shoulder_hours = 2

[overlap.work_hours]
"Asia/Tokyo" = "22:00-06:00"
"Mars/Olympus" = "never"
"#;

fn write(dir: &Path, text: &str) -> PathBuf {
    let path = dir.join("config.toml");
    fs::write(&path, text).unwrap();
    path
}

fn source(path: &Path) -> ConfigSource {
    ConfigSource::new(Some(path.to_path_buf()), path.to_path_buf())
}

fn load(text: &str) -> anyhow::Result<FileConfig> {
    let dir = tempdir().unwrap();
    load_file_config(&source(&write(dir.path(), text)))
}

fn merge(args: &[&str], file: &FileConfig) -> SessionConfig {
    let args = std::iter::once("ztl").chain(args.iter().copied());
    merge_with_cli(&Cli::parse_from(args), file).unwrap()
}

fn zones(session: &SessionConfig) -> Vec<&str> {
    session.places.iter().map(|p| p.zone.as_str()).collect()
}

#[test]
fn explicit_config_path_controls_load_and_save_target() {
    let root = tempdir().unwrap();
    let explicit = root.path().join("custom.toml");
    fs::write(&explicit, "[general]\nnhours = 8\n").unwrap();

    let source = locate_config(Some(explicit.clone()), &ConfigRoots::from_base(root.path()));

    assert_eq!(source.load_path, Some(explicit.clone()));
    assert_eq!(source.save_path, explicit);
}

#[test]
fn missing_new_config_falls_back_to_legacy_for_read_but_not_write() {
    let root = tempdir().unwrap();
    let legacy = root.path().join("zonetimeline").join("config");
    fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    fs::write(&legacy, "[general]\nnhours = 12\n").unwrap();

    let source = locate_config(None, &ConfigRoots::from_base(root.path()));

    assert_eq!(source.load_path, Some(legacy));
    assert_eq!(
        source.save_path,
        root.path().join("zonetimeline-tui").join("config.toml")
    );
}

#[test]
fn new_config_wins_over_legacy_when_both_exist() {
    let root = tempdir().unwrap();
    let roots = ConfigRoots::from_base(root.path());

    fs::create_dir_all(roots.new_config_path.parent().unwrap()).unwrap();
    fs::create_dir_all(roots.legacy_config_path.parent().unwrap()).unwrap();
    fs::write(&roots.new_config_path, "[general]\nnhours = 8\n").unwrap();
    fs::write(&roots.legacy_config_path, "[general]\nnhours = 12\n").unwrap();

    let source = locate_config(None, &roots);

    assert_eq!(source.load_path, Some(roots.new_config_path.clone()));
    assert_eq!(source.save_path, roots.new_config_path);
}

#[test]
fn missing_configs_default_save_target_to_new_path() {
    let root = tempdir().unwrap();
    let roots = ConfigRoots::from_base(root.path());

    let source = locate_config(None, &roots);

    assert_eq!(source.load_path, None);
    assert_eq!(source.save_path, roots.new_config_path);
}

#[test]
fn load_file_config_returns_default_when_file_is_missing() {
    let source = ConfigSource::new(None, std::env::temp_dir().join("config.toml"));

    let loaded = load_file_config(&source).unwrap();

    assert_eq!(loaded, FileConfig::default());
}

#[test]
fn version_1_converts_without_losing_places_order_or_hours() {
    let file = load(VERSION_1).unwrap();
    assert_eq!(file.version, CONFIG_VERSION);

    let session = merge(&[], &file);
    assert_eq!(
        zones(&session),
        ["UTC", "Asia/Tokyo", "Europe/London", "America/New_York"]
    );
    assert_eq!(
        session.places[1].hours.as_ref().unwrap().to_string(),
        "22:00-06:00"
    );
    assert_eq!(session.places[2].hours, None);
    assert_eq!(session.default_window.to_string(), "08:00-16:00");
    assert_eq!(session.default_days.to_string(), "Mon-Fri");
    assert_eq!(session.shoulder_hours, 2);
    assert_eq!(session.nhours, None, "the old default becomes the new one");
    assert_eq!(session.anchor_time, Some(time(7, 30, 0, 0)));
    assert_eq!(session.width, Some(120));
    assert_eq!(session.sort_mode, SortMode::Manual);
    assert_eq!(session.default_view, ViewMode::Map);
}

#[test]
fn version_1_without_a_saved_order_lists_zones_then_zone() {
    let file =
        load("[general]\nzones = [\"Europe/London\"]\nzone = [\"Asia/Tokyo\"]\nnhours = 36\n")
            .unwrap();
    let session = merge(&[], &file);
    assert_eq!(zones(&session), ["UTC", "Europe/London", "Asia/Tokyo"]);
    assert_eq!(session.nhours, Some(36));
}

#[test]
fn settings_only_version_1_config_gets_the_default_places() {
    let file = load("[general]\nnhours = 8\n").unwrap();
    assert_eq!(
        merge(&[], &file).places,
        merge(&[], &FileConfig::default()).places
    );
}

#[test]
fn first_save_backs_up_a_version_1_file() {
    let dir = tempdir().unwrap();
    let path = write(dir.path(), VERSION_1);
    let file = load_file_config(&source(&path)).unwrap();
    let mut store = Store::new(source(&path), file.clone(), false);
    let backup = dir.path().join("config.toml.bak");

    store.update(|_| {}).unwrap();
    assert!(!backup.exists(), "nothing changed, nothing written");

    store
        .update(|file| file.places.push(Place::new("Asia/Dubai")))
        .unwrap();
    assert_eq!(fs::read_to_string(&backup).unwrap(), VERSION_1);
    let mut expected = file;
    expected.places.push(Place::new("Asia/Dubai"));
    assert_eq!(load_file_config(&source(&path)).unwrap(), expected);

    // Later saves leave the backup alone.
    store.update(|file| file.places.clear()).unwrap();
    assert_eq!(fs::read_to_string(&backup).unwrap(), VERSION_1);
    let names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names.len(), 2, "no temporary files left: {names:?}");
}

#[test]
fn version_2_round_trips_names_hours_days_and_home() {
    let text = r#"
version = 2

[general]
step_minutes = 30
sort_mode = "label_desc"

[overlap]
default_window = "09:00-17:00"
default_days = "Sun-Thu"
shoulder_hours = 0

[home]
name = "Base"
zone = "Asia/Dubai"

[[places]]
name = "San Francisco"
zone = "America/Los_Angeles"

[[places]]
zone = "America/Los_Angeles"
hours = "22:00-06:00"
days = "Mon,Wed"
"#;
    let dir = tempdir().unwrap();
    let path = write(dir.path(), text);
    let file = load_file_config(&source(&path)).unwrap();
    let session = merge(&[], &file);
    assert_eq!(session.places[0].label(), "San Francisco");
    assert_eq!(session.places[1].days.unwrap().to_string(), "Mon,Wed");
    assert_eq!(session.home.as_ref().unwrap().label(), "Base");
    assert_eq!(session.step_minutes, 30);
    assert_eq!(session.default_days.to_string(), "Sun-Thu");

    let mut store = Store::new(source(&path), file.clone(), false);
    store
        .update(|file| file.general.sort_mode = Some(SortMode::Manual))
        .unwrap();
    let mut expected = file;
    expected.general.sort_mode = Some(SortMode::Manual);
    assert_eq!(load_file_config(&source(&path)).unwrap(), expected);
}

#[test]
fn bad_values_are_reported_with_the_file_name() {
    for (text, problem) in [
        ("not toml", "expected"),
        ("[general]\nanchor_time = \"25:99\"\n", "anchor_time"),
        ("[general]\nzones = [\"Mars/Olympus\"]\n", "Mars/Olympus"),
        ("[overlap]\ndefault_window = \"nine\"\n", "nine"),
        ("version = 3\n", "version 3"),
        ("version = 2\n[[places]]\nzone = \"Łódź\"\n", "Łódź"),
        (
            "version = 2\n[[places]]\nzone = \"UTC\"\ndays = \"often\"\n",
            "often",
        ),
        ("version = 2\n[home]\nzone = \"Nowhere\"\n", "Nowhere"),
        ("version = 2\n[general]\nstep_minutes = 0\n", "step_minutes"),
        ("version = 2\n[general]\nnight_shade = 101\n", "night_shade"),
        ("version = 2\n[general]\nclock = \"13h\"\n", "13h"),
        (
            "version = 2\n[overlap]\nshoulder_hours = 25\n",
            "shoulder_hours",
        ),
    ] {
        let error = format!("{:#}", load(text).unwrap_err());
        assert!(error.contains("failed to parse config file"), "{error}");
        assert!(error.contains(problem), "{text:?}: {error}");
    }
}

#[test]
fn command_line_values_win_over_the_file() {
    let file = load(VERSION_1).unwrap();
    let session = merge(
        &[
            "-n",
            "48",
            "-t",
            "09:00",
            "-w",
            "60",
            "--shoulder-hours",
            "3",
        ],
        &file,
    );
    assert_eq!(session.nhours, Some(48));
    assert_eq!(session.anchor_time, Some(time(9, 0, 0, 0)));
    assert_eq!(session.width, Some(60));
    assert_eq!(session.shoulder_hours, 3);
    assert!(merge(&["--plain"], &file).plain);
    assert_eq!(
        merge(&["--map"], &FileConfig::default()).default_view,
        ViewMode::Map
    );
}

#[test]
fn zones_replaces_the_saved_list_and_zone_adds_to_it() {
    let file = load(VERSION_1).unwrap();
    assert_eq!(
        zones(&merge(&["--zones", "Asia/Dubai,UTC"], &file)),
        ["Asia/Dubai", "UTC"]
    );
    assert_eq!(
        zones(&merge(&["--zone", "Asia/Dubai"], &file)),
        [
            "UTC",
            "Asia/Tokyo",
            "Europe/London",
            "America/New_York",
            "Asia/Dubai"
        ]
    );
    assert_eq!(
        zones(&merge(&["--zones", "UTC", "--zone", "Asia/Dubai"], &file)),
        ["UTC", "Asia/Dubai"]
    );
}

#[test]
fn places_can_be_given_by_name_on_the_command_line() {
    let file = load("version = 2\n[[places]]\nzone = \"Asia/Dubai\"\n").unwrap();
    let labels = |args: &[&str]| -> Vec<String> {
        merge(args, &file).places.iter().map(Place::label).collect()
    };
    assert_eq!(labels(&["Naples", "Mum=Europe/London"]), ["Naples", "Mum"]);
    assert_eq!(
        labels(&["Naples", "--zones", "Boston,UTC"]),
        ["Naples", "Boston", "UTC"]
    );
    assert_eq!(
        labels(&["--zone", "Portland, Maine"]),
        ["Dubai", "Portland"]
    );
}

#[test]
fn a_city_keeps_its_location_through_a_save() {
    let text = saved(COMMENTED, |file| {
        file.places.push(Place::parse("San Francisco").unwrap());
    });
    assert!(text.contains("location = [37.77, -122.42]\n"), "{text}");
    assert!(load("version = 2\n[[places]]\nzone = \"UTC\"\nlocation = [91, 0]\n").is_err());
}

#[test]
fn defaults_apply_without_a_config() {
    let session = merge(&[], &FileConfig::default());
    assert_eq!(&zones(&session)[..2], ["UTC", "local"]);
    assert_eq!(session.nhours, None);
    assert_eq!(session.step_minutes, 15);
    assert_eq!(session.shoulder_hours, 1);
    assert_eq!(session.sort_mode, SortMode::UtcOffsetAsc);
    assert_eq!(session.default_view, ViewMode::Both);
}

#[test]
fn reset_restores_defaults_and_keeps_a_backup() {
    let dir = tempdir().unwrap();
    let path = write(
        dir.path(),
        "version = 2\n[[places]]\nzone = \"Asia/Dubai\"\n",
    );
    let before = fs::read_to_string(&path).unwrap();

    let backup = reset_config(&source(&path)).unwrap().unwrap();
    assert_eq!(fs::read_to_string(backup).unwrap(), before);
    assert_eq!(
        load_file_config(&source(&path)).unwrap(),
        FileConfig::default()
    );

    let fresh = dir.path().join("new").join("config.toml");
    assert_eq!(reset_config(&source(&fresh)).unwrap(), None);
    assert!(fresh.exists());
}

#[cfg(unix)]
#[test]
fn saving_keeps_a_symlinked_config_and_its_permissions() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let dir = tempdir().unwrap();
    let real = dir.path().join("dotfiles.toml");
    fs::write(&real, "version = 2\n").unwrap();
    fs::set_permissions(&real, fs::Permissions::from_mode(0o600)).unwrap();
    let link = dir.path().join("config.toml");
    symlink(&real, &link).unwrap();

    let mut store = Store::new(source(&link), FileConfig::default(), false);
    store
        .update(|file| file.places.push(Place::new("Asia/Dubai")))
        .unwrap();

    assert!(link.is_symlink());
    assert!(fs::read_to_string(&real).unwrap().contains("Asia/Dubai"));
    assert_eq!(
        fs::metadata(&real).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

const COMMENTED: &str = r#"# My clocks
version = 2

[general]
sort_mode = "manual" # my own order
colour = "mauve"

# Colleagues

# Tokyo office
[[places]]
zone = "Asia/Tokyo"
hours = '08:00-16:00' # early start

# Works late
[[places]]
zone = "Asia/Dubai"

# Family

# Mum
[[places]]
name = "Mum"
zone = "Europe/London"

# The end
"#;

/// Save `change` to a file holding `text` and return what is then on disk,
/// checking that it loads as exactly the changed config.
fn saved(text: &str, change: impl FnOnce(&mut FileConfig)) -> String {
    let dir = tempdir().unwrap();
    let path = write(dir.path(), text);
    let mut expected = load_file_config(&source(&path)).unwrap();
    let mut store = Store::new(source(&path), expected.clone(), false);
    change(&mut expected);
    store.update(|file| *file = expected.clone()).unwrap();
    assert_eq!(load_file_config(&source(&path)).unwrap(), expected);
    fs::read_to_string(&path).unwrap()
}

#[test]
fn saving_changes_only_the_lines_that_changed() {
    let text = saved(COMMENTED, |file| {
        file.general.sort_mode = Some(SortMode::LabelAsc);
        file.places[0].hours = Some("10:00-18:00".parse().unwrap());
    });
    assert_eq!(
        text,
        COMMENTED
            .replace("\"manual\"", "\"label_asc\"")
            .replace("'08:00-16:00'", "\"10:00-18:00\"")
    );
}

#[test]
fn comments_follow_places_that_move() {
    let text = saved(COMMENTED, |file| file.places.swap(1, 2));
    let at = |needle: &str| text.find(needle).unwrap();
    assert!(at("# Mum") < at("# Works late"));
    assert!(at("# Works late\n[[places]]\nzone = \"Asia/Dubai\"") < at("# The end"));
}

#[test]
fn removing_a_place_keeps_the_heading_above_it() {
    let text = saved(COMMENTED, |file| {
        file.places.remove(0);
    });
    assert!(
        text.contains("# Colleagues\n\n# Works late\n[[places]]"),
        "{text}"
    );
    assert!(!text.contains("Tokyo"), "{text}");

    let text = saved(COMMENTED, |file| file.places.clear());
    for heading in ["# My clocks", "# Colleagues", "# Family", "# The end"] {
        assert!(text.contains(heading), "{heading} lost:\n{text}");
    }
}

#[test]
fn home_and_new_places_are_added_and_cleared_without_disturbing_the_rest() {
    let mut with_home = saved(COMMENTED, |file| {
        file.home = Some(Place::new("Asia/Dubai"));
        file.places.push(Place::new("Asia/Seoul"));
    });
    assert!(with_home.contains("# My clocks") && with_home.contains("colour = \"mauve\""));
    with_home = saved(&with_home, |file| {
        file.home = None;
        file.places.pop();
    });
    assert_eq!(with_home, COMMENTED);
}

#[test]
fn inline_places_and_home_can_be_edited() {
    let text = r#"version = 2
home = { zone = "Asia/Dubai" } # base
places = [{ zone = "Asia/Tokyo" }, { zone = "Asia/Dubai" }]
"#;
    let text = saved(text, |file| {
        file.home = Some(Place::new("Asia/Tokyo"));
        file.places.swap(0, 1);
    });
    assert!(text.contains("# base"), "{text}");
}

#[test]
fn converting_version_1_keeps_comments_on_settings_that_remain() {
    let text = saved(
        "# My clocks\n[general]\nzones = [\"Asia/Tokyo\"]\nnhours = 24\n# Always the map\ndefault_view = \"map\"\n",
        |file| file.places.push(Place::new("Asia/Dubai")),
    );
    assert!(
        text.starts_with("version = 2\n\n# My clocks\n[general]"),
        "{text}"
    );
    assert!(text.contains("# Always the map\ndefault_view"), "{text}");
    assert!(!text.contains("zones ="), "{text}");
    saved(VERSION_1, |file| file.places.push(Place::new("Asia/Dubai")));
}

#[test]
fn edits_made_to_the_file_while_running_are_respected() {
    let dir = tempdir().unwrap();
    let path = write(dir.path(), COMMENTED);
    let file = load_file_config(&source(&path)).unwrap();
    let mut store = Store::new(source(&path), file, false);

    fs::write(&path, "version = 2\n[[places]\n").unwrap();
    assert!(store.update(|file| file.places.clear()).is_err());
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "version = 2\n[[places]\n"
    );

    fs::write(
        &path,
        COMMENTED.replace("colour", "step_minutes = 5\ncolour"),
    )
    .unwrap();
    store
        .update(|file| file.general.sort_mode = Some(SortMode::LabelAsc))
        .unwrap();
    let reloaded = load_file_config(&source(&path)).unwrap();
    assert_eq!(reloaded.general.step_minutes, Some(5));
    assert_eq!(reloaded.general.sort_mode, Some(SortMode::LabelAsc));
}

#[test]
fn views_and_colours_are_read_from_the_config() {
    let general = |settings: &str| {
        merge(
            &[],
            &load(&format!("version = 2\n[general]\n{settings}\n")).unwrap(),
        )
    };
    for (name, view) in [
        ("both", ViewMode::Both),
        ("map", ViewMode::Map),
        ("table", ViewMode::Table),
        // The main view before 0.7, saved by pressing s.
        ("timeline", ViewMode::Both),
    ] {
        let session = general(&format!("default_view = \"{name}\""));
        assert_eq!(session.default_view, view, "{name}");
    }
    assert_eq!(general("").land_color, LandColor::Neutral);
    assert_eq!(
        general("land_color = \"closest\"").land_color,
        LandColor::Closest
    );
    assert_eq!(general("").bar_color, BarColor::City);
    assert_eq!(
        general("bar_color = \"status\"").bar_color,
        BarColor::Status
    );

    let shown =
        general("clock = \"12h\"\nmap_labels = \"zone\"\nnight_shade = 30\noverlap_row = false");
    assert_eq!(shown.clock, ClockFormat::H12);
    assert_eq!(shown.map_labels, MapLabels::Zone);
    assert_eq!((shown.night_shade, shown.overlap_row), (30, false));
    let default = general("");
    assert_eq!(default.clock, ClockFormat::H24);
    assert_eq!(default.map_labels, MapLabels::Time);
    assert_eq!((default.night_shade, default.overlap_row), (100, true));

    let color = |number: u8| {
        load(&format!(
            "version = 2\n[[places]]\nzone = \"UTC\"\ncolor = {number}\n"
        ))
    };
    assert_eq!(color(10).unwrap().places[0].color, Some(10));
    assert!(color(0).is_err());
    assert!(color(11).is_err());
}

#[test]
fn presets_and_the_mouse_can_be_configured() {
    let text = |overlap: &str| format!("version = 2\n[overlap]\n{overlap}\n");
    let session = merge(&[], &load(&text("")).unwrap());
    assert_eq!(session.hours_presets, default_presets());
    assert!(session.mouse);

    let own = "hours_presets = [\"06:00-14:00\", \"22:00-06:00\"]";
    let session = merge(&["--no-mouse"], &load(&text(own)).unwrap());
    let presets: Vec<String> = session
        .hours_presets
        .iter()
        .map(|p| p.to_string())
        .collect();
    assert_eq!(presets, ["06:00-14:00", "22:00-06:00"]);
    assert!(!session.mouse);

    let off = load("version = 2\n[general]\nmouse = false\n").unwrap();
    assert!(!merge(&[], &off).mouse);
    let error = format!("{:#}", load(&text("hours_presets = []")).unwrap_err());
    assert!(error.contains("hours_presets"), "{error}");
}

#[test]
fn the_theme_comes_from_the_command_line_then_the_file() {
    use zonetimeline_tui::core::model::ThemeName;
    let file: FileConfig = toml::from_str("version = 2\n[general]\ntheme = \"nord\"").unwrap();
    assert_eq!(
        merge(&[], &FileConfig::default()).theme,
        ThemeName::Midnight
    );
    assert_eq!(merge(&[], &file).theme, ThemeName::Nord);
    assert_eq!(merge(&["--theme", "light"], &file).theme, ThemeName::Light);
}

#[test]
fn hours_with_breaks_alerts_and_the_ambient_map_load() {
    use zonetimeline_tui::core::model::AmbientMap;
    let text = r#"
version = 2
[general]
ambient_map = "follow"
ambient_follow = "07:30"
[alerts]
list = ["09:00 Tokyo", "open NYSE"]
desktop = false
[[places]]
zone = "Europe/Madrid"
hours = "09:00-14:00,16:00-19:00"
"#;
    let session = merge(&[], &load(text).unwrap());
    assert_eq!(session.ambient_map, AmbientMap::Follow);
    assert_eq!(session.ambient_follow.to_string(), "07:30:00");
    assert_eq!(session.alerts.len(), 2);
    assert!(session.alert_bell && !session.alert_desktop);
    let hours = session.places[0].hours.as_ref().unwrap();
    assert_eq!(hours.to_string(), "09:00-14:00,16:00-19:00");

    for bad in [
        "[general]\nambient_follow = \"noonish\"",
        "[alerts]\nlist = [\"someday\"]",
        "[overlap]\ndefault_window = \"13:00-17:00,09:00-12:00\"",
    ] {
        assert!(load(&format!("version = 2\n{bad}\n")).is_err(), "{bad}");
    }
}

fn unknown(text: &str) -> Vec<String> {
    let dir = tempdir().unwrap();
    load_config(&source(&write(dir.path(), text))).unwrap().1
}

#[test]
fn settings_nobody_knows_are_listed_and_kept() {
    let text = "version = 2\nextra = 1\n\n[general]\nthme = \"nord\" # soon\n\n[colours]\nsky = 1\n\n\
                [home]\nzone = \"UTC\"\nhuors = 1\n\n\
                [[places]]\nzone = \"Asia/Tokyo\"\nhuors = 1\n\n\
                [[places]]\nzone = \"Europe/London\"\nhuors = 1\n";
    let mut found = unknown(text);
    found.sort();
    let expected = [
        "colours",
        "extra",
        "huors (home)",
        "huors (places)",
        "thme (general)",
    ];
    assert_eq!(found, expected);

    // A newer ztl may have written them, so saving leaves them alone.
    let saved = saved(text, |file| file.general.theme = Some(ThemeName::Nord));
    assert!(saved.contains("thme = \"nord\" # soon"), "{saved}");
    assert!(saved.contains("[colours]\nsky = 1"), "{saved}");
    assert_eq!(saved.matches("huors = 1").count(), 3, "{saved}");
}

#[test]
fn the_example_in_the_docs_loads_without_unknown_settings() {
    let page = fs::read_to_string("docs/reference/configuration.md").unwrap();
    let (_, example) = page.split_once("```toml").unwrap();
    let (example, _) = example.split_once("```").unwrap();
    assert!(example.contains("[[places]]"));
    assert_eq!(unknown(example), Vec::<String>::new());
}
