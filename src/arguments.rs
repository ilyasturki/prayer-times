pub mod generation;

use std::path::PathBuf;

use crate::config::{check_latitude, check_longitude, parse_name, parse_timezone};
use crate::high_latitude::HighLatitude;
use crate::madhab::Madhab;
use crate::method::MethodVariant;
use crate::notification_urgency::NotifUrgency;
use clap::Args;
use clap::Parser;
use clap::Subcommand;

/// Program to notify prayer times
#[derive(Parser)]
#[command(name = "prayer-times")]
// Read from `Cargo.toml`
#[command(author, version, about, long_about = None)]
pub struct Arguments {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Latitude. Defaults to the current location
    #[arg(short = 'l', long, requires = "longitude")]
    #[arg(allow_hyphen_values = true, value_parser = latitude)]
    pub latitude: Option<f64>,
    /// Longitude. Defaults to the current location
    #[arg(short = 'L', long, requires = "latitude")]
    #[arg(allow_hyphen_values = true, value_parser = longitude)]
    pub longitude: Option<f64>,

    /// Disable the IP-based geolocation fallback used when no location is set
    #[arg(long)]
    pub no_geolocation: bool,

    /// Timezone for prayer times (e.g., "America/New_York", "UTC") [default: system timezone]
    #[arg(short = 't', long, value_parser = parse_timezone)]
    pub timezone: Option<String>,

    /// Calculation Method to use
    #[arg(short = 'm', long, value_parser = parse_name::<MethodVariant>)]
    pub method: Option<MethodVariant>,
    /// Madhab to use
    #[arg(short = 'M', long, value_parser = parse_name::<Madhab>)]
    pub madhab: Option<Madhab>,
    // /// Custom Fajr angle
    // #[arg(long)]
    // pub fajr_angle: Option<f64>,
    // /// Custom Isha angle
    // #[arg(long)]
    // pub isha_angle: Option<f64>,
    /// Minutes to add or remove to the Fajr time
    #[arg(long, allow_hyphen_values = true)]
    pub fajr_mod: Option<i8>,
    /// Minutes to add or remove to the Dhuhr time
    #[arg(long, allow_hyphen_values = true)]
    pub dhuhr_mod: Option<i8>,
    /// Minutes to add or remove to the Asr time
    #[arg(long, allow_hyphen_values = true)]
    pub asr_mod: Option<i8>,
    /// Minutes to add or remove to the Maghrib time
    #[arg(long, allow_hyphen_values = true)]
    pub maghrib_mod: Option<i8>,
    /// Minutes to add or remove to the Isha time
    #[arg(long, allow_hyphen_values = true)]
    pub isha_mod: Option<i8>,

    /// Limit on Fajr and Isha where nights are short or twilight never ends: angle, middle or seventh [default: angle, except RUSSIA: Moscow's own summer limits]
    #[arg(long, value_parser = parse_name::<HighLatitude>)]
    pub high_latitude: Option<HighLatitude>,

    /// Show notification 10 minutes before prayer time [default: false]
    #[arg(long)]
    pub notify_before: Option<bool>,
    /// Custom icon path for notifications
    #[arg(long)]
    pub icon: Option<PathBuf>,

    /// Notification urgency
    #[arg(long, value_parser = parse_name::<NotifUrgency>)]
    pub urgency: Option<NotifUrgency>,
}

fn latitude(value: &str) -> Result<f64, String> {
    check_latitude(
        value
            .parse()
            .map_err(|_| "expected a number from -90 to 90")?,
    )
}

fn longitude(value: &str) -> Result<f64, String> {
    check_longitude(
        value
            .parse()
            .map_err(|_| "expected a number from -180 to 180")?,
    )
}

impl Arguments {
    pub fn runs_daemon(&self) -> bool {
        matches!(self.command, None | Some(Commands::Daemon(_)))
    }
}

#[derive(Subcommand)]
pub enum Commands {
    /// Start the process that will send notifications on prayers time (default)
    Daemon(DaemonArgs),
    /// Get the previous prayer
    Previous,
    /// Get the current prayer
    Current,
    /// Get the next prayer
    Next,
    /// List all the prayers of a specific date (defaults to current day)
    Prayers(ListPrayersArgs),
    /// List all methods available for the calculation of the prayer times
    Methods,
    /// List all madhab available for the calculation of the prayer times
    Madhab,
    /// Show the next prayer in a notification to test if everything works
    DryRun,
    /// Get the path of the toml config file
    Config,
    /// Generate shell completions and man pages
    GenerateShell,
}

impl Default for Commands {
    fn default() -> Self {
        Self::Daemon(DaemonArgs { interval: None })
    }
}

#[derive(Args)]
pub struct DaemonArgs {
    /// Interval in seconds for checking new prayers
    #[arg(short, long, value_parser = clap::value_parser!(u64).range(1..))]
    pub interval: Option<u64>,
}

#[derive(Args)]
pub struct ListPrayersArgs {
    /// Date to list prayers for in YYYY-MM-DD format (defaults to current day)
    #[arg(short, long)]
    pub date: Option<String>,
}
