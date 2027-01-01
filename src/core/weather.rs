//! Current weather: where it is asked for, what it is, and how it is worded.

use serde::{Deserialize, Serialize};

/// Whether to show the weather, and in which units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum WeatherSetting {
    /// Not shown, and never asked for (default).
    #[default]
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "c")]
    Celsius,
    #[serde(rename = "f")]
    Fahrenheit,
}

impl WeatherSetting {
    /// The one after this.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Celsius,
            Self::Celsius => Self::Fahrenheit,
            Self::Fahrenheit => Self::Off,
        }
    }

    /// `°C` or `°F`.
    pub fn unit(self) -> &'static str {
        match self {
            Self::Off => "",
            Self::Celsius => "°C",
            Self::Fahrenheit => "°F",
        }
    }
}

/// A point to a tenth of a degree, about ten kilometres. That is as exact as the
/// weather needs, and all that leaves this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Spot {
    lat_tenths: i16,
    lon_tenths: i16,
}

impl Spot {
    pub fn new(lat: f64, lon: f64) -> Self {
        let tenths = |degrees: f64| (degrees * 10.0).round() as i16;
        Self {
            lat_tenths: tenths(lat),
            lon_tenths: tenths(lon),
        }
    }

    pub fn lat(self) -> f64 {
        f64::from(self.lat_tenths) / 10.0
    }

    pub fn lon(self) -> f64 {
        f64::from(self.lon_tenths) / 10.0
    }
}

/// The weather somewhere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weather {
    pub celsius: f64,
    /// What it is doing, as a WMO weather code.
    pub code: u8,
}

impl Weather {
    /// Whole degrees in the units of `setting`.
    pub fn degrees(self, setting: WeatherSetting) -> i32 {
        let degrees = match setting {
            WeatherSetting::Fahrenheit => self.celsius * 1.8 + 32.0,
            WeatherSetting::Off | WeatherSetting::Celsius => self.celsius,
        };
        degrees.round() as i32
    }

    /// One or two words for it, or none for a code without a meaning.
    pub fn word(self) -> &'static str {
        match self.code {
            0 => "clear",
            1 => "fair",
            2 => "cloudy",
            3 => "overcast",
            45 | 48 => "fog",
            51 | 53 | 55 => "drizzle",
            56 | 57 | 66 | 67 => "icy rain",
            61 | 63 | 65 => "rain",
            71 | 73 | 75 | 77 | 85 | 86 => "snow",
            80..=82 => "showers",
            95..=99 => "storm",
            _ => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temperatures_round_in_either_unit_without_a_negative_zero() {
        let at = |celsius| Weather { celsius, code: 0 };
        assert_eq!(at(-0.4).degrees(WeatherSetting::Celsius).to_string(), "0");
        assert_eq!(at(-40.0).degrees(WeatherSetting::Fahrenheit), -40);
        assert_eq!(at(21.6).degrees(WeatherSetting::Celsius), 22);
        assert_eq!(at(21.6).degrees(WeatherSetting::Fahrenheit), 71);
    }

    #[test]
    fn spots_give_away_no_more_than_a_tenth_of_a_degree() {
        let spot = Spot::new(51.5074, -0.1278);
        assert_eq!((spot.lat(), spot.lon()), (51.5, -0.1));
        assert_eq!(spot, Spot::new(51.4601, -0.0999));
    }
}
