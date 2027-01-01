# M5 (desktop integration) — done on branch `parity-push`

From the design: reminder notifications, tray icon, run in background (configurable
close behaviour, start-at-login).

## Done

1. **Notifications** (`core/reminders.rs`, `gui.rs` `rebuild_reminders` /
   `fire_reminders`, `worker.rs` `notify_desktop`): each event's own on-screen
   notifications, or its calendar's usual ones (timed events only, as at Google); all-day
   events count from local midnight; none for a declined invitation. Worked out for the
   coming four weeks when the cache changes and every hour; shown every five seconds
   through `org.freedesktop.Notifications`. Nothing that fell before the app started or
   more than 15 minutes ago is shown. Text is escaped where the service reads markup.
   Every calendar notifies, ticked in the sidebar or not.
2. **Tray and keep running** (setting, off by default): Slint's `SystemTrayIcon`; the
   window's close leaves the app in the tray, whose menu opens it or quits.
3. **One copy at a time**: the app owns `io.github.vsisl.gcal_client` on the session bus;
   a second start asks the first to show its window (`instance.rs`). Not in test builds.
4. **Start at login** (setting): an entry in `~/.config/autostart` that runs the app (the
   AppImage file, when run from one) with `--hidden`.

## Not done / not tried

- Clicking a notification opens the event (branch `editor-completeness`), where the
  notification service offers actions; checked with a simulated click (`gdbus emit`).
- E-mail notifications are Google's; the app shows on-screen ones only.
- The tray menu, closing the window through the window manager, and a real login were
  not driven by a script (the test server cannot); the tray's registration and the
  autostart file were checked.
- A Flatpak will need the notification and tray permissions (later). *Done 2026-12-26: the
  manifest has them, and starting at login goes through the Background portal there.*
