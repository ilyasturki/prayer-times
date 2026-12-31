// Every command and option, with something a user can see change, and every key of the settings file
mod common;

use chrono::NaiveTime;
use common::{
    instants, paris, serve_location, title, utc, Bus, Daemon, Home, Notification, Simulated,
};
use std::net::TcpListener;
use std::process::Command;

const PLACE: [&str; 5] = ["--no-geolocation", "-l", "48.8566", "-L", "2.3522"];
const ZONE: [&str; 2] = ["-t", "Europe/Paris"];
const DATE: [&str; 3] = ["prayers", "-d", "2027-02-10"];
// 14:00 in Paris, between Dhuhr and Asr
const NOW: &str = "13:00:00";

fn output(home: &Home, args: &[&str]) -> String {
    home.run(args).success().to_string()
}

fn times(listed: &str) -> Vec<(String, NaiveTime)> {
    listed
        .lines()
        .map(|line| {
            let (event, time) = line.split_once(" at ").expect(line);
            (event.to_string(), time.parse().expect(line))
        })
        .collect()
}

// The events whose time differs, with the difference in minutes
fn moved(from: &str, to: &str) -> Vec<(String, i64)> {
    times(from)
        .into_iter()
        .zip(times(to))
        .filter(|(from, to)| from.1 != to.1)
        .map(|(from, to)| (from.0, (to.1 - from.1).num_minutes()))
        .collect()
}

fn listed(home: &Home, options: &[&str]) -> String {
    output(home, &[&PLACE[..], &ZONE, options, &DATE].concat())
}

#[test]
fn each_adjustment_moves_its_prayer_alone() {
    let home = Home::new("adjust");
    let base = listed(&home, &[]);
    for (option, event) in [
        ("--fajr-mod", "Fajr"),
        ("--dhuhr-mod", "Dhuhr"),
        ("--asr-mod", "Asr"),
        ("--maghrib-mod", "Maghrib"),
        ("--isha-mod", "Isha"),
    ] {
        for minutes in [7, -7] {
            let adjusted = listed(&home, &[option, &minutes.to_string()]);
            assert_eq!(moved(&base, &adjusted), [(event.to_string(), minutes)]);
        }
    }
}

#[test]
fn the_method_madhab_place_timezone_and_date_change_the_times() {
    let home = Home::new("calculation");
    let base = listed(&home, &[]);
    let changed = |options: &[&str]| -> Vec<String> {
        moved(&base, &listed(&home, options))
            .into_iter()
            .map(|(event, _)| event)
            .collect()
    };
    for method in ["-m", "--method"] {
        assert_eq!(changed(&[method, "FRANCE"]), ["Fajr", "Isha"]);
    }
    for madhab in ["-M", "--madhab"] {
        assert_eq!(changed(&[madhab, "Hanafi"]), ["Asr"]);
    }
    for zone in ["-t", "--timezone"] {
        let args = [&PLACE[..], &[zone, "Africa/Cairo"], &DATE].concat();
        let shifted = moved(&base, &output(&home, &args));
        assert!(shifted.len() == 8 && shifted.iter().all(|(_, minutes)| *minutes == 60));
    }
    let makkah = [
        "--no-geolocation",
        "--latitude",
        "21.4",
        "--longitude",
        "39.8",
    ];
    assert_eq!(
        moved(&base, &output(&home, &[&makkah[..], &ZONE, &DATE].concat())).len(),
        8
    );
    for date in ["-d", "--date"] {
        let later = [&PLACE[..], &ZONE, &["prayers", date, "2027-05-10"]].concat();
        assert_eq!(moved(&base, &output(&home, &later)).len(), 8);
    }
}

#[test]
fn a_date_that_is_not_one_is_refused() {
    let home = Home::new("bad-date");
    for date in ["2027-02-30", "10/02/2027", "today"] {
        let output = home.run(&paris(&["prayers", "-d", date]));
        assert!(output.refused(1).contains("YYYY-MM-DD"), "{date}");
    }
}

// Each key of the file does what its option does, and the option wins over it
#[test]
fn the_settings_file_is_honoured_and_an_option_beats_it() {
    let home = Home::new("file-keys");
    let zone = [&["--no-geolocation"][..], &ZONE].concat();
    let paris = [&PLACE[..], &ZONE].concat();
    // The key, the option that says the same, one that says otherwise, and what is always typed
    type Case<'a> = (&'a str, &'a [&'a str], &'a [&'a str], &'a [&'a str]);
    let cases: &[Case] = &[
        (
            "timezone = \"Asia/Tokyo\"",
            &["-t", "Asia/Tokyo"],
            &["-t", "UTC"],
            &PLACE,
        ),
        (
            "[location]\nlat = 21.4\nlon = 39.8",
            &["-l", "21.4", "-L", "39.8"],
            &["-l", "30", "-L", "31"],
            &zone,
        ),
        (
            "[prayer]\nmethod = \"FRANCE\"",
            &["-m", "FRANCE"],
            &["-m", "MAKKAH"],
            &paris,
        ),
        (
            "[prayer]\nmadhab = \"Hanafi\"",
            &["-M", "Hanafi"],
            &["-M", "Shafi"],
            &paris,
        ),
        (
            "[prayer]\nfajr_mod = 7",
            &["--fajr-mod", "7"],
            &["--fajr-mod", "-3"],
            &paris,
        ),
        (
            "[prayer]\ndhuhr_mod = 7",
            &["--dhuhr-mod", "7"],
            &["--dhuhr-mod", "-3"],
            &paris,
        ),
        (
            "[prayer]\nasr_mod = 7",
            &["--asr-mod", "7"],
            &["--asr-mod", "-3"],
            &paris,
        ),
        (
            "[prayer]\nmaghrib_mod = 7",
            &["--maghrib-mod", "7"],
            &["--maghrib-mod", "-3"],
            &paris,
        ),
        (
            "[prayer]\nisha_mod = 7",
            &["--isha-mod", "7"],
            &["--isha-mod", "-3"],
            &paris,
        ),
    ];
    for &(file, same, other, rest) in cases {
        let run = |config: &str, options: &[&str]| {
            home.write(config);
            output(&home, &[rest, options, &DATE].concat())
        };
        let from_file = run(file, &[]);
        assert_eq!(from_file, run("", same), "{file:?}");
        let overridden = run(file, other);
        assert_eq!(overridden, run("", other), "{file:?} with {other:?}");
        assert_ne!(overridden, from_file, "{file:?}");
    }
}

fn dry_run(bus: &Bus, home: &Home, options: &[&str]) -> Notification {
    let args = paris(&[options, &["dry-run"]].concat());
    common::finish(bus.command(home, &args)).success();
    bus.next_notification()
}

#[test]
fn urgency_and_icon_reach_the_notification_from_the_file_or_an_option() {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new("look");
    let icon = |name: &str| {
        let path = home.config_path().with_file_name(name);
        std::fs::write(&path, "").unwrap();
        path.canonicalize().unwrap().display().to_string()
    };
    let (filed, typed) = (icon("filed.png"), icon("typed.png"));
    home.write(&format!(
        "[notification]\nurgency = \"Low\"\nicon = \"{filed}\""
    ));
    let from_file = dry_run(&bus, &home, &[]);
    assert_eq!(
        (from_file.urgency, from_file.icon),
        (Some(0), filed.clone())
    );
    for (urgency, level) in [("Normal", 1), ("Critical", 2)] {
        let heard = dry_run(&bus, &home, &["--urgency", urgency, "--icon", &typed]);
        assert_eq!((heard.urgency, heard.icon), (Some(level), typed.clone()));
    }
    home.write("");
    assert_eq!(dry_run(&bus, &home, &[]).urgency, Some(2));
    assert_eq!(
        dry_run(&bus, &home, &["--icon", "face-smile"]).icon,
        "face-smile"
    );
}

#[test]
fn the_daemon_takes_urgency_and_icon_too() {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new("daemon-look");
    let start = utc("2027-02-10", "13:00:00.5");
    let args = paris(&["--urgency", "Low", "--icon", "face-smile", "daemon"]);
    let mut run = Simulated::start(&bus, &home, &args, start);
    run.run_until(utc("2027-02-10", "17:00:00"));
    let heard = run.take();
    assert!(!heard.is_empty());
    for (_, heard) in heard {
        assert_eq!(
            (heard.urgency, heard.icon.as_str()),
            (Some(0), "face-smile")
        );
    }
}

#[test]
fn notify_before_and_interval_come_from_the_file_or_an_option() {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new("daemon-keys");
    let asr = instants(&home, &PLACE, "2027-02-10".parse().unwrap())[3].1;
    let start = asr - chrono::Duration::seconds(299);
    let run = |config: &str, options: &[&str]| {
        home.write(config);
        let mut run = Simulated::start(&bus, &home, &paris(options), start);
        (run.slept, run.summaries().len())
    };
    let on = "[notification]\nnotify_before = true\ninterval = 45";
    assert_eq!(run("", &["daemon"]), (20, 0));
    assert_eq!(run(on, &["daemon"]), (45, 1));
    assert_eq!(run(on, &[]), (45, 1));
    for interval in ["-i", "--interval"] {
        assert_eq!(run(on, &["daemon", interval, "7"]), (7, 1));
    }
    assert_eq!(run(on, &["--notify-before", "false", "daemon"]), (45, 0));
    assert_eq!(run("", &["--notify-before", "true", "daemon"]), (20, 1));
}

fn at_now(home: &Home, args: &[&str]) -> Command {
    let mut command = home.command(&paris(args));
    command.env("PRAYER_TIMES_TEST_CLOCK", format!("2027-02-10T{NOW}Z"));
    command
}

#[test]
fn previous_current_next_and_prayers_answer_for_the_moment() {
    let home = Home::new("moment");
    let now = |args: &[&str]| common::finish(at_now(&home, args)).success().to_string();
    let today = output(&home, &paris(&DATE));
    assert_eq!(now(&["prayers"]), today);
    let line = |index: usize| format!("{}\n", today.lines().nth(index).unwrap());
    assert_eq!(now(&["previous"]), line(1));
    assert_eq!(now(&["current"]), line(2));

    let asr = times(&today)[3].1;
    // The listed time is in Paris, one hour ahead of the clock
    let left = asr - NaiveTime::from_hms_opt(14, 0, 0).unwrap();
    let at = asr + chrono::Duration::seconds(30);
    assert_eq!(
        now(&["next"]),
        format!(
            "Asr in {:02}H{:02} (at {})\n",
            left.num_hours(),
            left.num_minutes() % 60,
            at.format("%H:%M")
        )
    );
}

#[test]
fn dry_run_notifies_the_next_prayer() {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new("dry-run-now");
    let mut command = at_now(&home, &["dry-run"]);
    command.env("DBUS_SESSION_BUS_ADDRESS", &bus.address);
    common::finish(command).success();
    assert_eq!(bus.next_notification().summary, title("Asr"));
}

#[test]
fn config_madhab_help_and_version_print_what_they_say() {
    let home = Home::new("print");
    assert_eq!(
        output(&home, &["config"]),
        format!("Config file: {}\n", home.config_path().display())
    );
    assert_eq!(output(&home, &["madhab"]), "Shafi\nHanafi\n");
    for version in ["-V", "--version"] {
        assert_eq!(
            output(&home, &[version]),
            format!("prayer-times {}\n", env!("CARGO_PKG_VERSION"))
        );
    }
    for help in [&["-h"][..], &["--help"], &["help"]] {
        let help = output(&home, help);
        for word in ["daemon", "dry-run", "generate-shell", "--notify-before"] {
            assert!(help.contains(word), "no {word} in {help}");
        }
    }
    assert!(output(&home, &["help", "daemon"]).contains("--interval"));
}

#[test]
fn completions_are_generated_for_three_shells() {
    let home = Home::new("completions");
    let said = output(&home, &["generate-shell"]);
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/target/completions");
    for (shell, file) in [
        ("bash", "prayer-times.bash"),
        ("zsh", "_prayer-times"),
        ("fish", "prayer-times.fish"),
    ] {
        let line = format!("Shell completion for {shell} written to {dir}");
        assert!(said.contains(&line), "{said}");
        let script = std::fs::read_to_string(format!("{dir}/{file}")).unwrap();
        for word in ["generate-shell", "notify-before", "interval", "date"] {
            assert!(script.contains(word), "no {word} in {file}");
        }
    }
}

#[test]
fn without_a_network_every_command_answers_when_the_location_is_set() {
    let home = Home::new("offline-placed");
    for command in [
        &["previous"][..],
        &["current"],
        &["next"],
        &["prayers"],
        &["config"],
        &["methods"],
        &["madhab"],
        &["generate-shell"],
    ] {
        let output = home.run(&paris(command));
        assert_ne!(output.success(), "", "{command:?}{}", output.stderr);
    }
    let mut daemon = Daemon::start(home.command(&paris(&["daemon"])));
    daemon.wait_for("Starting Prayer Times");
    assert!(daemon.is_running(), "{:#?}", daemon.log);
    if let Some(bus) = Bus::start() {
        dry_run(&bus, &home, &[]);
    }
}

#[test]
fn without_a_location_the_commands_that_compute_nothing_still_answer() {
    let home = Home::new("offline-unplaced");
    for command in ["config", "methods", "madhab", "generate-shell"] {
        assert_ne!(output(&home, &[command]), "");
    }
}

#[test]
fn no_geolocation_keeps_the_program_from_asking_for_the_location() {
    let home = Home::new("ask");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let proxy = format!("http://{}", listener.local_addr().unwrap());
    serve_location(listener, "48.8566".to_string(), "2.3522".to_string());
    let run = |args: &[&str]| {
        let mut command = home.command(&[args, &ZONE, &DATE].concat());
        command.env("http_proxy", &proxy);
        common::finish(command)
    };
    assert_eq!(run(&[]).success(), listed(&home, &[]));
    assert!(run(&["--no-geolocation"]).refused(1).contains("--latitude"));
}

#[test]
fn the_high_latitude_rule_comes_from_the_file_or_an_option() {
    let home = Home::new("high-latitude");
    let june = |config: &str, options: &[&str]| {
        home.write(config);
        let date = ["prayers", "-d", "2027-06-21"];
        output(&home, &[&PLACE[..], &ZONE, options, &date].concat())
    };
    let default = june("", &[]);
    let filed = june("[prayer]\nhigh_latitude = \"seventh\"", &[]);
    assert_eq!(filed, june("", &["--high-latitude", "seventh"]));
    let events: Vec<String> = moved(&default, &filed)
        .into_iter()
        .map(|(event, _)| event)
        .collect();
    assert_eq!(events, ["Fajr", "Isha"]);
    let overridden = june(
        "[prayer]\nhigh_latitude = \"seventh\"",
        &["--high-latitude", "middle"],
    );
    assert_eq!(overridden, june("", &["--high-latitude", "middle"]));
    assert_ne!(overridden, filed);
}
