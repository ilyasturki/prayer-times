# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

**Nix users:** change `github:Yasso9/prayer-times` to `github:ilyasturki/prayer-times` in your flake inputs: another account now holds the old name.

### Added

- `next` also shows the time of the prayer: `Fajr in 05H20 (at 06:45)`. What comes before the parenthesis is unchanged.
- `no_geolocation = true` in the settings file works like `--no-geolocation`.
- `high_latitude` in `[prayer]` and `--high-latitude` choose how far Fajr and Isha may be from sunrise and sunset where summer nights are short: `angle` (default except for `RUSSIA`, which has Moscow's own summer limits; the method's angle out of 60 of the night, as on aladhan.com), `middle` (half the night) or `seventh` (a seventh of it).

### Changed

- A wrong setting now stops the program with a message saying what to fix, instead of continuing with other values: broken settings file, unknown key, method, madhab, urgency or timezone, latitude without longitude (or the reverse), coordinates or minutes out of range, an interval of 0. Check your `config.toml` if a command starts failing after the upgrade: a misspelled key that was silently ignored is now refused. A file written by 0.3.x is refused too: delete it and it is written again.
- The systemd service no longer restarts over a wrong setting; it sends one notification naming what to fix.
- The daemon no longer quits when it starts without a network and has no location set: it retries until it finds one.
- The sunrise and midnight notifications read `Sunrise` and `Midnight`, without `Adhan`.
- `methods` shows the name to type for every method.
- Every method now applies what its authority adds to its angles, so these times move. If you had set `fajr_mod`, `dhuhr_mod`, `asr_mod`, `maghrib_mod` or `isha_mod` to make up for the difference, remove it: your minutes are now added on top.
  - `TURKEY`: Sunrise −7, Dhuhr +5, Asr +4, Maghrib +7 minutes.
  - `JORDAN`: Sunrise −6.5, Maghrib +6.5.
  - `QATAR`: Fajr −1, Dhuhr +1, Asr +1, Maghrib and Isha +2 (+3 in Ramadan).
  - `SINGAPORE`: Fajr +1, Dhuhr +2, Maghrib +1, Isha +1.
  - `RUSSIA`: Fajr at 18° instead of 16°, Sunrise −5, Dhuhr +5, Maghrib +5, and Moscow's own limits on summer nights (in June and July Fajr moves by up to 130 minutes and Isha by up to an hour and a half).
  - `DUBAI`: Sunrise −3, Dhuhr +3, Asr +1, Maghrib +3.
  - `JAKIM`: Fajr at 18° instead of 20° (about 10 minutes later), Sunrise −1, Dhuhr +3, Asr +2, Maghrib +2, Isha +2.
  - `TUNISIA`: Fajr −1, Dhuhr +7, Maghrib +2, Isha +1.
  - `ALGERIA`: Maghrib +3.
  - `KEMENAG`: Fajr +3, Sunrise −3, Dhuhr +4, Asr +3, Maghrib +3, Isha +2.
  - `MOROCCO`: Sunrise −3, Dhuhr +5, Maghrib +5.
  - `PORTUGAL`: Dhuhr +5, Maghrib and Isha +3.
  - `MAKKAH`: Isha is 120 minutes after Maghrib during Ramadan, 90 otherwise.
  - `TEHRAN`: Maghrib at 4.5° below the horizon (about 20 minutes after sunset), Midnight halfway from sunset to Fajr (about 45 minutes earlier).
  - `JAFARI`: Maghrib at 4° below the horizon (about 16 minutes after sunset), Midnight halfway from sunset to Fajr (about 40 minutes earlier).
- `FRANCE`, `MWL` and every other method: where summer nights are short (Paris, London, Oslo), Fajr and Isha now follow the `high_latitude` rule.
- All methods, including `EGYPT`, `KARACHI`, `KUWAIT`, `GULF` and `ISNA`: times are rounded to the minute as official timetables are, and the sun's position is taken at the time of each prayer (except `TURKEY` and `MOROCCO`). Outside short summer nights this moves a time by two minutes at most.
- `methods` shows what each method applies beyond its angles.
- The "Prayer times stopped" notification is only sent when the daemon could not start: a mistyped command or option, as a status bar may repeat every minute, prints its error and notifies nothing.
- A setting of the wrong kind (`lat = "48,8"`, `location = "Paris"`) says what is expected in plain words, with an example where the shape is wrong.
- The crate on crates.io holds only what builds, tests and documents the program.

### Fixed

- Negative latitudes and longitudes are accepted on the command line (`--longitude -74.0`, `-l -.5`).
- Method, madhab and urgency names are accepted in any letter case (`-m turkey`).
- The daemon now notifies Midnight when it arrives, not only 10 minutes before.
- After a suspend, the daemon notifies the prayer whose time is running, also when earlier ones were missed, and no longer announces a missed Sunrise or Midnight late.
- Where the clock runs a day ahead of the longitude (Kiribati, Samoa, Tonga), `next` and the notifications use the times of the day instead of the day before.
- Fajr and Isha no longer show as 00:00 where twilight never ends. Where the sun does not rise or set at all, times keep the intervals of Mecca around local noon and are reported as estimated.
- Times after midnight keep their real date, so `next`, `current`, `previous` and notifications stay in order on the longest days.
- Isha and Midnight no longer come after the next day's Fajr on short summer nights (Tromsø in May and July), and Midnight no longer comes before Maghrib.
- The daemon notifies every prayer when two fall in the same minute.
- Countdowns are right across a clock change.
- The system's timezone database is read when there is one, so recent law changes and new zone names apply: `Africa/Casablanca` is no longer an hour late.
- By the date line (`Pacific/Kiritimati`), times follow the sun of the day listed, not of the next one.
- The warning before a prayer reads `in 1 minute`, not `in 1 minutes`, and is no longer sent as `in 0 minutes` when less than a minute is left.
- The project's links, the AUR packages, the Nix instructions and the service file point to `github.com/ilyasturki/prayer-times`.
- `prayer-times-bin` installs the notification icon.
- The AUR packages verify the checksum of every file they download.

## [0.4.5] - 2026-11-26

### Fixed

- Builds no longer fail against OpenSSL 4: the program no longer links OpenSSL (nor libdbus) at all, so the AUR package builds again on current Arch.
- IP-based geolocation now locates the machine's public address; it used to send a local interface address, which failed behind NAT.
- `next` and the daemon no longer jump a full day after Isha: Midnight is reported for the same night, and the daemon no longer skips the following day's prayers.
- The daemon now notifies Maghrib instead of waiting on Sunset, which shares its time.
- Timezones with a fractional UTC offset (e.g. `Asia/Kolkata`, `Asia/Tehran`) are no longer truncated to the hour, which shifted every prayer by up to 45 minutes.
- Countdowns and `current`/`next` use the configured timezone's clock, and dates outside the current DST period use their own offset when no timezone is set.
- The default notification icon now resolves for packaged installs, through the `prayer-times` theme icon; an icon path that no longer exists, such as the old default saved in config files, falls back to it.
- The release test suite passes, so the AUR and Nix packages run every test.

### Changed

- Dependencies updated; `geolocation` and `get_if_addrs` replaced by `ureq` without TLS.

## [0.4.4] - 2026-04-21

### Fixed

- AUR `prayer-times` package now declares `rust` (not `cargo`) as the sole Rust `makedepends`, so clean-chroot builds no longer pull in `rustup` and fail with "could not choose a version of rustc".

## [0.4.3] - 2026-04-21

### Added

- systemd user unit (`contrib/prayer-times.service`) shipped via the AUR packages and the Nix flake's `postInstall`.
- NixOS module exposed as `nixosModules.default` with a `services.prayer-times.enable` option.

### Changed

- Daemon output now flows through the `log` crate; per-tick lines are demoted to `debug`. Set `RUST_LOG=debug` to restore the previous verbosity.
- Auto-detected location is logged once at `info` level instead of being printed only during the daemon command.

## [0.4.2] - 2026-04-19

### Added

- `--no-geolocation` flag (and matching config option) to disable the IP-based location fallback.

### Fixed

- Prayer calculation no longer panics at extreme latitudes where the sun does not reach the required altitude; the affected event falls back to midnight instead of aborting.
- Latitude and longitude are now validated on startup, with a clear error message when values are out of range or non-finite.
- Config load errors no longer panic when the underlying error has no source.

## [0.4.1] - 2026-04-17

### Added

- Re-enabled the `dry-run` command.
- Partial config files now load cleanly, with missing fields falling back to defaults.

### Changed

- Breaking: upgraded `confy`, `strum`, `strum_macros`, and `toml` to new major versions.
- Upgraded `chrono`, `clap`, `notify-rust`, `serde`, and `time` to the latest compatible versions.
- Retired the manual PKGBUILD in favour of documented install channels (AUR, crates.io, Nix).
- Removed the `justfile` and its `run` recipe.

### Fixed

- Invalid notification icons are skipped instead of aborting the notification.
- Timezone offset now uses the prayer date rather than the current date.

## [0.4.0] - 2025-10-15

### Added

- Timezone support via `--timezone` / config with fallback to system timezone.
- Date argument for the `prayers` command (list prayers for any day).
- More calculation methods; expanded and refactored method catalog.
- `run` recipe in the justfile for quick cargo execution.

### Changed

- Breaking: API reshuffle across several commands; removed the `dry-run` command.
- Breaking: core prayer calculations now account for the configured timezone.
- Refactored calculation module into shared mathematical utilities.
- Updated prayer coordinates for Makkah and improved degree normalization.
- Migrated development environment from devenv to a Nix shell (flake.nix).

### Fixed

- Correct fallback to system timezone when none is specified.
- Julian day calculation.
- Dhuhr prayer offset and Asr calculation in the southern hemisphere.
- Asr calculation bug and assorted typos.

## [0.3.1] - 2024-04-02

### Added

- Better error logging for location lookup failures.

### Fixed

- PKGBUILD error when generating shell completions without a configured location.

## [0.3.0] - 2024-03-31

### Added

- Shell tab completion generation (`generate-shell`).
- Custom icon path for notifications (`--icon`).
- Interval option for checking new prayers.
- `methods` and `madhab` listing commands.
- TOML configuration file and CLI getter for config path.
- IP-based geolocation when coordinates are not provided.

### Changed

- Daemon now displays the automatically discovered location.
- Technical rework: file management, command-line getters, configuration plumbing.

### Fixed

- Clippy warnings across the codebase.

## [0.2.0] - 2024-02-18

### Added

- Notification urgency as a CLI argument.
- `.SRCINFO` for AUR.

### Fixed

- Icon in release builds.
- Double-notification bug and missing notifications after system suspend.

## [0.1.0] - 2024-01-20

### Added

- Initial release: prayer-time calculation (Fajr, Dhuhr, Asr, Maghrib, Isha)
  with desktop notifications, config-driven method/madhab selection, and
  per-prayer time modifications.
- PKGBUILD for Arch Linux.
- README and project metadata.

[Unreleased]: https://github.com/ilyasturki/prayer-times/compare/v0.4.5...HEAD
[0.4.5]: https://github.com/ilyasturki/prayer-times/compare/v0.4.4...v0.4.5
[0.4.4]: https://github.com/ilyasturki/prayer-times/compare/v0.4.3...v0.4.4
[0.4.3]: https://github.com/ilyasturki/prayer-times/compare/v0.4.2...v0.4.3
[0.4.2]: https://github.com/ilyasturki/prayer-times/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/ilyasturki/prayer-times/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/ilyasturki/prayer-times/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/ilyasturki/prayer-times/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/ilyasturki/prayer-times/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/ilyasturki/prayer-times/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/ilyasturki/prayer-times/releases/tag/v0.1.0
