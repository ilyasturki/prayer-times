use std::path::{Component, Path, PathBuf};

use chrono::{DateTime, Duration, Local, NaiveDate, NaiveDateTime, Offset, TimeZone, Utc};

use crate::config::utc_offset_hours;

#[derive(Clone, Debug)]
pub enum Zone {
    System(tz::TimeZone, Option<chrono_tz::Tz>),
    Embedded(chrono_tz::Tz),
    Local,
}

impl Zone {
    pub fn find(name: &str) -> Option<Self> {
        let embedded = name.parse::<chrono_tz::Tz>().ok();
        match system_zone(name) {
            Some(system) => Some(Self::System(system, embedded)),
            None => embedded.map(Self::Embedded),
        }
    }

    pub fn load(name: Option<&str>) -> Self {
        name.and_then(Self::find).unwrap_or(Self::Local)
    }

    fn offset_seconds(&self, instant: DateTime<Utc>) -> i32 {
        let utc = instant.naive_utc();
        match self {
            Self::System(system, embedded) => {
                match system.find_local_time_type(instant.timestamp()) {
                    Ok(local) => local.ut_offset(),
                    Err(_) => {
                        embedded.map_or(0, |zone| Self::Embedded(zone).offset_seconds(instant))
                    }
                }
            }
            Self::Embedded(zone) => zone.offset_from_utc_datetime(&utc).fix().local_minus_utc(),
            Self::Local => Local.offset_from_utc_datetime(&utc).fix().local_minus_utc(),
        }
    }

    pub fn local_time(&self, instant: DateTime<Utc>) -> NaiveDateTime {
        instant.naive_utc() + Duration::seconds(self.offset_seconds(instant).into())
    }

    pub fn noon_offset_hours(&self, date: NaiveDate) -> f64 {
        match self {
            Self::System(..) => {
                let noon = date.and_hms_opt(12, 0, 0).unwrap_or_default().and_utc();
                f64::from(self.offset_seconds(noon)) / 3600.
            }
            Self::Embedded(zone) => utc_offset_hours(zone, date),
            Self::Local => utc_offset_hours(&Local, date),
        }
    }
}

// The system's tzdata follows law changes that the table compiled into chrono-tz misses.
fn system_zone(name: &str) -> Option<tz::TimeZone> {
    // Unit tests must not depend on the machine's tzdata.
    if cfg!(test) {
        return None;
    }
    let inside = |part| matches!(part, Component::Normal(_));
    if !Path::new(name).components().all(inside) {
        return None;
    }
    let directories = match std::env::var_os("TZDIR") {
        Some(directory) => vec![directory.into()],
        None => vec![PathBuf::from("/etc/zoneinfo"), "/usr/share/zoneinfo".into()],
    };
    directories.iter().find_map(|directory| {
        tz::TimeZone::from_tz_data(&std::fs::read(directory.join(name)).ok()?).ok()
    })
}
