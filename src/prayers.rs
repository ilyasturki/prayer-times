use crate::calculations::AstronomicalMeasures;
use crate::clock;
use crate::event::Event;
use crate::prayer::Prayer;
use crate::Config;
use chrono::{DateTime, Days, NaiveDate, Utc};

pub fn current(config: &Config) -> Prayer {
    next(config).previous()
}

pub fn next(config: &Config) -> Prayer {
    next_after(config, clock::now())
}

// Whether a prayer whose time has passed is still the one to announce
pub fn is_due(config: &Config, prayer: &Prayer) -> bool {
    is_due_at(config, prayer, clock::now())
}

// Midnight is never "current", so it is due for as long as nothing has followed it
fn is_due_at(config: &Config, prayer: &Prayer, now: DateTime<Utc>) -> bool {
    last_passed(config, now).is_some_and(|last| last.instant() == prayer.instant())
}

// Prayers can share a minute, on the shortest days or under the middle-of-the-night rule
pub fn at_the_same_time(config: &Config, prayer: &Prayer) -> Vec<Prayer> {
    let mut prayers = timeline(config, prayer.date());
    prayers.retain(|other| other.instant() == prayer.instant());
    prayers
}

fn last_passed(config: &Config, now: DateTime<Utc>) -> Option<Prayer> {
    timeline(config, config.zone().local_time(now).date())
        .into_iter()
        .rfind(|prayer| prayer.instant() < now)
}

// The prayers around a date in the order they happen: a short night or a far timezone
// puts times on the neighbouring days. Sunset is left out: it is not a prayer of its own.
fn timeline(config: &Config, date: NaiveDate) -> Vec<Prayer> {
    let first = date.checked_sub_days(Days::new(2)).unwrap_or(date);
    let mut prayers: Vec<Prayer> = first
        .iter_days()
        .take(5)
        .flat_map(|date| {
            let measures = AstronomicalMeasures::new(date, config);
            Event::list()
                .into_iter()
                .filter(|&event| event != Event::Sunset)
                .map(move |event| Prayer::new_from_measures(event, measures.clone(), config))
        })
        .collect();
    prayers.sort_by_key(Prayer::instant);
    prayers
}

fn next_after(config: &Config, now: DateTime<Utc>) -> Prayer {
    let today = config.zone().local_time(now).date();

    timeline(config, today)
        .into_iter()
        .find(|prayer| prayer.instant() >= now)
        .unwrap_or_else(|| {
            let tomorrow = today.checked_add_days(Days::new(1)).unwrap_or(today);
            Prayer::new(Event::Fajr, tomorrow, config)
        })
}

// The prayer that came before this one, Midnight aside
pub fn before(config: &Config, prayer: &Prayer) -> Prayer {
    let timeline = timeline(config, prayer.date());
    let end = timeline
        .iter()
        .position(|other| other == prayer)
        .unwrap_or_else(|| timeline.partition_point(|other| other.instant() < prayer.instant()));

    timeline
        .into_iter()
        .take(end)
        .rfind(|other| other.event() != Event::Midnight)
        .unwrap_or_else(|| {
            let date = prayer.date();
            let yesterday = date.pred_opt().unwrap_or(date);
            Prayer::new(Event::Isha, yesterday, config)
        })
}

pub fn list_prayers_for_date(config: &Config, date: NaiveDate) -> [Prayer; 8] {
    [
        Prayer::new(Event::Fajr, date, config),
        Prayer::new(Event::Sunrise, date, config),
        Prayer::new(Event::Dhuhr, date, config),
        Prayer::new(Event::Asr, date, config),
        Prayer::new(Event::Sunset, date, config),
        Prayer::new(Event::Maghrib, date, config),
        Prayer::new(Event::Isha, date, config),
        Prayer::new(Event::Midnight, date, config),
    ]
}

pub fn list_prayers(config: &Config) -> [Prayer; 8] {
    list_prayers_for_date(config, config.now().date())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::high_latitude::HighLatitude;
    use crate::madhab::Madhab;
    use crate::method::MethodVariant;
    use crate::test_util::{
        build, cairo_config, delhi_config, istanbul_config, makkah_config, medina_config,
        paris_config, paris_config_with_modifications, simple, Fixture,
    };
    use chrono::{Datelike, NaiveDateTime, Timelike};

    fn paris_at(date: (i32, u32, u32), time: (u32, u32)) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(date.0, date.1, date.2)
            .unwrap()
            .and_hms_opt(time.0, time.1, 0)
            .unwrap()
    }

    // The instant a Paris wall clock shows that time
    fn paris_instant(config: &Config, time: NaiveDateTime) -> DateTime<Utc> {
        let offset = config.timezone_offset(time.date());
        time.and_utc() - chrono::Duration::seconds((offset * 3600.) as i64)
    }

    // Paris 2025-10-02: Isha 20:36, Midnight 01:40 on 2025-10-03.
    #[test]
    fn test_next_after_isha_is_midnight_of_the_same_night() {
        let config = paris_config();
        let next = next_after(
            &config,
            paris_instant(&config, paris_at((2025, 10, 2), (21, 0))),
        );
        assert_eq!(next.event(), Event::Midnight);
        assert_eq!(
            next.date_time().date(),
            NaiveDate::from_ymd_opt(2025, 10, 3).unwrap()
        );
        assert_eq!(next.time().format("%H:%M").to_string(), "01:39");
    }

    #[test]
    fn test_next_before_midnight_after_calendar_day_change() {
        let config = paris_config();
        let next = next_after(
            &config,
            paris_instant(&config, paris_at((2025, 10, 3), (0, 30))),
        );
        assert_eq!(next.event(), Event::Midnight);
        assert_eq!(next.time().format("%H:%M").to_string(), "01:39");
    }

    #[test]
    fn test_next_uses_the_times_of_today_where_the_date_is_ahead_of_the_longitude() {
        let config = simple(
            1.9,
            -157.4,
            "Pacific/Kiritimati",
            MethodVariant::MWL,
            Madhab::Shafi,
        );
        let now = paris_at((2027, 1, 1), (0, 36));
        let today = now.date();
        let next = next_after(&config, paris_instant(&config, now));
        assert_eq!(next.event(), Event::Fajr);
        assert_eq!(
            next.date_time(),
            Prayer::new(Event::Fajr, today, &config).date_time()
        );
        assert_eq!(next.date_time().date(), today);
    }

    #[test]
    fn test_next_after_midnight_is_fajr() {
        let config = paris_config();
        let next = next_after(
            &config,
            paris_instant(&config, paris_at((2025, 10, 3), (2, 0))),
        );
        assert_eq!(next.event(), Event::Fajr);
        assert_eq!(
            next.date_time().date(),
            NaiveDate::from_ymd_opt(2025, 10, 3).unwrap()
        );
    }

    // The daemon notifies a prayer once it passes and current() resolves to it.
    #[test]
    fn test_daemon_gate_matches_each_passed_prayer() {
        for (config, date) in [
            (
                paris_config(),
                NaiveDate::from_ymd_opt(2025, 10, 2).unwrap(),
            ),
            (
                paris_config_with_modifications(),
                NaiveDate::from_ymd_opt(2024, 8, 10).unwrap(),
            ),
        ] {
            for event in [
                Event::Fajr,
                Event::Sunrise,
                Event::Dhuhr,
                Event::Asr,
                Event::Maghrib,
                Event::Isha,
            ] {
                let prayer = Prayer::new(event, date, &config);
                let before = prayer.instant() - chrono::Duration::seconds(1);
                let after = prayer.instant() + chrono::Duration::seconds(1);
                assert!(
                    next_after(&config, before) == prayer,
                    "{event} should be next"
                );
                assert!(
                    next_after(&config, after).previous() == prayer,
                    "{event} should be current once passed"
                );
            }
        }
    }

    #[test]
    fn test_every_prayer_midnight_included_is_due_until_the_next_one() {
        let config = paris_config();
        let date = NaiveDate::from_ymd_opt(2025, 10, 2).unwrap();
        let second = chrono::Duration::seconds(1);
        for event in [
            Event::Fajr,
            Event::Sunrise,
            Event::Dhuhr,
            Event::Asr,
            Event::Maghrib,
            Event::Isha,
            Event::Midnight,
        ] {
            let prayer = Prayer::new(event, date, &config);
            let mut following = next_after(&config, prayer.instant() + second);
            // Isha stays the current prayer through Midnight
            if event == Event::Isha {
                following = next_after(&config, following.instant() + second);
            }
            assert!(
                is_due_at(&config, &prayer, prayer.instant() + second),
                "{event} should be due once passed"
            );
            assert!(
                !is_due_at(&config, &prayer, following.instant() + second),
                "{event} should not be due after {}",
                following.event()
            );
        }
    }

    #[test]
    fn test_tromso_nights_go_isha_midnight_fajr() {
        use Event::{Fajr, Isha, Maghrib, Midnight};
        let config = simple(
            69.65,
            18.96,
            "Europe/Oslo",
            MethodVariant::MWL,
            Madhab::Shafi,
        );
        let second = chrono::Duration::seconds(1);
        for (month, day) in [(5, 14), (7, 25)] {
            let date = NaiveDate::from_ymd_opt(2026, month, day).unwrap();
            let mut now = Prayer::new(Maghrib, date, &config).instant() + second;
            let mut announced = Vec::new();
            while announced.last() != Some(&Fajr) {
                let next = next_after(&config, now);
                let current = next_after(&config, now).previous();
                let before = current.previous().event();
                match announced.last() {
                    None => assert_eq!(
                        (next.event(), current.event(), before),
                        (Isha, Maghrib, Event::Asr)
                    ),
                    Some(Isha) => assert_eq!(
                        (next.event(), current.event(), before),
                        (Midnight, Isha, Maghrib)
                    ),
                    _ => assert_eq!(
                        (next.event(), current.event(), before),
                        (Fajr, Isha, Maghrib)
                    ),
                }
                now = next.instant() + second;
                assert!(is_due_at(&config, &next, now));
                announced.extend(at_the_same_time(&config, &next).iter().map(Prayer::event));
                assert!(announced.len() <= 3, "{date} {announced:?}");
            }
            assert_eq!(announced, [Isha, Midnight, Fajr], "{date}");
        }
    }

    // Tromsø 2026-11-27 has Asr and Maghrib in one minute, and Oslo's June nights under
    // the middle rule put Isha, Midnight and Fajr together.
    #[test]
    fn test_prayers_sharing_a_minute_are_all_due() {
        let date = |month, day| NaiveDate::from_ymd_opt(2026, month, day).unwrap();
        for (lat, lon, rule, day, first, together) in [
            (
                69.65,
                18.96,
                HighLatitude::Angle,
                date(11, 27),
                Event::Asr,
                vec![Event::Asr, Event::Maghrib],
            ),
            (
                59.9139,
                10.7522,
                HighLatitude::Middle,
                date(6, 21),
                Event::Isha,
                vec![Event::Isha, Event::Midnight, Event::Fajr],
            ),
        ] {
            let config = build(Fixture {
                lat,
                lon,
                tz: "Europe/Oslo",
                method: MethodVariant::MWL,
                madhab: Madhab::Shafi,
                fajr_mod: None,
                dhuhr_mod: None,
                asr_mod: None,
                maghrib_mod: None,
                isha_mod: None,
                high_latitude: Some(rule),
            });
            let prayer = Prayer::new(first, day, &config);
            let sharing = at_the_same_time(&config, &prayer);
            assert_eq!(
                sharing.iter().map(Prayer::event).collect::<Vec<_>>(),
                together
            );
            let after = prayer.instant() + chrono::Duration::seconds(1);
            for other in sharing {
                assert!(is_due_at(&config, &other, after), "{}", other.event());
            }
        }
    }

    // Oslo 2026-06-21: Isha falls at 00:12 and Midnight at 01:19, both on the 22nd.
    #[test]
    fn test_oslo_june_prayers_follow_their_real_date_around_midnight() {
        let config = simple(
            59.9139,
            10.7522,
            "Europe/Oslo",
            MethodVariant::MWL,
            Madhab::Shafi,
        );
        let at = |day, hour, minute| {
            paris_instant(
                &config,
                NaiveDate::from_ymd_opt(2026, 6, day)
                    .unwrap()
                    .and_hms_opt(hour, minute, 0)
                    .unwrap(),
            )
        };
        let seen = |prayer: &Prayer| (prayer.event(), prayer.date_time().date().day());

        let next = next_after(&config, at(21, 23, 50));
        let current = next.previous();
        assert_eq!(seen(&next), (Event::Isha, 22));
        assert_eq!(seen(&current), (Event::Maghrib, 21));
        assert_eq!(seen(&current.previous()), (Event::Asr, 21));

        let next = next_after(&config, at(22, 0, 30));
        let current = next.previous();
        assert_eq!(seen(&next), (Event::Midnight, 22));
        assert_eq!(seen(&current), (Event::Isha, 22));
        assert_eq!(seen(&current.previous()), (Event::Maghrib, 21));
    }

    // Paris leaps from 02:00 to 03:00 on 2027-03-28 and goes back on 2027-10-31:
    // Fajr comes at 06:28 and 06:25, five and a half and seven and a half hours after midnight.
    #[test]
    fn test_countdowns_span_real_time_across_clock_changes() {
        let config = paris_config();
        for (month, day, midnight_utc, on_the_clock, real) in [
            (3, 28, "2027-03-27T23:00:00Z", 6, 5),
            (10, 31, "2027-10-30T22:00:00Z", 6, 7),
        ] {
            let date = NaiveDate::from_ymd_opt(2027, month, day).unwrap();
            let fajr = Prayer::new(Event::Fajr, date, &config);
            assert_eq!(fajr.time().hour(), on_the_clock);
            let left = fajr.time_remaining_from(midnight_utc.parse().unwrap());
            assert_eq!(left.num_hours(), real, "{date}");
        }
    }

    // Paris 2025-10-02: Sunset and Maghrib both at 19:28.
    #[test]
    fn test_next_before_sunset_is_maghrib() {
        let config = paris_config();
        let next = next_after(
            &config,
            paris_instant(&config, paris_at((2025, 10, 2), (19, 0))),
        );
        assert_eq!(next.event(), Event::Maghrib);
        assert_eq!(next.previous().event(), Event::Asr);
    }

    #[test]
    fn test_next_during_the_day() {
        let config = paris_config();
        let next = next_after(
            &config,
            paris_instant(&config, paris_at((2025, 10, 2), (14, 0))),
        );
        assert_eq!(next.event(), Event::Asr);
        assert_eq!(next.time().format("%H:%M").to_string(), "16:48");
        assert_eq!(next.previous().event(), Event::Dhuhr);
    }

    #[test]
    fn test_paris_prayer_times_october_2_2025() {
        let config = paris_config();
        let date = NaiveDate::from_ymd_opt(2025, 10, 2).unwrap();

        let prayers = list_prayers_for_date(&config, date);

        // curl -X GET "https://api.aladhan.com/v1/timings/02-10-2025?latitude=48.8566&longitude=2.3522&method=12&timezonestring=Europe%2FParis" -H 'accept: application/json' | jq
        assert_eq!(prayers[0].time().format("%H:%M").to_string(), "06:44");
        assert_eq!(prayers[1].time().format("%H:%M").to_string(), "07:52");
        assert_eq!(prayers[2].time().format("%H:%M").to_string(), "13:40");
        assert_eq!(prayers[3].time().format("%H:%M").to_string(), "16:48");
        assert_eq!(prayers[4].time().format("%H:%M").to_string(), "19:27");
        assert_eq!(prayers[5].time().format("%H:%M").to_string(), "19:27");
        assert_eq!(prayers[6].time().format("%H:%M").to_string(), "20:35");
        assert_eq!(prayers[7].time().format("%H:%M").to_string(), "01:39");
    }

    #[test]
    fn test_makkah_prayer_times_january_1_2022() {
        let config = makkah_config();
        let date = NaiveDate::from_ymd_opt(2022, 1, 1).unwrap();

        let prayers = list_prayers_for_date(&config, date);

        // curl -X GET "https://api.aladhan.com/v1/timings/01-01-2022?latitude=21.42664&longitude=39.82563&method=4&timezonestring=Asia%2FRiyadh" -H 'accept: application/json' | jq
        assert_eq!(prayers[0].time().format("%H:%M").to_string(), "05:38");
        assert_eq!(prayers[1].time().format("%H:%M").to_string(), "06:58");
        assert_eq!(prayers[2].time().format("%H:%M").to_string(), "12:25");
        assert_eq!(prayers[3].time().format("%H:%M").to_string(), "15:29");
        assert_eq!(prayers[4].time().format("%H:%M").to_string(), "17:50");
        assert_eq!(prayers[5].time().format("%H:%M").to_string(), "17:50");
        assert_eq!(prayers[6].time().format("%H:%M").to_string(), "19:20");
        assert_eq!(prayers[7].time().format("%H:%M").to_string(), "00:24");
    }

    #[test]
    fn test_cairo_prayer_times_march_15_2024() {
        let config = cairo_config();
        let date = NaiveDate::from_ymd_opt(2024, 3, 15).unwrap();

        let prayers = list_prayers_for_date(&config, date);

        // curl -X GET "https://api.aladhan.com/v1/timings/15-03-2024?latitude=30.0444&longitude=31.2357&method=5&timezonestring=Africa/Cairo" -H 'accept: application/json' | jq
        assert_eq!(prayers[0].time().format("%H:%M").to_string(), "04:38");
        assert_eq!(prayers[1].time().format("%H:%M").to_string(), "06:05");
        assert_eq!(prayers[2].time().format("%H:%M").to_string(), "12:04");
        assert_eq!(prayers[3].time().format("%H:%M").to_string(), "15:29");
        assert_eq!(prayers[4].time().format("%H:%M").to_string(), "18:04");
        assert_eq!(prayers[5].time().format("%H:%M").to_string(), "18:04");
        assert_eq!(prayers[6].time().format("%H:%M").to_string(), "19:21");
        assert_eq!(prayers[7].time().format("%H:%M").to_string(), "00:04");
    }

    #[test]
    fn test_istanbul_prayer_times_june_20_2024() {
        let config = istanbul_config();
        let date = NaiveDate::from_ymd_opt(2024, 6, 20).unwrap();

        let prayers = list_prayers_for_date(&config, date);

        // curl -X GET "https://api.aladhan.com/v1/timings/20-06-2024?latitude=41.0082&longitude=28.9784&method=13&timezonestring=Europe/Istanbul&school=1" -H 'accept: application/json' | jq
        assert_eq!(prayers[0].time().format("%H:%M").to_string(), "03:24");
        assert_eq!(prayers[1].time().format("%H:%M").to_string(), "05:25");
        assert_eq!(prayers[2].time().format("%H:%M").to_string(), "13:11");
        assert_eq!(prayers[3].time().format("%H:%M").to_string(), "18:25");
        assert_eq!(prayers[4].time().format("%H:%M").to_string(), "20:40");
        assert_eq!(prayers[5].time().format("%H:%M").to_string(), "20:47");
        assert_eq!(prayers[6].time().format("%H:%M").to_string(), "22:38");
        assert_eq!(prayers[7].time().format("%H:%M").to_string(), "01:06");
    }

    #[test]
    fn test_medina_prayer_times_september_10_2023() {
        let config = medina_config();
        let date = NaiveDate::from_ymd_opt(2023, 9, 10).unwrap();

        let prayers = list_prayers_for_date(&config, date);

        // curl -X GET "https://api.aladhan.com/v1/timings/10-09-2023?latitude=24.5247&longitude=39.5692&method=4&timezonestring=Asia/Riyadh&school=1" -H 'accept: application/json' | jq
        assert_eq!(prayers[0].time().format("%H:%M").to_string(), "04:47");
        assert_eq!(prayers[1].time().format("%H:%M").to_string(), "06:05");
        assert_eq!(prayers[2].time().format("%H:%M").to_string(), "12:19");
        assert_eq!(prayers[3].time().format("%H:%M").to_string(), "16:47");
        assert_eq!(prayers[4].time().format("%H:%M").to_string(), "18:32");
        assert_eq!(prayers[5].time().format("%H:%M").to_string(), "18:32");
        assert_eq!(prayers[6].time().format("%H:%M").to_string(), "20:02");
        assert_eq!(prayers[7].time().format("%H:%M").to_string(), "00:19");
    }

    // Asia/Kolkata is UTC+05:30; aladhan rounds to the minute, so allow one minute.
    #[test]
    fn test_delhi_prayer_times_january_15_2025() {
        let config = delhi_config();
        let date = NaiveDate::from_ymd_opt(2025, 1, 15).unwrap();

        let prayers = list_prayers_for_date(&config, date);

        // curl -X GET "https://api.aladhan.com/v1/timings/15-01-2025?latitude=28.6139&longitude=77.2090&method=1&timezonestring=Asia/Kolkata" -H 'accept: application/json' | jq
        let expected = [
            "05:52", "07:15", "12:31", "15:26", "17:46", "17:46", "19:09", "00:31",
        ];
        for (prayer, expected) in prayers.iter().zip(expected) {
            let expected = chrono::NaiveTime::parse_from_str(expected, "%H:%M").unwrap();
            let delta = (prayer.time() - expected).num_seconds().abs();
            assert!(
                delta <= 60,
                "{} at {} expected {expected}",
                prayer.event(),
                prayer.time()
            );
        }
    }

    #[test]
    fn test_paris_prayer_times_with_modifications_august_10_2024() {
        let config = paris_config_with_modifications();
        let date = NaiveDate::from_ymd_opt(2024, 8, 10).unwrap();

        let prayers = list_prayers_for_date(&config, date);

        // Base times from API (without modifications):
        // curl -X GET "https://api.aladhan.com/v1/timings/10-08-2024?latitude=48.8566&longitude=2.3522&method=12&timezonestring=Europe/Paris" -H 'accept: application/json' | jq
        assert_eq!(prayers[0].time().format("%H:%M").to_string(), "05:21"); // Fajr: 05:16 + 5 min
        assert_eq!(prayers[1].time().format("%H:%M").to_string(), "06:37"); // Sunrise: no modification
        assert_eq!(prayers[2].time().format("%H:%M").to_string(), "13:54"); // Dhuhr: 13:55 - 2 min
        assert_eq!(prayers[3].time().format("%H:%M").to_string(), "17:59"); // Asr: 17:56 + 3 min
        assert_eq!(prayers[4].time().format("%H:%M").to_string(), "21:14"); // Sunset: no modification
        assert_eq!(prayers[5].time().format("%H:%M").to_string(), "21:13"); // Maghrib: 21:14 - 1 min
        assert_eq!(prayers[6].time().format("%H:%M").to_string(), "22:39"); // Isha: 22:35 + 4 min
        assert_eq!(prayers[7].time().format("%H:%M").to_string(), "01:55"); // Midnight: no modification
    }
}
