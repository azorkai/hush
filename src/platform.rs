//! Desktop integration: notifications now, tray icon later.

/// Shows a desktop notification for an incoming message.
pub trait Notifier {
    fn notify(&self, title: &str, body: &str);
}

/// Does nothing. Used by tests, snapshots and when notifications are off.
pub struct Silent;

impl Notifier for Silent {
    fn notify(&self, _title: &str, _body: &str) {}
}

/// Native notifications: WinRT toasts on Windows, the user notification center on
/// macOS, the freedesktop D-Bus service on Linux. No helper processes are started.
pub struct Desktop;

impl Notifier for Desktop {
    fn notify(&self, title: &str, body: &str) {
        let mut n = notify_rust::Notification::new();
        n.summary(title).body(body).appname("hush");
        if let Err(e) = n.show() {
            tracing::warn!(error = %e, "could not show notification");
        }
    }
}

/// What the notification says. Message text is shown only when the user allows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationContent {
    NameAndMessage,
    NameOnly,
    Off,
}

/// Where a tray icon plugs in.
///
/// Planned: `tray-icon` on Windows and macOS, StatusNotifierItem on Linux, with
/// "close to tray" keeping the backend connected so notifications keep coming.
/// The app talks to this trait only, so the UI code does not change when it lands.
pub trait Tray {
    /// Shows the unread total next to the icon (badge or tooltip).
    fn set_unread(&mut self, count: u32);
}

pub struct NoTray;

impl Tray for NoTray {
    fn set_unread(&mut self, _count: u32) {}
}
