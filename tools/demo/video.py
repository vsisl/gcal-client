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
again, and a public holiday calendar that it takes off the list again. With the
Workspace account it only reads: every editor opened for it is closed without saving.
It never presses "Remove account": the keyring is the real one.
"""
import json
import sqlite3
import sys
import time

sys.path.insert(0, __file__.rsplit("/", 2)[0] + "/e2e")
from common import *  # noqa: E402

if len(sys.argv) != 8:
    sys.exit(__doc__)
TEST, CONTACT, OTHER, WORKSPACE, COLLEAGUE = sys.argv[3:8]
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
    time.sleep(2)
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
key("w")
key("c")
type_slowly(TITLE)
key(ENTER)
must("created at Google", lambda: len(named(TITLE)) == 1)
must("shown", lambda: len(items(TITLE)) == 1, 20)
pause(f"Show \"{TITLE}\" in Google Calendar on the web (refresh the page).")

call("click_element", elementHandle=items(TITLE)[0])
time.sleep(0.6)
key("e")
time.sleep(0.6)
type_slowly(RENAMED[len(TITLE):])
click("Button", "Save")
must("renamed at Google", lambda: len(named(RENAMED)) == 1)
pause("Show the new name on the web (refresh).")

before = named(RENAMED)[0]["start"]["dateTime"]
h = items(RENAMED)[0]
p = json.loads(call("get_element_properties", elementHandle=h)["content"][0]["text"])
pos, size = p["absolutePosition"], p["size"]
# One column over: the next day at the same time, or on a Sunday (the week's last
# column) the day before.
step = -1 if date.today().weekday() == 6 else 1
call("drag_element", elementHandle=h, target={"x": pos["x"] + size["width"] * (0.5 + step),
                                              "y": pos["y"] + size["height"] / 2})
must("moved at Google", lambda: named(RENAMED)[0]["start"]["dateTime"] != before)
pause("Show it on its new day on the web (refresh).")

call("click_element", elementHandle=items(RENAMED)[0])
time.sleep(0.6)
key(DEL)
must("deleted at Google", lambda: not named(RENAMED))
pause("Show on the web that it is gone (refresh).")

if calendar(HOLIDAYS):
    sys.exit("video: the holiday calendar is already on the list; take it off by hand first")
click("Button", f"Add a calendar to {TEST}")
click("TextInput", CALENDAR_HINT)
type_slowly(HOLIDAYS)
key(ENTER)
must("calendar added at Google", lambda: calendar(HOLIDAYS) is not None)
name = calendar(HOLIDAYS).get("summaryOverride") or calendar(HOLIDAYS).get("summary", "")
time.sleep(3)
pause(f"Show \"{name}\" in the calendar list on the web (refresh).")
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
# The suggestions come from the account of the event's calendar: the Workspace one.
current = [label(h) for h in find("Combobox") if label(h) == TEST]
if current:
    click("Combobox", TEST)
    click("ListItem", WORKSPACE)
else:
    pause(f"Choose the calendar {WORKSPACE} in the editor.")
suggest(COLLEAGUE)
close_editor()
must("nothing was saved", lambda: not named("AT demo directory"), 5)
pause("Stop the screen recording (Ctrl+Shift+Alt+R). Do NOT press \"Remove account\".")
print("Done. Blur the Workspace account's calendars and the colleagues' names with blur.py.")
