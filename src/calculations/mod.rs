use crate::high_latitude::HighLatitude;
use crate::method::{ParamValue, Rounding};
use crate::{config::Config, event::Event, ramadan::is_ramadan};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, Utc};

mod math;

pub(crate) fn positive_mod(value: f64, modulus: f64) -> f64 {
    let result = value - modulus * (value / modulus).floor();
    if result < 0. {
        result + modulus
    } else if result >= modulus {
        result - modulus
    } else {
        result
    }
}

pub(crate) fn normalize_degrees(angle: f64) -> f64 {
    positive_mod(angle, 360.)
}
fn normalize_hours(hour: f64) -> f64 {
    positive_mod(hour, 24.)
}

// https://orbital-mechanics.space/reference/julian-date.html
pub(crate) fn julian_day(date: NaiveDate) -> f64 {
    let day = date.day() as i32;
    let month = date.month() as i32;
    let year = date.year();

    let a = (month - 14) / 12;
    let b = 1461 * (year + 4800 + a);
    let c = 367 * (month - 2 - 12 * a);
    let e = (year + 4900 + a) / 100;

    f64::from(b / 4 + c / 12 - 3 * e / 4 + day - 32075)
}

const MECCA_LATITUDE: f64 = 21.4225;
const MECCA_LONGITUDE: f64 = 39.8262;
// Depression of the sun's centre at sunrise and sunset: refraction and its radius
const HORIZON: f64 = 0.833;

#[derive(Clone, Copy)]
struct Sun {
    declination: f64,
    equation_of_time: f64,
}

impl Sun {
    // https://praytimes.org/calculation#astronomical_measures
    fn on(date: NaiveDate) -> Self {
        Self::at(julian_day(date) - 2_451_545.0)
    }

    // d counts days from 2000-01-01 12:00 UTC
    fn at(d: f64) -> Self {
        let g = normalize_degrees(357.529 + 0.985_600_28 * d);
        let q = normalize_degrees(280.459 + 0.985_647_36 * d);
        let l = normalize_degrees(q + 1.915 * math::dsin(g) + 0.020 * math::dsin(2. * g));
        let e = 23.439 - 0.000_000_36 * d;
        let ra = math::darctan2(math::dcos(e) * math::dsin(l), math::dcos(l)) / 15.;

        Self {
            declination: math::darcsin(math::dsin(e) * math::dsin(l)),
            equation_of_time: normalize_hours(q / 15. - normalize_hours(ra) + 12.) - 12.,
        }
    }

    // Hours between solar noon and the sun standing at this altitude, if it ever does
    fn hours_from_noon(&self, altitude: f64, latitude: f64) -> Option<f64> {
        let numerator = math::dsin(altitude) - math::dsin(latitude) * math::dsin(self.declination);
        let denominator = math::dcos(latitude) * math::dcos(self.declination);
        let angle = math::darccos(numerator / denominator);
        angle.is_finite().then_some(angle / 15.)
    }
}

// Hours from solar noon, the method's margins included
#[derive(Clone, Copy)]
struct Day {
    fajr: f64,
    sunrise: f64,
    dhuhr: f64,
    asr: f64,
    sunset: f64,
    maghrib: f64,
    isha: f64,
    midnight: f64,
}

impl Day {
    // None when the sun does not both rise and set
    fn new(
        date: NaiveDate,
        solar_date: NaiveDate,
        latitude: f64,
        longitude: f64,
        config: &Config,
    ) -> Option<Self> {
        let method = config.method();
        let sun = Sun::on(solar_date);
        // Hours from solar noon to an altitude, before noon when side is -1 and after when 1
        let reach = |altitude: f64, side: f64| {
            let mut hours = sun.hours_from_noon(altitude, latitude)?;
            if !method.noon_sun {
                for _ in 0..2 {
                    let from_noon_utc = side * hours - longitude / 15.;
                    let then = Sun::at(julian_day(solar_date) - 2_451_545.0 + from_noon_utc / 24.);
                    let Some(there) = then.hours_from_noon(altitude, latitude) else {
                        break;
                    };
                    hours = there - side * (then.equation_of_time - sun.equation_of_time);
                }
            }
            Some(hours)
        };
        let morning = reach(-HORIZON, -1.)?;
        let evening = reach(-HORIZON, 1.)?;
        let night = 24. - morning - evening;
        let ramadan = is_ramadan(date);

        // Hours from noon to a twilight angle, no further from the horizon than the night allows
        let twilight = |angle: f64, russian_portion: f64, side: f64| {
            let portion = match config.high_latitude() {
                Some(rule) => rule.night_portion(angle),
                None if method.russian_summer => russian_portion,
                None => HighLatitude::Angle.night_portion(angle),
            };
            let limit = (if side < 0. { morning } else { evening }) + portion * night;
            reach(-angle, side).map_or(limit, |hours| hours.min(limit))
        };

        let [fajr_bias, sunrise_bias, dhuhr_bias, asr_bias, maghrib_bias, isha_bias] =
            match method.rounding {
                Rounding::Nearest => [0.; 6],
                Rounding::Up => [0.5; 6],
                Rounding::UpSunriseDown => [0.5, -0.5, 0.5, 0.5, 0.5, 0.5],
            };
        let [fajr_margin, sunrise_margin, dhuhr_margin, asr_margin, maghrib_margin, isha_margin] =
            method.margins;
        let hours = |minutes: f64| minutes / 60.;

        let sunrise = -morning + hours(sunrise_margin + sunrise_bias);
        let fajr = match config.fajr_param() {
            ParamValue::Angle(angle) => -twilight(angle, 0.30, -1.),
            ParamValue::Minutes(minutes) => -morning - hours(minutes.into()),
        };
        let fajr = (fajr + hours(fajr_margin + fajr_bias)).min(sunrise);
        let dhuhr = hours(dhuhr_margin + dhuhr_bias);

        let asr = {
            let shadow = f64::from(config.shadow_multiplier());
            let altitude = math::darccot(shadow + math::dtan((latitude - sun.declination).abs()));
            // A sun that barely clears the horizon casts no measurable shadow
            reach(altitude, 1.).unwrap_or(evening / 2.).min(evening)
        };
        let asr = (asr + hours(asr_margin + asr_bias)).max(dhuhr);

        let ramadan_maghrib = if ramadan { method.ramadan_maghrib } else { 0. };
        let maghrib = method
            .maghrib_angle
            .map_or(evening, |angle| twilight(angle, 0.25, 1.));
        let maghrib = (maghrib + hours(maghrib_margin + maghrib_bias + ramadan_maghrib)).max(asr);

        let midnight = if method.midnight_to_fajr {
            (evening + 24. + fajr) / 2.
        } else {
            (evening + 24. - morning) / 2.
        };
        let isha = match config.isha_param() {
            ParamValue::Angle(angle) => {
                twilight(angle, russian_isha_portion(date), 1.) + hours(isha_margin + isha_bias)
            }
            ParamValue::Minutes(minutes) => {
                let minutes = method.ramadan_isha.filter(|_| ramadan).unwrap_or(minutes);
                let isha = maghrib + hours(minutes.into());
                // In a night shorter than the interval Isha would fall after Fajr
                if isha < 24. + fajr {
                    isha
                } else {
                    midnight
                }
            }
        }
        .max(maghrib);

        Some(Self {
            fajr,
            sunrise,
            dhuhr,
            asr,
            sunset: evening + hours(maghrib_bias),
            maghrib,
            isha,
            midnight,
        })
    }
}

// Fitted on the 2026 monthly tables of the Spiritual Administration of Muslims of Russia
fn russian_isha_portion(date: NaiveDate) -> f64 {
    let on = |month, day| NaiveDate::from_ymd_opt(date.year(), month, day).unwrap_or(date);
    let ramp = |from: NaiveDate, to: NaiveDate| {
        (date - from).num_days() as f64 / (to - from).num_days() as f64
    };
    let extra = if date < on(4, 27) || date > on(8, 4) {
        0.
    } else if date < on(6, 2) {
        ramp(on(4, 27), on(6, 2))
    } else if date <= on(6, 29) {
        1.
    } else {
        ramp(on(8, 4), on(6, 29))
    };
    0.25 + 0.05 * extra
}

#[derive(Clone)]
pub struct AstronomicalMeasures {
    date: NaiveDate,
    // Hours from 00:00 UTC of the date
    noon: f64,
    day: Day,
    estimated: bool,
}
impl AstronomicalMeasures {
    pub fn new(date: NaiveDate, config: &Config) -> Self {
        let mut measures = Self::computed(date, config);

        // The middle rule puts Isha, Midnight and the next Fajr together, reckoned from two days
        if config.high_latitude() == Some(HighLatitude::Middle) {
            if let Some(tomorrow) = date.succ_opt() {
                let next_fajr = Self::computed(tomorrow, config).instant(Event::Fajr);
                let since_midnight = next_fajr - date.and_time(NaiveTime::MIN).and_utc();
                let latest = since_midnight.num_minutes() as f64 / 60. - measures.noon;
                measures.day.isha = measures.day.isha.min(latest);
                measures.day.midnight = measures.day.midnight.min(latest);
            }
        }

        // The user's own minutes come last, so that nothing else moves with them
        measures.day.fajr += config.offset(Event::Fajr);
        measures.day.dhuhr += config.offset(Event::Dhuhr);
        measures.day.asr += config.offset(Event::Asr);
        measures.day.maghrib += config.offset(Event::Maghrib);
        measures.day.isha += config.offset(Event::Isha);
        measures
    }

    fn computed(date: NaiveDate, config: &Config) -> Self {
        // https://praytimes.org/calculation#dhuhr
        let local_noon = 12. + config.timezone_offset(date)
            - config.lon() / 15.
            - Sun::on(date).equation_of_time;
        // By the date line, the solar noon of a date falls on its neighbour in UTC
        let days = ((normalize_hours(local_noon) - local_noon) / 24.).round() as i64;
        let solar_date = date
            .checked_add_signed(Duration::days(days))
            .unwrap_or(date);
        let noon =
            12. + 24. * days as f64 - config.lon() / 15. - Sun::on(solar_date).equation_of_time;

        let (day, estimated) = match Day::new(date, solar_date, config.lat(), config.lon(), config)
        {
            Some(day) => (day, false),
            // Where the sun never rises or never sets, mosques keep Mecca's intervals around local noon
            None => (
                Day::new(date, solar_date, MECCA_LATITUDE, MECCA_LONGITUDE, config)
                    .expect("The sun rises and sets in Mecca"),
                true,
            ),
        };

        Self {
            date,
            noon,
            day,
            estimated,
        }
    }

    pub fn date(&self) -> NaiveDate {
        self.date
    }

    pub fn estimated(&self) -> bool {
        self.estimated
    }

    // Rounded to the minute, as official timetables are
    pub fn instant(&self, event: Event) -> DateTime<Utc> {
        let day = &self.day;
        let from_noon = match event {
            Event::Fajr => day.fajr,
            Event::Sunrise => day.sunrise,
            Event::Dhuhr => day.dhuhr,
            Event::Asr => day.asr,
            Event::Sunset => day.sunset,
            Event::Maghrib => day.maghrib,
            Event::Isha => day.isha,
            Event::Midnight => day.midnight,
        };
        let minutes = ((self.noon + from_noon) * 60.).round() as i64;
        self.date.and_time(NaiveTime::MIN).and_utc() + Duration::minutes(minutes)
    }
}

#[cfg(test)]
mod tests {
    use super::{julian_day, normalize_degrees, positive_mod, AstronomicalMeasures};
    use crate::arguments::Arguments;
    use crate::config::Config;
    use crate::event::Event;
    use crate::madhab::Madhab;
    use crate::method::MethodVariant;
    use chrono::NaiveDate;

    #[test]
    fn test_positive_mod_handles_negative() {
        assert!((positive_mod(-10.0, 360.0) - 350.0).abs() < 1e-10);
        assert!((positive_mod(370.0, 360.0) - 10.0).abs() < 1e-10);
        assert!(positive_mod(0.0, 360.0).abs() < 1e-10);
        assert!((positive_mod(-720.0, 360.0)).abs() < 1e-10);
    }

    #[test]
    fn test_normalize_degrees_in_range() {
        for input in [-720.0_f64, -370.0, -1.0, 0.0, 1.0, 359.999, 360.0, 720.0] {
            let normalized = normalize_degrees(input);
            assert!(
                (0.0..360.0).contains(&normalized),
                "input {input} normalized to {normalized} which is outside [0, 360)"
            );
        }
    }

    // The J2000 reference epoch used at calculations/mod.rs is 2_451_545; anchor
    // against that and two nearby dates so a JDN formula regression is caught.
    #[test]
    fn test_julian_day_known_dates() {
        let j2000 = NaiveDate::from_ymd_opt(2000, 1, 1).unwrap();
        assert!((julian_day(j2000) - 2_451_545.0).abs() < f64::EPSILON);

        let before = NaiveDate::from_ymd_opt(1999, 12, 31).unwrap();
        assert!((julian_day(before) - 2_451_544.0).abs() < f64::EPSILON);

        let paris_test_date = NaiveDate::from_ymd_opt(2025, 10, 2).unwrap();
        assert!((julian_day(paris_test_date) - 2_460_951.0).abs() < f64::EPSILON);
    }

    fn config_at(lat: f64, lon: f64) -> Config {
        let args = Arguments {
            command: None,
            latitude: Some(lat),
            longitude: Some(lon),
            no_geolocation: true,
            timezone: Some("UTC".to_string()),
            method: Some(MethodVariant::MWL),
            madhab: Some(Madhab::Shafi),
            fajr_mod: None,
            dhuhr_mod: None,
            asr_mod: None,
            maghrib_mod: None,
            isha_mod: None,
            high_latitude: None,
            notify_before: None,
            icon: None,
            urgency: None,
        };
        Config::merge(&args, Config::default())
    }

    #[test]
    fn test_polar_night_keeps_the_intervals_of_mecca() {
        let date = NaiveDate::from_ymd_opt(2024, 12, 21).unwrap();
        let measures = AstronomicalMeasures::new(date, &config_at(85.0, 0.0));
        assert!(measures.estimated());

        let mecca = AstronomicalMeasures::new(date, &config_at(21.4225, 39.8262));
        assert!(!mecca.estimated());
        for event in Event::list() {
            let from_dhuhr = |measures: &AstronomicalMeasures| {
                measures.instant(event) - measures.instant(Event::Dhuhr)
            };
            let difference = from_dhuhr(&measures) - from_dhuhr(&mecca);
            assert!(difference.num_minutes().abs() <= 1, "{event}");
        }
    }

    #[test]
    fn test_a_year_of_northern_and_southern_days_stays_in_order() {
        use crate::high_latitude::HighLatitude;
        use crate::madhab::Madhab;
        use crate::method::MethodVariant;
        use crate::test_util::Fixture;
        use chrono::Datelike;

        for (lat, lon, tz) in [
            (48.8566, 2.3522, "Europe/Paris"),
            (51.5074, -0.1278, "Europe/London"),
            (59.9139, 10.7522, "Europe/Oslo"),
            (69.65, 18.96, "Europe/Oslo"),
            (-54.8, -68.3, "America/Argentina/Ushuaia"),
        ] {
            for method in [
                MethodVariant::MWL,
                MethodVariant::FRANCE,
                MethodVariant::RUSSIA,
            ] {
                for rule in [
                    HighLatitude::Angle,
                    HighLatitude::Middle,
                    HighLatitude::Seventh,
                ] {
                    let config = crate::test_util::build(Fixture {
                        lat,
                        lon,
                        tz,
                        method,
                        madhab: Madhab::Shafi,
                        fajr_mod: None,
                        dhuhr_mod: None,
                        asr_mod: None,
                        maghrib_mod: None,
                        isha_mod: None,
                        high_latitude: Some(rule),
                    });
                    let mut date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
                    while date.year() < 2028 {
                        let today = AstronomicalMeasures::new(date, &config);
                        date = date.succ_opt().unwrap();
                        let tomorrow = AstronomicalMeasures::new(date, &config);
                        let at = |event| today.instant(event);
                        let next_fajr = tomorrow.instant(Event::Fajr);
                        assert!(
                            at(Event::Fajr) < at(Event::Sunrise)
                                && at(Event::Sunrise) <= at(Event::Dhuhr)
                                && at(Event::Dhuhr) <= at(Event::Asr)
                                && at(Event::Asr) <= at(Event::Maghrib)
                                && at(Event::Maghrib) < at(Event::Isha)
                                && at(Event::Isha) <= next_fajr
                                && at(Event::Maghrib) < at(Event::Midnight)
                                // Where one day is estimated and the other is not, they do not meet
                                && (today.estimated() != tomorrow.estimated()
                                    || at(Event::Midnight) <= next_fajr),
                            "{tz} {lat} {method:?} {rule:?} {}",
                            today.date()
                        );
                    }
                }
            }
        }
    }

    // Kiritimati's clock reads Honolulu's, a day later
    #[test]
    fn test_a_zone_a_day_ahead_of_its_longitude_takes_the_same_sun() {
        let at = |timezone| {
            crate::test_util::simple(1.87, -157.4, timezone, MethodVariant::MWL, Madhab::Shafi)
        };
        let (kiritimati, honolulu) = (at("Pacific/Kiritimati"), at("Pacific/Honolulu"));
        for date in NaiveDate::from_ymd_opt(2026, 1, 1)
            .unwrap()
            .iter_days()
            .take(365)
        {
            let here = AstronomicalMeasures::new(date.succ_opt().unwrap(), &kiritimati);
            let there = AstronomicalMeasures::new(date, &honolulu);
            for event in Event::list() {
                assert_eq!(here.instant(event), there.instant(event), "{date} {event}");
            }
        }
    }
}
