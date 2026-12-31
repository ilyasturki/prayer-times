use crate::config::{default_icon, Config, ICON_NAME};
use crate::event::Event;
use crate::prayer::Prayer;
use notify_rust::{Notification, Urgency};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

fn send_notification(summary: &str, body: &str, urgency: Urgency, icon: &Path) {
    let mut notification = Notification::new(); // so the notification will live
    let notification = notification.summary(summary).body(body).urgency(urgency);

    if let Some(icon_str) = resolve_icon(icon).to_str() {
        notification.icon(icon_str);
    }

    match notification.show() {
        Ok(_) => log::info!("Notification sent"),
        Err(err) => eprintln!("Failed to send notification: {err}"),
    }
}

// A bare name is a theme icon; a missing path (such as the pre-0.4.5 default
// persisted in config files) falls back to the packaged theme icon.
fn resolve_icon(icon: &Path) -> PathBuf {
    if icon.components().count() <= 1 && !icon.is_absolute() {
        return icon.to_path_buf();
    }
    std::fs::canonicalize(icon).unwrap_or_else(|_| PathBuf::from(ICON_NAME))
}

fn title(event: Event) -> String {
    match event {
        Event::Sunrise | Event::Midnight => event.to_string(),
        _ => format!("Adhan {event}"),
    }
}

pub fn notify_prayer(prayer: &Prayer, config: &Config) {
    if prayer.estimated() {
        log::warn!(
            "{} is estimated from Mecca's day: the sun does not both rise and set here",
            prayer.event()
        );
    }
    let summary = title(prayer.event());
    send_notification(&summary, "", config.urgency(), &config.icon());
}

pub fn notify_stopped(reason: &str) {
    // Whoever typed the command reads the message there, and the service may well be running
    if std::io::stderr().is_terminal() {
        return;
    }
    // Some notification servers read the body as markup and drop what is between < and >
    let body = reason.replace(['<', '>'], "");
    let icon = default_icon();
    send_notification("Prayer times stopped", &body, Urgency::Critical, &icon);
}

pub fn notify_before_prayer(prayer: &Prayer, duration: chrono::Duration, config: &Config) {
    let minutes = duration.num_minutes();
    // Under a minute, the notification of the prayer itself is about to say it
    if minutes == 0 {
        return;
    }
    let unit = if minutes == 1 { "minute" } else { "minutes" };
    let summary = format!("{} in {minutes} {unit}", title(prayer.event()));
    send_notification(&summary, "", Urgency::Low, &config.icon());
}

#[cfg(test)]
mod tests {
    use super::{resolve_icon, ICON_NAME};
    use std::path::{Path, PathBuf};

    #[test]
    fn test_resolve_icon_keeps_theme_name() {
        assert_eq!(
            resolve_icon(Path::new("prayer-times")),
            PathBuf::from("prayer-times")
        );
    }

    #[test]
    fn test_resolve_icon_missing_path_falls_back_to_theme_icon() {
        let old_default = Path::new("/usr/share/icons/mosque-svgrepo-com.png");
        assert_eq!(resolve_icon(old_default), PathBuf::from(ICON_NAME));
    }

    #[test]
    fn test_resolve_icon_existing_path() {
        let asset = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/mosque-svgrepo-com.png");
        assert_eq!(resolve_icon(&asset), asset.canonicalize().unwrap());
    }
}
