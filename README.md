# Prayer Times

## Overview

`prayer-times` is a program that provides Islamic prayer times notifications based on your geographical location. It calculates prayer times for Fajr, Dhuhr, Asr, Maghrib, and Isha using specified calculation methods and adjustments.

It uses accurate calculation of prayer times based on geographical coordinates based on the algorithm provided by [praytimes.org](http://praytimes.org/).

## Installation

### Arch linux

`prayer-times` is available in the AUR. Two packages are published on each release:

- [`prayer-times`](https://aur.archlinux.org/packages/prayer-times) builds from source.
- [`prayer-times-bin`](https://aur.archlinux.org/packages/prayer-times-bin) installs the pre-compiled binary from the GitHub release (faster install, no Rust toolchain needed).

```sh
yay -S prayer-times        # or prayer-times-bin
paru -S prayer-times       # or prayer-times-bin
```

### NixOS / Nix

Add the flake input to your NixOS configuration:

```nix
# flake.nix
{
  inputs.prayer-times.url = "github:ilyasturki/prayer-times";

  outputs = { nixpkgs, prayer-times, ... }: {
    # Option 1: Add the package directly
    environment.systemPackages = [ prayer-times.packages.${system}.default ];

    # Option 2: Use the overlay
    nixpkgs.overlays = [ prayer-times.overlays.default ];
    environment.systemPackages = [ pkgs.prayer-times ];

    # Option 3: Enable the user service via the NixOS module
    imports = [ prayer-times.nixosModules.default ];
    services.prayer-times.enable = true;
  };
}
```

Or run it directly without installing:

```sh
nix run github:ilyasturki/prayer-times
```

### Cargo (crates.io)

```sh
cargo install prayer-times
```

No system libraries are needed at build time. A running D-Bus session bus is needed at runtime to deliver desktop notifications (usually provided by your desktop environment).

### Pre-built binary

Download the Linux `x86_64` or `aarch64` binary for your architecture from the [latest release](https://github.com/ilyasturki/prayer-times/releases/latest) and place it somewhere on your `PATH`.

### Manual

Clone the repository and build the executable. You should have `cargo` installed:

```sh
git clone https://github.com/ilyasturki/prayer-times
cd prayer-times
cargo build --release
```

## Usage

```man
Islamic Prayer Times Information and Notifications

Usage: prayer-times [OPTIONS] [COMMAND]

Commands:
  daemon          Start the process that will send notifications on prayers time (default)
  previous        Get the previous prayer
  current         Get the current prayer
  next            Get the next prayer
  prayers         List all the prayers of a specific date (defaults to current day)
  methods         List all methods available for the calculation of the prayer times
  madhab          List all madhab available for the calculation of the prayer times
  dry-run         Show the next prayer in a notification to test if everything works
  config          Get the path of the toml config file
  generate-shell  Generate shell completions and man pages
  help            Print this message or the help of the given subcommand(s)

Options:
  -l, --latitude <LATITUDE>            Latitude. Defaults to the current location
  -L, --longitude <LONGITUDE>          Longitude. Defaults to the current location
      --no-geolocation                 Disable the IP-based geolocation fallback used when no location is set
  -t, --timezone <TIMEZONE>            Timezone for prayer times (e.g., "America/New_York", "UTC") [default: system timezone]
  -m, --method <METHOD>                Calculation Method to use
  -M, --madhab <MADHAB>                Madhab to use
      --fajr-mod <FAJR_MOD>            Minutes to add or remove to the Fajr time
      --dhuhr-mod <DHUHR_MOD>          Minutes to add or remove to the Dhuhr time
      --asr-mod <ASR_MOD>              Minutes to add or remove to the Asr time
      --maghrib-mod <MAGHRIB_MOD>      Minutes to add or remove to the Maghrib time
      --isha-mod <ISHA_MOD>            Minutes to add or remove to the Isha time
      --notify-before <NOTIFY_BEFORE>  Show notification 10 minutes before prayer time [default: false] [possible values: true, false]
      --icon <ICON>                    Custom icon path for notifications
      --urgency <URGENCY>              Notification urgency
  -h, --help                           Print help
  -V, --version                        Print version
```

A few subcommands accept their own options:

- `daemon -i, --interval <SECONDS>` — polling interval used by the background loop (overrides `notification.interval` in the config; defaults to the config value).
- `prayers -d, --date <YYYY-MM-DD>` — list prayer times for a specific date instead of today.

### Running as a systemd service

The AUR packages and the Nix flake install a user unit at `/usr/lib/systemd/user/prayer-times.service` (or `share/systemd/user/` under the Nix store). Enable it with:

```sh
systemctl --user daemon-reload
systemctl --user enable --now prayer-times.service
journalctl --user -u prayer-times -f
```

The service is restarted after a crash, not on a wrong setting: it then sends one notification naming what to fix and stays failed until you run `systemctl --user restart prayer-times`.

NixOS users can skip the manual `systemctl` call by setting `services.prayer-times.enable = true;` after importing `prayer-times.nixosModules.default`.

Daemon output uses the `log` crate. The default level is `info`; per-tick chatter (next-prayer countdown, sleep notice) sits at `debug`. Override with `RUST_LOG=debug` (or `warn`, etc.).

You can also configure the program from a config file located at `$XDG_CONFIG_HOME/prayer-times/config.toml` (usually `~/.config/prayer-times/config.toml`). Here is the default config:

```toml
[prayer]
method = "MWL"
madhab = "Shafi"
fajr_mod = 0
dhuhr_mod = 0
asr_mod = 0
maghrib_mod = 0
isha_mod = 0

[notification]
notify_before = false
urgency = "Critical"
icon = "prayer-times"
interval = 20
```

Location and timezone are optional and have no defaults (they fall back to IP-based geolocation and the system timezone respectively). When you want to pin them, add:

```toml
timezone = "Europe/Paris"

[location]
lat = 48.8566
lon = 2.3522
```

`timezone` and `[location]` live at the top of the file, above the `[prayer]` and `[notification]` sections, as does `no_geolocation = true`, which works like `--no-geolocation`.

Method, madhab and urgency names are accepted in any letter case. A wrong setting, in the file or on the command line (broken syntax, unknown key or name, unknown timezone, latitude without longitude, coordinates out of range), stops every command that computes times with a message saying what to fix; `config`, `methods` and `madhab` keep working.

If you specify CLI arguments, they take precedence over what you have in your config. If you don't specify any latitude and longitude, they will be inferred from your IP address. IP-based location is not very accurate, so specifying your own latitude and longitude is recommended for more accurate prayer times. CLI flags use `--latitude` and `--longitude`, which go together. When the location cannot be detected, the daemon keeps trying until the network is there; the other commands stop with a message.

> **Privacy note:** When no location is configured, the program asks [ip-api.com](https://ip-api.com) over plain HTTP to locate your public IP address on every launch. If you'd rather not make that request, set a location explicitly or pass `--no-geolocation` to disable the fallback.

## Examples

`prayer-times next`
```
Dhuhr in 01H13 (at 13:36)
```

`prayer-times prayers`
```
Fajr at 07:03:06
Sunrise at 08:11:30
Dhuhr at 13:36:18
Asr at 16:28:00
Sunset at 19:01:05
Maghrib at 19:01:05
Isha at 20:09:29
Midnight at 01:36:18
```

`prayer-times methods`
```
Muslim World League (MWL) : [ fajr: 18°, isha: 17° ]
Islamic Society of North America (ISNA) : [ fajr: 15°, isha: 15° ]
Egyptian General Authority of Survey (EGYPT) : [ fajr: 19.5°, isha: 17.5° ]
Umm Al-Qura University, Makkah (MAKKAH) : [ fajr: 18.5°, isha: 90 min ]
University of Islamic Sciences, Karachi (KARACHI) : [ fajr: 18°, isha: 18° ]
Institute of Geophysics, University of Tehran (TEHRAN) : [ fajr: 17.7°, isha: 14° ]
Shia Ithna-Ashari, Leva Institute, Qum (JAFARI) : [ fajr: 16°, isha: 14° ]
Gulf Region (GULF) : [ fajr: 19.5°, isha: 90 min ]
Kuwait (KUWAIT) : [ fajr: 18°, isha: 17.5° ]
Qatar (QATAR) : [ fajr: 18°, isha: 90 min ]
Majlis Ugama Islam Singapura, Singapore (SINGAPORE) : [ fajr: 20°, isha: 18° ]
Union Organization Islamic de France (FRANCE) : [ fajr: 12°, isha: 12° ]
Diyanet İşleri Başkanlığı, Turkey (TURKEY) : [ fajr: 18°, isha: 17° ]
Spiritual Administration of Muslims of Russia (RUSSIA) : [ fajr: 16°, isha: 15° ]
Dubai (DUBAI) : [ fajr: 18.2°, isha: 18.2° ]
Jabatan Kemajuan Islam Malaysia (JAKIM) : [ fajr: 20°, isha: 18° ]
Tunisia (TUNISIA) : [ fajr: 18°, isha: 18° ]
Algeria (ALGERIA) : [ fajr: 18°, isha: 17° ]
Kementerian Agama Republik Indonesia (KEMENAG) : [ fajr: 20°, isha: 18° ]
Morocco (MOROCCO) : [ fajr: 19°, isha: 17° ]
Comunidade Islamica de Lisboa (PORTUGAL) : [ fajr: 18°, isha: 77 min ]
Ministry of Awqaf, Islamic Affairs and Holy Places, Jordan (JORDAN) : [ fajr: 18°, isha: 18° ]
```

`prayer-times madhab`
```
Shafi
Hanafi
```


## License

This project is licensed under the [MIT License](LICENSE). Feel free to use and contribute to this open-source project.
