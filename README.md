# gcal-client

[![Sponsor on GitHub](https://img.shields.io/badge/Sponsor-GitHub-ea4aaa?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/vsisl)
[![Buy me a coffee](https://img.shields.io/badge/Buy%20me%20a%20coffee-ffdd00?logo=buymeacoffee&logoColor=black)](https://buymeacoffee.com/vsisl)

A native desktop client for Google Calendar that shows the calendars of several Google
accounts in one view, the way the phone app does and the web interface does not.

- **Several accounts at once**: for example a personal and a work account, side by side,
  each calendar ticked on and off.
- **Works like the web interface**: the same views, the same keyboard shortcuts.
- **Native and light**: written in Rust, no browser inside.
- **Private**: it talks to Google and to nothing else. No statistics, no crash reports,
  no update checks.

![The week view with the calendars of two accounts](screenshots/week.png)

<sub>Made-up data. More pictures: [month](screenshots/month.png),
[an event](screenshots/details.png), [the editor](screenshots/editor.png).</sub>

Not affiliated with or endorsed by Google. Google Calendar is a trademark of Google LLC.
Homepage: <https://www.vaclavsisl.cz/projects/gcal-client>.

**Status:** early development, first release. `gcal-client` is a working name.

## Features

| Feature | |
|---|---|
| Several Google accounts in one view, each calendar ticked on and off | ✅ |
| Day, week, a few days, month, year and schedule views; go to a date | ✅ |
| Create, edit, move, resize and delete events, with undo; move them to another calendar of the account | ✅ |
| Repeating events: change "this / this and following / all" | ✅ |
| Guests: suggested from your contacts and your organisation's directory, shown with their pictures; optional guests | ✅ |
| Answering invitations | ✅ |
| Google Meet links | ✅ |
| Several notifications per event | ✅ |
| Adding a colleague's or a public calendar to your list | ✅ |
| Settings: theme, first day of the week, 12/24-hour clock (taken from your Google settings at first), secondary time zone, zoom | ✅ |
| Works offline for viewing; syncs every five minutes and when the window comes to the front | ✅ |
| Notifications on the desktop (a click opens the event); tray icon, running in the background, starting at login | ✅ |
| Picking dates and times from a small month and a list | ✅ |
| Search | ✅ |
| Creating, colouring, renaming and deleting your own calendars; exporting a calendar as .ics | ✅ |
| Custom repeat rules, as the web's "Custom recurrence" | ✅ |
| Tasks, birthdays, out of office and other special entries | coming soon |
| "Find a time" and rooms | coming soon |
| Sharing calendars; importing .ics files | coming soon |

[Propose further features](https://github.com/vsisl/gcal-client/issues/new?labels=enhancement&title=Feature%3A%20)

## Supported platforms

| Platform | x86_64 (Intel, AMD) | arm64 |
|---|---|---|
| Linux | ✅ | ✅ |
| Windows | coming soon | coming soon |
| macOS | coming soon | coming soon |

## Install

Two ways, both from the
[latest release](https://github.com/vsisl/gcal-client/releases/latest). Pick the file for
your processor: `x86_64` for Intel and AMD, `aarch64` for arm64 (`uname -m` tells which).

### Flatpak

1. Download `gcal-client-<version>-<processor>.flatpak`.
2. Open it with your software centre (GNOME Software, Discover), or install it from a
   terminal (with the name of the file you downloaded):

   ```sh
   flatpak install --user gcal-client-0.4.0-x86_64.flatpak
   ```

Install it once: later versions **arrive as ordinary updates** (software centre or
`flatpak update`), from the app's own Flatpak repository at `flatpak.vaclavsisl.cz`.
The app is not on Flathub; the base it runs on (the Freedesktop runtime) comes from
there, so Flathub must be known to Flatpak, as it is on most distributions:
`flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo`.

### AppImage

1. Download `gcal-client-<version>-<processor>.AppImage`.
2. Either open it with [Gear Lever](https://flathub.org/apps/it.mijorus.gearlever), which
   adds it to your applications and **keeps it up to date** (it finds new releases by
   itself), or make it executable and start it (with the name of the file you downloaded):

   ```sh
   chmod +x gcal-client-0.3.0-x86_64.AppImage
   ./gcal-client-0.3.0-x86_64.AppImage
   ```

It needs a 64-bit Linux desktop (Wayland or X11) with a keyring such as GNOME Keyring or
KWallet, where it keeps the accounts' sign-ins.

The Flatpak and the AppImage keep their data apart: moving from one to the other means
adding the accounts again (the calendars then sync again).

## Using it

Start the app and choose **Add account**: your browser opens Google's sign-in page, and the
account's calendars appear once you have agreed. Repeat for further accounts. Google's
page also asks whether the app may read your contacts and your profile picture: the
contacts are for suggesting guests while you type a name and for showing their pictures,
the profile picture is shown by the account, and each can be left unticked. **Settings → Permissions…** shows what
each account allows and what each permission is for, and lets you allow what is missing
(also the optional one for a company's directory). The first sync
of a large account can take a few minutes; a bar under the top bar and a count show that it
is alive.

- **Look around:** the button at the top right lists the views; the small month, or
  `g` and a date, jumps to a day.
- **Create:** click an empty time (or drag one out), click the strip above the hours or a
  day in the month for an all-day event, or press `Shift+C` (`q` for an all-day one).
  "More options" opens the editor; `c` opens it straight away.
- **Change:** drag an event to move it, drag its lower edge to resize it, or open it and
  press `e` for the editor.
- **Delete:** open the event and press `Delete`.
- **Undo:** "Undo" in the bar that appears at the bottom left for ten seconds, or `z`.
  Two changes cannot be undone, and offer no "Undo": editing or moving "this and
  following events" of a repeating event, and deleting all events of a repeating event
  in which single ones had been changed or deleted before.
- **Search:** `/` or "Search", then a word or two and `Enter`: events of every account,
  two years back and ahead, found in the copy on this computer.
- **Calendars:** the `⋮` beside a calendar shows only that one, sets its colour, exports
  it as an .ics file into Downloads and, for your own calendars, renames or deletes it.
  The `+` beside an account adds someone's calendar or creates a new one.
- **Notifications** appear on the desktop while the app runs. In the settings it can keep
  running in the tray when its window is closed, and start when you log in.
- **Zoom** the day columns: `Ctrl` and the mouse wheel (or two fingers on a touchpad),
  `Ctrl +` / `Ctrl −`, pinch on a touch screen, or the buttons in the settings.

Changes go straight to Google; nothing is kept for later. Without a connection the app
shows what it fetched last and lets you change nothing until the connection is back.

### Keyboard shortcuts

| Key | What it does |
|---|---|
| `t` | Today |
| `j` or `n` / `k` or `p` | Next / previous period |
| `d` `w` `m` `x` `a` `y` (or `1`–`6`) | Day, week, month, a few days, schedule, year |
| `g` | Go to a date |
| `c` | Create an event (the editor) |
| `Shift+C` / `q` | Create an event / an all-day event (the small card) |
| `e` | Edit the open event |
| `Delete` or `Backspace` | Delete the open event |
| `z` or `Ctrl+Z` | Undo the last change |
| `Ctrl+S` or `Ctrl+Enter` | Save in the editor |
| `/` | Search |
| `r` | Refresh |
| `s` | Settings |
| `Ctrl +` / `Ctrl −` / `Ctrl 0` | Zoom in / out / usual size |
| `?` or `Ctrl+/` | Show this list |
| `Esc` | Close whatever is open |

### Where things are kept

| What | Where |
|---|---|
| Your own sign-in key, if you made one (needed by a build from source; a released AppImage uses it in place of its own) | `~/.config/gcal-client/client.toml` |
| The accounts' sign-ins | The system keyring (GNOME Keyring, KWallet, ...), never a plain file |
| A copy of your calendars, and the app's settings | `~/.local/share/gcal-client/cache.db` |
| Starting at login, if you chose it | `~/.config/autostart/io.github.vsisl.gcal_client.desktop` |

The Flatpak keeps the first and the third under
`~/.var/app/io.github.vsisl.gcal_client/` (`config/…` and `data/…`), and the sign-ins in a
keyring of its own that the desktop unlocks for it.

The app talks to Google and to nothing else: no statistics, no crash reports, no update
checks. (Updates of the Flatpak are looked for by Flatpak itself, not by the app.) Removing an account in the app deletes its sign-in and its cached data.

### From the terminal

`gcal-client` without arguments opens the window. For looking into sign-in and sync
problems there are also:

```
gcal-client login            sign in to a Google account in your browser, then sync it
gcal-client sync             fetch changes for every signed-in account
gcal-client accounts         list signed-in accounts and their calendars
gcal-client logout <email>   remove an account and its cached data
```

## Privacy

The app talks to Google's servers and to nothing else. What it fetches stays on your
computer; nothing is sent to the author or to anyone else. The details, including what
each Google permission is used for, are in the
[privacy policy](https://www.vaclavsisl.cz/projects/gcal-client/privacy).

## Building from source

Requires the Rust toolchain ([rustup](https://rustup.rs); the current stable release, as
`rust-toolchain.toml` says) and, on Debian/Ubuntu:

```sh
sudo apt install pkg-config libfontconfig-dev libxkbcommon-dev libxcb-shape0-dev libxcb-xfixes0-dev libdbus-1-dev
```

Then:

```sh
cargo run --release -p gcal-client
```

`gcal-client --version` says whether a build has a sign-in key built in.

### Your own Google sign-in key

The released AppImages carry the app's sign-in key, which Google has verified. Google does
not allow an open-source project to publish that key in its source, so a build of your
own has none: it needs a key of your own, made once. It is free and takes about ten
minutes. A key of your own is also used by a released AppImage, in place of the built-in
one, as long as the file below exists.

1. Open the [Google Cloud Console](https://console.cloud.google.com/) and create a project.
2. Under **APIs & Services → Library**, enable the **Google Calendar API** and, for
   suggestions of guests and profile pictures, the **People API**.
3. Under **APIs & Services → OAuth consent screen** (also called "Google Auth Platform"),
   set the app up as **External**, and add every Google account you want to use as a
   **test user**.
4. Under **Credentials → Create credentials → OAuth client ID**, choose **Desktop app**.
5. Put the client ID and secret it shows into `~/.config/gcal-client/client.toml`:

   ```toml
   client_id = "1234567890-abc.apps.googleusercontent.com"
   client_secret = "GOCSPX-..."
   ```

Keep that file to yourself and never commit it. While the Google project is in "testing",
Google ends each sign-in after seven days; the app then asks you to add the account again.

## For developers

The design, the decisions behind it and the roadmap are in
[plans/i-want-to-create-deep-hamster.md](plans/i-want-to-create-deep-hamster.md); what is
left of each milestone is in the other files under [plans](plans). Known gaps are tracked
as GitHub issues. Conventions for working on the code, by hand or with a coding agent, are
in [AGENTS.md](AGENTS.md).

| Crate | Purpose |
|---|---|
| `crates/core` | Pure calendar logic: model, repeat rules, layout of the views |
| `crates/google` | Sign-in and the Google Calendar API client |
| `crates/store` | Local SQLite cache |
| `crates/sync` | Sync engine |
| `crates/app` | The application: window (Slint), background worker, editor logic |

Checks, the same ones the pull-request CI runs:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`cargo test` covers the logic and the API client against a mock of Google. The window is
tested end to end against a real test account with the scripts in [tools/e2e](tools/e2e);
`AGENTS.md` says how to run them safely.

## Supporting it

The app is free and stays free. If it saves you time and you want to say thanks:
[buy me a coffee](https://buymeacoffee.com/vsisl), or use the Sponsor button at the top of
the repository.

## Licence

[GPL-3.0-or-later](LICENSE).
