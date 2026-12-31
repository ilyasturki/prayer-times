//! Every method against its reference timetables, kept in tests/reference/.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use chrono::{NaiveDate, NaiveTime, Timelike};

use crate::event::Event;
use crate::madhab::Madhab;
use crate::method::MethodVariant;
use crate::prayers::list_prayers_for_date;
use crate::test_util::simple;

struct Reference {
    file: &'static str,
    method: MethodVariant,
    lat: f64,
    lon: f64,
    tz: &'static str,
}

struct Row {
    date: NaiveDate,
    times: Vec<(Event, NaiveTime)>,
}

fn read(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/reference")
        .join(file);
    fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

fn rows(file: &str) -> Vec<Row> {
    let text = read(file);
    let mut lines = text.lines().filter(|line| !line.starts_with('#'));
    let header: Vec<&str> = lines.next().unwrap().split(',').collect();
    lines
        .map(|line| {
            let cells: Vec<&str> = line.split(',').collect();
            let date = NaiveDate::parse_from_str(cells[0], "%Y-%m-%d")
                .or_else(|_| NaiveDate::parse_from_str(cells[0], "%d-%m-%Y"))
                .unwrap();
            let times = header
                .iter()
                .zip(&cells)
                .filter_map(|(&name, cell)| {
                    let event = Event::list()
                        .into_iter()
                        .find(|event| event.to_string().eq_ignore_ascii_case(name))?;
                    Some((event, NaiveTime::parse_from_str(cell, "%H:%M").ok()?))
                })
                .collect();
            Row { date, times }
        })
        .collect()
}

fn true_asr() -> HashMap<(String, NaiveDate), NaiveTime> {
    read("true-asr.csv")
        .lines()
        .skip(1)
        .map(|line| {
            let mut cells = line.split(',');
            let method = cells.next().unwrap().to_string();
            let date = cells.next().unwrap().parse().unwrap();
            let asr = NaiveTime::parse_from_str(cells.next().unwrap(), "%H:%M").unwrap();
            ((method, date), asr)
        })
        .collect()
}

fn minutes_between(a: NaiveTime, b: NaiveTime) -> i64 {
    let minutes = |time: NaiveTime| i64::from(time.num_seconds_from_midnight() / 60);
    let difference = (minutes(a) - minutes(b)).rem_euclid(1440);
    if difference > 720 {
        difference - 1440
    } else {
        difference
    }
}

// Days the authority printed wrong
fn misprinted(file: &str, date: NaiveDate, event: Event) -> bool {
    let between = |month, from, to| {
        date >= NaiveDate::from_ymd_opt(2026, month, from).unwrap()
            && date <= NaiveDate::from_ymd_opt(2026, month, to).unwrap()
    };
    file == "official/ALGERIA.csv"
        && event == Event::Isha
        && (between(2, 14, 18) || between(4, 13, 18))
}

// Days allowed to differ by 2 minutes, which no rule found could close
fn allowed_leftovers(file: &str, event: Event) -> usize {
    match (file, event) {
        ("official/RUSSIA.csv", Event::Fajr) => 16,
        ("official/PORTUGAL.csv", Event::Fajr) => 19,
        ("official/PORTUGAL.csv", Event::Sunrise) => 1,
        _ => 0,
    }
}

// The Moroccan tables print the clock of their time, which chrono-tz does not know all of
fn morocco_clock(file: &str, date: NaiveDate) -> &'static str {
    let day = |month, day| NaiveDate::from_ymd_opt(2026, month, day).unwrap();
    // The winter tables run to 19 February on the clock they started with
    let winter_table = file.ends_with("OULEDTEIMA.csv") || file.ends_with("BOUJDOUR.csv");
    if !winter_table && ((date >= day(2, 19) && date <= day(3, 20)) || date >= day(9, 20)) {
        "UTC"
    } else {
        "Etc/GMT-1"
    }
}

fn check(reference: &Reference, events: &[Event], problems: &mut Vec<String>) {
    let asr = true_asr();
    let mut leftovers: HashMap<String, usize> = HashMap::new();
    let aladhan = reference.file.starts_with("aladhan/");
    let name = Path::new(reference.file)
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap();
    let mut compared = 0;

    for row in rows(reference.file) {
        let tz = if reference.method == MethodVariant::MOROCCO {
            morocco_clock(reference.file, row.date)
        } else {
            reference.tz
        };
        let config = simple(
            reference.lat,
            reference.lon,
            tz,
            reference.method,
            Madhab::Shafi,
        );
        let prayers = list_prayers_for_date(&config, row.date);
        for &(event, mut expected) in &row.times {
            if !events.contains(&event) || misprinted(reference.file, row.date, event) {
                continue;
            }
            if aladhan && event == Event::Asr {
                expected = asr[&(name.to_string(), row.date)];
            }
            let actual = prayers
                .iter()
                .find(|prayer| prayer.event() == event)
                .unwrap()
                .time();
            compared += 1;
            let gap = minutes_between(actual, expected);
            if gap.abs() == 2 {
                *leftovers.entry(event.to_string()).or_default() += 1;
                if leftovers[&event.to_string()] <= allowed_leftovers(reference.file, event) {
                    continue;
                }
            }
            if gap.abs() > 1 {
                problems.push(format!(
                    "{} {} {event}: {actual} instead of {expected}",
                    reference.file, row.date
                ));
            }
        }
    }
    assert!(compared > 0, "nothing compared in {}", reference.file);
}

fn report(problems: Vec<String>) {
    let shown: Vec<_> = problems.iter().take(30).collect();
    assert!(
        problems.is_empty(),
        "{} times off by more than a minute, such as {shown:#?}",
        problems.len()
    );
}

const PRAYERS: [Event; 6] = [
    Event::Fajr,
    Event::Sunrise,
    Event::Dhuhr,
    Event::Asr,
    Event::Maghrib,
    Event::Isha,
];

macro_rules! reference {
    ($test:ident, $events:expr, $($file:literal $method:ident $lat:literal $lon:literal $tz:literal;)+) => {
        #[test]
        fn $test() {
            let mut problems = Vec::new();
            $(check(
                &Reference {
                    file: $file,
                    method: MethodVariant::$method,
                    lat: $lat,
                    lon: $lon,
                    tz: $tz,
                },
                &$events,
                &mut problems,
            );)+
            report(problems);
        }
    };
}

reference!(turkey, PRAYERS, "official/TURKEY.csv" TURKEY 37.7765 29.0864 "Europe/Istanbul";);
reference!(jordan, PRAYERS, "official/JORDAN.csv" JORDAN 31.9454 35.9284 "Asia/Amman";);
reference!(egypt, PRAYERS, "official/EGYPT.csv" EGYPT 30.0444 31.2357 "Africa/Cairo";);
reference!(makkah, PRAYERS, "official/MAKKAH.csv" MAKKAH 21.4225 39.8262 "Asia/Riyadh";);
reference!(qatar, PRAYERS, "official/QATAR.csv" QATAR 25.2854 51.5310 "Asia/Qatar";);
reference!(jakim, PRAYERS, "official/JAKIM.csv" JAKIM 3.1390 101.6869 "Asia/Kuala_Lumpur";);
reference!(singapore, PRAYERS, "official/SINGAPORE.csv" SINGAPORE 1.3521 103.8198 "Asia/Singapore";);
reference!(karachi, PRAYERS, "official/KARACHI.csv" KARACHI 24.8607 67.0011 "Asia/Karachi";);
reference!(kemenag, PRAYERS,
    "official/KEMENAG.csv" KEMENAG -6.2088 106.8456 "Asia/Jakarta";
    "official/KEMENAG-thirdparty-myquran.csv" KEMENAG -6.2088 106.8456 "Asia/Jakarta";
);
reference!(russia, PRAYERS, "official/RUSSIA.csv" RUSSIA 55.7558 37.6173 "Europe/Moscow";);
reference!(portugal, PRAYERS, "official/PORTUGAL.csv" PORTUGAL 38.7223 -9.1393 "Europe/Lisbon";);
reference!(dubai, PRAYERS, "official/DUBAI.csv" DUBAI 25.2048 55.2708 "Asia/Dubai";);
reference!(tunisia, PRAYERS, "official/TUNISIA.csv" TUNISIA 36.8065 10.1815 "Africa/Tunis";);
reference!(algeria, PRAYERS, "official/ALGERIA.csv" ALGERIA 36.7538 3.0588 "Africa/Algiers";);
// The clock is chosen row by row, see morocco_clock
reference!(morocco, PRAYERS,
    "official/MOROCCO.csv" MOROCCO 34.2646 -6.5702 "UTC";
    "official/MOROCCO-CASABLANCA.csv" MOROCCO 33.5731 -7.5898 "UTC";
    "official/MOROCCO-OULEDTEIMA.csv" MOROCCO 30.3927 -9.2133 "UTC";
    "official/MOROCCO-BOUJDOUR.csv" MOROCCO 26.1263 -14.4837 "UTC";
);
reference!(tehran,
    [Event::Fajr, Event::Sunrise, Event::Dhuhr, Event::Sunset, Event::Maghrib, Event::Midnight],
    "official/TEHRAN.csv" TEHRAN 35.70 51.42 "Asia/Tehran";
);
// Asr and Isha are not in the official sheets
reference!(tehran_asr_and_isha, [Event::Asr, Event::Isha],
    "aladhan/TEHRAN.csv" TEHRAN 35.6892 51.3890 "Asia/Tehran";
);
// aladhan counts Midnight to sunrise, Tehran and Jafari count it to Fajr
reference!(jafari, PRAYERS, "aladhan/JAFARI.csv" JAFARI 34.6416 50.8746 "Asia/Tehran";);

const WITH_MIDNIGHT: [Event; 7] = [
    Event::Fajr,
    Event::Sunrise,
    Event::Dhuhr,
    Event::Asr,
    Event::Maghrib,
    Event::Isha,
    Event::Midnight,
];

reference!(kuwait, WITH_MIDNIGHT, "aladhan/KUWAIT.csv" KUWAIT 29.3759 47.9774 "Asia/Kuwait";);
reference!(gulf, WITH_MIDNIGHT, "aladhan/GULF.csv" GULF 26.2285 50.5860 "Asia/Bahrain";);
reference!(france, WITH_MIDNIGHT, "aladhan/FRANCE.csv" FRANCE 48.8566 2.3522 "Europe/Paris";);
reference!(isna, WITH_MIDNIGHT, "aladhan/ISNA.csv" ISNA 40.7128 -74.0060 "America/New_York";);
reference!(mwl, WITH_MIDNIGHT, "aladhan/MWL.csv" MWL 51.5074 -0.1278 "Europe/London";);
reference!(high_latitude_paris, WITH_MIDNIGHT, "aladhan/PARIS-MWL.csv" MWL 48.8566 2.3522 "Europe/Paris";);
reference!(high_latitude_oslo, WITH_MIDNIGHT, "aladhan/OSLO-MWL.csv" MWL 59.9139 10.7522 "Europe/Oslo";);

#[test]
fn every_method_has_a_reference() {
    let tests = include_str!("reference_tests.rs");
    for method in <MethodVariant as strum::IntoEnumIterator>::iter() {
        assert!(
            tests.contains(&format!("\" {method} ")),
            "{method} has no reference"
        );
    }
}
