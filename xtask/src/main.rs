//! Dev-only generator for the vendored map data tables.
//!
//! `cargo xtask gen-map-data` fetches the pinned upstream sources and rewrites
//! `src/tui/map/zone_coords.rs`. The table is committed so the main build stays
//! offline; this tool exists so it is reproducible instead of hand-maintained, and
//! CI regenerates then diffs to catch drift.
//!
//! `cargo xtask gen-zone-grid` rewrites `src/tui/map/zone_grid.bin`, the time zone
//! of every quarter-degree cell of land. Its download is large, so CI only checks it
//! when this crate or the file changes.
//!
//! `cargo xtask gen-cities` rewrites `src/core/cities.txt` from GeoNames. That
//! source changes daily and has no versions to pin, so CI does not check it.
//!
//! Fetching shells out to the system `curl` to keep the dev dependency tree
//! tiny (no bundled TLS stack), which also keeps `cargo deny` green.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use zonetimeline_tui::core::cities::fold;
use zonetimeline_tui::core::timezones::parse_zone;
use zonetimeline_tui::tui::map::zone_grid::{CELLS_PER_DEGREE, COLUMNS, LAT_MAX, ROWS};

/// Pinned upstream revision of `nvkelso/natural-earth-vector`.
const NE_REF: &str = "v5.1.2";
/// Pinned upstream revision of `eggert/tz`.
const TZ_REF: &str = "2026a";

fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("gen-map-data") => gen_map_data(),
        Some("gen-zone-grid") => gen_zone_grid(),
        Some("gen-cities") => gen_cities(),
        _ => bail!("usage: cargo xtask <gen-map-data|gen-zone-grid|gen-cities>"),
    }
}

/// Repository root; the xtask crate lives at `<root>/xtask`.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask crate has a parent directory")
        .to_path_buf()
}

fn gen_map_data() -> Result<()> {
    let root = repo_root();

    let targets = [("src/tui/map/zone_coords.rs", gen_zone_coords()?)];
    for (rel, contents) in targets {
        let path = root.join(rel);
        std::fs::write(&path, contents).with_context(|| format!("writing {}", path.display()))?;
        println!("wrote {}", path.display());
    }
    Ok(())
}

/// Fetch a URL as text via the system `curl`.
fn fetch(url: &str) -> Result<String> {
    String::from_utf8(fetch_bytes(url)?).context("response was not UTF-8")
}

fn fetch_bytes(url: &str) -> Result<Vec<u8>> {
    let out = Command::new("curl")
        .args(["-sSfL", "--retry", "3", url])
        .output()
        .with_context(|| format!("running curl for {url}"))?;
    if !out.status.success() {
        bail!(
            "curl failed for {url}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(out.stdout)
}

/// Round to two decimals and print the shortest literal that keeps one decimal
/// digit (`141` -> `141.0`, `-2.60` -> `-2.6`), normalising negative zero.
fn fmt_coord(v: f64) -> String {
    let s = format!("{v:.2}");
    let trimmed = s.trim_end_matches('0');
    let out = if trimmed.ends_with('.') {
        format!("{trimmed}0")
    } else {
        trimmed.to_string()
    };
    if out == "-0.0" {
        "0.0".to_string()
    } else {
        out
    }
}

/// Legacy abbreviation zones. The tz database links them to a representative
/// city, but they name a time standard rather than a place.
const ABBREVIATION_ZONES: [&str; 11] = [
    "CET", "CST6CDT", "EET", "EST", "EST5EDT", "HST", "MET", "MST", "MST7MDT", "PST8PDT", "WET",
];

fn gen_zone_coords() -> Result<String> {
    let fetch_tz = |file: &str| {
        fetch(&format!(
            "https://raw.githubusercontent.com/eggert/tz/{TZ_REF}/{file}"
        ))
    };

    // zone1970.tab takes precedence; zone.tab adds the per-country zones that it
    // merges into a neighbour (e.g. Europe/Amsterdam into Europe/Brussels).
    let mut zones: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for file in ["zone1970.tab", "zone.tab"] {
        for line in fetch_tz(file)?.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut fields = line.split('\t');
            let _codes = fields.next().context("zone table row missing codes")?;
            let coords = fields
                .next()
                .context("zone table row missing coordinates")?;
            let name = fields.next().context("zone table row missing name")?;
            let position =
                parse_iso6709(coords).with_context(|| format!("parsing coordinates for {name}"))?;
            zones.entry(name.to_string()).or_insert(position);
        }
    }

    // `backward` maps old names to current ones. Where the link target is in
    // another country, a trailing `#= <zone>` names the zone's real location.
    let backward = fetch_tz("backward")?;
    let mut links: BTreeMap<&str, &str> = BTreeMap::new();
    for line in backward.lines() {
        let mut fields = line.split_whitespace();
        if fields.next() != Some("Link") {
            continue;
        }
        let target = fields.next().context("link row missing target")?;
        let name = fields.next().context("link row missing name")?;
        let location = match fields.next() {
            Some("#=") => fields.next().context("link row has an empty #= comment")?,
            _ => target,
        };
        links.insert(name, location);
    }
    for (&name, &location) in &links {
        if ABBREVIATION_ZONES.contains(&name) {
            continue;
        }
        // Follow chained links; Etc/* targets have no position and are skipped.
        let mut current = location;
        while !zones.contains_key(current) {
            match links.get(current) {
                Some(&next) if next != current => current = next,
                _ => break,
            }
        }
        if let Some(&position) = zones.get(current) {
            zones.entry(name.to_string()).or_insert(position);
        }
    }

    let mut body = String::new();
    for (name, (lat, lon)) in &zones {
        let (lat_s, lon_s) = (fmt_coord(*lat), fmt_coord(*lon));
        writeln!(body, "    ({name:?}, {lat_s}, {lon_s}),")?;
    }

    Ok(format!(
        "//! Vendored representative coordinates for IANA time zones.\n\
         //!\n\
         //! @generated by `cargo xtask gen-map-data` from the IANA time zone database\n\
         //! `zone1970.tab`, `zone.tab` and `backward` (public domain), pinned at eggert/tz\n\
         //! `{TZ_REF}`.\n\
         //! Source: https://github.com/eggert/tz/tree/{TZ_REF}\n\
         //!\n\
         //! Each entry is `(iana_name, latitude_deg, longitude_deg)`, sorted by name for\n\
         //! binary search. Coordinates are the zone's representative location. Do not edit\n\
         //! by hand -- run `cargo xtask gen-map-data` to refresh; the data is committed so\n\
         //! the build stays offline.\n\
         #![cfg_attr(rustfmt, rustfmt::skip)]\n\
         \n\
         /// Representative `(latitude, longitude)` in degrees for IANA zones, sorted by name.\n\
         pub static ZONE_COORDS: &[(&str, f32, f32)] = &[\n\
         {body}];\n"
    ))
}

/// Parse an ISO 6709 `±DDMM[SS]±DDDMM[SS]` coordinate into decimal degrees.
fn parse_iso6709(s: &str) -> Result<(f64, f64)> {
    let bytes = s.as_bytes();
    let split = (1..bytes.len())
        .find(|&i| bytes[i] == b'+' || bytes[i] == b'-')
        .with_context(|| format!("no longitude sign in {s:?}"))?;
    let lat = parse_component(&s[..split], 2)?;
    let lon = parse_component(&s[split..], 3)?;
    Ok((lat, lon))
}

/// Parse one `±D{deg_digits}MM[SS]` component into signed decimal degrees.
fn parse_component(s: &str, deg_digits: usize) -> Result<f64> {
    let sign = match s.as_bytes().first() {
        Some(b'+') => 1.0,
        Some(b'-') => -1.0,
        _ => bail!("bad sign in {s:?}"),
    };
    let digits = &s[1..];
    if digits.len() < deg_digits {
        bail!("coordinate component {s:?} too short");
    }
    let deg: f64 = digits[..deg_digits]
        .parse()
        .with_context(|| format!("degrees in {s:?}"))?;
    let rest = &digits[deg_digits..];
    let (min, sec): (f64, f64) = match rest.len() {
        0 => (0.0, 0.0),
        2 => (rest.parse()?, 0.0),
        4 => (rest[..2].parse()?, rest[2..].parse()?),
        _ => bail!("odd coordinate component length in {s:?}"),
    };
    Ok(sign * (deg + min / 60.0 + sec / 3600.0))
}

const GEONAMES: &str = "https://download.geonames.org/export/dump";
/// Smallest city listed. National capitals are listed whatever their size.
const MIN_POPULATION: u64 = 50_000;
/// Smallest regional capital listed.
const MIN_REGIONAL_CAPITAL: u64 = 15_000;

fn gen_cities() -> Result<()> {
    let mut out = format!(
        "# Cities from GeoNames (https://www.geonames.org/), CC BY 4.0, changed: filtered,\n\
         # reduced to these fields, and other names simplified for searching.\n\
         # Generated by `cargo xtask gen-cities`. Do not edit by hand.\n\
         # @country code|country\n\
         # name|country code|region|zone|latitude|longitude|simplified name;other names\n\
         # Cities with {MIN_POPULATION} people or more, and capitals; most populous first.\n"
    );

    for line in fetch(&format!("{GEONAMES}/countryInfo.txt"))?.lines() {
        if !line.starts_with('#') {
            let fields: Vec<&str> = line.split('\t').collect();
            writeln!(out, "@{}|{}", fields[0], fields[4])?;
        }
    }
    let regions_text = fetch(&format!("{GEONAMES}/admin1CodesASCII.txt"))?;
    let regions: HashMap<&str, &str> = regions_text
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            Some((fields.next()?, fields.nth(1)?))
        })
        .collect();

    let cities_text = fetch_zipped("cities5000")?;
    let mut cities: Vec<(u64, Vec<&str>)> = Vec::new();
    for line in cities_text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let population: u64 = fields[14].parse().context("population")?;
        let wanted = match fields[7] {
            // Districts, and places that no longer exist.
            "PPLX" | "PPLH" | "PPLQ" | "PPLW" => false,
            "PPLC" | "PPLG" => true,
            "PPLA" => population >= MIN_REGIONAL_CAPITAL,
            _ => population >= MIN_POPULATION,
        };
        if wanted {
            cities.push((population, fields));
        }
    }
    // Name and id break ties, so the order never depends on the download.
    cities.sort_by(|(a, x), (b, y)| b.cmp(a).then_with(|| (x[1], x[0]).cmp(&(y[1], y[0]))));

    for (_, fields) in &cities {
        let name = match fields[1] {
            "New York City" => "New York",
            name => name,
        };
        let zone = fields[17];
        parse_zone(zone).with_context(|| format!("zone of {name}"))?;
        let (country, region) = (fields[8], format!("{}.{}", fields[8], fields[10]));
        let mut keys = vec![fold(name)];
        for other in fields[3].split(',') {
            // Lowercase entries are romanised spellings nobody types.
            if !other.starts_with(char::is_uppercase) {
                continue;
            }
            let key = fold(other);
            if key.is_ascii()
                && key.len() > 1
                && key.split(' ').count() <= 3
                && !keys.contains(&key)
            {
                keys.push(key);
            }
        }
        writeln!(
            out,
            "{name}|{country}|{}|{zone}|{}|{}|{}",
            regions.get(region.as_str()).unwrap_or(&""),
            fmt_coord(fields[4].parse()?),
            fmt_coord(fields[5].parse()?),
            keys.join(";")
        )?;
    }

    let path = repo_root().join("src/core/cities.txt");
    std::fs::write(&path, out).with_context(|| format!("writing {}", path.display()))?;
    println!("wrote {} ({} cities)", path.display(), cities.len());
    Ok(())
}

/// Fetch `<name>.zip` from GeoNames and return the `<name>.txt` inside it.
fn fetch_zipped(name: &str) -> Result<String> {
    let text = fetch_from_zip(&format!("{GEONAMES}/{name}.zip"), &format!("{name}.txt"))?;
    String::from_utf8(text).context("city list was not UTF-8")
}

/// Download the zip file at `url` and return `member` from it.
fn fetch_from_zip(url: &str, member: &str) -> Result<Vec<u8>> {
    let zip = std::env::temp_dir().join(format!("ztl-{}-{member}.zip", std::process::id()));
    std::fs::write(&zip, fetch_bytes(url)?)?;
    let out = Command::new("unzip")
        .arg("-p")
        .arg(&zip)
        .arg(member)
        .output()
        .context("running unzip")?;
    std::fs::remove_file(&zip)?;
    if !out.status.success() {
        bail!(
            "unzip failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(out.stdout)
}

/// Pinned release of `evansiroky/timezone-boundary-builder`.
const TZBB_REF: &str = "2026f";

#[derive(Deserialize)]
struct FeatureCollection {
    features: Vec<Feature>,
}

#[derive(Deserialize)]
struct Feature {
    properties: Properties,
    geometry: Geometry,
}

#[derive(Deserialize)]
struct Properties {
    tzid: Option<String>,
}

type Ring = Vec<[f64; 2]>;

#[derive(Deserialize)]
#[serde(tag = "type", content = "coordinates")]
enum Geometry {
    Polygon(Vec<Ring>),
    MultiPolygon(Vec<Vec<Ring>>),
}

impl Geometry {
    fn polygons(&self) -> &[Vec<Ring>] {
        match self {
            Self::Polygon(rings) => std::slice::from_ref(rings),
            Self::MultiPolygon(polygons) => polygons,
        }
    }
}

fn gen_zone_grid() -> Result<()> {
    let land: FeatureCollection = serde_json::from_slice(&fetch_bytes(&format!(
        "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/{NE_REF}/geojson/ne_50m_land.geojson"
    ))?)
    .context("parsing land")?;
    let zones: FeatureCollection = serde_json::from_slice(&fetch_from_zip(
        &format!("https://github.com/evansiroky/timezone-boundary-builder/releases/download/{TZBB_REF}/timezones-1970.geojson.zip"),
        "combined-1970.json",
    )?)
    .context("parsing time zone borders")?;

    let mut is_land = vec![false; COLUMNS * ROWS];
    for polygon in land.features.iter().flat_map(|f| f.geometry.polygons()) {
        fill_polygon(polygon, |cell| is_land[cell] = true);
    }
    let mut names = Vec::new();
    let mut cells = vec![0u16; COLUMNS * ROWS]; // 0 is no zone; otherwise index + 1
    for feature in &zones.features {
        let name = feature.properties.tzid.as_deref().context("no tzid")?;
        parse_zone(name)?;
        names.push(name);
        for polygon in feature.geometry.polygons() {
            fill_polygon(polygon, |cell| cells[cell] = names.len() as u16);
        }
    }
    spread_zones(&mut cells);
    let no_zone = names.len() as u16 + 1;
    let antarctica = ANTARCTICA_ROW * COLUMNS;
    for (index, (zone, &land)) in cells.iter_mut().zip(&is_land).enumerate() {
        if !land {
            *zone = 0;
        } else if index >= antarctica || *zone == 0 {
            *zone = no_zone;
        }
    }

    let mut out = format!(
        "# The time zone of each quarter-degree cell of land, from 90°N to 90°S.\n\
         # 0 is water, 1..=N are the N zone names below, and N + 1 is land where no\n\
         # time is kept (all land south of 60°S; Antarctic research stations keep\n\
         # their own times, but are too small to show at this scale).\n\
         # Made from timezone-boundary-builder {TZBB_REF}, which contains information from\n\
         # OpenStreetMap (https://www.openstreetmap.org/copyright), and Natural Earth\n\
         # {NE_REF} land (public domain). This file is made available under the Open\n\
         # Database License 1.0: https://opendatacommons.org/licenses/odbl/1-0/\n\
         # Generated by `cargo xtask gen-zone-grid`. Do not edit by hand.\n\
         # zone names, then an empty line, then runs of (zone, length) from the north-west\n"
    )
    .into_bytes();
    for name in &names {
        out.extend_from_slice(name.as_bytes());
        out.push(b'\n');
    }
    out.push(b'\n');
    for run in cells.chunk_by(|a, b| a == b) {
        push_varint(&mut out, usize::from(run[0]));
        push_varint(&mut out, run.len());
    }

    let path = repo_root().join("src/tui/map/zone_grid.bin");
    std::fs::write(&path, &out).with_context(|| format!("writing {}", path.display()))?;
    println!("wrote {} ({} bytes)", path.display(), out.len());
    Ok(())
}

/// Call `fill` with every grid cell whose centre is inside `rings` (even-odd rule).
fn fill_polygon(rings: &[Ring], mut fill: impl FnMut(usize)) {
    let column_of = |lon: f64| (lon + 180.0) * CELLS_PER_DEGREE - 0.5;
    let row_of = |lat: f64| (LAT_MAX - lat) * CELLS_PER_DEGREE - 0.5;
    let mut crossings: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
    for ring in rings {
        for edge in ring.windows(2) {
            let (x0, y0) = (column_of(edge[0][0]), row_of(edge[0][1]));
            let (x1, y1) = (column_of(edge[1][0]), row_of(edge[1][1]));
            // Rows in (top, bottom], so a shared vertex counts once.
            let first = (y0.min(y1).floor() + 1.0).max(0.0) as usize;
            let last = y0.max(y1).floor().min(ROWS as f64 - 1.0);
            if last < 0.0 {
                continue;
            }
            for row in first..=last as usize {
                let x = x0 + (row as f64 - y0) / (y1 - y0) * (x1 - x0);
                crossings.entry(row).or_default().push(x);
            }
        }
    }
    for (row, mut xs) in crossings {
        xs.sort_by(f64::total_cmp);
        for span in xs.as_chunks::<2>().0 {
            let first = span[0].ceil().max(0.0) as usize;
            let end = (span[1].ceil().max(0.0) as usize).min(COLUMNS);
            (first..end).for_each(|column| fill(row * COLUMNS + column));
        }
    }
}

/// First row south of 60°S. Land from here south (Antarctica) is marked as keeping
/// no time; research stations keep their own times, but are too small to show.
const ANTARCTICA_ROW: usize = ((LAT_MAX - -60.0) * CELLS_PER_DEGREE) as usize;

/// Give cells without a zone their nearest neighbour's, a ring at a time. The two
/// sources draw coasts slightly differently, which leaves slivers of land uncovered.
/// Only spreads north of 60°S so Antarctica stays without a time zone.
fn spread_zones(cells: &mut [u16]) {
    let mut frontier: Vec<usize> = (0..ANTARCTICA_ROW * COLUMNS)
        .filter(|&i| cells[i] != 0)
        .collect();
    while !frontier.is_empty() {
        let mut next = Vec::new();
        for cell in frontier {
            let (row, column) = (cell / COLUMNS, cell % COLUMNS);
            let sideways = [column + 1, column + COLUMNS - 1].map(|c| row * COLUMNS + c % COLUMNS);
            let above = (row > 0).then(|| cell - COLUMNS);
            let below = (row + 1 < ANTARCTICA_ROW).then(|| cell + COLUMNS);
            for neighbour in sideways.into_iter().chain(above).chain(below) {
                if cells[neighbour] == 0 {
                    cells[neighbour] = cells[cell];
                    next.push(neighbour);
                }
            }
        }
        frontier = next;
    }
}

/// Append `value` seven bits at a time, lowest first; the top bit marks more to come.
fn push_varint(out: &mut Vec<u8>, mut value: usize) {
    while value >= 0x80 {
        out.push(value as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}
