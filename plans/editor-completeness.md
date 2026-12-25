# Editor completeness: custom repeat rules, moving events, opening from a notification

Branch `editor-completeness` (made from `main` after v0.2.0). Plan written 2026-12-22;
this file is meant to be enough to start in a fresh session.

## Context

v0.2.0 brought the app close to the web interface (PR 42). The owner chose this as the
next PR: the editor is the part used most, and three gaps remain there, each an open
issue:

1. **Custom repeat rules** (#37): the editor can only offer six fixed rules. A rule
   it does not know is kept ("As it repeats now") but cannot be made or changed.
2. **Moving an event to another calendar** (#38): for an existing event the editor
   shows the calendar as plain text.
3. **Clicking a notification opens the event** (#41): notifications (v0.2.0) offer no
   action.

Read first: `AGENTS.md` (rules, testing, the etag rule, Slint lessons), `README.md`.
Then the code named below. Follow every working rule in `AGENTS.md`: granular commits
with reasons, dead ends committed, the three checks before each commit (never piped),
a test for new logic, writes to Google only with the test account in a one-account
folder, ask before pushing, Codex review of the PR.

## What the web does (read in its editor, 2026-12-22, light theme, 12-hour clock)

Repeat list of a new event starting Tuesday 22 December 2026:
`Does not repeat`, `Daily`, `Weekly on Tuesday`, `Monthly on the fourth Tuesday`,
`Annually on December 22`, `Every weekday (Monday to Friday)`, `Custom...`.

"Custom recurrence" dialog (Cancel / Done):
- **Repeat every** [number with up/down] [unit: day | week | month | year]
- for **week**: **Repeat on** — seven round toggles S M T W T F S (labels Sunday ...
  Saturday), the start's weekday preselected;
- for **month**: a second list `Monthly on day 22` | `Monthly on the fourth Tuesday`;
- **Ends**: radio `Never` | `On` [date, default three months after the start] |
  `After` [number] `occurrences` (default 13).

Also seen: the end-time list of the web starts at the start itself ("11:30am (0 mins)")
and goes on past midnight in half hours ("12:00am (12.5 hrs)" ... "11:00am (23.5 hrs)").
Ours (v0.2.0, `time_choices` in `gui.rs`) starts a quarter after the start and stops at
23:45. Optional small fix in this PR.

## 1. Custom repeat rules (#37)

### Where things are
- `crates/app/src/editor.rs`: `REPEAT_NONE` … `REPEAT_CUSTOM` (choices of the list,
  index = position), `repeat_rules(choice, start, kept)` (choice → RRULE lines),
  `form_of` (line ~230: the choice is found by comparing
  `repeat_rules(choice, …)` with the event's rule, else `REPEAT_CUSTOM`), `Kept`
  (`recurrence` keeps the event's own lines), `fields()` writes `"recurrence"`.
- `crates/app/ui/app.slint`: `repeat-row := EditorRow` with a `Choice`; options switch on
  `editor-custom-repeat` (adds "As it repeats now"). `EditorForm.repeat: int`.
- `crates/core/src/recurrence.rs`: expansion uses the `rrule` crate; helpers
  `split_dates`, `end_series_before`, `remaining_series`, `shift_weekdays`.
- Tests on repeat choices in `editor.rs` (`common_rules_and_reminders_are_recognised`,
  around line 1095–1130 and 1480–1530).

### Design
- New pure module `crates/core/src/repeat.rs`:
  - `struct Repeat { freq: Freq (Daily|Weekly|Monthly|Yearly), interval: u32 (1–99),
    weekdays: Vec<Weekday> (weekly), monthly: MonthlyBy (DayOfMonth | NthWeekday(n, wd)
    incl. last = -1), end: End (Never | Until(NaiveDate) | Count(u32 1–730)) }`.
  - `Repeat::to_rrule(&self, start: NaiveDate) -> String` and
    `Repeat::parse(line: &str) -> Option<Repeat>` for the subset the dialog can show;
    anything else (BYSETPOS, BYHOUR, several RRULEs, RDATE/EXDATE beyond what the
    series already has) → `None`, so the editor keeps the rule as it is (today's
    `REPEAT_CUSTOM` behaviour must stay for those).
  - `describe(&Repeat, start) -> String` in the web's words for the list's
    "custom" entry ("Every 2 weeks on Monday, Thursday", "Monthly on the fourth
    Tuesday, until 31 March 2027", "Daily, 10 times").
  - UNTIL: for a timed event write `UNTIL=YYYYMMDDT235959Z` of the end date in the
    event's zone converted to UTC (as `end_series_before` does); for an all-day event
    `UNTIL=YYYYMMDD`. Check what Google returns after saving with `patch` (the test
    build command) before settling.
  - Tests: round trip for each shape; parse of rules Google writes for the web's choices
    (`FREQ=MONTHLY;BYDAY=4TU`, `FREQ=WEEKLY;WKST=SU;BYDAY=MO,TH;INTERVAL=2`,
    `COUNT=13`, `UNTIL=…Z`); refusal of unsupported parts; "fourth"/"last" weekday of a
    month (day 22–28 → 4th, day ≥ 29 or the last such weekday → also offer `-1`, as the
    web does: check in the web for a start on the 29th–31st).
- List entries as the web words them, from the start date: `Weekly on Tuesday`,
  `Monthly on the fourth Tuesday` (the web's monthly default is the n-th weekday, ours
  is "same day": switch to the web's and keep recognising `FREQ=MONTHLY` alone as the
  day-of-month rule it already is), `Annually on December 22`. The labels come from
  Rust (`editor-repeat-labels: [string]`), not fixed in `.slint`, since they depend on
  the date; they change when the start date changes (`start_edited` in `gui.rs`).
- `Custom...` as the last entry opens a card **inside the editor card** (an overlay
  like the date picker of v0.2.0, `picker` in `app.slint`: not a `PopupWindow`, which
  takes the keyboard away), filled from the current rule or the start. Done sets the
  form's rule (`EditorForm` gets `custom-rule: string`, the RRULE line) and the list
  shows its description as the chosen entry; Cancel leaves the list as it was.
- Esc closes the card before the editor (add it to the order in the `keys` FocusScope;
  see "Slint: what we learned" in `AGENTS.md`).
- "This and following" and "all" for a series already handle a changed rule
  (`plan_form` → `editor::for_series` / `following_series`); check that a custom rule
  with COUNT on "this and following" counts from the split (`remaining_series`).

### Checks
- Unit tests above; `editor.rs` tests for the new labels and for keeping an unknown rule.
- Window: demo data (`tools/demo/make_demo_cache.py`), screenshots of the list and the
  card next to the web's (Playwright, a new event's editor, closed without saving).
- Google (test account): extend `tools/e2e/ed.py` with a step that makes
  "every 2 weeks on Mon and Thu, 5 times" and one "monthly on the fourth Tuesday until
  a date", and checks the rule and the occurrences at Google; undo; clean up.

## 2. Moving an event to another calendar (#38)

### Where things are
- Editor for an existing event: `save_editor` → `Saved` → `send_form` → `plan_form`
  (`gui.rs` ~1317) → `send_edit` → `Command::EditEvent { edit: Edit::… }`; the window
  queues `Pending { undo }` and matches answers in order (`change_finished`). Every
  write command must be answered exactly once (`AGENTS.md`).
- `Edit` enum and `edit_event` in `worker.rs` (~136, ~1267); `GoogleClient::patch_event`
  in `crates/google/src/client.rs` (~440).
- The calendar row of the editor (`app.slint` ~3928): `Choice` for a new event
  (`editor-calendars`, `draft-calendar`), plain text for an existing one
  (`editor-calendar-name`).
- `Target` (`gui.rs` ~909): account, calendar, event id, etag, occurrence.

### Google's rules (check against the API reference before coding)
- `POST calendars/{calendarId}/events/{eventId}/move?destination={id}` with
  `sendUpdates`; returns the moved event (same id). Only within one account (same
  token). Only `eventType` "default". A single occurrence of a series cannot be moved,
  only the whole series (moving the master moves its changed occurrences too). The
  account must be the organiser and may write to both calendars.
- No If-Match on move (verify). To keep the rule "never overwrite silently": fetch the
  event first and compare its etag with `Target.etag`; if it differs, treat as
  `ApiError::Changed` (sync and the dialog, as `written()` does).

### Design
- Editor: for an existing event whose account owns it and that is not a single
  occurrence, the calendar row becomes a `Choice` of that **account's** writable
  calendars (other accounts are not offered: a move across accounts would be delete +
  create, losing guests' answers; leave it for later). For an occurrence of a series
  the choice appears only when "All events" will be chosen — simplest: offer it, and
  if the user picks another calendar and then "This event", say in the dialog that
  only a whole series can move (as the web does: check its wording).
- Order of writes: first the field changes (existing `Edit`), then the move — as one
  new `Edit::Move { event_id, etag, destination, changes: Option<Value> }`, so the
  queue gets one answer. Worker: etag check → patch (if changes) → move → apply the
  answer to the cache: remove from the old calendar (`store.remove_event`), apply into
  the new (`store.apply_event`); for a series also move its stored occurrences (they
  belong to the master's calendar: re-fetch the destination calendar's events or move
  the rows in the store; a store function with a test).
- Undo: `UndoKind::Move { event_id, back_to, changes }` — move back, then patch back.
- The remembered "new event calendar" setting is not touched by a move.
- Guests: moving changes the organiser; ask about e-mails as for any change with guests
  (the existing `ask_edit_scope` flow) and pass `sendUpdates`.

### Checks
- Mock-server tests for the client call and for the worker's order (etag check, patch,
  move, cache) where the worker can be tested; store test for moving rows.
- Google (test account): the test account has one calendar; create a second one in the
  script (as `tools/e2e/calendars.py` does, named "AT …", deleted at the end), move a
  plain event and a series there and back, undo, clean up. New script
  `tools/e2e/move.py`; add it to the table in `AGENTS.md`.

## 3. Clicking a notification opens the event (#41)

### Where things are
- `worker.rs` `notify_desktop` sends `Notify` (returns the notification's id, `u32`,
  which is ignored today); the bus connection is kept in `Worker.bus`.
- `gui.rs` `rebuild_reminders` / `fire_reminders`, `Upcoming { at, key, title, body }`.
  `key` holds account, calendar, event id, occurrence start and time.
- Opening details today: `ui.on_event_clicked(instance)` with an index valid only until
  the next redraw (`AGENTS.md`: anything that outlives a redraw must carry identifiers).

### Design
- `Command::Notify` carries the event's identifiers (account, calendar id, event id,
  occurrence start). Send the action `["default", "Open"]` with the notification; keep
  `id → identifiers` in the worker (bounded: forget after a day, at most a few hundred).
- In `instance.rs`/worker: subscribe to `org.freedesktop.Notifications.ActionInvoked`
  (match rule on the session bus, zbus `MessageStream` or a proxy) and on `"default"`
  post to the window: show the window (`ui.show()`, as `Activation::activate` does),
  go to the occurrence's day (`View::show`), then find the instance on screen by
  identifiers (`targets` holds account, calendar, event id, start) and open its
  details as `on_event_clicked` does. A new `View::open_event(...)` with a pure helper
  that finds the index, with a test.
- Hints: keep `desktop-entry`; add `resident: false`. If the service lacks the
  "actions" capability (`GetCapabilities`, already read), send none.

### Checks
- Unit test for finding the instance by identifiers.
- Live: demo copy with a reminder a minute ahead (see how v0.2.0 tested notifications:
  `dbus-monitor` on `Notify`), then emit the action by hand with
  `gdbus emit --session --object-path /org/freedesktop/Notifications --signal
  org.freedesktop.Notifications.ActionInvoked <id> default` and check by screenshot
  that the details card opens. Clicking a real notification is for the owner to try.

## Order of work and commits

1. `core/repeat.rs` with tests → commit.
2. Editor list labels from Rust, monthly default as the web's → commit.
3. Custom card in the editor → commit; window screenshots vs the web.
4. `ed.py` steps against Google → commit.
5. Move: client call + mock test → commit; store move of rows + test → commit;
   `Edit::Move` + worker + undo → commit; editor choice → commit; `move.py` → commit.
6. Notification action → commit; live check.
7. (Optional) end-time list as the web's → commit.
8. README features table ("Custom repeat rules" ✅, new row for moving events),
   `plans/m3-editing.md` / `plans/m5-desktop.md` "left" lists, this file's outcome.
9. Regression: the e2e scripts in `AGENTS.md`'s table (fresh one-account folder from
   `tools/e2e/make_test_cache.py`; `ed.py … clean` between scripts that leave events).
10. Ask the owner before pushing; then PR (no "Generated with" line), CI green, Codex
    review (`codex exec -m <most capable from codex debug models>
    -c model_reasoning_effort=xhigh -s read-only … < /dev/null`), post it, fix or file
    each point, answer on the PR. The git remote is named `GitHub`.

## Verification summary for the report

Say per item what was tested how: unit/mock tests, demo screenshots compared with the
web, scripts against the test account, live D-Bus checks; and what was not (a real click
on a notification, moves across accounts, which are not offered).

## Outcome (2026-12-25)

All three parts and the optional end-time list are done, each committed with its
checks:
- Custom repeat rules: `core/repeat.rs`; the list worded as the web's (monthly is now
  the n-th weekday); the card; `ed.py` steps passed against Google. Google stores a
  rule's parts in an order of its own, so rules are compared part by part.
- Moving: `Edit::Move`, store and client calls, undo; `move.py` passed against Google.
  Google gives a moved event a new version after answering the move; the undo
  compares with the version the following sync brings.
- Notification click: actions and the ActionInvoked signal; checked with a simulated
  click, not a real one.
- End-time list from the start, past midnight.
