# M2 (browsing parity) — what is left

Done so far: day, custom (2–7 days), week, month, schedule and year views; the list of
views as a menu; calendar tick boxes; the event details card with the event's own time
zone; the sidebar's small month; go to date; the `?` shortcuts list; background sync;
remembered series occurrences; settings for theme, first day of the week, 12/24-hour
clock, custom view length and zoom; the app reopens on the last view; a day's full list
behind "N more" in the month view.

What the design (`plans/i-want-to-create-deep-hamster.md`, milestone M2) still asks for.
None of it depends on later milestones.

## Views and navigation

- Done on `parity-push`: the schedule grows when scrolled to its end and shows the
  present moment as a red line; bars that go on into another week are cut square; sync
  when the window comes to the front (winit's Focused event, at most once a minute).

## Settings

- Done on `parity-push`: week start and time format are taken once from the first
  account's Google settings. The time zone is not (the computer's is used).
- The editor's time fields are 24-hour whatever the time format.

## Time zones

- Display zone is the computer's (`local_zone`); a setting to choose it is open.
- Secondary time zone and world clock are M7.

## Look

- Done on `parity-push`: calendar colours in the web's modern palette
  (`core/colors.rs`, read from the web's colour menu); hour labels "1 PM" for the
  12-hour clock.
- Event colours tuned for the dark theme.
- **Strings from Rust** ("All day", "Until …", month and weekday names, messages) are
  not yet marked for translation; the `.slint` side is. Slint 1.18 has no `tr!` for
  Rust, and no translation is set up yet.
- Renderer choice (OpenGL vs CPU, memory) was left open in M0 "until M2": measure with the
  real app and decide.

## Robustness

- Cache compaction after account removal: confirmed once by the owner on the real cache.
- Done on `parity-push`: shortcuts checked against the web's `?` dialog (c, Shift+C, q,
  Ctrl+Z, Ctrl+/ added; its words and groups). Not taken: `/` (until search exists),
  Ctrl+P, the side-panel and screen-reader keys.
