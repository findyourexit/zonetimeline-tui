//! The part of the world on screen, and where it falls in the terminal.

use std::ops::RangeInclusive;

use ratatui::layout::{Position, Rect};

use super::locations::wrap_lon;
use super::zone_grid::{LAT_MAX, LAT_MIN};

/// How many times larger than the whole map each zoom level is.
pub const ZOOMS: [u16; 7] = [1, 2, 3, 4, 6, 8, 12];

/// Latitude band of the inhabited world: north down to south, 140 degrees.
const HABITED: RangeInclusive<f64> = 82.0..=-58.0;
const HABITED_SPAN: f64 = *HABITED.start() - *HABITED.end();
const LAT_RANGE: f64 = LAT_MAX - LAT_MIN;
/// Most the default view zooms in to fill a tall area (at least a third of the world).
const MAX_DEFAULT_CROP: u16 = 3;
/// Most times round the world a wide area shows, before it has margins at the sides.
const MAX_WORLDS: f64 = 1.5;

/// Rows at which the whole globe (-90..90) fills `columns` in proportion.
pub fn whole_rows(columns: u16) -> u16 {
    columns / 4
}

/// A rectangle of the world drawn in a rectangle of cells.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub cells: Rect,
    pub north: f64,
    pub west: f64,
    pub lat_span: f64,
    pub lon_span: f64,
}

impl Viewport {
    /// The view centred on `center` (latitude, longitude), or as near to its latitude
    /// as the poles allow. At zoom 1 the latitudes are fixed: wide areas keep the
    /// inhabited ones and go round up to [`MAX_WORLDS`] times, taller ones extend to the poles, and still
    /// taller ones crop longitude up to a third of the world. `None` if `area` is too
    /// small.
    pub fn fit(area: Rect, zoom: u16, center: (f64, f64)) -> Option<Self> {
        if area.width == 0 || area.height == 0 || zoom == 0 || whole_rows(area.width) == 0 {
            return None;
        }
        let w = f64::from(area.width);
        let h = f64::from(area.height);
        let habited_height = w * HABITED_SPAN / 720.0;
        let whole_height = w / 4.0;
        let max_cropped_rows = (u32::from(area.width) * u32::from(MAX_DEFAULT_CROP) / 4) as u16;

        // Columns the whole 360 degrees of longitude would span at zoom 1.
        let world_cols_1 = if h <= habited_height {
            h * 720.0 / HABITED_SPAN
        } else if h <= whole_height {
            w
        } else {
            4.0 * f64::from(area.height.min(max_cropped_rows))
        };

        // Where the world is narrower than the area, it carries on past 360 degrees.
        let world_cols = world_cols_1 * f64::from(zoom);
        let width = w.min((world_cols * MAX_WORLDS).round()).max(1.0) as u16;
        let lon_span = 360.0 * f64::from(width) / world_cols;
        let (height, lat_span, north) = if zoom == 1 {
            if h <= habited_height {
                (area.height, HABITED_SPAN, *HABITED.start())
            } else if h <= whole_height {
                let lat_span = (h * 720.0 / w).min(LAT_RANGE);
                let extra = (lat_span - HABITED_SPAN).max(0.0);
                let north_share = (LAT_MAX - *HABITED.start()) / (LAT_RANGE - HABITED_SPAN);
                let north =
                    (*HABITED.start() + extra * north_share).clamp(LAT_MIN + lat_span, LAT_MAX);
                (area.height, lat_span, north)
            } else {
                (area.height.min(max_cropped_rows).max(1), LAT_RANGE, LAT_MAX)
            }
        } else {
            let world_rows = world_cols / 4.0;
            let (height, lat_span) = if world_rows <= h {
                ((world_rows.round() as u16).clamp(1, area.height), LAT_RANGE)
            } else {
                (area.height, (LAT_RANGE * h / world_rows).min(LAT_RANGE))
            };
            let north = (center.0 + lat_span / 2.0).clamp(LAT_MIN + lat_span, LAT_MAX);
            (height, lat_span, north)
        };

        Some(Self {
            cells: Rect::new(
                area.x + (area.width - width) / 2,
                area.y + (area.height - height) / 2,
                width,
                height,
            ),
            north,
            west: wrap_lon(center.1 - lon_span / 2.0),
            lat_span,
            lon_span,
        })
    }

    /// Every longitude in view with no crop and `middle` in the middle, extending
    /// latitude as far as the height allows and centring with margins if taller than
    /// `whole_rows`.
    pub fn whole(area: Rect, middle: f64) -> Option<Self> {
        let max_rows = whole_rows(area.width);
        if max_rows == 0 || area.height == 0 {
            return None;
        }
        let height = area.height.min(max_rows);
        let clamped = Rect::new(
            area.x,
            area.y + (area.height - height) / 2,
            area.width,
            height,
        );
        Self::fit(clamped, 1, (0.0, middle))
    }

    /// Whether longitude is cropped to less than the full 360 degrees.
    pub fn is_cropped(&self) -> bool {
        self.lon_span < 360.0 - 1e-6
    }

    /// The view moved to the nearest whole dot, so that coastlines keep their shape
    /// while the map moves.
    pub fn snapped(self) -> Self {
        let across = self.lon_span / (f64::from(self.cells.width) * 2.0);
        let down = self.lat_span / (f64::from(self.cells.height) * 4.0);
        Self {
            north: LAT_MAX - ((LAT_MAX - self.north) / down).round() * down,
            west: wrap_lon((self.west / across).round() * across),
            ..self
        }
    }

    pub fn contains(&self, x: u16, y: u16) -> bool {
        self.cells.contains(Position::new(x, y))
    }

    /// Latitude and longitude of the middle of the view.
    pub fn center(&self) -> (f64, f64) {
        (
            self.north - self.lat_span / 2.0,
            wrap_lon(self.west + self.lon_span / 2.0),
        )
    }

    /// Latitude and longitude at the centre of a cell. Cells outside the map take
    /// the value at its edge, so day and night run on into the margins.
    pub fn point_at(&self, x: u16, y: u16) -> (f64, f64) {
        let (across, down) = self.share(x, y);
        (
            self.north - down * self.lat_span,
            wrap_lon(self.west + across * self.lon_span),
        )
    }

    /// The cell holding a point, or `None` if it is out of view. Of several, this is
    /// the one nearest the middle.
    pub fn cell_of(&self, lat: f64, lon: f64) -> Option<(u16, u16)> {
        let across = 0.5 + wrap_lon(lon - self.center().1) / self.lon_span;
        let down = (self.north - lat) / self.lat_span;
        ((0.0..1.0).contains(&across) && (0.0..1.0).contains(&down)).then(|| {
            (
                self.cells.x + (across * f64::from(self.cells.width)) as u16,
                self.cells.y + (down * f64::from(self.cells.height)) as u16,
            )
        })
    }

    /// The centre of a view that is further right by `columns` and down by `rows`.
    pub fn center_after(&self, columns: f64, rows: f64) -> (f64, f64) {
        let (lat, lon) = self.center();
        (
            lat - rows * self.lat_span / f64::from(self.cells.height),
            wrap_lon(lon + columns * self.lon_span / f64::from(self.cells.width)),
        )
    }

    /// The centre of a view that has `point` in the middle of cell `(x, y)`.
    pub fn center_with(&self, (lat, lon): (f64, f64), x: u16, y: u16) -> (f64, f64) {
        let (across, down) = self.share(x, y);
        (
            lat + (down - 0.5) * self.lat_span,
            wrap_lon(lon - (across - 0.5) * self.lon_span),
        )
    }

    /// How far across and down the view the centre of a cell is, from 0 to 1.
    fn share(&self, x: u16, y: u16) -> (f64, f64) {
        let Rect { width, height, .. } = self.cells;
        let column = x.clamp(self.cells.x, self.cells.right() - 1) - self.cells.x;
        let row = y.clamp(self.cells.y, self.cells.bottom() - 1) - self.cells.y;
        (
            (f64::from(column) + 0.5) / f64::from(width),
            (f64::from(row) + 0.5) / f64::from(height),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(3, 1, 120, 20);

    fn close(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-6 && wrap_lon(a.1 - b.1).abs() < 1e-6
    }

    fn assert_in_proportion(view: &Viewport) {
        let lon_per_col = view.lon_span / f64::from(view.cells.width);
        let lat_per_row = view.lat_span / f64::from(view.cells.height);
        let ratio = lon_per_col / lat_per_row;
        assert!(
            (ratio - 0.5).abs() <= 0.5 * 0.03,
            "ratio {ratio} out of tolerance for {view:?}"
        );
    }

    #[test]
    fn wide_area_keeps_inhabited_latitudes_and_proportions() {
        let view = Viewport::fit(AREA, 1, (51.5, -0.1)).unwrap();
        assert_eq!(view.north, *HABITED.start());
        assert!(
            close((view.center().1, 0.0), (-0.1, 0.0)),
            "turned to London"
        );
        assert_eq!(view.lat_span, HABITED_SPAN);
        // The world goes on past once round to fill the width, and each point is
        // where it comes closest to the middle.
        assert_eq!(view.cells, AREA);
        assert!(view.lon_span > 400.0);
        let middle = f64::from(AREA.x) + f64::from(AREA.width) / 2.0;
        for lon in [-179.0, -90.0, 0.0, 90.0, 179.0] {
            let (x, _) = view.cell_of(0.0, lon).expect("every longitude is in view");
            let away = (f64::from(x) + 0.5 - middle).abs() * view.lon_span / 120.0;
            assert!(away < 182.0, "{lon} is {away} degrees away");
            assert!(wrap_lon(view.point_at(x, 9).1 - lon).abs() < 4.0);
        }
        assert!(!view.is_cropped());
        assert_in_proportion(&view);
        assert!(Viewport::fit(Rect::new(0, 0, 3, 9), 1, (0.0, 0.0)).is_none());
    }

    #[test]
    fn extended_and_whole_globe_latitudes_reach_poles_at_quarter_width() {
        // Width 80: habited_rows = 15, whole_rows = 20.
        let mid = Viewport::fit(Rect::new(0, 0, 80, 18), 1, (0.0, 0.0)).unwrap();
        assert_eq!(mid.cells, Rect::new(0, 0, 80, 18));
        assert_eq!(mid.lon_span, 360.0);
        assert!(mid.lat_span > HABITED_SPAN && mid.lat_span < LAT_RANGE);
        assert!(mid.north > *HABITED.start() && mid.north < LAT_MAX);
        assert_in_proportion(&mid);

        let full = Viewport::fit(Rect::new(0, 0, 80, 20), 1, (0.0, 0.0)).unwrap();
        assert_eq!(full.cells, Rect::new(0, 0, 80, 20));
        assert!((full.north - LAT_MAX).abs() < 1e-9);
        assert!((full.lat_span - LAT_RANGE).abs() < 1e-9);
        assert_eq!(full.lon_span, 360.0);
        assert!(!full.is_cropped());
        assert_in_proportion(&full);
    }

    #[test]
    fn tall_areas_crop_up_to_third_of_the_world_then_centre() {
        // Width 80: cropped between 21 and 60 rows, centred beyond 60.
        let cropped = Viewport::fit(Rect::new(0, 0, 80, 30), 1, (0.0, 10.0)).unwrap();
        assert_eq!(cropped.cells, Rect::new(0, 0, 80, 30));
        assert!((cropped.lat_span - LAT_RANGE).abs() < 1e-9);
        assert!((cropped.lon_span - 240.0).abs() < 1e-9);
        assert!(cropped.is_cropped());
        assert_in_proportion(&cropped);

        let limit = Viewport::fit(Rect::new(0, 0, 80, 60), 1, (0.0, 10.0)).unwrap();
        assert_eq!(limit.cells, Rect::new(0, 0, 80, 60));
        assert!((limit.lon_span - 120.0).abs() < 1e-9);
        assert!((limit.lat_span - LAT_RANGE).abs() < 1e-9);
        assert_in_proportion(&limit);

        let tall = Viewport::fit(Rect::new(0, 0, 80, 80), 1, (0.0, 10.0)).unwrap();
        assert_eq!(tall.cells.height, 60);
        assert_eq!(tall.cells.y, 10);
        assert!((tall.lon_span - 120.0).abs() < 1e-9);
        assert!((tall.lat_span - LAT_RANGE).abs() < 1e-9);
        assert_in_proportion(&tall);

        let whole = Viewport::whole(Rect::new(0, 0, 80, 80), 10.0).unwrap();
        assert_eq!(whole.cells.height, 20);
        assert_eq!(whole.cells.y, 30);
        assert_eq!(whole.lon_span, 360.0);
        assert!(!whole.is_cropped());
        assert_in_proportion(&whole);
    }

    #[test]
    fn proportions_and_globe_bounds_hold_across_shapes_and_zooms() {
        let shapes = [
            Rect::new(0, 0, 200, 8),  // far too wide
            Rect::new(0, 0, 120, 16), // wide
            Rect::new(0, 0, 80, 15),  // full-width habited
            Rect::new(0, 0, 80, 18),  // extended
            Rect::new(0, 0, 80, 20),  // whole globe
            Rect::new(0, 0, 80, 32),  // cropped
            Rect::new(0, 0, 80, 55),  // cropped up to 3x
            Rect::new(0, 0, 80, 80),  // taller than 3x crop
        ];
        for area in shapes {
            for zoom in ZOOMS {
                for center in [(51.5, -0.1), (89.0, 179.0), (-85.0, -179.5)] {
                    let view = Viewport::fit(area, zoom, center).unwrap();
                    assert!(view.lat_span <= LAT_RANGE + 1e-9);
                    assert!(view.lon_span < 360.0 * MAX_WORLDS + 5.0);
                    let fills = view.cells.width == area.width;
                    assert!(
                        fills || view.lon_span > 360.0 * MAX_WORLDS - 5.0,
                        "{view:?}"
                    );
                    assert!(view.north <= LAT_MAX + 1e-9);
                    assert!(view.north - view.lat_span >= LAT_MIN - 1e-9);
                    assert_in_proportion(&view);
                }
            }
        }
    }

    #[test]
    fn zooming_fills_the_area_and_stays_on_the_map() {
        for zoom in ZOOMS.into_iter().skip(1) {
            for center in [(51.5, -0.1), (89.0, 179.0), (-80.0, -179.5)] {
                let view = Viewport::fit(AREA, zoom, center).unwrap();
                assert_eq!(view.cells, AREA);
                assert!(view.north <= LAT_MAX && view.north - view.lat_span >= LAT_MIN - 1e-9);
            }
            let london = Viewport::fit(AREA, zoom, (20.0, -0.1)).unwrap();
            assert!(close(london.center(), (20.0, -0.1)));
        }
    }

    #[test]
    fn cells_and_points_agree_across_the_date_line() {
        for (area, zoom) in [(AREA, 4), (Rect::new(3, 1, 80, 30), 1)] {
            let view = Viewport::fit(area, zoom, (-17.0, 179.0)).unwrap();
            let points = [
                (view.cells.x, view.cells.y),
                (
                    view.cells.x + view.cells.width / 2,
                    view.cells.y + view.cells.height / 2,
                ),
                (view.cells.right() - 1, view.cells.bottom() - 1),
            ];
            for (x, y) in points {
                let (lat, lon) = view.point_at(x, y);
                assert_eq!(view.cell_of(lat, lon), Some((x, y)));
                assert!(close(view.center_with((lat, lon), x, y), view.center()));
            }
            assert!(view.cell_of(-17.0, -178.0).is_some());
            assert_eq!(view.cell_of(-17.0, 0.0), None);
        }
    }
}
