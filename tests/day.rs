mod common;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use common::{instants, title, Bus, Home, Notification, Simulated};

const PARIS: &str = "2.3522";
// Far enough west in the Paris zone for Midnight to fall between 02:00 and 03:00 on the nights
// the clocks change
const WEST: &str = "-16";

fn place(lon: &str) -> [&str; 7] {
    [
        "--no-geolocation",
        "-l",
        "48.8566",
        "-L",
        lon,
        "-m",
        "FRANCE",
    ]
}

fn daemon<'a>(lon: &'a str, options: &[&'a str]) -> Vec<&'a str> {
    [&place(lon)[..], &["-t", "Europe/Paris"], options].concat()
}

struct Due {
    summary: String,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    urgency: u8,
}

// Every notification of the days from `first`, in the order they should come
fn expected(home: &Home, lon: &str, first: &str, days: i64, warned: bool) -> Vec<Due> {
    let first: NaiveDate = first.parse().unwrap();
    let tick = Duration::seconds(21);
    let mut due = Vec::new();
    for day in 0..days {
        for (event, at) in instants(home, &place(lon), first + Duration::days(day)) {
            if warned {
                // The first check with less than 11 minutes left
                due.push(Due {
                    summary: format!("{} in 10 minutes", title(event)),
                    from: at - Duration::minutes(11),
                    to: at - Duration::minutes(11) + tick,
                    urgency: 0,
                });
            }
            due.push(Due {
                summary: title(event),
                from: at,
                to: at + tick,
                urgency: 2,
            });
        }
    }
    due
}

#[track_caller]
fn assert_heard(heard: Vec<(DateTime<Utc>, Notification)>, due: &[Due]) {
    let summaries: Vec<&str> = heard.iter().map(|(_, n)| n.summary.as_str()).collect();
    let wanted: Vec<&str> = due.iter().map(|due| due.summary.as_str()).collect();
    assert_eq!(summaries, wanted);
    for ((at, heard), due) in heard.iter().zip(due) {
        assert!(
            (due.from..=due.to).contains(at),
            "{} at {at}, expected from {} to {}",
            due.summary,
            due.from,
            due.to
        );
        assert_eq!(heard.body, "", "{}", heard.summary);
        assert_eq!(heard.urgency, Some(due.urgency), "{}", heard.summary);
    }
}

fn before_fajr(home: &Home, lon: &str, date: &str) -> DateTime<Utc> {
    let (_, fajr) = instants(home, &place(lon), date.parse().unwrap())[0];
    fajr - Duration::minutes(30) + Duration::milliseconds(500)
}

// Runs the daemon over `days` days, from half an hour before the first Fajr
fn live(name: &str, lon: &str, first: &str, days: i64) {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new(name);
    for warned in [false, true] {
        let notify_before = if warned { "true" } else { "false" };
        let args = daemon(lon, &["--notify-before", notify_before, "daemon"]);
        let start = before_fajr(&home, lon, first);
        let mut run = Simulated::start(&bus, &home, &args, start);
        run.run_until(start + Duration::days(days));
        assert_heard(run.take(), &expected(&home, lon, first, days, warned));
    }
}

#[test]
fn a_whole_day_brings_each_notification_once() {
    live("day", PARIS, "2027-02-10", 1);
}

#[test]
fn a_short_summer_night_brings_each_notification_once() {
    live("summer", PARIS, "2027-06-21", 1);
}

#[test]
fn the_night_the_clocks_go_forward_brings_each_notification_once() {
    live("forward", PARIS, "2027-03-27", 2);
    live("forward-skipped-hour", WEST, "2027-03-27", 2);
}

#[test]
fn the_night_the_clocks_go_back_brings_each_notification_once() {
    live("back", PARIS, "2027-10-30", 2);
    live("back-repeated-hour", WEST, "2027-10-30", 2);
}

#[test]
fn the_command_alone_is_the_daemon() {
    let Some(bus) = Bus::start() else { return };
    let home = Home::new("bare");
    let start = before_fajr(&home, PARIS, "2027-02-10");
    let mut run = Simulated::start(&bus, &home, &daemon(PARIS, &[]), start);
    run.run_until(start + Duration::days(1));
    assert_heard(run.take(), &expected(&home, PARIS, "2027-02-10", 1, false));
}

struct Winter {
    home: Home,
}

impl Winter {
    fn new(name: &str) -> Self {
        Self {
            home: Home::new(name),
        }
    }

    // `minutes` after the given prayer of 10 February 2027, or of a later day
    fn after(&self, event: &str, day: i64, minutes: i64) -> DateTime<Utc> {
        let date = NaiveDate::from_ymd_opt(2027, 2, 10).unwrap() + Duration::days(day);
        let (_, at) = instants(&self.home, &place(PARIS), date)
            .into_iter()
            .find(|(name, _)| *name == event)
            .unwrap();
        at + Duration::minutes(minutes) + Duration::milliseconds(500)
    }

    fn start<'a>(&self, bus: &'a Bus, options: &[&str], at: DateTime<Utc>) -> Simulated<'a> {
        let args = daemon(PARIS, &[options, &["daemon"]].concat());
        Simulated::start(bus, &self.home, &args, at)
    }
}

#[test]
fn started_five_minutes_early_it_warns_then_notifies() {
    let Some(bus) = Bus::start() else { return };
    let winter = Winter::new("five-before");
    let start = winter.after("Dhuhr", 0, -5) - Duration::seconds(1);
    let mut run = winter.start(&bus, &["--notify-before", "true"], start);
    run.run_until(winter.after("Dhuhr", 0, 2));
    assert_eq!(run.summaries(), ["Adhan Dhuhr in 5 minutes", "Adhan Dhuhr"]);
}

#[test]
fn the_warning_counts_one_minute_and_is_dropped_under_one() {
    let Some(bus) = Bus::start() else { return };
    let winter = Winter::new("last-minute");
    for (seconds, warning) in [(90, Some("Adhan Dhuhr in 1 minute")), (30, None)] {
        let start = winter.after("Dhuhr", 0, 0) - Duration::seconds(seconds);
        let mut run = winter.start(&bus, &["--notify-before", "true"], start);
        run.run_until(winter.after("Dhuhr", 0, 2));
        let wanted: Vec<&str> = warning.into_iter().chain(["Adhan Dhuhr"]).collect();
        assert_eq!(run.summaries(), wanted);
    }
}

// The daemon runs from `before`, the computer is suspended and wakes at `wake`
fn on_resume(
    winter: &Winter,
    bus: &Bus,
    before: DateTime<Utc>,
    wake: DateTime<Utc>,
) -> Vec<String> {
    let mut run = winter.start(bus, &[], before);
    run.run_until(before + Duration::minutes(2));
    run.take();
    run.wake_at(wake);
    run.run_until(wake + Duration::minutes(2));
    run.summaries()
}

#[test]
fn a_resume_announces_only_the_prayer_still_running() {
    let Some(bus) = Bus::start() else { return };
    let winter = Winter::new("suspend");
    type At = (&'static str, i64, i64);
    let cases: &[(At, At, &[&str])] = &[
        // Within the period of the prayer it was waiting for
        (("Dhuhr", 0, -30), ("Dhuhr", 0, 30), &["Adhan Dhuhr"]),
        // Past that one, in the next one's period
        (("Dhuhr", 0, -30), ("Asr", 0, 30), &["Adhan Asr"]),
        (("Dhuhr", 0, -30), ("Asr", 1, 30), &["Adhan Asr"]),
        (("Isha", 0, -30), ("Isha", 0, 30), &["Adhan Isha"]),
        // After Midnight and before Fajr, Isha is still running
        (("Isha", 0, -30), ("Midnight", 0, 60), &["Adhan Isha"]),
        (("Maghrib", 0, -30), ("Midnight", 0, 60), &["Adhan Isha"]),
        // Sunrise and Midnight are never announced late
        (("Sunrise", 0, -30), ("Sunrise", 0, 180), &[]),
        (("Fajr", 0, -30), ("Sunrise", 0, 180), &[]),
        (("Midnight", 0, -30), ("Midnight", 0, 60), &[]),
        // Already announced, or not reached yet
        (("Dhuhr", 0, -1), ("Dhuhr", 0, 40), &[]),
        (("Dhuhr", 0, -60), ("Dhuhr", 0, -20), &[]),
    ];
    for &(before, wake, wanted) in cases {
        let at = |(event, day, minutes): At| winter.after(event, day, minutes);
        assert_eq!(
            on_resume(&winter, &bus, at(before), at(wake)),
            wanted,
            "from {before:?} to {wake:?}"
        );
    }
}

#[test]
fn a_resume_just_before_a_prayer_warns_of_it_after_the_running_one() {
    let Some(bus) = Bus::start() else { return };
    let winter = Winter::new("resume-warning");
    let mut run = winter.start(
        &bus,
        &["--notify-before", "true"],
        winter.after("Dhuhr", 0, -30),
    );
    run.wake_at(winter.after("Asr", 0, -5) - Duration::seconds(1));
    run.run_until(winter.after("Asr", 0, 2));
    assert_eq!(
        run.summaries(),
        ["Adhan Dhuhr", "Adhan Asr in 4 minutes", "Adhan Asr"]
    );
}
