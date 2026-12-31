use std::time::Duration;

use serde::de::Error as _;
use serde::Serialize;
use serde::{Deserialize, Deserializer};

use crate::config::{check_latitude, check_longitude, settings_file, validate_location};

// ip-api.com serves its free tier over plain HTTP only; with no IP in the path it locates the caller.
const GEOLOCATION_URL: &str = "http://ip-api.com/json/?fields=status,message,country,city,lat,lon";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(try_from = "WrittenLocation")]
pub struct Location {
    pub lat: f64,
    pub lon: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(
    expecting = "a [location] section with lat and lon on the lines below it, \
                     such as lat = 48.8566 and lon = 2.3522"
)]
struct WrittenLocation {
    #[serde(default, deserialize_with = "latitude")]
    lat: Option<f64>,
    #[serde(default, deserialize_with = "longitude")]
    lon: Option<f64>,
}

impl TryFrom<WrittenLocation> for Location {
    type Error = &'static str;

    fn try_from(written: WrittenLocation) -> Result<Self, Self::Error> {
        match (written.lat, written.lon) {
            (Some(lat), Some(lon)) => Ok(Self { lat, lon }),
            (Some(_), None) => Err("[location] has lat without lon: add lon, from -180 to 180"),
            (None, Some(_)) => Err("[location] has lon without lat: add lat, from -90 to 90"),
            (None, None) => Err("[location] needs lat, from -90 to 90, and lon, from -180 to 180"),
        }
    }
}

fn latitude<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f64>, D::Error> {
    let value = f64::deserialize(deserializer).map_err(|_| {
        D::Error::custom("expected a number with a dot and no quotes, such as 48.8566")
    })?;
    check_latitude(value).map(Some).map_err(D::Error::custom)
}

fn longitude<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f64>, D::Error> {
    let value = f64::deserialize(deserializer).map_err(|_| {
        D::Error::custom("expected a number with a dot and no quotes, such as 2.3522")
    })?;
    check_longitude(value).map(Some).map_err(D::Error::custom)
}

#[derive(Deserialize, Debug)]
struct IpApiResponse {
    status: String,
    message: Option<String>,
    lat: Option<f64>,
    lon: Option<f64>,
    city: Option<String>,
    country: Option<String>,
}

fn fetch_geolocation() -> Result<String, ureq::Error> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    agent
        .get(GEOLOCATION_URL)
        .call()?
        .body_mut()
        .read_to_string()
}

fn parse_geolocation(body: &str) -> Result<(Location, IpApiResponse), String> {
    let response: IpApiResponse =
        serde_json::from_str(body).map_err(|err| format!("invalid response: {err}"))?;
    if response.status != "success" {
        return Err(response
            .message
            .unwrap_or_else(|| format!("status {}", response.status)));
    }
    let (Some(lat), Some(lon)) = (response.lat, response.lon) else {
        return Err("response has no coordinates".to_string());
    };
    Ok((Location { lat, lon }, response))
}

pub fn current_location() -> Result<Location, String> {
    let body = fetch_geolocation().map_err(|err| err.to_string())?;
    let (location, info) = parse_geolocation(&body)?;
    validate_location(&location)?;

    log::info!(
        "Location auto-detected: lat={}, lon={}, city={}, country={}",
        location.lat,
        location.lon,
        info.city.unwrap_or_default(),
        info.country.unwrap_or_default(),
    );

    Ok(location)
}

pub fn wait_for_location() -> Location {
    const LONGEST_DELAY: u64 = 60;
    let mut delay = 1;
    let mut failed_before = false;
    loop {
        match current_location() {
            Ok(location) => return location,
            Err(err) if failed_before => log::debug!("Location auto-detection failed: {err}"),
            Err(err) => {
                log::warn!(
                    "Location auto-detection failed, retrying until it works: {err}. \
                     To set it yourself, add lat and lon under [location] in {} and restart",
                    settings_file()
                )
            }
        }
        failed_before = true;
        std::thread::sleep(Duration::from_secs(delay));
        delay = (delay * 2).min(LONGEST_DELAY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_geolocation_success() {
        let body =
            r#"{"status":"success","country":"France","city":"Paris","lat":48.8566,"lon":2.3522}"#;
        let (location, info) = parse_geolocation(body).expect("should parse");
        assert_eq!(
            location,
            Location {
                lat: 48.8566,
                lon: 2.3522
            }
        );
        assert_eq!(info.city.as_deref(), Some("Paris"));
        assert_eq!(info.country.as_deref(), Some("France"));
    }

    #[test]
    fn test_parse_geolocation_fail_status() {
        let body = r#"{"status":"fail","message":"private range"}"#;
        assert_eq!(parse_geolocation(body).unwrap_err(), "private range");
    }

    #[test]
    fn test_parse_geolocation_missing_coordinates() {
        let body = r#"{"status":"success","country":"France"}"#;
        assert!(parse_geolocation(body).is_err());
    }

    #[test]
    fn test_parse_geolocation_invalid_json() {
        assert!(parse_geolocation("<html>").is_err());
    }
}
