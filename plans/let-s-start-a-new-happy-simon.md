# Parity push: look, desktop, calendar management, editor (branch `parity-push`)

## Context

v0.1.0 is out (PR 33). The owner wants the remaining features built autonomously so the
app "works and feels just like the web version", checked side by side against the web
app in Playwright (signed in with one of the owner's secondary accounts, read-only use:
nothing is created or changed in the web app from Playwright). Owner's answers:

- Order: 1. look & browsing parity, 2. desktop integration (M5), 3. calendar
  management (M7), 4. editor & people leftovers.
- The update check is **skipped** (it would break "talks to Google only"). Settings
  only show the version (`CARGO_PKG_VERSION`, no network).
- When done: push, open the PR, run the Codex review, post it, fix or file each
  finding, answer on the PR.

The uncommitted change in `plans/i-received-this-email-tidy-pumpkin.md` is the owner's;
it is not staged on this branch.

## Method (every step)

1. Look at the feature in the web app (Playwright snapshot + screenshot: layout,
   wording, colours, shortcuts). Record measured values (hex colours, sizes, strings)
   in the commit message or a test.
2. Test first for logic (`core`, `editor.rs`, planning functions in `gui.rs`, store
   migrations, `wiremock` for new API calls).
3. Build, then check the window with the ui-testing build (`tools/e2e` pattern, port
   8766, empty `XDG_CONFIG_HOME` for looks; the test account from memory for writes).
   Compare screenshots with the web's.
4. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace` (no pipes), then one commit with why. Dead ends committed.
5. Each new kind of write gets a step in an e2e script; update `plans/` and README
   "Features" as items land.

## 1. Look & browsing parity (`plans/m2-remaining.md`)

- Settings: "Version x.y.z" row (`crates/app/ui/app.slint` settings card, set from
  `gui.rs`).
- Modern Google colours: read the classic→modern map from the web (calendar list
  colours and event `colorId` palette in Playwright, light and dark), table in
  `gui.rs` next to the existing `colorId` table (line ~60); dark-theme variants.
- Month view: show `continues_before/after` (`crates/core/src/month.rs`) as the web
  does (cut corners/arrows).
- Schedule view scrolls on endlessly (load the next 30 days at the end).
- Sync on window focus (winit window event via Slint's winit backend access).
- Seed week start, time format, time zone once from `settings.list` (new client
  call + mock test); editor times follow the 12/24-hour setting.
- Shortcut list verified against the web's `?` dialog; fix differences.
- Rust strings marked for translation where Slint allows (`slint::tr!`).

## 2. Desktop integration (M5)

- Reminder notifications from the events' popup reminders (`notify-rust` or the
  freedesktop portal via `oo7`'s zbus already in the tree; prefer no new heavy crate),
  scheduled by the worker from the cache; pure "which reminders fire when" in `core`
  with tests.
- Tray icon (StatusNotifierItem over zbus) and "keep running when closed" setting;
  start at login (XDG autostart `.desktop` file) setting.

## 3. Calendar management (M7)

- Search (web's search box and results list), from the cache plus `events.list?q=`.
- Create / delete a secondary calendar; calendar colour and name change.
- ICS export of a calendar; ICS import into a calendar (via `events.import`).
- Secondary time zone column in day/week views (setting).
- Recently deleted: local list with restore (from the stored JSON).

## 4. Editor & people leftovers

- Date picker (small month) and time list (issue 23).
- Custom repeat rule dialog (as the web's "Custom…").
- Move an event to another calendar of the same account (`events.move`).
- Note with an RSVP answer; rooms by name/address; find a time (`freebusy.query`).

## Verification

- Unit/mock tests for each logic piece; full three checks before every commit.
- Window checks via ui-testing build with screenshots compared to the web's
  screenshots in Playwright; writes only against the test account
  (`make_test_cache.py`, one-account folder), e-mails unticked, events named "AT …".
- Existing e2e scripts re-run at the end (`e2e.py`, `drag.py`, `ed.py`, …).
- Report states what was tested how, and what was not (e.g. notifications and tray
  checked by hand on this desktop only).
- End: push `parity-push`, `gh pr create`, wait for CI green, Codex review
  (`codex exec -m <model from memory> -c model_reasoning_effort=xhigh -s read-only`,
  stdin `/dev/null`), post it, fix or file findings, reply on the PR.

Scope is large; items not reached are left in `plans/` and as issues, and the report
says so.

## Outcome (2026-12-22)

Done: parts 1 and 2 entirely except translation of Rust strings (Slint 1.18 has no
`tr!` for Rust) and dark-theme event colours (would need the web account's theme
changed); part 3 search, own calendars, export, secondary zone; part 4 date and time
pickers. Left as issues: .ics import, recently deleted, custom repeat rules, moving an
event to another calendar, a note with an RSVP, rooms, find a time, opening the event
from a notification. Details in `plans/m2-remaining.md`, `plans/m5-desktop.md`,
`plans/m7-calendars.md`.
