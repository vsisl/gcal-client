"""Drives the test app through the demo video for Google's review, step by step, while
the owner records the screen. The steps and the rules are in plans/google-review.md,
"The second video".

usage: video.py <screenshot folder> <cache.db of the data folder> <test account>
                <contact letters> <other-contact letters> <Workspace account>
                <colleague letters>

The letters are the first letters of a saved contact and of an "other contact" of the
test account, and of a colleague in the Workspace directory: typed into the guests
field, they bring up the suggestion the video must show.

Start the test build (AGENTS.md, "Driving the window") on a NEW, EMPTY data folder, so
that the window opens without an account and the sign-in is part of the video:

    SLINT_MCP_PORT=8766 XDG_DATA_HOME=<new folder> <scratch folder>/gcal-uitest

Every pause waits for Enter in this terminal, so the owner sets the pace: answer
Google's pages in the browser, show the change in Google Calendar on the web, then
press Enter here and, within 3 seconds, click the top bar of the app's window (the app
takes keys only while its window is the active one).

What it writes goes to the test account only: an event "AT demo event" that it deletes
again, and a public holiday calendar that it takes off the list again. Before each
write it makes sure that the app on the port works on the cache given here and knows the
test account only. With the Workspace account it only reads: every editor opened for it
is closed without saving. It never presses "Remove account": the keyring is the real
one. If it stops after the event was made, it says so: delete the event by hand.

The screenshot folder is for checking the run; keep it outside the repository, as the
pictures show real names.
"""
import atexit
import json
import sqlite3
import sys
import time

sys.path.insert(0, __file__.rsplit("/", 2)[0] + "/e2e")
from common import *  # noqa: E402

if len(sys.argv) != 8:
    sys.exit(__doc__)
TEST, CONTACT, OTHER, WORKSPACE, COLLEAGUE = sys.argv[3:8]
if TEST.lower() == WORKSPACE.lower():
    sys.exit("video: the test account and the Workspace account must differ; only the test account is written to")
TITLE = "AT demo event"
RENAMED = "AT demo event, renamed"
HOLIDAYS = "en.usa#holiday@group.v.calendar.google.com"
GUESTS_HINT = "ann@example.com, bob@example.com"
CALENDAR_HINT = "ann@example.com"
END, BACK = "\uf72b", "\u0008"


def pause(what):
    # The app takes keys only while its window is the active one, and pressing Enter
    # here makes this terminal the active one: so the click on the app comes after.
    input(f"\n>>> {what}\n    Then press Enter here, and within 3 seconds click the top bar of "
          "the app's window (where its close button is). ")
    for left in (3, 2, 1):
        print(f"    {left}…", end=" ", flush=True)
        time.sleep(1)
    print()


def rows(sql, *args):
    c = sqlite3.connect(f"file:{dbpath}?mode=ro", uri=True)
    found = c.execute(sql, args).fetchall()
    c.close()
    return found


def accounts():
    return [r[0] for r in rows("select email from accounts")]


def scopes(email):
    found = rows("select scopes from accounts where email = ?", email)
    return (found[0][0] or "") if found else ""


def calendar(cid):
    found = rows("select json from calendars where id = ?", cid)
    return json.loads(found[0][0]) if found else None


def setting(name):
    found = rows("select value from settings where key = ?", name)
    return found[0][0] if found else None


def same_app():
    """Stops unless the app behind the port works on this cache and knows the test
    account only: it writes the view it is switched to into its own cache and nowhere
    else (as pair.py checks). Nothing goes to Google; ends on the week."""
    for view, number in (("d", "0"), ("m", "2"), ("w", "1")):
        key(view)
        if not wait(f"the app writes to {dbpath}", lambda: setting("last_view") == number, 5):
            sys.exit("video: the app on the port does not work on the cache given; nothing was written")
    if accounts() != [TEST]:
        sys.exit(f"video: the app must know {TEST} only before a write; nothing was written")


def mine():
    """This run's event in the cache, by the id it got at Google, or None."""
    return next((e for e in events() if e.get("id") == made and e.get("status") != "cancelled"), None)


def only_item(prefix):
    """The one event on screen whose name starts so; stops if there are several, as
    the wrong one could be changed."""
    found = items(prefix)
    if len(found) != 1:
        sys.exit(f"video: {len(found)} events on screen start with {prefix!r}, expected one")
    return found[0]


made = None


@atexit.register
def left_behind():
    if made and mine():
        print(f"\nvideo: the event {mine().get('summary')!r} (id {made}) is still in {TEST}'s "
              "calendar: delete it by hand.")


def by_label(role, text):
    return [h for h in find(role) if label(h) == text]


def click(role, text):
    found = by_label(role, text)
    if not found:
        shot("missing-" + text[:30].replace(" ", "-"))
        sys.exit(f"video: nothing on screen is called {text!r} ({role})")
    call("click_element", elementHandle=found[0])
    time.sleep(0.6)


def must(what, cond, timeout=60):
    if not wait(what, cond, timeout):
        sys.exit(f"video: stopped, {what} did not happen")


def type_slowly(text):
    # About as fast as a person types: key() of the tests waits 0.3 s after each key,
    # which looked slow in the video.
    for ch in text:
        call("dispatch_key_event", windowHandle=W, text=ch)
        time.sleep(0.06)
    time.sleep(0.3)


def editor_closed():
    return not by_label("Button", "Save")


def close_editor():
    """Closes an editor without saving; a question about losing the changes is
    answered "discard" by a second Escape."""
    key(ESC)
    time.sleep(0.5)
    if not editor_closed():
        key(ESC)
        time.sleep(0.5)
    if not editor_closed():
        pause("The editor is still open: close it WITHOUT saving (Cancel / Discard).")


def suggest(letters):
    """Types letters into the guests field of the open editor, leaves the suggestions
    on screen for the viewer, then erases them."""
    click("TextInput", GUESTS_HINT)
    key(END)
    type_slowly(letters)
    if not wait(f"suggestions for {letters!r}", lambda: items("Suggestion: "), 15):
        pause(f"No suggestion came for {letters!r}: check the account and the permission, "
              "and stop the script (Ctrl+C) if it cannot be fixed.")
    time.sleep(1)
    shot("suggest-" + letters)
    pause(f"The suggestions for {letters!r} are on screen (with a picture, if the person has one).")
    click("TextInput", GUESTS_HINT)
    key(END)
    type_slowly(BACK * len(letters))


# Before anything: an empty data folder, so that nothing real is on screen and every
# write can only go to the account signed in during the video.
if accounts():
    sys.exit("video: the data folder already knows an account; start the test app on a new, empty folder")
pause("Start the screen recording (Ctrl+Shift+Alt+R) now.")

# 1. Sign-in of the test account: the consent page with every scope, then its picture.
click("Button", "Add account")
pause(f"Sign in as {TEST} in the browser. On the consent page open \"Show all\" if "
      "Google folds the permissions, show them, and allow them all.")
must("the test account is signed in", lambda: accounts() == [TEST], 120)
must("its first sync told what it allows", lambda: "calendar" in scopes(TEST), 60)
time.sleep(3)
shot("signed-in")
pause("The account and its picture are in the side panel.")

# 2. Writes, each followed by the same change in Google Calendar on the web.
# An event of an earlier, stopped run would be found in place of this run's: refuse.
if named(TITLE) or named(RENAMED) or items("AT demo"):
    sys.exit("video: an \"AT demo\" event of an earlier run is still there; delete it by hand first")
same_app()
key("c")
type_slowly(TITLE)
key(ENTER)
must("created at Google", lambda: len(named(TITLE)) == 1)
made = named(TITLE)[0]["id"]
must("shown", lambda: len(items(TITLE)) == 1, 20)
pause(f"Show \"{TITLE}\" in Google Calendar on the web (refresh the page).")

call("click_element", elementHandle=only_item(TITLE))
time.sleep(0.6)
key("e")
time.sleep(0.6)
type_slowly(RENAMED[len(TITLE):])
click("Button", "Save")
must("renamed at Google", lambda: mine()["summary"] == RENAMED)
pause("Show the new name on the web (refresh).")

before = mine()["start"]["dateTime"]
h = only_item(RENAMED)
p = json.loads(call("get_element_properties", elementHandle=h)["content"][0]["text"])
pos, size = p["absolutePosition"], p["size"]
# One column over: the next day at the same time, or on a Sunday (the week's last
# column) the day before. The block is a day wide unless another event overlaps it; then
# the drag is too short and is left to the owner.
step = -1 if date.today().weekday() == 6 else 1
call("drag_element", elementHandle=h, target={"x": pos["x"] + size["width"] * (0.5 + step),
                                              "y": pos["y"] + size["height"] / 2})
if not wait("moved at Google", lambda: mine()["start"]["dateTime"] != before, 30):
    pause(f"The drag did not move it (another event at that time?): drag \"{RENAMED}\" "
          "to the next day by hand.")
    must("moved at Google", lambda: mine()["start"]["dateTime"] != before)
pause("Show it on its new day on the web (refresh).")

call("click_element", elementHandle=only_item(RENAMED))
time.sleep(0.6)
key(DEL)
must("deleted at Google", lambda: mine() is None)
pause("Show on the web that it is gone (refresh).")

if calendar(HOLIDAYS):
    sys.exit("video: the holiday calendar is already on the list; take it off by hand first")
same_app()
click("Button", f"Add a calendar to {TEST}")
click("TextInput", CALENDAR_HINT)
type_slowly(HOLIDAYS)
key(ENTER)
must("calendar added at Google", lambda: calendar(HOLIDAYS) is not None)


def shown_name(c):
    return c.get("summaryOverride") or c.get("summary", "")


name = shown_name(calendar(HOLIDAYS))
time.sleep(3)
pause(f"Show \"{name}\" in the calendar list on the web (refresh).")
# The button is found by the name on screen: another calendar of the same name could be
# taken off in its place.
same = [r for r in rows("select json from calendars") if shown_name(json.loads(r[0])) == name]
if len(same) != 1 or len(by_label("Button", f"Remove calendar {name}")) != 1:
    sys.exit(f"video: more than one calendar is called {name!r}; take the holiday calendar off by hand")
click("Button", f"Remove calendar {name}")
click("Button", f"Remove {name} from the list")
must("calendar removed at Google", lambda: calendar(HOLIDAYS) is None)
pause("Show on the web that it is off the list (refresh).")

# 3. Suggestions from the contacts and the other contacts, in a new event's editor.
key("c")
type_slowly("AT demo guests")
click("Button", "More options")
suggest(CONTACT)
suggest(OTHER)
close_editor()
must("nothing was saved", lambda: not named("AT demo guests"), 5)

# 4. The Workspace account: its sign-in, the directory allowed in the settings, and a
# colleague suggested. Nothing is written with it.
click("Button", "Add account")
pause(f"Sign in as {WORKSPACE} in the browser and show its consent page "
      "(the directory is not asked for here).")
must("the Workspace account is signed in", lambda: WORKSPACE in accounts(), 120)
must("its first sync told what it allows", lambda: "calendar" in scopes(WORKSPACE), 60)
key("s")
click("Button", "Permissions…")
time.sleep(1)
shot("permissions")
click("Button", f"Allow Your organisation's directory for {WORKSPACE}")
pause("Show the directory's consent page in the browser and allow it.")
must("the directory is allowed", lambda: "directory.readonly" in scopes(WORKSPACE), 120)
time.sleep(1)
pause("The settings show the directory as allowed.")
key(ESC)

key("c")
type_slowly("AT demo directory")
click("Button", "More options")
# The suggestions come from the account of the event's calendar: the Workspace one. A
# calendar is listed by its address, or as "name · address" when it has another name.


def calendar_choice(account):
    return [h for h in find("Combobox") if label(h) == account or label(h).endswith(" · " + account)]


if not calendar_choice(WORKSPACE) and calendar_choice(TEST):
    call("click_element", elementHandle=calendar_choice(TEST)[0])
    time.sleep(0.6)
    choices = [h for h in find("ListItem") if label(h) == WORKSPACE or label(h).endswith(" · " + WORKSPACE)]
    if choices:
        call("click_element", elementHandle=choices[0])
        time.sleep(0.6)
if not calendar_choice(WORKSPACE):
    pause(f"Choose a calendar of {WORKSPACE} in the editor.")
    if not calendar_choice(WORKSPACE):
        sys.exit(f"video: the editor's calendar is not one of {WORKSPACE}")
suggest(COLLEAGUE)
close_editor()
must("nothing was saved", lambda: not named("AT demo directory"), 5)
pause("Stop the screen recording (Ctrl+Shift+Alt+R). Do NOT press \"Remove account\".")
print("Done. Blur the Workspace account's calendars and the colleagues' names with blur.py.")
