use chrono::{DateTime, Utc};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

// Tests only: time stands still until `sleep` prints its seconds and reads the next instant on stdin
static TEST_NOW: LazyLock<Option<Mutex<DateTime<Utc>>>> = LazyLock::new(|| {
    let start = std::env::var("PRAYER_TIMES_TEST_CLOCK").ok()?;
    Some(Mutex::new(start.parse().expect("an RFC 3339 instant")))
});

pub fn now() -> DateTime<Utc> {
    match &*TEST_NOW {
        Some(now) => *now.lock().expect("clock"),
        None => Utc::now(),
    }
}

pub fn sleep(duration: Duration) {
    let Some(now) = &*TEST_NOW else {
        return std::thread::sleep(duration);
    };
    println!("{}", duration.as_secs());
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    match line.trim().parse() {
        Ok(next) => *now.lock().expect("clock") = next,
        Err(_) => std::process::exit(0),
    }
}
