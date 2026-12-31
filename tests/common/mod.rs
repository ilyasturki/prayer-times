#![allow(dead_code)]

use chrono::{DateTime, Duration, DurationRound, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

pub const PARIS: [&str; 7] = [
    "--no-geolocation",
    "--latitude",
    "48.8566",
    "--longitude",
    "2.3522",
    "-t",
    "Europe/Paris",
];

const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);

pub fn paris<'a>(args: &[&'a str]) -> Vec<&'a str> {
    PARIS.iter().chain(args).copied().collect()
}

pub struct Output {
    pub status: ExitStatus,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    pub fn success(&self) -> &str {
        assert!(self.status.success(), "{}: {}", self.status, self.stderr);
        &self.stdout
    }

    pub fn refused(&self, code: i32) -> &str {
        assert_eq!(self.status.code(), Some(code), "stderr: {}", self.stderr);
        assert_eq!(self.stdout, "");
        &self.stderr
    }
}

pub struct Home {
    dir: PathBuf,
}

impl Home {
    pub fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("prayer-times")).unwrap();
        Self { dir }
    }

    pub fn config_path(&self) -> PathBuf {
        self.dir.join("prayer-times/config.toml")
    }

    pub fn write(&self, config: &str) {
        std::fs::write(self.config_path(), config).unwrap();
    }

    // The proxy points nowhere, so geolocation never leaves the machine
    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_prayer-times"));
        command
            .args(args)
            .env_clear()
            .env("HOME", &self.dir)
            .env("XDG_CONFIG_HOME", &self.dir)
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
            .env("http_proxy", "http://127.0.0.1:1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    pub fn run(&self, args: &[&str]) -> Output {
        finish(self.command(args))
    }

    pub fn run_now(&self, args: &[&str]) -> Output {
        finish(at_now(self.command(args)))
    }
}

pub fn now() -> DateTime<Utc> {
    utc("2027-02-10", "13:00:00")
}

pub fn at_now(mut command: Command) -> Command {
    command.env("PRAYER_TIMES_TEST_CLOCK", now().to_rfc3339());
    command
}

pub fn finish(mut command: Command) -> Output {
    let mut child = command.spawn().unwrap();
    let deadline = Instant::now() + TIMEOUT;
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("{command:?} did not exit");
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    Output {
        status: output.status,
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
}

pub struct Daemon {
    child: Child,
    lines: Receiver<String>,
    pub log: Vec<String>,
}

impl Daemon {
    pub fn start(mut command: Command) -> Self {
        let mut child = command.stdout(Stdio::null()).spawn().unwrap();
        let stderr = BufReader::new(child.stderr.take().unwrap());
        let (sender, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in stderr.lines().map_while(Result::ok) {
                let _ = sender.send(line);
            }
        });
        Self {
            child,
            lines,
            log: Vec::new(),
        }
    }

    pub fn wait_for(&mut self, needle: &str) {
        loop {
            let line = self
                .lines
                .recv_timeout(TIMEOUT)
                .unwrap_or_else(|_| panic!("no line with {needle:?} in {:#?}", self.log));
            let found = line.contains(needle);
            self.log.push(line);
            if found {
                return;
            }
        }
    }

    pub fn is_running(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Debug)]
pub struct Notification {
    pub summary: String,
    pub body: String,
    pub icon: String,
    // 0 low, 1 normal, 2 critical
    pub urgency: Option<u8>,
}

struct Server(Sender<Notification>);

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Server {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        _app_name: String,
        _replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        _actions: Vec<String>,
        hints: HashMap<String, zbus::OwnedVariant>,
        _expire_timeout: i32,
    ) -> u32 {
        let urgency = hints
            .get("urgency")
            .and_then(|hint| u8::try_from(&**hint).ok());
        let _ = self.0.send(Notification {
            urgency,
            summary,
            body,
            icon: app_icon,
        });
        1
    }
}

pub struct Bus {
    daemon: Child,
    pub address: String,
    notifications: Receiver<Notification>,
    _server: zbus::Connection,
}

impl Bus {
    // None where `dbus-daemon` does not exist, as in the AUR and Nix build sandboxes
    pub fn start() -> Option<Self> {
        let spawned = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn();
        let Ok(mut daemon) = spawned else {
            skipped("dbus-daemon");
            return None;
        };
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        let address = address.trim().to_string();
        let (sender, notifications) = mpsc::channel();
        let server = zruntime::block_on(async {
            zbus::connection::Builder::address(address.as_str())
                .serve_at("/org/freedesktop/Notifications", Server(sender))
                .name("org.freedesktop.Notifications")
                .build()
                .await
        })
        .unwrap();
        Some(Self {
            daemon,
            address,
            notifications,
            _server: server,
        })
    }

    pub fn command(&self, home: &Home, args: &[&str]) -> Command {
        let mut command = home.command(args);
        command.env("DBUS_SESSION_BUS_ADDRESS", &self.address);
        command
    }

    pub fn pending(&self) -> Vec<Notification> {
        self.notifications.try_iter().collect()
    }

    pub fn next_notification(&self) -> Notification {
        self.notifications
            .recv_timeout(TIMEOUT)
            .expect("no notification")
    }

    pub fn assert_silent(&self) {
        let extra = self
            .notifications
            .recv_timeout(std::time::Duration::from_secs(2));
        assert!(extra.is_err(), "unexpected {extra:?}");
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

// The longitude, on the equator in UTC, that makes `event` happen at the minute nearest `delay` after `now()`
pub fn longitude_putting(home: &Home, event: &str, delay: Duration) -> String {
    let target: NaiveDateTime = (now().naive_utc() + delay)
        .duration_round(Duration::minutes(1))
        .unwrap();
    for days in [0, -1, 1] {
        let date = target.date() + Duration::days(days);
        let listed = |longitude: &str| {
            let place = ["--no-geolocation", "--latitude", "0", "--longitude"];
            let asked = ["-t", "UTC", "prayers", "-d", &date.to_string()];
            let output = home.run(&[&place[..], &[longitude], &asked].concat());
            time_of(output.success(), event)
        };
        let mut at_zero = date.and_time(listed("0")) - date.and_time(Default::default());
        // Midnight at longitude 0 falls on either side of the end of its day
        if event == "Midnight" && at_zero < Duration::hours(12) {
            at_zero += Duration::days(1);
        }
        let ahead = at_zero - (target - date.and_time(Default::default()));
        let mut degrees = ahead.num_seconds() as f64 / 240.;
        if (-180.0..180.0).contains(&degrees) {
            // The sun moves a little between two longitudes, enough to change the minute
            let late = (listed(&format!("{degrees:.4}")) - target.time()).num_minutes();
            degrees += late.signum() as f64 / 8.;
            return format!("{degrees:.4}");
        }
    }
    panic!("no longitude puts {event} at {target}");
}

pub fn time_of(prayers: &str, event: &str) -> chrono::NaiveTime {
    let time = prayers
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{event} at ")))
        .unwrap_or_else(|| panic!("no {event} in {prayers}"));
    time.parse().unwrap()
}

// An HTTP proxy standing in for ip-api.com: every location request gets `lat` and `lon`
pub fn serve_location(listener: TcpListener, lat: String, lon: String) {
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut head = read_head(&mut stream);
            if head.starts_with("CONNECT") {
                stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
                head = read_head(&mut stream);
            }
            assert!(head.starts_with("GET"), "{head}");
            let body = format!(r#"{{"status":"success","lat":{lat},"lon":{lon}}}"#);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
        }
    });
}

fn read_head(stream: &mut impl Read) -> String {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap() == 1 {
        head.push(byte[0]);
    }
    String::from_utf8(head).unwrap()
}

// Written past the test harness capture, so a skip shows in the output of a passing run
pub fn skipped(program: &str) {
    assert!(
        std::env::var_os("PRAYER_TIMES_REQUIRE_PROGRAMS").is_none(),
        "{program} not found, and PRAYER_TIMES_REQUIRE_PROGRAMS forbids skipping"
    );
    let test = std::thread::current();
    let test = test.name().unwrap_or_default();
    let _ = writeln!(std::io::stderr(), "skipped {test}: {program} not found");
}

const EVENTS: [&str; 7] = [
    "Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha", "Midnight",
];

pub fn title(event: &str) -> String {
    match event {
        "Sunrise" | "Midnight" => event.to_string(),
        _ => format!("Adhan {event}"),
    }
}

pub fn utc(date: &str, time: &str) -> DateTime<Utc> {
    format!("{date}T{time}Z").parse().unwrap()
}

// The instants of the prayers of `date` at `place`, as `prayers` lists them in UTC
pub fn instants(
    home: &Home,
    place: &[&str],
    date: NaiveDate,
) -> Vec<(&'static str, DateTime<Utc>)> {
    let day = date.to_string();
    let args = [place, &["-t", "UTC", "prayers", "-d", &day]].concat();
    let listed = home.run(&args);
    let listed = listed.success();
    EVENTS
        .into_iter()
        .map(|event| {
            let time = time_of(listed, event);
            // Around longitude 0, only Midnight can fall on the next day
            let next_day = event == "Midnight" && time < NaiveTime::from_hms_opt(12, 0, 0).unwrap();
            let date = date + Duration::days(i64::from(next_day));
            (event, date.and_time(time).and_utc())
        })
        .collect()
}

// The daemon on a clock the test moves: time passes only when the test says so
pub struct Simulated<'a> {
    bus: &'a Bus,
    child: Child,
    stdin: ChildStdin,
    sleeps: Receiver<u64>,
    stderr: PathBuf,
    now: DateTime<Utc>,
    // Seconds the daemon asked to sleep, last time
    pub slept: u64,
    heard: Vec<(DateTime<Utc>, Notification)>,
}

impl<'a> Simulated<'a> {
    pub fn start(bus: &'a Bus, home: &Home, args: &[&str], start: DateTime<Utc>) -> Self {
        let stderr = home.dir.join("daemon.log");
        let mut child = bus
            .command(home, args)
            .env("PRAYER_TIMES_TEST_CLOCK", start.to_rfc3339())
            .stdin(Stdio::piped())
            .stderr(std::fs::File::create(&stderr).unwrap())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let (sender, sleeps) = mpsc::channel();
        std::thread::spawn(move || {
            for line in stdout.lines().map_while(Result::ok) {
                let _ = sender.send(line.parse().expect("seconds to sleep"));
            }
        });
        let mut daemon = Self {
            bus,
            child,
            stdin,
            sleeps,
            stderr,
            now: start,
            slept: 0,
            heard: Vec::new(),
        };
        daemon.settle();
        daemon
    }

    // The daemon sends a notification before it sleeps, so all of them are there by then
    fn settle(&mut self) {
        self.slept = self.sleeps.recv_timeout(TIMEOUT).unwrap_or_else(|_| {
            let log = std::fs::read_to_string(&self.stderr).unwrap_or_default();
            panic!("the daemon stopped sleeping at {}:\n{log}", self.now)
        });
        let now = self.now;
        self.heard
            .extend(self.bus.pending().into_iter().map(|heard| (now, heard)));
    }

    // The computer wakes at `instant`, whether after one sleep or a long suspend
    pub fn wake_at(&mut self, instant: DateTime<Utc>) {
        self.now = instant;
        writeln!(self.stdin, "{}", instant.to_rfc3339()).unwrap();
        self.settle();
    }

    pub fn run_until(&mut self, end: DateTime<Utc>) {
        while self.now < end {
            let step = Duration::seconds(self.slept as i64);
            self.wake_at(end.min(self.now + step));
        }
    }

    // What arrived since the last call, with the instant it did
    pub fn take(&mut self) -> Vec<(DateTime<Utc>, Notification)> {
        std::mem::take(&mut self.heard)
    }

    pub fn summaries(&mut self) -> Vec<String> {
        self.take()
            .into_iter()
            .map(|(_, heard)| heard.summary)
            .collect()
    }
}

impl Drop for Simulated<'_> {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
