# M7 (calendar management and the rest) — part done on branch `parity-push`

## Done

1. **Search** (`core/search.rs`): `/` or the Search button; every word in the title,
   place, description or guests; events of every account's ticked calendars, two years
   back and ahead, from the cache (offline, nothing sent to Google). Results as the
   web's: a schedule with the year, from today; at most 1000, each listed once.
2. **Own calendars**: create (from the account's `+`), colour (the web's 24, in its
   order), rename, delete (not the main one; asked twice); "Display this only".
   `tools/e2e/calendars.py`. Google's calendar-list changes leave out a calendar's new
   name, so a rename forgets the list's sync token.
3. **Export** a calendar as .ics (`core/ical.rs`) into Downloads, under a safe name.
4. **Secondary time zone** in the settings; its hours beside the main ones.

## Left

- Importing .ics files (needs an iCalendar reader with VTIMEZONE; `events.import`).
- Recently deleted with restore (a local list; a new cache table, which
  `tools/e2e/make_test_cache.py` must then clean too).
- Sharing a calendar (ACL), world clock, print.
