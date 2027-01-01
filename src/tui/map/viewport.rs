//! The part of the world on screen, and where it falls in the terminal.

use ratatui::layout::{Position, Rect};

use super::locations::wrap_lon;
use super::zone_grid::{LAT_MAX, LAT_MIN};

/// How many times larger than the whole map each zoom level is.
pub const ZOOMS: [u16; 7] = [1, 2, 3, 4, 6, 8, 12];

const LAT_RANGE: f64 = LAT_MAX - LAT_MIN;
/// Columns per row at which the map is in proportion, with cells twice as tall as wide.
const ASPECT: f64 = 360.0 / LAT_RANGE * 2.0;

/// Rows of the whole map that `columns` leaves room for.
pub fn rows_for_width(columns: u16) -> u16 {
    (f64::from(columns) / ASPECT) as u16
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
    /// The view centred as near to `center` (latitude, longitude) as the edges of
    /// the map allow. The whole map keeps its proportions, which can leave margins
    /// in `area`; zoomed in, it spreads into them. `None` if `area` is too small.
    pub fn fit(area: Rect, zoom: u16, center: (f64, f64)) -> Option<Self> {
        let rows = area.height.min(rows_for_width(area.width));
        let columns = ((f64::from(rows) * ASPECT).round() as u16).min(area.width);
        if rows == 0 || columns == 0 {
            return None;
        }
        let (all_columns, all_rows) = (columns.saturating_mul(zoom), rows.saturating_mul(zoom));
        let width = area.width.min(all_columns);
        let height = area.height.min(all_rows);
        let lat_span = LAT_RANGE * f64::from(height) / f64::from(all_rows);
        let lon_span = 360.0 * f64::from(width) / f64::from(all_columns);
        let (lat, lon) = center;
        Some(Self {
            cells: Rect::new(
                area.x + (area.width - width) / 2,
                area.y + (area.height - height) / 2,
                width,
                height,
            ),
            north: (lat + lat_span / 2.0).max(LAT_MIN + lat_span).min(LAT_MAX),
            west: if width == all_columns {
                -180.0
            } else {
                wrap_lon(lon - lon_span / 2.0)
            },
            lat_span,
            lon_span,
        })
    }

    /// The whole map turned to have the longitude `middle` in the middle, to the
    /// nearest dot.
    pub fn turned(area: Rect, middle: f64) -> Option<Self> {
        let whole = Self::fit(area, 1, (0.0, 0.0))?;
        let dot = 360.0 / (f64::from(whole.cells.width) * 2.0);
        Some(Self {
            west: wrap_lon((middle / dot).round() * dot - 180.0),
            ..whole
        })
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

    /// The cell holding a point, or `None` if it is out of view.
    pub fn cell_of(&self, lat: f64, lon: f64) -> Option<(u16, u16)> {
        let across = (lon - self.west).rem_euclid(360.0) / self.lon_span;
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

    #[test]
    fn the_whole_map_ignores_the_centre_and_keeps_its_proportions() {
        let view = Viewport::fit(AREA, 1, (51.5, -0.1)).unwrap();
        assert_eq!((view.north, view.west), (LAT_MAX, -180.0));
        assert_eq!((view.lat_span, view.lon_span), (LAT_RANGE, 360.0));
        assert!(view.cells.width < AREA.width);
        assert!(Viewport::fit(Rect::new(0, 0, 3, 9), 1, (0.0, 0.0)).is_none());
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
        let view = Viewport::fit(AREA, 4, (-17.0, 179.0)).unwrap();
        for (x, y) in [(3, 1), (60, 10), (122, 20)] {
            let (lat, lon) = view.point_at(x, y);
            assert_eq!(view.cell_of(lat, lon), Some((x, y)));
            assert!(close(view.center_with((lat, lon), x, y), view.center()));
        }
        assert!(view.cell_of(-17.0, -178.0).is_some());
        assert_eq!(view.cell_of(-17.0, 0.0), None);
        assert_eq!(view.cell_of(60.0, 179.0), None);
    }
}
