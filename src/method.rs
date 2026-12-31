use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;
use strum_macros::{Display, EnumIter, EnumString};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParamValue {
    /// numeric angle in degrees (e.g. 18, 19.5)
    Angle(f64),
    /// minutes after maghrib / minutes for Isha (e.g. 90)
    Minutes(u32),
}

#[derive(Debug, Clone, Copy)]
pub struct Params {
    pub fajr: ParamValue,
    pub isha: ParamValue,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rounding {
    Nearest,
    Up,
    UpSunriseDown,
}

#[derive(Debug, Clone, Copy)]
pub struct Method {
    pub name: &'static str,
    pub params: Params,
    /// minutes the authority adds: fajr, sunrise, dhuhr, asr, maghrib, isha
    pub margins: [f64; 6],
    pub rounding: Rounding,
    /// Maghrib by a sun angle instead of sunset
    pub maghrib_angle: Option<f64>,
    /// Isha in minutes after maghrib during Ramadan
    pub ramadan_isha: Option<u32>,
    /// minutes added to maghrib during Ramadan, on top of its margin
    pub ramadan_maghrib: f64,
    /// Midnight halfway from sunset to Fajr instead of sunrise
    pub midnight_to_fajr: bool,
    /// The sun's position at the time of each event instead of at noon
    pub sun_at_each_event: bool,
    /// Moscow's summer limits on the night replace the high latitude rule
    pub russian_summer: bool,
}

const PLAIN: Method = Method {
    name: "",
    params: Params {
        fajr: ParamValue::Angle(18.0),
        isha: ParamValue::Angle(17.0),
    },
    margins: [0.0; 6],
    rounding: Rounding::Nearest,
    maghrib_angle: None,
    ramadan_isha: None,
    ramadan_maghrib: 0.0,
    midnight_to_fajr: false,
    sun_at_each_event: false,
    russian_summer: false,
};

// https://api.aladhan.com/v1/methods

pub const MWL: Method = Method {
    name: "Muslim World League",
    params: Params {
        fajr: ParamValue::Angle(18.0),
        isha: ParamValue::Angle(17.0),
    },
    sun_at_each_event: true,
    ..PLAIN
};
pub const ISNA: Method = Method {
    name: "Islamic Society of North America",
    params: Params {
        fajr: ParamValue::Angle(15.0),
        isha: ParamValue::Angle(15.0),
    },
    ..PLAIN
};

pub const EGYPT: Method = Method {
    name: "Egyptian General Authority of Survey",
    params: Params {
        fajr: ParamValue::Angle(19.5),
        isha: ParamValue::Angle(17.5),
    },
    ..PLAIN
};

pub const MAKKAH: Method = Method {
    name: "Umm Al-Qura University, Makkah",
    params: Params {
        fajr: ParamValue::Angle(18.5),
        isha: ParamValue::Minutes(90),
    },
    rounding: Rounding::UpSunriseDown,
    ramadan_isha: Some(120),
    sun_at_each_event: true,
    ..PLAIN
};

pub const KARACHI: Method = Method {
    name: "University of Islamic Sciences, Karachi",
    params: Params {
        fajr: ParamValue::Angle(18.0),
        isha: ParamValue::Angle(18.0),
    },
    ..PLAIN
};

pub const TEHRAN: Method = Method {
    name: "Institute of Geophysics, University of Tehran",
    params: Params {
        fajr: ParamValue::Angle(17.7),
        isha: ParamValue::Angle(14.0),
    },
    maghrib_angle: Some(4.5),
    midnight_to_fajr: true,
    ..PLAIN
};

pub const JAFARI: Method = Method {
    name: "Shia Ithna-Ashari, Leva Institute, Qum",
    params: Params {
        fajr: ParamValue::Angle(16.0),
        isha: ParamValue::Angle(14.0),
    },
    maghrib_angle: Some(4.0),
    midnight_to_fajr: true,
    ..PLAIN
};

pub const GULF: Method = Method {
    name: "Gulf Region",
    params: Params {
        fajr: ParamValue::Angle(19.5),
        isha: ParamValue::Minutes(90),
    },
    ..PLAIN
};

pub const KUWAIT: Method = Method {
    name: "Kuwait",
    params: Params {
        fajr: ParamValue::Angle(18.0),
        isha: ParamValue::Angle(17.5),
    },
    ..PLAIN
};

pub const QATAR: Method = Method {
    name: "Qatar",
    params: Params {
        fajr: ParamValue::Angle(18.0),
        isha: ParamValue::Minutes(90),
    },
    margins: [-1.0, 0.0, 1.0, 1.0, 2.0, 0.0],
    ramadan_maghrib: 1.0,
    ..PLAIN
};

pub const SINGAPORE: Method = Method {
    name: "Majlis Ugama Islam Singapura, Singapore",
    params: Params {
        fajr: ParamValue::Angle(20.0),
        isha: ParamValue::Angle(18.0),
    },
    margins: [1.0, 0.0, 2.0, 0.0, 1.0, 1.0],
    ..PLAIN
};

pub const FRANCE: Method = Method {
    name: "Union Organization Islamic de France",
    params: Params {
        fajr: ParamValue::Angle(12.0),
        isha: ParamValue::Angle(12.0),
    },
    ..PLAIN
};

pub const TURKEY: Method = Method {
    name: "Diyanet İşleri Başkanlığı, Turkey",
    params: Params {
        fajr: ParamValue::Angle(18.0),
        isha: ParamValue::Angle(17.0),
    },
    margins: [0.0, -7.0, 5.0, 4.0, 7.0, 0.0],
    ..PLAIN
};

pub const RUSSIA: Method = Method {
    name: "Spiritual Administration of Muslims of Russia",
    params: Params {
        fajr: ParamValue::Angle(18.0),
        isha: ParamValue::Angle(15.0),
    },
    margins: [0.0, -5.0, 5.0, 0.0, 5.0, 0.0],
    russian_summer: true,
    sun_at_each_event: true,
    ..PLAIN
};

pub const DUBAI: Method = Method {
    name: "Dubai",
    params: Params {
        fajr: ParamValue::Angle(18.2),
        isha: ParamValue::Angle(18.2),
    },
    margins: [0.0, -3.2, 3.0, 1.0, 3.0, 0.0],
    ..PLAIN
};

pub const JAKIM: Method = Method {
    name: "Jabatan Kemajuan Islam Malaysia",
    params: Params {
        fajr: ParamValue::Angle(18.0),
        isha: ParamValue::Angle(18.0),
    },
    margins: [2.0, -1.0, 3.0, 2.0, 2.0, 2.0],
    ..PLAIN
};

pub const TUNISIA: Method = Method {
    name: "Tunisia",
    params: Params {
        fajr: ParamValue::Angle(18.0),
        isha: ParamValue::Angle(18.0),
    },
    margins: [-1.0, 0.0, 7.0, 0.0, 2.0, 1.0],
    ..PLAIN
};

pub const ALGERIA: Method = Method {
    name: "Algeria",
    params: Params {
        fajr: ParamValue::Angle(18.0),
        isha: ParamValue::Angle(17.0),
    },
    margins: [0.0, 0.0, 0.0, 0.0, 3.0, 0.0],
    rounding: Rounding::Up,
    ..PLAIN
};

pub const KEMENAG: Method = Method {
    name: "Kementerian Agama Republik Indonesia",
    params: Params {
        fajr: ParamValue::Angle(20.0),
        isha: ParamValue::Angle(18.0),
    },
    margins: [3.0, -3.0, 4.0, 3.0, 3.0, 2.0],
    ..PLAIN
};

pub const MOROCCO: Method = Method {
    name: "Morocco",
    params: Params {
        fajr: ParamValue::Angle(19.0),
        isha: ParamValue::Angle(17.0),
    },
    margins: [0.0, -3.0, 5.0, 0.0, 5.0, 0.0],
    ..PLAIN
};

pub const PORTUGAL: Method = Method {
    name: "Comunidade Islamica de Lisboa",
    params: Params {
        fajr: ParamValue::Angle(18.0),
        isha: ParamValue::Minutes(77),
    },
    margins: [0.0, 0.0, 5.0, 0.0, 3.0, 0.0],
    rounding: Rounding::UpSunriseDown,
    sun_at_each_event: true,
    ..PLAIN
};

pub const JORDAN: Method = Method {
    name: "Ministry of Awqaf, Islamic Affairs and Holy Places, Jordan",
    params: Params {
        fajr: ParamValue::Angle(18.0),
        isha: ParamValue::Angle(18.0),
    },
    margins: [0.0, -6.5, 0.5, 0.5, 6.5, 0.5],
    ..PLAIN
};

#[derive(
    Default, Debug, Clone, Copy, PartialEq, EnumString, Serialize, Deserialize, EnumIter, Display,
)]
#[strum(ascii_case_insensitive)]
#[allow(clippy::upper_case_acronyms)]
pub enum MethodVariant {
    #[default]
    MWL,
    ISNA,
    EGYPT,
    MAKKAH,
    KARACHI,
    TEHRAN,
    JAFARI,
    GULF,
    KUWAIT,
    QATAR,
    SINGAPORE,
    FRANCE,
    TURKEY,
    RUSSIA,
    DUBAI,
    JAKIM,
    TUNISIA,
    ALGERIA,
    KEMENAG,
    MOROCCO,
    PORTUGAL,
    JORDAN,
}

impl MethodVariant {
    /// Get the method data for this variant
    pub fn get(&self) -> &'static Method {
        match self {
            MethodVariant::MWL => &MWL,
            MethodVariant::ISNA => &ISNA,
            MethodVariant::EGYPT => &EGYPT,
            MethodVariant::MAKKAH => &MAKKAH,
            MethodVariant::KARACHI => &KARACHI,
            MethodVariant::TEHRAN => &TEHRAN,
            MethodVariant::JAFARI => &JAFARI,
            MethodVariant::GULF => &GULF,
            MethodVariant::KUWAIT => &KUWAIT,
            MethodVariant::QATAR => &QATAR,
            MethodVariant::SINGAPORE => &SINGAPORE,
            MethodVariant::FRANCE => &FRANCE,
            MethodVariant::TURKEY => &TURKEY,
            MethodVariant::RUSSIA => &RUSSIA,
            MethodVariant::DUBAI => &DUBAI,
            MethodVariant::JAKIM => &JAKIM,
            MethodVariant::TUNISIA => &TUNISIA,
            MethodVariant::ALGERIA => &ALGERIA,
            MethodVariant::KEMENAG => &KEMENAG,
            MethodVariant::MOROCCO => &MOROCCO,
            MethodVariant::PORTUGAL => &PORTUGAL,
            MethodVariant::JORDAN => &JORDAN,
        }
    }

    pub fn list() {
        for variant in MethodVariant::iter() {
            let method = variant.get();
            println!("{} ({variant}) : [ {} ]", method.name, method.summary());
        }
    }
}

impl Method {
    fn summary(&self) -> String {
        let value = |param| match param {
            ParamValue::Angle(a) => format!("{a}°"),
            ParamValue::Minutes(m) => format!("{m} min"),
        };
        let mut parts = vec![
            format!("fajr: {}", value(self.params.fajr)),
            format!("isha: {}", value(self.params.isha)),
        ];
        if let Some(angle) = self.maghrib_angle {
            parts.push(format!("maghrib: {angle}°"));
        }
        let names = ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"];
        for (name, margin) in names.iter().zip(self.margins) {
            // Half minutes on their own only imitate how the authority rounds
            if margin.abs() >= 1. {
                parts.push(format!("{name} {margin:+} min"));
            }
        }
        if let Some(minutes) = self.ramadan_isha {
            parts.push(format!("ramadan isha: {minutes} min"));
        }
        if self.ramadan_maghrib != 0. {
            let total = self.margins[4] + self.ramadan_maghrib;
            parts.push(format!("ramadan maghrib {total:+} min"));
        }
        if self.midnight_to_fajr {
            parts.push("midnight: sunset to fajr".to_string());
        }
        if self.russian_summer {
            parts.push("summer: own night limits".to_string());
        }
        parts.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::{MethodVariant, ParamValue};
    use strum::IntoEnumIterator;

    #[test]
    fn test_method_get_returns_correct_params_sample() {
        let mwl = MethodVariant::MWL.get();
        assert_eq!(mwl.params.fajr, ParamValue::Angle(18.0));
        assert_eq!(mwl.params.isha, ParamValue::Angle(17.0));

        let isna = MethodVariant::ISNA.get();
        assert_eq!(isna.params.fajr, ParamValue::Angle(15.0));
        assert_eq!(isna.params.isha, ParamValue::Angle(15.0));

        let makkah = MethodVariant::MAKKAH.get();
        assert_eq!(makkah.params.fajr, ParamValue::Angle(18.5));
        assert_eq!(makkah.params.isha, ParamValue::Minutes(90));

        let portugal = MethodVariant::PORTUGAL.get();
        assert_eq!(portugal.params.fajr, ParamValue::Angle(18.0));
        assert_eq!(portugal.params.isha, ParamValue::Minutes(77));

        let tehran = MethodVariant::TEHRAN.get();
        assert_eq!(tehran.params.fajr, ParamValue::Angle(17.7));
        assert_eq!(tehran.params.isha, ParamValue::Angle(14.0));
    }

    // Guards against forgetting a variant when adding methods: every EnumIter
    // entry must resolve through .get() without panicking.
    #[test]
    fn test_all_variants_have_method() {
        for variant in MethodVariant::iter() {
            let method = variant.get();
            assert!(
                !method.name.is_empty(),
                "method name empty for variant {variant:?}"
            );
        }
    }

    #[test]
    fn test_default_variant_is_mwl() {
        assert_eq!(MethodVariant::default(), MethodVariant::MWL);
    }

    #[test]
    fn test_from_str_parses_known_names() {
        assert_eq!(
            "KARACHI".parse::<MethodVariant>().unwrap(),
            MethodVariant::KARACHI
        );
        assert_eq!(
            "FRANCE".parse::<MethodVariant>().unwrap(),
            MethodVariant::FRANCE
        );
        assert_eq!("MWL".parse::<MethodVariant>().unwrap(), MethodVariant::MWL);
        assert!("NOT_A_METHOD".parse::<MethodVariant>().is_err());
    }
}
