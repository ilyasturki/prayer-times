use std::path;

use crate::arguments::Commands;
use crate::clock;
use crate::event::Event;
use crate::high_latitude::HighLatitude;
use crate::location::Location;
use crate::location::{current_location, wait_for_location};
use crate::madhab::Madhab;
use crate::method::{Method, MethodVariant, ParamValue};
use crate::notification::notify_stopped;
use crate::notification_urgency::NotifUrgency;
use crate::zone::Zone;
use crate::Arguments;
use chrono::{NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeZone};
use notify_rust::Urgency;
use serde::de::Error as _;
use serde::Serialize;
use serde::{Deserialize, Deserializer};
use std::fmt::Display;
use std::fs;
use std::io::ErrorKind;
use std::str::FromStr;
use std::sync::OnceLock;
use strum::IntoEnumIterator;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default, deny_unknown_fields)]
#[serde(
    expecting = "a [prayer] section, with its settings on the lines below it, \
                     such as method = \"MWL\""
)]
struct PrayerConfig {
    #[serde(deserialize_with = "name_in_any_case")]
    method: MethodVariant,
    #[serde(deserialize_with = "name_in_any_case")]
    madhab: Madhab,
    #[serde(deserialize_with = "minutes")]
    fajr_mod: i8,
    #[serde(deserialize_with = "minutes")]
    dhuhr_mod: i8,
    #[serde(deserialize_with = "minutes")]
    asr_mod: i8,
    #[serde(deserialize_with = "minutes")]
    maghrib_mod: i8,
    #[serde(deserialize_with = "minutes")]
    isha_mod: i8,
    #[serde(
        deserialize_with = "optional_name_in_any_case",
        skip_serializing_if = "Option::is_none"
    )]
    high_latitude: Option<HighLatitude>,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
#[serde(
    expecting = "a [notification] section, with its settings on the lines below it, \
                     such as interval = 20"
)]
struct NotificationConfig {
    #[serde(deserialize_with = "true_or_false")]
    notify_before: bool,
    #[serde(deserialize_with = "name_in_any_case")]
    urgency: NotifUrgency,
    #[serde(deserialize_with = "file_path")]
    icon: path::PathBuf,
    #[serde(deserialize_with = "seconds")]
    interval: u64,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    location: Option<Location>,
    #[serde(deserialize_with = "known_timezone")]
    timezone: Option<String>,
    #[serde(
        deserialize_with = "true_or_false",
        skip_serializing_if = "std::ops::Not::not"
    )]
    no_geolocation: bool,
    prayer: PrayerConfig,
    notification: NotificationConfig,
    #[serde(skip)]
    zone: OnceLock<Zone>,
}

impl Default for NotificationConfig {
    fn default() -> Self {
        Self {
            notify_before: false,
            urgency: NotifUrgency::Critical,
            icon: default_icon(),
            interval: 20,
        }
    }
}

impl Config {
    // Generate a new Config from command line arguments
    pub fn new(args: &Arguments) -> Self {
        // println!("{:?}", args);

        let config = load_file().unwrap_or_else(|err| stop(args, &err.report, &err.notice));
        Self::merge(args, config)
    }

    // Layer command line arguments over a config read from file
    pub(crate) fn merge(args: &Arguments, config: Config) -> Self {
        let mut interval = config.notification.interval;
        if let Some(Commands::Daemon(daemon)) = &args.command {
            if let Some(daemon_interval) = daemon.interval {
                interval = daemon_interval;
            }
        }

        let location: Location;
        if let (Some(latitude), Some(longitude)) = (args.latitude, args.longitude) {
            location = Location {
                lat: latitude,
                lon: longitude,
            };
        } else if let Some(cfg_location) = config.location {
            location = cfg_location;
        } else if args.no_geolocation || config.no_geolocation {
            let reason = "No location is set and geolocation is disabled \
                          (--no-geolocation or no_geolocation = true)";
            stop_without_location(args, reason);
        } else if args.runs_daemon() {
            location = wait_for_location();
        } else {
            location = current_location().unwrap_or_else(|err| {
                log::warn!("Location auto-detection failed: {err}");
                let reason = "No location is set and it could not be detected automatically";
                stop_without_location(args, reason)
            });
        }

        let timezone = args.timezone.clone().or(config.timezone);

        Self {
            location: Some(location),
            timezone,
            no_geolocation: config.no_geolocation,
            prayer: PrayerConfig {
                method: args.method.unwrap_or(config.prayer.method),
                madhab: args.madhab.clone().unwrap_or(config.prayer.madhab),
                fajr_mod: args.fajr_mod.unwrap_or(config.prayer.fajr_mod),
                dhuhr_mod: args.dhuhr_mod.unwrap_or(config.prayer.dhuhr_mod),
                asr_mod: args.asr_mod.unwrap_or(config.prayer.asr_mod),
                maghrib_mod: args.maghrib_mod.unwrap_or(config.prayer.maghrib_mod),
                isha_mod: args.isha_mod.unwrap_or(config.prayer.isha_mod),
                high_latitude: args.high_latitude.or(config.prayer.high_latitude),
            },
            notification: NotificationConfig {
                notify_before: args
                    .notify_before
                    .unwrap_or(config.notification.notify_before),
                icon: args.icon.clone().unwrap_or(config.notification.icon),
                urgency: args.urgency.clone().unwrap_or(config.notification.urgency),
                interval,
            },
            zone: OnceLock::new(),
        }
    }

    pub fn lat(&self) -> f64 {
        if let Some(location) = &self.location {
            return location.lat;
        }
        0.
    }
    pub fn lon(&self) -> f64 {
        if let Some(location) = &self.location {
            return location.lon;
        }
        0.
    }

    pub fn zone(&self) -> &Zone {
        self.zone
            .get_or_init(|| Zone::load(self.timezone.as_deref()))
    }

    // UTC offset in hours, fractional for zones like Asia/Kolkata (+05:30)
    pub fn timezone_offset(&self, date: NaiveDate) -> f64 {
        self.zone().noon_offset_hours(date)
    }

    // Wall-clock time in the configured timezone
    pub fn now(&self) -> NaiveDateTime {
        self.zone().local_time(clock::now())
    }

    pub fn method(&self) -> &'static Method {
        self.prayer.method.get()
    }
    pub fn high_latitude(&self) -> Option<HighLatitude> {
        self.prayer.high_latitude
    }
    pub fn fajr_param(&self) -> ParamValue {
        self.prayer.method.get().params.fajr
    }
    pub fn isha_param(&self) -> ParamValue {
        self.prayer.method.get().params.isha
    }
    pub fn shadow_multiplier(&self) -> u8 {
        self.prayer.madhab.shadow_multiplier()
    }

    pub fn offset(&self, event: Event) -> f64 {
        let minutes_mod = match event {
            Event::Fajr => self.prayer.fajr_mod,
            Event::Dhuhr => self.prayer.dhuhr_mod,
            Event::Asr => self.prayer.asr_mod,
            Event::Maghrib => self.prayer.maghrib_mod,
            Event::Isha => self.prayer.isha_mod,
            Event::Sunrise | Event::Sunset | Event::Midnight => 0,
        };
        f64::from(minutes_mod) / 60.
    }

    pub fn notify_before(&self) -> bool {
        self.notification.notify_before
    }
    pub fn urgency(&self) -> Urgency {
        self.notification.urgency.clone().into()
    }
    pub fn icon(&self) -> path::PathBuf {
        self.notification.icon.clone()
    }
    pub fn interval(&self) -> u64 {
        self.notification.interval
    }
}

struct SettingsError {
    report: String,
    notice: String,
}

fn load_file() -> Result<Config, SettingsError> {
    let (program, name) = config_options();
    let path = match confy::get_configuration_file_path(program, name) {
        Ok(path) => path,
        Err(err) => {
            eprintln!("No settings file: {err}");
            return Ok(Config::default());
        }
    };
    let file = path.display();
    let unreadable = |err: std::io::Error| {
        let report = format!("Cannot read the settings file {file}: {err}");
        SettingsError {
            notice: report.clone(),
            report,
        }
    };
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => {
            if let Err(err) = confy::store_path(&path, Config::default()) {
                eprintln!("Could not write the default settings file {file}: {err}");
            }
            return Ok(Config::default());
        }
        Err(err) => return Err(unreadable(err)),
    };
    toml::from_str(&text).map_err(|err| {
        let start = err.span().map_or(0, |span| span.start);
        let line = text[..start].matches('\n').count() + 1;
        let written = text.lines().nth(line - 1).unwrap_or_default().trim();
        SettingsError {
            report: format!("Wrong setting in {file}\n{err}"),
            notice: format!("{file}, line {line}: {written}\n{}", err.message()),
        }
    })
}

pub(crate) fn stop(args: &Arguments, report: &str, notice: &str) -> ! {
    eprintln!("{report}");
    if args.runs_daemon() {
        notify_stopped(notice);
    }
    std::process::exit(1)
}

pub(crate) fn settings_file() -> String {
    let (program, name) = config_options();
    confy::get_configuration_file_path(program, name)
        .map_or_else(|_| "config.toml".into(), |path| path.display().to_string())
}

fn stop_without_location(args: &Arguments, reason: &str) -> ! {
    let program = env!("CARGO_PKG_NAME");
    let fix = format!("Set lat and lon under [location] in {}", settings_file());
    stop(
        args,
        &format!("{reason}\n{fix}, or run: {program} --latitude <LAT> --longitude <LON>"),
        &format!("{reason}. {fix}"),
    )
}

pub(crate) fn parse_name<T>(value: &str) -> Result<T, String>
where
    T: FromStr + IntoEnumIterator + Display,
{
    value.parse().map_err(|_| {
        let names: Vec<String> = T::iter().map(|name| name.to_string()).collect();
        format!("expected one of: {}", names.join(", "))
    })
}

fn name_in_any_case<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: FromStr + IntoEnumIterator + Display,
{
    let value = toml::Value::deserialize(deserializer)?;
    let written = value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_string);
    parse_name(&written)
        .map_err(|err| D::Error::custom(format!("unknown value `{written}`, {err}")))
}

fn optional_name_in_any_case<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: FromStr + IntoEnumIterator + Display,
{
    name_in_any_case(deserializer).map(Some)
}

pub(crate) fn parse_timezone(value: &str) -> Result<String, String> {
    match Zone::find(value) {
        Some(_) => Ok(value.to_string()),
        None => Err(format!(
            "unknown timezone `{value}`, expected a name such as Europe/Paris, \
             America/New_York or UTC (`timedatectl list-timezones` lists them all)"
        )),
    }
}

fn known_timezone<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    let value = String::deserialize(deserializer).map_err(|_| {
        D::Error::custom("expected a timezone name in quotes, such as \"Europe/Paris\"")
    })?;
    parse_timezone(&value).map(Some).map_err(D::Error::custom)
}

fn true_or_false<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    bool::deserialize(deserializer)
        .map_err(|_| D::Error::custom("expected true or false, without quotes"))
}

fn file_path<'de, D: Deserializer<'de>>(deserializer: D) -> Result<path::PathBuf, D::Error> {
    path::PathBuf::deserialize(deserializer)
        .map_err(|_| D::Error::custom("expected a file path in quotes"))
}

fn minutes<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i8, D::Error> {
    i8::deserialize(deserializer)
        .map_err(|_| D::Error::custom("expected a whole number of minutes from -128 to 127"))
}

fn seconds<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    u64::deserialize(deserializer)
        .ok()
        .filter(|&seconds| seconds > 0)
        .ok_or_else(|| D::Error::custom("expected a whole number of seconds, 1 or more"))
}

fn check_coordinate(name: &str, value: f64, limit: f64) -> Result<f64, String> {
    if (-limit..=limit).contains(&value) {
        return Ok(value);
    }
    Err(format!(
        "{name} {value} is out of range (expected -{limit} to {limit})"
    ))
}

pub(crate) fn check_latitude(value: f64) -> Result<f64, String> {
    check_coordinate("latitude", value, 90.)
}

pub(crate) fn check_longitude(value: f64) -> Result<f64, String> {
    check_coordinate("longitude", value, 180.)
}

pub(crate) fn validate_location(location: &Location) -> Result<(), String> {
    check_latitude(location.lat)?;
    check_longitude(location.lon)?;
    Ok(())
}

pub(crate) fn utc_offset_hours<Tz: TimeZone>(timezone: &Tz, date: NaiveDate) -> f64 {
    let noon = date.and_time(NaiveTime::from_hms_opt(12, 0, 0).unwrap_or(NaiveTime::MIN));
    let seconds = timezone
        .offset_from_local_datetime(&noon)
        .earliest()
        .map_or(0, |offset| offset.fix().local_minus_utc());
    f64::from(seconds) / 3600.
}

// Packages install the icon into the hicolor theme under this name
pub(crate) const ICON_NAME: &str = "prayer-times";

pub(crate) fn default_icon() -> path::PathBuf {
    if cfg!(debug_assertions) {
        path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/mosque-svgrepo-com.png")
    } else {
        path::PathBuf::from(ICON_NAME)
    }
}

pub fn config_options<'a>() -> (&'a str, &'a str) {
    const PROGRAM_NAME: &str = env!("CARGO_PKG_NAME");
    (PROGRAM_NAME, "config")
}

#[cfg(test)]
mod tests {
    use crate::config::Config;
    use crate::event::Event;
    use crate::method::ParamValue;

    #[test]
    fn test_config_from_str() {
        let config_str = r#"
        timezone = "Europe/Paris"

        [location]
        lat = 48.8566
        lon = 2.3522

        [prayer]
        method = "KARACHI"
        madhab = "Hanafi"
        "#;

        let config: Config =
            toml::from_str(config_str).expect("Failed to parse config from string");

        assert_eq!(config.lat(), 48.8566);
        assert_eq!(config.lon(), 2.3522);
        assert_eq!(config.fajr_param(), ParamValue::Angle(18.0));
        assert_eq!(config.isha_param(), ParamValue::Angle(18.0));
        assert_eq!(config.shadow_multiplier(), 2);
        assert_eq!(config.offset(Event::Fajr), 0.0);
        assert_eq!(config.offset(Event::Dhuhr), 0.0);
        assert_eq!(config.offset(Event::Asr), 0.0);
        assert_eq!(config.offset(Event::Maghrib), 0.0);
        assert_eq!(config.offset(Event::Isha), 0.0);
        assert_eq!(config.timezone_offset(date(2025, 1, 15)), 1.);
        assert_eq!(config.icon(), super::default_icon());
    }

    #[test]
    fn test_default_icon_resolves() {
        let icon = super::default_icon();
        if cfg!(debug_assertions) {
            assert!(icon.is_file(), "{} should exist", icon.display());
        } else {
            assert_eq!(icon, std::path::PathBuf::from(super::ICON_NAME));
        }
    }

    #[test]
    fn test_validate_location_rejects_nan() {
        assert!(super::validate_location(&crate::location::Location {
            lat: f64::NAN,
            lon: 0.0,
        })
        .is_err());
        assert!(super::validate_location(&crate::location::Location {
            lat: 0.0,
            lon: f64::NAN,
        })
        .is_err());
    }

    #[test]
    fn test_validate_location_rejects_infinite() {
        assert!(super::validate_location(&crate::location::Location {
            lat: f64::INFINITY,
            lon: 0.0,
        })
        .is_err());
        assert!(super::validate_location(&crate::location::Location {
            lat: f64::NEG_INFINITY,
            lon: 0.0,
        })
        .is_err());
        assert!(super::validate_location(&crate::location::Location {
            lat: 0.0,
            lon: f64::INFINITY,
        })
        .is_err());
    }

    #[test]
    fn test_validate_location_rejects_out_of_range() {
        for (lat, lon) in [(91.0_f64, 0.0), (-91.0, 0.0), (0.0, 181.0), (0.0, -181.0)] {
            assert!(
                super::validate_location(&crate::location::Location { lat, lon }).is_err(),
                "expected reject for lat={lat}, lon={lon}"
            );
        }
    }

    #[test]
    fn test_validate_location_accepts_boundaries() {
        for (lat, lon) in [
            (90.0_f64, 0.0),
            (-90.0, 0.0),
            (0.0, 180.0),
            (0.0, -180.0),
            (0.0, 0.0),
        ] {
            assert!(
                super::validate_location(&crate::location::Location { lat, lon }).is_ok(),
                "expected accept for lat={lat}, lon={lon}"
            );
        }
    }

    fn date(y: i32, m: u32, d: u32) -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn test_utc_offset_hours_fixed() {
        let d = date(2025, 1, 15);
        assert_eq!(super::utc_offset_hours(&chrono_tz::UTC, d), 0.);
        assert_eq!(super::utc_offset_hours(&chrono_tz::Asia::Riyadh, d), 3.);
        assert_eq!(super::utc_offset_hours(&chrono_tz::Asia::Kolkata, d), 5.5);
        assert_eq!(
            super::utc_offset_hours(&chrono_tz::Asia::Kathmandu, d),
            5.75
        );
        assert_eq!(
            super::utc_offset_hours(&chrono_tz::America::St_Johns, d),
            -3.5
        );
    }

    #[test]
    fn test_utc_offset_hours_dst() {
        let winter = date(2025, 1, 15);
        let summer = date(2025, 7, 15);
        assert_eq!(
            super::utc_offset_hours(&chrono_tz::Europe::Paris, winter),
            1.
        );
        assert_eq!(
            super::utc_offset_hours(&chrono_tz::Europe::Paris, summer),
            2.
        );
        assert_eq!(
            super::utc_offset_hours(&chrono_tz::America::New_York, winter),
            -5.
        );
        assert_eq!(
            super::utc_offset_hours(&chrono_tz::America::New_York, summer),
            -4.
        );
    }

    #[test]
    fn test_unknown_timezone_is_refused() {
        assert!(toml::from_str::<Config>(r#"timezone = "Not/A_Real_Tz""#).is_err());
    }

    #[test]
    fn test_timezone_offset_valid() {
        let config: Config = toml::from_str(r#"timezone = "Asia/Kolkata""#).unwrap();
        assert_eq!(config.timezone_offset(date(2025, 1, 15)), 5.5);
    }

    #[test]
    fn test_offset_per_event_applies_minute_modifier() {
        use crate::arguments::Arguments;
        use crate::madhab::Madhab;
        use crate::method::MethodVariant;

        let args = Arguments {
            command: None,
            latitude: Some(0.0),
            longitude: Some(0.0),
            no_geolocation: true,
            timezone: Some("UTC".to_string()),
            method: Some(MethodVariant::MWL),
            madhab: Some(Madhab::Shafi),
            fajr_mod: Some(5),
            dhuhr_mod: Some(-10),
            asr_mod: Some(15),
            maghrib_mod: Some(-20),
            isha_mod: Some(25),
            high_latitude: None,
            notify_before: None,
            icon: None,
            urgency: None,
        };
        let config = Config::merge(&args, Config::default());

        assert!((config.offset(Event::Fajr) - 5.0 / 60.0).abs() < 1e-10);
        assert!((config.offset(Event::Dhuhr) + 10.0 / 60.0).abs() < 1e-10);
        assert!((config.offset(Event::Asr) - 15.0 / 60.0).abs() < 1e-10);
        assert!((config.offset(Event::Maghrib) + 20.0 / 60.0).abs() < 1e-10);
        assert!((config.offset(Event::Isha) - 25.0 / 60.0).abs() < 1e-10);

        // Sunrise / Sunset / Midnight are never offset, even when per-prayer
        // modifiers are set.
        assert_eq!(config.offset(Event::Sunrise), 0.0);
        assert_eq!(config.offset(Event::Sunset), 0.0);
        assert_eq!(config.offset(Event::Midnight), 0.0);
    }

    #[test]
    fn test_config_from_str_empty_uses_defaults() {
        let config: Config = toml::from_str("").expect("Failed to parse empty config");

        assert_eq!(config.fajr_param(), ParamValue::Angle(18.0));
        assert_eq!(config.isha_param(), ParamValue::Angle(17.0));
        assert_eq!(config.shadow_multiplier(), 1);
        assert!(!config.notify_before());
        assert_eq!(config.interval(), 20);
        for event in [
            Event::Fajr,
            Event::Dhuhr,
            Event::Asr,
            Event::Maghrib,
            Event::Isha,
        ] {
            assert_eq!(config.offset(event), 0.0);
        }
    }
}
