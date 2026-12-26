# gcal-client

Google Calendar native desktop client, behaves just like Google calendar web interface but supports multiple Google accounts 
natively, just like the mobile Google Calendar app does.

Written in Rust with Slint, GPLv3, Linux first. It is open source: every user signs in with
their own accounts.

Read first: `README.md` (what it does, how to build and run), then
`plans/i-want-to-create-deep-hamster.md` (design, decisions, milestones M0–M9). The other
files in `plans/` say what is done and what is left of each milestone; open gaps are
GitHub issues.

## Decisions that stand

Made by the owner; do not reopen them without being asked.

- Pure-Rust native UI with Slint. No web view, no Electron.
- Look and behaviour follow the web app as closely as is legal: same layout, shortcuts
  and wording; no Google logos or product names in the app's own name.
- An event that is in two accounts is shown twice. Settings are app-wide and local.
- Offline is view-only: no change is kept for later.
- New events go to the calendar used last. A feature Google offers no API for is handed
  to the browser.
- The app talks to Google only: no telemetry, crash reports or update checks.
- The Google sign-in key is never in the repository (Google's terms forbid it). Google
  verified the project on 2026-12-21. Releases carry a key of their own (a second
  Desktop client of that project), built in at compile time from the repository's
  GitHub secrets `GCAL_CLIENT_ID` and `GCAL_CLIENT_SECRET` (`built_in_key` in
  `crates/app/src/main.rs`). Each developer has their own key in
  `~/.config/gcal-client/client.toml`, which takes precedence over a built-in one.
- The homepage (https://www.vaclavsisl.cz/projects/gcal-client) and the privacy policy
  (…/privacy) are on the owner's own domain, as Google's review requires, and are kept
  in the owner's website repository (`VS-des-website`), not here. A change of what the
  app reads from Google or keeps needs a change of the policy there.
- Packaging: an AppImage, published as GitHub releases and updated through Gear Lever,
  and a Flatpak (2026-12-26): a `.flatpak` file on each release that takes its updates
  from the app's own signed repository on this project's GitHub Pages, at
  `https://flatpak.vaclavsisl.cz/repo/` (`packaging/flatpak/`,
  `.github/workflows/release.yml`). Not on Flathub: its rules forbid AI-written
  manifests and AI-made pull requests, and its builds could not carry the sign-in key.
  The repository's address and signing key must never change (see
  `packaging/flatpak/README.md` for how to move either).
  English, with every string in `.slint` marked `@tr`.

## Working rules

**Git**
- Work on a branch, never on `main`. Make granular commits as you go, one per working
  step, each with a message that explains why.
- Commit dead ends and their fixes too (what was tried, the error, what replaced it), so
  the history shows the path. Never squash.
- Pictures and other binary files are kept with Git LFS (`.gitattributes`); run
  `git lfs install` once in a new clone.
- Ask before pushing. Pull requests are merged with a merge commit.
- Everything reaches `main` through a pull request, and every pull request gets a Codex
  review before it is merged, however small it is:
  1. CI must be green.
  2. Run a Codex review of the pull request's diff (read-only; Codex has no network
     access, so it only writes the review), with the most capable model Codex offers
     at "xhigh" reasoning (`codex debug models` lists them; in November 2026
     `codex exec -m gpt-6.2-astra -c model_reasoning_effort=xhigh -s read-only`, with
     stdin from `/dev/null`, or it waits for input). "max" took over 20 minutes for a
     medium-sized pull request.
  3. Post the review, as Codex wrote it, as a comment on the pull request.
  4. Fix each finding on the branch, or file it as a GitHub issue if it is to wait, and
     answer on the pull request with what was done about each.

**Secrets and real data**
- Never print, paste or commit the contents of `~/.config/gcal-client/client.toml` or
  anything from the keyring.
- The developer's cache (`~/.local/share/gcal-client/cache.db`) holds real calendars.
  Read it only when needed, and never write to it from a script.
- Never run anything that writes to Google against the developer's own accounts. Writes
  are tested with a dedicated test account only (see "End to end" below).

**Checks before every commit**

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Do not pipe these into `tail` or `grep` when deciding whether they passed: the pipe hides
the exit status (this once let a failing commit through). CI runs the same three on pull
requests.

**Releases**
- A release is a tag `v<version>` on `main`, with the same version in `Cargo.toml`
  (`[workspace.package]`), and an entry for it in the metainfo's `<releases>`. The
  release workflow builds an AppImage and a Flatpak for x86_64 and for aarch64 (each on
  a runner of its own processor), checks that each starts and, on a tag, that it has
  the sign-in key built in, and attaches them and the AppImages' `.zsync` files to a
  GitHub release. After that it deploys the signed Flatpak repository to GitHub Pages.
  Only the owner tags.
- The AppImages are also built for every change that reaches `main` (kept with the run,
  not published), not for pull requests: it takes a quarter of an hour. A pull request
  that changes `packaging/` or the release workflow gets a build started by hand on
  its branch (Actions → Release → Run workflow) before it is merged.
- The file names `gcal-client-<version>-<arch>.AppImage` and the update information in
  the workflow belong together, per processor: Gear Lever finds new versions by them.
  Change neither without the other.

**Reporting**
- Say plainly what was tested and how, and what was not. "Compiles" is not "works".
- New logic gets a test. A bug gets a test that fails without the fix.

## Layout

| Path | What is there |
|---|---|
| `crates/core` | No I/O. `model` (events, calendars), `recurrence` (expanding series, cutting and splitting them), `week` / `month` / `schedule` (layout of the views), `text` |
| `crates/google` | `auth` (browser sign-in with PKCE, token refresh), `client` (Calendar API: list, insert, patch, delete, instances, the calendar list; People API: search), `config`, `Permission` (the scopes) |
| `crates/store` | SQLite cache: accounts, calendars, events (each with its complete JSON), sync tokens, settings. Migrations by `user_version` |
| `crates/sync` | Full and incremental sync of one account, with progress |
| `crates/app/src/main.rs` | Entry point and the small command line |
| `crates/app/src/gui.rs` | The window's logic: what is shown, and planning of every change (`plan_deletion`, `plan_drag`, `plan_form`) with its undo |
| `crates/app/src/editor.rs` | The editor's form: fields ↔ Google's resource, and what to send for a change. No window, no network |
| `crates/app/src/worker.rs` | Background thread: sign-in, sync, and every write to Google |
| `crates/app/ui/app.slint` | The whole window |
| `tools/e2e` | End-to-end scripts that drive the window against a test account |
| `packaging` | The icon, the launcher's entry, the AppStream metadata, and the script that packs the AppImage |
| `packaging/flatpak` | The Flatpak's manifest, its build script, the repository's public key, and how the repository works |
| `screenshots` | The README's pictures, taken by `tools/demo` |
| `tools/demo` | Made-up data (two accounts, no real ones) and the script that takes the README's screenshots from it; the script that drives the demo video for Google's review, and the one that blurs it |
| `plans` | Design and per-milestone plans, and the owner's checklist for Google's review (kept off the website) |
| `spikes` | Throwaway experiments from M0; not part of the workspace's product |

## How it hangs together

- The window's thread never waits on the network. It sends a `Command` to the worker;
  the worker posts back into the window's event loop.
- A write goes to Google first; the cache is then updated from Google's answer, and the
  window redraws from the cache. Nothing is written to the cache in the hope that Google
  will agree.
- A change to an existing event carries the `etag` of the version the user saw
  (`If-Match`). A change made elsewhere is then refused (HTTP 412), the calendar is
  synced, and a dialog says so. Never overwrite silently. This is the rule for new
  code; it does not hold everywhere yet: an occurrence of a series that was never
  changed has no cached version and is written without one (issue 7), and so is the
  repair after a failed split. Creating an event has nothing to compare with.
- Writes run one at a time, in the order sent, under the same lock a sync holds. The
  window keeps what it sent in a queue (`pending`) and matches the worker's answers
  against it in order. Every write command must therefore be answered exactly once,
  whether it succeeded or not.
- The store keeps each event's complete JSON. Send only the fields that changed (see
  `editor::diff`), so that what the app does not understand stays untouched.
- Repeating events: the cache holds the series and its changed or cancelled occurrences;
  occurrences are worked out for the range on screen (`Series`). A change asks "this /
  this and following / all": one occurrence is an event of its own, found at Google by
  its original start; "following" cuts the series and creates a second one.
- Times: instants are UTC, the display zone is the computer's. Arithmetic on days is
  done on the local clock (so a move keeps the time of day across a clock change), and
  for a series on the series' own zone.
- Input from Google is not trusted: calendars shared by strangers are among it. No
  slicing of such text at byte positions, no unbounded expansion of repeat rules.

## Slint: what we learned

- Never replace a list model; patch its rows (`patch()` in `gui.rs`). Replacing the model
  of a few hundred events drops to 12–15 frames per second.
- Cards that are typed into are overlays inside the window, not `PopupWindow` (which
  takes the keyboard away from the text field).
- One `FocusScope` (`keys`) handles the shortcuts. Whatever is open on top must take all
  keys before the calendar's shortcuts are looked at; add a new card to that order.
- Rust refers to what is on screen by an instance index that is only valid until the
  next redraw. Anything that outlives a redraw (the editor, a pending question) must
  carry the event's identifiers, not the index. Drags compare `generation`.
- A dragged element moves under the pointer, so measure a drag in window coordinates
  taken at the press (`absolute-position` + `mouse-x/y`), not inside the element.
- A `TextInput`'s `text` binding breaks once the user types; report edits with
  `edited` and rebuild the card (`if visible:`) to start fresh.
- Touchpad pinch reaches the app on macOS only (winit); on Linux the gesture for zoom
  is Ctrl + scroll.

## Testing

**Unit and mock-server tests** (`cargo test`): logic in `core` and `editor.rs`, the
planning functions in `gui.rs`, the API client and the sync against `wiremock`.

**Driving the window.** A build with Slint's test server lets a script read the element
tree, click, drag, type and take screenshots:

```sh
SLINT_EMIT_DEBUG_INFO=1 cargo build --features ui-testing -p gcal-client --target-dir target/uitest
# Under another name, so that stopping it cannot stop the owner's running app:
cp target/uitest/debug/gcal-client <scratch folder>/gcal-uitest
SLINT_MCP_PORT=8766 XDG_DATA_HOME=<data folder> <scratch folder>/gcal-uitest
```

The scripts in `tools/e2e` show how to talk to it (JSON-RPC over HTTP at `/mcp`). Things
to know: an element query returns each element once per path to it (deduplicate); only
elements with an accessible role are found, and a press goes to an element's centre, so
empty places and thin handles cannot be pressed; keys cannot be sent with Ctrl held;
elements scrolled out of view are not found. Look at the screenshots: a check that
passes for the wrong reason is worse than none.

To look at the window without a sign-in key, also point `XDG_CONFIG_HOME` at an empty
folder: nothing can then be sent to Google, and every change fails with a dialog. This
holds for local builds only, which have no key built in (`--version` says so); a
released AppImage has one. The
keyring is still the real one, whatever the folders: removing an account in a test app
(or `logout`) deletes the owner's real sign-in. Never do that in a test.

**End to end, against Google.** Only with the test account the owner has set aside for
this; ask the owner which one it is. It must be signed in to the app once (by the owner,
in the browser), and it must be an account made for testing: the test app can reach
every calendar that account has access to, so no real calendar may be shared to it with
write access.

```sh
# Every step runs only if the one before succeeded (&&): nothing may reach Google
# unless the one-account folder was made and is the one in use.
#
# 1. A data folder that knows the test account and no other. It prints the calendars
#    the account can reach: read that list.
python3 tools/e2e/make_test_cache.py <test account> <data folder> &&
export XDG_DATA_HOME=<data folder> &&
# 2. The event a script starts from, dated in the current week, created with the test
#    build's `insert` (account, calendar, file).
python3 tools/e2e/fixture.py series <scratch folder>/fixture.json &&
<scratch folder>/gcal-uitest insert <test account> <test account> <scratch folder>/fixture.json &&
# 3. The app, and the script that drives it.
{ SLINT_MCP_PORT=8766 timeout 300 <scratch folder>/gcal-uitest & } &&
python3 tools/e2e/e2e.py <screenshot folder> <data folder>/gcal-client/cache.db
```

As a second guard, `insert` refuses to run on a cache that holds more than one account,
which the real one usually does.

The test build also has `patch <test account> <calendar> <event id> <file>`: it sends
the changes in the file as that account and prints Google's answer, for finding out
what Google does with a change before the window is taught to make it. It runs on a
one-account folder only, and sends no e-mail unless `--email` is added (between the
owner's two test accounts only).

| Script | Covers | Needs first |
|---|---|---|
| `e2e.py` | create, delete, undo; a series: this / following / all | the `series` fixture |
| `drag.py` | move by dragging, undo | the `plain` fixture |
| `sdrag.py` | dragging occurrences: this / all / following | the `series` fixture |
| `ed.py` | the editor, also on a series | the `series` fixture |
| `quick.py` | quick create and its undo | — |
| `rsvp.py` | guests in the details, answering, changing an event with guests | the `invite` fixture (`fixture.py invite <file> <test account>`) |
| `rsvp_series.py` | answering an invitation to a repeating event: this event / all events | the `invites` fixture (`fixture.py invites <file> <test account>`) |
| `guests.py` | guests in the editor, the question about e-mails | — |
| `meet.py` | a Google Meet link: create, remove, undo | — |
| `subscribe.py` | adding a calendar to the account's list and taking it off (a public holiday calendar), a refused one | — |
| `calendars.py` | a calendar of the account's own: create, colour, rename, delete (named "AT cal") | — |
| `move.py` | moving an event and a series to another calendar of the account, undo, the refusal for one occurrence (makes and deletes "AT move cal") | the `plain` and the `series` fixtures |
| `zoom.py` | zoom through the settings | — |
| `perms.py` | the settings' list of what the account allows (reads only; "Allow" is not pressed) | — |
| `pair.py` | an invitation between two test accounts, from both sides: invite, answer, rename, delete | a second test account and a second test app (below) |

`pair.py` drives two test apps at once, each on a one-account folder of its own: the
organiser's on port 8766, the guest's on 8767 (`pair.py <screenshots> <organiser's
cache.db> <guest's cache.db>`). Both accounts must be test accounts of the owner's. Each
must accept invitations from the other: in Google Calendar's settings on the web, "Add
invitations to my calendar" set to "From everyone", or the other account known to it;
otherwise Google keeps an invitation sent without e-mail out of the guest's calendar.
A change reaches the other account some seconds late, so the script refreshes every
ten seconds while it waits. Before it writes anything it makes sure that each app works
on the cache it was given; if a step fails after the event was created, it deletes the
event again and ends with an error.

Each script that needs a fixture uses it up or changes it: insert a fresh one before
each. `ed.py … clean` deletes what the scripts left behind: every event on the month on
screen whose title starts with "AT " (so the owner must not keep events named like that
in the test calendar); it does not look at other months.

The fixtures and the checks are for the week with today in it (`MONDAY` in
`common.py`), which is the week the app opens on. `common.py` holds what the scripts
share. Known limits: `ed.py` types an end time of 23:30 for an event created "now", so
it fails late in the evening; a run across midnight on Sunday mixes two weeks; the
fixtures are at 09:00 UTC, which in time zones far west of UTC is still Sunday, so
there the series does not start in the week on screen.

Rules for these runs:
- Always with `XDG_DATA_HOME` on the one-account folder, never on the real one.
- Stop the test app with `pkill -x gcal-uitest`. `pkill -f` matches the shell that runs
  the script, and the name `gcal-client` would stop the owner's own app.
- Leave the test calendar as it was found. Events of the scripts are named "AT …";
  anything else in it is the owner's.
- The Undo offer lasts ten seconds, so a script must not wait longer before pressing `z`.
- Add a step to these scripts for every new kind of write.
- No e-mail may leave a test: every question about sending e-mails is unticked before
  it is confirmed, in clean-up too. Guests are made-up addresses (`@example.com`).
  The one exception, allowed by the owner: `pair.py`, whose guest is the owner's second
  test account, and which with `--email` lets Google e-mail that guest (an invitation,
  an update, a cancellation). The app cannot read mail, so whether they arrived is for
  the owner to look up in the guest's inbox.
- The app opens on the view it was closed with; a script that needs a view picks it.

Not covered by any test yet: Google failing or being slow, and the gestures the test
server cannot make (issue 9).

## Style

- Code comments say why, in plain sentences. No comment that repeats the code.
- User-facing text is plain English without jargon; errors say what happened and what
  the user can do.
- Keep dependencies few; the UI uses the app's own small components (`TextButton`,
  `Field`, `Choice`, ...) rather than a widget set.
