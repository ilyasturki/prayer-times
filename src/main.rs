mod arguments;
mod calculations;
mod config;
mod daemon;
mod event;
mod high_latitude;
mod location;
mod madhab;
mod method;
mod notification;
mod notification_urgency;
mod prayer;
mod prayers;
mod ramadan;
mod zone;

#[cfg(test)]
mod reference_tests;
#[cfg(test)]
mod test_util;

use self::{
    arguments::generation::generate, arguments::Arguments, arguments::Commands, config::Config,
    madhab::Madhab, notification::notify_prayer, prayer::Prayer,
};

use clap::{CommandFactory, Parser};
use daemon::run_daemon;
use method::MethodVariant;

fn refuse(err: clap::Error) -> ! {
    let cli = Arguments::command();
    let other_command = std::env::args_os()
        .skip(1)
        .any(|word| word != "daemon" && cli.find_subcommand(&word).is_some());
    if err.use_stderr() && !other_command {
        let message = err.to_string();
        let reason = message.split("\n\n").next().unwrap_or_default();
        notification::notify_stopped(reason);
    }
    err.exit()
}

fn main() {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("prayer_times=info"),
    )
    .init();

    let args = Arguments::try_parse().unwrap_or_else(|err| refuse(err));

    let default = Commands::default();
    let command = args.command.as_ref().unwrap_or(&default);
    match command {
        Commands::Daemon(_daemon) => {
            let config = Config::new(&args);
            run_daemon(&config);
        }
        Commands::Previous => {
            let config = Config::new(&args);
            let prayer = prayers::current(&config).previous();
            warn_estimated(&prayer);
            println!("{}", prayer.text_time());
        }
        Commands::Current => {
            let config = Config::new(&args);
            let prayer = prayers::current(&config);
            warn_estimated(&prayer);
            println!("{}", prayer.text_time());
        }
        Commands::Next => {
            let config = Config::new(&args);
            let prayer = prayers::next(&config);
            warn_estimated(&prayer);
            println!("{}", prayer.text_next());
        }
        Commands::Prayers(list_prayers_args) => {
            let config = Config::new(&args);

            let prayer_list = if let Some(date_str) = &list_prayers_args.date {
                match chrono::NaiveDate::parse_from_str(date_str, "%Y-%m-%d") {
                    Ok(date) => prayers::list_prayers_for_date(&config, date),
                    Err(_) => {
                        eprintln!("Error: Invalid date format. Please use YYYY-MM-DD format.");
                        std::process::exit(1);
                    }
                }
            } else {
                prayers::list_prayers(&config)
            };

            warn_estimated(&prayer_list[0]);
            for prayer in prayer_list {
                println!("{}", prayer.text_time());
            }
        }
        Commands::Methods => {
            MethodVariant::list();
        }
        Commands::Madhab => {
            Madhab::list_all();
        }
        Commands::DryRun => {
            let config = Config::new(&args);
            let next_prayer = prayers::next(&config);
            notify_prayer(&next_prayer, &config);
        }
        Commands::Config => {
            let (program, config) = config::config_options();
            let result = confy::get_configuration_file_path(program, config);
            match result {
                Ok(path) => {
                    println!("Config file: {}", path.display());
                }
                Err(e) => {
                    eprintln!("Error reading config file: {e}");
                    std::process::exit(1);
                }
            }
        }
        Commands::GenerateShell => generate(),
    }
}

fn warn_estimated(prayer: &Prayer) {
    if prayer.estimated() {
        eprintln!(
            "Estimated: the sun does not both rise and set here on {}, times follow Mecca's day",
            prayer.day()
        );
    }
}
