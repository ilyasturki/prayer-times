mod common;

use chrono::{Duration, Timelike, Utc};
use common::{longitude_putting, paris, serve_location, utc, Bus, Daemon, Home, Simulated};
use std::net::TcpListener;
use std::process::{Command, Stdio};

fn equator(lon: &str) -> [&str; 7] {
    ["--no-geolocation", "-l", "0", "-L", lon, "-t", "UTC"]
}

const TITLES: [(&str, &str); 7] = [
    ("Fajr", "Adhan Fajr"),
    ("Sunrise", "Sunrise"),
    ("Dhuhr", "Adhan Dhuhr"),
    ("Asr", "Adhan Asr"),
    ("Maghrib", "Adhan Maghrib"),
    ("Isha", "Adhan Isha"),
    ("Midnight", "Midnight"),
];

#[test]
fn only_prayers_are_announced_as_adhan() {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new("titles");
    for (event, title) in TITLES {
        let lon = longitude_putting(&home, event, Duration::minutes(5));
        let dry_run = [&equator(&lon)[..], &["dry-run"]].concat();
        common::finish(bus.command(&home, &dry_run)).success();
        assert_eq!(bus.next_notification().summary, title);

        let warned = [&equator(&lon)[..], &["--notify-before", "true", "daemon"]].concat();
        let _daemon = Daemon::start(bus.command(&home, &warned));
        let summary = bus.next_notification().summary;
        assert!(
            summary == format!("{title} in 4 minutes")
                || summary == format!("{title} in 5 minutes"),
            "{summary}"
        );
    }
}

#[test]
fn sunrise_and_midnight_are_still_notified_when_they_come() {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new("on-time");
    // Prayers fall on whole minutes, so both daemons start a few seconds before one
    let wait = (60 + 52 - Utc::now().second()) % 60;
    std::thread::sleep(std::time::Duration::from_secs(wait.into()));
    let longitudes =
        ["Sunrise", "Midnight"].map(|event| longitude_putting(&home, event, Duration::seconds(8)));
    let _daemons = longitudes.each_ref().map(|lon| {
        let args = [&equator(lon)[..], &["daemon", "-i", "1"]].concat();
        Daemon::start(bus.command(&home, &args))
    });
    let mut summaries = [(); 2].map(|_| bus.next_notification().summary);
    summaries.sort();
    assert_eq!(summaries, ["Midnight", "Sunrise"]);
}

#[test]
fn a_daemon_stopped_by_a_wrong_setting_says_so_once() {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new("stopped");
    home.write("[prayer]\nmethod = \"Turky\"");
    common::finish(bus.command(&home, &paris(&["daemon"]))).refused(1);
    let notification = bus.next_notification();
    let path = home.config_path();
    for word in [path.to_str().unwrap(), "line 2", "Turky", "TURKEY"] {
        assert!(notification.body.contains(word), "{notification:?}");
    }
    bus.assert_silent();

    home.write("");
    common::finish(bus.command(&home, &["-m", "Turky"])).refused(2);
    assert!(bus.next_notification().body.contains("--method"));
    let repeated = ["-m", "MWL", "-m", "ISNA", "daemon"];
    common::finish(bus.command(&home, &repeated)).refused(2);
    assert!(bus.next_notification().body.contains("--method"));
    common::finish(bus.command(&home, &["--no-geolocation"])).refused(1);
    assert!(bus.next_notification().body.contains("lat"));
    bus.assert_silent();
}

#[test]
fn other_commands_never_notify_about_a_wrong_setting() {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new("quiet");
    home.write("[prayer]\nmethod = \"Turky\"");
    common::finish(bus.command(&home, &paris(&["next"]))).refused(1);
    common::finish(bus.command(&home, &["-m", "Turky", "next"])).refused(2);
    bus.assert_silent();
}

#[test]
fn a_mistake_typed_in_a_terminal_raises_no_notification() {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new("terminal");
    home.write("[prayer]\nmethod = \"Turky\"");
    for typed in ["-l 40", "--date 2026-03-01", ""] {
        let configured = bus.command(&home, &[]);
        // `script` gives the program a terminal, as when someone types the command
        let mut script = Command::new("script");
        let line = format!("'{}' {typed}", env!("CARGO_BIN_EXE_prayer-times"));
        script
            .args(["-qec", &line, "/dev/null"])
            .env_clear()
            .envs(
                configured
                    .get_envs()
                    .filter_map(|(key, value)| Some((key, value?))),
            )
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if Command::new("script").arg("-V").output().is_err() {
            common::skipped("script");
            return;
        }
        let output = common::finish(script);
        assert!(!output.status.success(), "{typed}: {}", output.stdout);
    }
    bus.assert_silent();
}

#[test]
fn the_daemon_waits_for_the_network_and_then_notifies() {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new("retry");
    let lon = longitude_putting(&home, "Dhuhr", Duration::minutes(5));
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut command = bus.command(&home, &["-t", "UTC", "--notify-before", "true", "daemon"]);
    command.env("http_proxy", format!("http://127.0.0.1:{port}"));
    let mut daemon = Daemon::start(command);
    daemon.wait_for("Location auto-detection failed");
    let warning = daemon.log.last().unwrap();
    let path = home.config_path();
    for word in ["[location]", path.to_str().unwrap()] {
        assert!(warning.contains(word), "{warning}");
    }
    // Several retries fail in this window
    std::thread::sleep(std::time::Duration::from_secs(5));
    assert!(daemon.is_running());

    serve_location(
        TcpListener::bind(("127.0.0.1", port)).unwrap(),
        "0".to_string(),
        lon,
    );
    let summary = bus.next_notification().summary;
    assert!(summary.starts_with("Adhan Dhuhr in "), "{summary}");
    daemon.wait_for("Location auto-detected");
    let failures = daemon
        .log
        .iter()
        .filter(|line| line.contains("failed"))
        .count();
    assert_eq!(failures, 1, "{:#?}", daemon.log);
}

#[test]
fn a_mistyped_command_or_option_notifies_nothing() {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new("mistyped");
    for typed in [
        "nxt",
        "--bogus",
        "-i 5",
        "--metho MWL",
        "-m Turky nxt",
        "--icon daemon nxt",
        "help nxt",
    ] {
        let args: Vec<&str> = typed.split(' ').collect();
        let output = common::finish(bus.command(&home, &args));
        assert!(!output.refused(2).is_empty(), "{typed}");
    }
    bus.assert_silent();
}

#[test]
fn a_daemon_refused_over_its_own_options_says_so() {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new("daemon-option");
    for typed in ["daemon --bogus", "--bogus daemon", "-i 0 daemon"] {
        let args: Vec<&str> = typed.split(' ').collect();
        common::finish(bus.command(&home, &args)).refused(2);
        assert_eq!(bus.next_notification().summary, "Prayer times stopped");
    }
    bus.assert_silent();
}

#[test]
fn tromso_summer_nights_announce_isha_midnight_fajr_once_each() {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new("tromso");
    let daemon = [
        "--no-geolocation",
        "-l",
        "69.65",
        "-L",
        "18.96",
        "-t",
        "Europe/Oslo",
        "daemon",
    ];
    for (date, start, end) in [
        ("2026-05-14", "22:00:00", "23:20:00"),
        ("2026-07-25", "18:00:00", "22:55:00"),
    ] {
        let mut daemon = Simulated::start(&bus, &home, &daemon, utc(date, start));
        daemon.run_until(utc(date, end));
        assert_eq!(
            daemon.summaries(),
            ["Adhan Isha", "Midnight", "Adhan Fajr"],
            "{date}"
        );
    }
}
