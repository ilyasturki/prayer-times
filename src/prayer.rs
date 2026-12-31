use crate::calculations::AstronomicalMeasures;
use crate::clock;
use crate::event::Event;
use crate::{prayers, Config};
use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, NaiveTime, Utc};

pub struct Prayer {
    event: Event,
    instant: DateTime<Utc>,
    date: NaiveDateTime,
    measures: AstronomicalMeasures,
    config: Config,
}
impl PartialEq for Prayer {
    fn eq(&self, other: &Self) -> bool {
        self.event() == other.event() && self.instant() == other.instant()
    }
}
impl Prayer {
    pub fn new(event: Event, date: NaiveDate, config: &Config) -> Prayer {
        Self::new_from_measures(event, AstronomicalMeasures::new(date, config), config)
    }

    pub fn new_from_measures(
        event: Event,
        measures: AstronomicalMeasures,
        config: &Config,
    ) -> Prayer {
        let instant = measures.instant(event);
        Self {
            event,
            instant,
            date: config.zone().local_time(instant),
            measures,
            config: config.clone(),
        }
    }

    pub fn event(&self) -> Event {
        self.event
    }
    pub fn instant(&self) -> DateTime<Utc> {
        self.instant
    }
    pub fn date_time(&self) -> NaiveDateTime {
        self.date
    }
    pub fn date(&self) -> NaiveDate {
        self.date_time().date()
    }
    pub fn time(&self) -> NaiveTime {
        self.date_time().time()
    }
    /// The day this prayer belongs to, which a time past midnight leaves
    pub fn day(&self) -> NaiveDate {
        self.measures.date()
    }
    pub fn estimated(&self) -> bool {
        self.measures.estimated()
    }

    pub fn previous(&self) -> Prayer {
        prayers::before(&self.config, self)
    }

    // Returns the time remaining for the next prayer to happen
    pub fn time_remaining(&self) -> Duration {
        self.time_remaining_from(clock::now())
    }

    pub fn time_remaining_from(&self, now: DateTime<Utc>) -> Duration {
        // Instants, not wall-clock times: a clock change does not alter how long is left
        let duration = self.instant.signed_duration_since(now);

        // The time remaining should not be negative
        if duration < Duration::zero() {
            return Duration::zero();
        }
        duration
    }

    // Returns true if the time of the prayer passed
    pub fn time_has_passed(&self) -> bool {
        self.time_remaining() <= Duration::zero()
    }

    pub fn text_duration(&self) -> String {
        let time_remaining = self.time_remaining();
        let in_or_since = if self.time_has_passed() {
            "since"
        } else {
            "in"
        };

        format!(
            "{} {in_or_since} {:02}H{:02}",
            self.event(),
            time_remaining.num_hours(),
            time_remaining.num_minutes() % 60
        )
    }
    pub fn text_next(&self) -> String {
        format!(
            "{} (at {})",
            self.text_duration(),
            self.time().format("%H:%M")
        )
    }
    pub fn text_time(&self) -> String {
        format!("{} at {}", self.event(), self.time())
        // format!("{} at {} the {}", self.event(), self.time(), self.date())
    }
}

#[cfg(test)]
mod tests {
    use super::Prayer;
    use crate::event::Event;
    use crate::test_util::paris_config;
    use chrono::NaiveDate;

    fn paris_date() -> NaiveDate {
        NaiveDate::from_ymd_opt(2025, 10, 2).unwrap()
    }

    #[test]
    fn test_partial_eq_same_event_and_time() {
        let config = paris_config();
        let date = paris_date();
        let a = Prayer::new(Event::Fajr, date, &config);
        let b = Prayer::new(Event::Fajr, date, &config);
        assert!(a == b);

        let c = Prayer::new(Event::Dhuhr, date, &config);
        assert!(a != c);
    }

    #[test]
    fn test_previous_stays_same_day_when_possible() {
        let config = paris_config();
        let date = paris_date();
        let isha = Prayer::new(Event::Isha, date, &config);
        let previous = isha.previous();
        assert_eq!(previous.event(), Event::Maghrib);
        assert_eq!(previous.date(), date);
    }

    #[test]
    fn test_previous_crosses_to_prior_day() {
        let config = paris_config();
        let date = paris_date();
        let fajr = Prayer::new(Event::Fajr, date, &config);
        let previous = fajr.previous();
        assert_eq!(previous.event(), Event::Isha);
        assert_eq!(
            previous.date(),
            NaiveDate::from_ymd_opt(2025, 10, 1).unwrap()
        );
    }

    #[test]
    fn test_text_next_shows_the_listed_minute() {
        let config = paris_config();
        for day in 0..30 {
            let fajr = Prayer::new(Event::Fajr, paris_date() + chrono::Days::new(day), &config);
            let text = fajr.text_next();
            let (_, at) = text.split_once(" (at ").expect(&text);
            assert_eq!(
                format!("{}:00", at.trim_end_matches(')')),
                fajr.time().to_string()
            );
        }
    }

    #[test]
    fn test_text_time_format() {
        let config = paris_config();
        let fajr = Prayer::new(Event::Fajr, paris_date(), &config);
        let text = fajr.text_time();
        assert!(text.starts_with("Fajr at "));
        assert!(text.len() == "Fajr at HH:MM:SS".len());
    }

    // For a date far in the past, the duration sign is stable regardless of
    // wall-clock time, so these tests avoid flakiness without needing an
    // injected clock.
    #[test]
    fn test_text_duration_since_format_for_old_date() {
        let config = paris_config();
        let date = NaiveDate::from_ymd_opt(2000, 1, 1).unwrap();
        let fajr = Prayer::new(Event::Fajr, date, &config);
        let text = fajr.text_duration();
        assert!(text.starts_with("Fajr since "));
        assert!(text.contains('H'));
    }

    #[test]
    fn test_time_has_passed_for_old_date() {
        let config = paris_config();
        let date = NaiveDate::from_ymd_opt(2000, 1, 1).unwrap();
        let fajr = Prayer::new(Event::Fajr, date, &config);
        assert!(fajr.time_has_passed());
        assert_eq!(fajr.time_remaining(), chrono::Duration::zero());
    }
}
