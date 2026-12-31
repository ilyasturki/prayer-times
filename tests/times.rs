mod common;

use chrono::Timelike;
use common::{finish, time_of, Home};
use std::fs;
use std::path::PathBuf;

const PARIS: [&str; 3] = ["48.8566", "2.3522", "Europe/Paris"];
const TROMSO: [&str; 3] = ["69.65", "18.96", "Europe/Oslo"];
const MECCA: [&str; 3] = ["21.4225", "39.8262", "Asia/Riyadh"];

// A zoneinfo folder of the test's own, so none comes from the machine
fn zoneinfo(home: &Home) -> PathBuf {
    home.config_path().with_file_name("zoneinfo")
}

fn run(home: &Home, [latitude, longitude, timezone]: [&str; 3], args: &[&str]) -> (String, String) {
    let option = (!timezone.is_empty()).then(|| format!("--timezone={timezone}"));
    let mut command = home.command(&["--no-geolocation"]);
    command
        .arg(format!("--latitude={latitude}"))
        .arg(format!("--longitude={longitude}"))
        .args(option)
        .args(args)
        .env("TZDIR", zoneinfo(home));
    let output = finish(command);
    output.success();
    (output.stdout, output.stderr)
}

// Minutes since midnight of one line of `prayers`
fn minutes(prayers: &str, name: &str) -> i32 {
    let time = time_of(prayers, name);
    (time.hour() * 60 + time.minute()) as i32
}

// The config file v0.4.5 wrote on first run
const OLD_CONFIG: &str = r#"[prayer]
method = "FRANCE"
madhab = "Shafi"
fajr_mod = 0
dhuhr_mod = 0
asr_mod = 0
maghrib_mod = 0
isha_mod = 0

[notification]
notify_before = false
urgency = "Critical"
icon = "prayer-times"
interval = 20
"#;

#[test]
fn high_latitude_rule_comes_from_the_option_then_the_file_then_angle() {
    let home = Home::new("high-latitude");
    let day = ["prayers", "-d", "2026-06-21"];
    // Minutes from Fajr to Sunrise, and the length of the night
    let dawn = |extra: &[&str]| {
        let (prayers, _) = run(&home, PARIS, &[extra, &day].concat());
        let sunrise = minutes(&prayers, "Sunrise");
        let night = 24 * 60 - (minutes(&prayers, "Sunset") - sunrise);
        (sunrise - minutes(&prayers, "Fajr"), night)
    };

    fs::write(home.config_path(), OLD_CONFIG).unwrap();
    let (angle, night) = dawn(&[]);
    assert!((angle - night * 12 / 60).abs() <= 2, "{angle} of {night}");
    assert_eq!(fs::read_to_string(home.config_path()).unwrap(), OLD_CONFIG);

    let seventh = OLD_CONFIG.replace(
        "isha_mod = 0\n",
        "isha_mod = 0\nhigh_latitude = \"seventh\"\n",
    );
    fs::write(home.config_path(), seventh).unwrap();
    let (from_file, night) = dawn(&[]);
    assert!((from_file - night / 7).abs() <= 2, "{from_file} of {night}");

    let (from_option, _) = dawn(&["--high-latitude", "middle"]);
    // Under the middle of the night rule Paris keeps its real 12 degree dawn, 103 minutes early
    assert!(from_option > angle + 5, "{from_option} after {angle}");
}

#[test]
fn days_without_sunrise_or_sunset_give_real_times_and_say_they_are_estimated() {
    let home = Home::new("polar");
    for date in ["2026-06-21", "2026-12-21"] {
        let (prayers, notice) = run(&home, TROMSO, &["prayers", "-d", date]);
        assert!(!prayers.contains("00:00:00"), "{date}: {prayers}");
        assert!(notice.starts_with("Estimated: "), "{date}: {notice}");
    }
    let (_, notice) = run(&home, PARIS, &["prayers", "-d", "2026-06-21"]);
    assert_eq!(notice, "");
}

#[test]
fn makkah_isha_waits_two_hours_after_maghrib_in_ramadan_only() {
    let home = Home::new("ramadan");
    for (date, wait) in [
        ("2027-02-07", 90),
        ("2027-02-08", 120),
        ("2027-03-08", 120),
        ("2027-03-10", 90),
    ] {
        let (prayers, _) = run(&home, MECCA, &["-m", "MAKKAH", "prayers", "-d", date]);
        assert_eq!(
            minutes(&prayers, "Isha") - minutes(&prayers, "Maghrib"),
            wait,
            "{date}"
        );
    }
}

#[test]
fn methods_lists_what_each_one_adds_to_its_angles() {
    let home = Home::new("methods");
    let (methods, _) = run(&home, PARIS, &["methods"]);
    let line = |key: &str| {
        methods
            .lines()
            .find(|line| line.contains(&format!("({key}) : [")))
            .unwrap_or_else(|| panic!("no {key} in {methods}"))
            .to_string()
    };
    for added in [
        "sunrise -7 min",
        "dhuhr +5 min",
        "asr +4 min",
        "maghrib +7 min",
    ] {
        assert!(line("TURKEY").contains(added), "{}", line("TURKEY"));
    }
    assert!(line("MAKKAH").contains("ramadan isha: 120 min"));
    assert!(line("TEHRAN").contains("maghrib: 4.5°"));
}

// A zoneinfo file for a zone that stays three hours ahead of UTC all year
fn fixed_plus_three() -> Vec<u8> {
    let block = |file: &mut Vec<u8>| {
        file.extend(b"TZif2");
        file.extend([0; 15]);
        // isut, isstd, leap and transition counts, then one time type and four name bytes
        for count in [0u32, 0, 0, 0, 1, 4] {
            file.extend(count.to_be_bytes());
        }
        file.extend(10800i32.to_be_bytes());
        file.extend([0, 0]);
        file.extend(b"+03\0");
    };
    let mut file = Vec::new();
    block(&mut file);
    block(&mut file);
    file.extend(b"\n<+03>-3\n");
    file
}

#[test]
fn the_system_zoneinfo_comes_before_the_built_in_table() {
    let home = Home::new("zoneinfo");
    let dhuhr = || {
        let casablanca = ["33.5731", "-7.5898", "Africa/Casablanca"];
        let (prayers, _) = run(&home, casablanca, &["prayers", "-d", "2026-01-15"]);
        minutes(&prayers, "Dhuhr")
    };

    let built_in = dhuhr();
    fs::create_dir_all(zoneinfo(&home).join("Africa")).unwrap();
    fs::write(
        zoneinfo(&home).join("Africa/Casablanca"),
        fixed_plus_three(),
    )
    .unwrap();
    assert_eq!(dhuhr() - built_in, 120);
}

#[test]
fn a_zone_only_the_system_knows_is_accepted() {
    let home = Home::new("new-zone");
    fs::create_dir_all(zoneinfo(&home).join("Europe")).unwrap();
    fs::write(zoneinfo(&home).join("Europe/Newtown"), fixed_plus_three()).unwrap();
    let dhuhr = |timezone| {
        let place = ["48.8566", "2.3522", timezone];
        let (prayers, _) = run(&home, place, &["prayers", "-d", "2026-01-15"]);
        minutes(&prayers, "Dhuhr")
    };

    let paris = dhuhr("Europe/Paris");
    assert_eq!(dhuhr("Europe/Newtown") - paris, 120);
    fs::write(home.config_path(), "timezone = \"Europe/Newtown\"\n").unwrap();
    assert_eq!(dhuhr("") - paris, 120);
}
