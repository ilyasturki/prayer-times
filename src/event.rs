use strum_macros::Display;

#[derive(Clone, Copy, Debug, Display, PartialEq)]
pub enum Event {
    Fajr,
    Sunrise,
    Dhuhr,
    Asr,
    Maghrib,
    Isha,
    Sunset,
    Midnight,
}
impl Event {
    pub fn list() -> [Event; 8] {
        use Event::{Asr, Dhuhr, Fajr, Isha, Maghrib, Midnight, Sunrise, Sunset};
        [Fajr, Sunrise, Dhuhr, Asr, Sunset, Maghrib, Isha, Midnight]
    }
}

#[cfg(test)]
mod tests {
    use super::Event;

    #[test]
    fn test_list_returns_all_eight_in_display_order() {
        use Event::{Asr, Dhuhr, Fajr, Isha, Maghrib, Midnight, Sunrise, Sunset};
        assert_eq!(
            Event::list(),
            [Fajr, Sunrise, Dhuhr, Asr, Sunset, Maghrib, Isha, Midnight]
        );
    }
}
