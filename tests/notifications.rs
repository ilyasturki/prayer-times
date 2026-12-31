mod common;

use chrono::Duration;
use common::{longitude_putting, paris, serve_location, Bus, Daemon, Home};
use std::net::TcpListener;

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
    for event in ["Sunrise", "Midnight"] {
        let lon = longitude_putting(&home, event, Duration::seconds(4));
        let args = [&equator(&lon)[..], &["daemon", "-i", "1"]].concat();
        let _daemon = Daemon::start(bus.command(&home, &args));
        assert_eq!(bus.next_notification().summary, event, "for {event}");
    }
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
