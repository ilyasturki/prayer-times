mod common;

use chrono::{Duration, Timelike, Utc};
use common::{longitude_putting, paris, time_of, Bus, Home, PARIS};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

const METHODS: [&str; 22] = [
    "MWL",
    "ISNA",
    "EGYPT",
    "MAKKAH",
    "KARACHI",
    "TEHRAN",
    "JAFARI",
    "GULF",
    "KUWAIT",
    "QATAR",
    "SINGAPORE",
    "FRANCE",
    "TURKEY",
    "RUSSIA",
    "DUBAI",
    "JAKIM",
    "TUNISIA",
    "ALGERIA",
    "KEMENAG",
    "MOROCCO",
    "PORTUGAL",
    "JORDAN",
];

fn rounded(prayers: &str, event: &str) -> String {
    let time = time_of(prayers, event);
    let (time, _) = time.overflowing_add_signed(Duration::seconds(30));
    format!("{:02}:{:02}", time.hour(), time.minute())
}

#[test]
fn next_adds_the_time_of_the_prayer_in_the_configured_timezone() {
    let home = Home::new("next-time");
    for event in [
        "Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha", "Midnight",
    ] {
        let lon = longitude_putting(&home, event, Duration::minutes(5));
        // Kathmandu is 5h45 ahead of UTC, so the same instant reads differently there
        for zone in ["UTC", "Asia/Kathmandu"] {
            let place = ["--no-geolocation", "-l", "0", "-L", &lon, "-t", zone];
            let next = home.run(&[&place[..], &["next"]].concat());
            let line = next.success().strip_suffix('\n').unwrap();
            let (countdown, at) = line.split_once(" (at ").expect(line);
            assert!(
                countdown == format!("{event} in 00H04")
                    || countdown == format!("{event} in 00H05"),
                "{line}"
            );
            let offset = if zone == "UTC" { 0 } else { 345 };
            let local = Utc::now().naive_utc() + Duration::minutes(offset + 5);
            // Near the date line the prayer belongs to the day before or after its clock date
            let listed: Vec<String> = [-1, 0, 1]
                .map(|days| {
                    let date = (local.date() + Duration::days(days)).to_string();
                    let prayers = home.run(&[&place[..], &["prayers", "-d", &date]].concat());
                    format!("{})", rounded(prayers.success(), event))
                })
                .into();
            assert!(
                listed.iter().any(|time| time == at),
                "{line} not in {listed:?}"
            );
        }
    }
}

#[test]
fn only_next_shows_the_time_in_parentheses() {
    let home = Home::new("next-only");
    for command in ["previous", "current"] {
        let output = home.run(&paris(&[command]));
        assert!(!output.success().contains('('), "{}", output.stdout);
    }
}

#[test]
fn negative_coordinates_are_accepted() {
    let home = Home::new("negative");
    for (latitude, longitude) in [("--latitude", "--longitude"), ("-l", "-L")] {
        let output = home.run(&[
            "--no-geolocation",
            latitude,
            "-33.9",
            longitude,
            "-74.0",
            "-t",
            "Australia/Sydney",
            "next",
        ]);
        assert!(output.success().contains(" (at "));
    }
}

#[test]
fn names_are_accepted_in_any_case_on_the_command_line() {
    let home = Home::new("case-options");
    let prayers = |args: &[&str]| {
        let args = [&PARIS[..], args, &["prayers", "-d", "2026-03-01"]].concat();
        home.run(&args).success().to_string()
    };
    assert_eq!(
        prayers(&["-m", "turkey", "-M", "hAnAfI", "--urgency", "low"]),
        prayers(&["-m", "TURKEY", "-M", "Hanafi", "--urgency", "Low"]),
    );
}

#[test]
fn names_are_accepted_in_any_case_in_the_settings_file() {
    let home = Home::new("case-file");
    let prayers = |config: &str| {
        home.write(config);
        let output = home.run(&paris(&["prayers", "-d", "2026-03-01"]));
        output.success().to_string()
    };
    assert_eq!(
        prayers("[prayer]\nmethod = \"turkey\"\nmadhab = \"HANAFI\"\n[notification]\nurgency = \"normal\""),
        prayers("[prayer]\nmethod = \"TURKEY\"\nmadhab = \"Hanafi\"\n[notification]\nurgency = \"Normal\""),
    );
}

const COMPUTING: [&[&str]; 6] = [
    &["previous"],
    &["current"],
    &["next"],
    &["prayers"],
    &["dry-run"],
    &["daemon"],
];

#[test]
fn a_wrong_settings_file_stops_every_command_that_computes_times() {
    let home = Home::new("wrong-file");
    let cases: &[(&str, &str, &[&str])] = &[
        ("[prayer]\nmethod = \"TURKEY", "line 2", &[]),
        (
            "[prayer]\nmethod = \"Turky\"",
            "line 2",
            &["Turky", "MWL", "TURKEY"],
        ),
        (
            "[prayer]\nmadhab = \"Maliki\"",
            "line 2",
            &["Maliki", "Shafi", "Hanafi"],
        ),
        (
            "[notification]\nurgency = \"High\"",
            "line 2",
            &["High", "Low", "Critical"],
        ),
        (
            "[prayer]\nmetod = \"TURKEY\"",
            "line 2",
            &["metod", "method", "madhab"],
        ),
        (
            "metod = \"TURKEY\"",
            "line 1",
            &["metod", "timezone", "prayer"],
        ),
        (
            "[notifications]\nurgency = \"Low\"",
            "line 1",
            &["notifications", "notification"],
        ),
        (
            "[location]\nlat = 1\nlon = 2\ncity = \"x\"",
            "line 4",
            &["city", "lat", "lon"],
        ),
        (
            "timezone = \"Europe/Pari\"",
            "line 1",
            &["Europe/Pari", "Europe/Paris"],
        ),
        ("timezone = \"CET+1\"", "line 1", &["CET+1", "Europe/Paris"]),
        ("\n[location]\nlat = 40", "line 2", &["lon", "-180", "180"]),
        ("[location]\nlon = 40", "line 1", &["lat", "-90", "90"]),
        (
            "[location]\nlat = 91\nlon = 0",
            "line 2",
            &["91", "-90", "90"],
        ),
        (
            "[location]\nlat = 0\nlon = -181",
            "line 3",
            &["-181", "-180", "180"],
        ),
        ("[location]\nlat = nan\nlon = 0", "line 2", &["-90", "90"]),
        ("[prayer]\nfajr_mod = 200", "line 2", &["-128", "127"]),
        ("[prayer]\nisha_mod = \"5\"", "line 2", &["-128", "127"]),
        ("[notification]\ninterval = 0", "line 2", &["1 or more"]),
        (
            "[notification]\nnotify_before = \"yes\"",
            "line 2",
            &["true or false"],
        ),
    ];
    for &(config, line, words) in cases {
        home.write(config);
        for command in COMPUTING {
            let output = home.run(&paris(command));
            let message = output.refused(1);
            let path = home.config_path();
            for word in words.iter().chain([&line, &path.to_str().unwrap()]) {
                assert!(
                    message.contains(word),
                    "{config:?}: no {word:?} in {message}"
                );
            }
        }
        assert_eq!(std::fs::read_to_string(home.config_path()).unwrap(), config);
    }
}

#[test]
fn an_option_does_not_hide_a_broken_file_and_fixing_it_works_again() {
    let home = Home::new("fixed-file");
    home.write("[prayer]\nmethod = \"Turky\"");
    home.run(&paris(&["-m", "MWL", "next"])).refused(1);
    home.write("[prayer]\nmethod = \"Turkey\"");
    home.run(&paris(&["next"])).success();
}

#[test]
fn the_commands_that_help_to_fix_a_broken_file_still_answer() {
    let home = Home::new("help-fix");
    home.write("[prayer\n");
    for command in ["config", "methods", "madhab", "generate-shell"] {
        assert_ne!(home.run(&[command]).success(), "");
    }
}

#[test]
fn a_wrong_option_is_refused_with_the_accepted_values() {
    let home = Home::new("wrong-option");
    home.write("[location]\nlat = 48.8\nlon = 2.3");
    let cases: &[(&[&str], &[&str])] = &[
        (&["--latitude", "40"], &["--longitude"]),
        (&["-L", "40"], &["--latitude"]),
        (&["-l", "91", "-L", "0"], &["--latitude", "-90", "90"]),
        (&["-l", "0", "-L", "-181"], &["--longitude", "-180", "180"]),
        (&["-t", "Europe/Pari"], &["--timezone", "Europe/Paris"]),
        (&["-t", "CET+1"], &["--timezone", "Europe/Paris"]),
        (&["-m", "Turky"], &["--method", "MWL", "TURKEY"]),
        (&["-M", "Maliki"], &["--madhab", "Shafi", "Hanafi"]),
        (&["--urgency", "High"], &["--urgency", "Low", "Critical"]),
        (&["--fajr-mod", "200"], &["--fajr-mod", "127"]),
    ];
    for &(options, words) in cases {
        let output = home.run(&[options, &["next"]].concat());
        let message = output.refused(2);
        for word in words {
            assert!(
                message.contains(word),
                "{options:?}: no {word:?} in {message}"
            );
        }
    }
    let output = home.run(&paris(&["daemon", "--interval", "0"]));
    assert!(output.refused(2).contains("--interval"));
}

#[test]
fn an_argument_that_is_not_text_is_refused_like_any_other() {
    let home = Home::new("not-utf8");
    let mut command = home.command(&["-t"]);
    command.arg(OsStr::from_bytes(b"\xff")).arg("next");
    common::finish(command).refused(2);
}

#[test]
fn settings_written_by_earlier_releases_still_load() {
    let home = Home::new("old-files");
    for release in 0..=5 {
        let fixture = format!(
            "{}/tests/fixtures/config-v0.4.{release}.toml",
            env!("CARGO_MANIFEST_DIR")
        );
        let config = std::fs::read_to_string(fixture).unwrap();
        assert!(
            config.contains("[notification]"),
            "v0.4.{release}: {config}"
        );
        home.write(&config);
        for command in ["previous", "current", "next", "prayers"] {
            home.run(&paris(&[command])).success();
        }
        if let Some(bus) = Bus::start() {
            common::finish(bus.command(&home, &paris(&["dry-run"]))).success();
            let icon = bus.next_notification().icon;
            assert!(
                icon == "prayer-times" || std::path::Path::new(&icon).is_file(),
                "v0.4.{release}: {icon}"
            );
        }
        assert_eq!(std::fs::read_to_string(home.config_path()).unwrap(), config);
    }
}

#[test]
fn a_first_run_writes_a_settings_file_that_loads() {
    let home = Home::new("first-run");
    home.run(&paris(&["next"])).success();
    let written = std::fs::read_to_string(home.config_path()).unwrap();
    assert!(written.contains("method = \"MWL\""), "{written}");
    home.run(&paris(&["next"])).success();
}

#[test]
fn no_geolocation_in_the_file_works_like_the_option() {
    let home = Home::new("no-geolocation");
    home.write("no_geolocation = true");
    for command in [&["next"][..], &["daemon"]] {
        let output = home.run(command);
        let message = output.refused(1);
        assert!(message.contains("no_geolocation"), "{message}");
        assert!(!message.contains("auto-detection"), "{message}");
    }
}

#[test]
fn without_a_network_the_other_commands_stop_at_once() {
    let home = Home::new("offline");
    for command in ["previous", "current", "next", "prayers", "dry-run"] {
        let output = home.run(&[command]);
        assert!(output.refused(1).contains("--latitude"));
    }
    let output = home.run(&["--no-geolocation", "daemon"]);
    assert!(output.refused(1).contains("--latitude"));
}

#[test]
fn methods_prints_the_name_to_type_for_each_method() {
    let home = Home::new("methods");
    let listed = home.run(&["methods"]).success().to_string();
    let lines: Vec<&str> = listed.lines().collect();
    assert_eq!(lines.len(), METHODS.len());
    for (line, key) in lines.iter().zip(METHODS) {
        let (name, _) = line.split_once(" : [ ").expect(line);
        assert!(name.ends_with(&format!(" ({key})")), "{line}");
        assert_eq!(name.matches(key).count(), 1, "{line}");
        for typed in [key.to_string(), key.to_lowercase()] {
            home.run(&paris(&["-m", &typed, "next"])).success();
            home.write(&format!("[prayer]\nmethod = \"{typed}\""));
            home.run(&paris(&["next"])).success();
        }
    }
    assert_eq!(
        lines[0],
        "Muslim World League (MWL) : [ fajr: 18°, isha: 17° ]"
    );
}

#[test]
fn neither_service_unit_restarts_on_a_wrong_setting() {
    let read = |file: &str| {
        std::fs::read_to_string(format!("{}/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    };
    let unit = read("contrib/prayer-times.service");
    assert!(unit.contains("\nRestart=on-failure\n"));
    assert!(unit.contains("\nRestartPreventExitStatus=1 2\n"));
    // The published crate, marked by this file, leaves the flake out
    if std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml.orig")).exists() {
        return;
    }
    let module = read("flake.nix");
    assert!(module.contains("Restart = \"on-failure\";"));
    assert!(module.contains("RestartPreventExitStatus = \"1 2\";"));
}

#[test]
fn a_value_of_the_wrong_kind_is_explained_in_plain_words() {
    let home = Home::new("plain-words");
    let cases: &[(&str, &str, &[&str])] = &[
        (
            "[location]\nlat = \"48,8\"\nlon = 2",
            "line 2",
            &["number", "48.8566"],
        ),
        (
            "[location]\nlat = 2\nlon = true",
            "line 3",
            &["number", "2.3522"],
        ),
        (
            "location = \"Paris\"",
            "line 1",
            &["[location]", "lat = 48.8566", "lon = 2.3522"],
        ),
        ("prayer = 3", "line 1", &["[prayer]", "method = \"MWL\""]),
        (
            "notification = 3",
            "line 1",
            &["[notification]", "interval = 20"],
        ),
        (
            "[notification]\nnotify_before = \"yes\"",
            "line 2",
            &["true or false"],
        ),
        ("no_geolocation = 1", "line 1", &["true or false"]),
        (
            "[notification]\ninterval = -1",
            "line 2",
            &["seconds, 1 or more"],
        ),
        (
            "[prayer]\nfajr_mod = 300",
            "line 2",
            &["minutes from -128 to 127"],
        ),
        ("[prayer]\nmethod = 3", "line 2", &["MWL", "TURKEY"]),
        ("[prayer]\nmadhab = 1", "line 2", &["Shafi", "Hanafi"]),
        (
            "[prayer]\nhigh_latitude = 1",
            "line 2",
            &["angle", "seventh"],
        ),
        (
            "[notification]\nurgency = true",
            "line 2",
            &["Low", "Critical"],
        ),
        ("timezone = 1", "line 1", &["Europe/Paris"]),
        ("[notification]\nicon = 3", "line 2", &["file path"]),
    ];
    const INTERNAL: [&str; 9] = [
        "f64",
        "u64",
        "i8",
        "struct",
        "Config",
        "WrittenLocation",
        "boolean",
        "a string",
        "path string",
    ];
    for &(config, line, words) in cases {
        home.write(config);
        let output = home.run(&paris(&["next"]));
        let message = output.refused(1);
        let path = home.config_path();
        for word in words.iter().chain([&line, &path.to_str().unwrap()]) {
            assert!(
                message.contains(word),
                "{config:?}: no {word:?} in {message}"
            );
        }
        // The temp path is the only part allowed to hold anything
        let said = message.replace(path.to_str().unwrap(), "");
        for word in INTERNAL {
            assert!(!said.contains(word), "{config:?}: {word:?} in {said}");
        }
    }
}

#[test]
fn a_coordinate_may_start_with_a_dot_after_the_minus() {
    let home = Home::new("minus-dot");
    let prayers = |value: &str| {
        let place = ["--no-geolocation", "-l", value, "-L", value, "-t", "UTC"];
        let output = home.run(&[&place[..], &["prayers", "-d", "2026-03-01"]].concat());
        output.success().to_string()
    };
    assert_eq!(prayers("-.5"), prayers("-0.5"));
}
