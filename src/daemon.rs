use crate::{
    clock,
    config::Config,
    event::Event,
    notification::{notify_before_prayer, notify_prayer},
    prayer::Prayer,
    prayers,
};
use std::time::Duration;

pub fn run_daemon(config: &Config) {
    let mut daemon = PrayerDaemon::new(config);
    daemon.run();
}

struct PrayerDaemon<'a> {
    config: &'a Config,
    next_prayer: Prayer,
    is_notified_before: bool,
}

impl<'a> PrayerDaemon<'a> {
    fn new(config: &'a Config) -> Self {
        Self {
            config,
            next_prayer: prayers::next(config),
            is_notified_before: false,
        }
    }

    pub fn run(&mut self) {
        log::info!("Starting Prayer Times Background Process");
        loop {
            self.log_info();

            if self.next_prayer.time_has_passed() {
                self.handle_passed_prayer();
            } else if self.should_notify_before() {
                self.notify_before_prayer();
            }

            self.sleep();
        }
    }

    fn log_info(&self) {
        log::debug!("{}", self.next_prayer.text_duration());
        log::debug!("{}", self.next_prayer.text_time());
    }

    fn handle_passed_prayer(&mut self) {
        log::info!("Prayer time has passed");
        for prayer in self.prayers_to_announce() {
            notify_prayer(&prayer, self.config);
        }

        // Update next prayer
        self.next_prayer = prayers::next(self.config);
        self.is_notified_before = false;
    }

    fn prayers_to_announce(&self) -> Vec<Prayer> {
        let awaited = &self.next_prayer;
        let late = (clock::now() - awaited.instant())
            .to_std()
            .unwrap_or_default();
        let on_time = late <= Duration::from_secs(self.config.interval().saturating_add(60));
        if on_time && prayers::is_due(self.config, awaited) {
            return prayers::at_the_same_time(self.config, awaited);
        }
        // The computer was suspended: only a prayer whose period still runs is worth saying late
        let running = prayers::current(self.config);
        if running.instant() < awaited.instant() {
            return Vec::new();
        }
        let mut missed = prayers::at_the_same_time(self.config, &running);
        missed.retain(|prayer| !matches!(prayer.event(), Event::Sunrise | Event::Midnight));
        missed
    }

    fn should_notify_before(&self) -> bool {
        const MINUTES_BEFORE: i64 = 10;
        self.config.notify_before()
            && !self.is_notified_before
            && self.next_prayer.time_remaining() < chrono::Duration::minutes(MINUTES_BEFORE + 1)
    }

    fn notify_before_prayer(&mut self) {
        for prayer in prayers::at_the_same_time(self.config, &self.next_prayer) {
            notify_before_prayer(&prayer, self.next_prayer.time_remaining(), self.config);
        }
        self.is_notified_before = true;
    }

    fn sleep(&self) {
        log::debug!("Next check in {} seconds", self.config.interval());
        clock::sleep(Duration::from_secs(self.config.interval()));
    }
}
