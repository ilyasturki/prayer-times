use serde::Serialize;
use strum_macros::{Display, EnumIter, EnumString};

/// Longest part of the night that may separate Fajr from sunrise and Isha from sunset
#[derive(Debug, Clone, Copy, PartialEq, Serialize, EnumString, EnumIter, Display)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase", ascii_case_insensitive)]
pub enum HighLatitude {
    Angle,
    Middle,
    Seventh,
}

impl HighLatitude {
    pub fn night_portion(self, angle: f64) -> f64 {
        match self {
            Self::Angle => angle / 60.,
            Self::Middle => 1. / 2.,
            Self::Seventh => 1. / 7.,
        }
    }
}
