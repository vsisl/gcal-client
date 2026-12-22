"""A calendar of the test account's own: created, given a colour, renamed and deleted,
each checked against what the app then has from Google. The calendar is named "AT …"
and is deleted at the end (also when a step failed), so the account is left as it was
found.

Needs no fixture.

  calendars.py <screenshot folder> <cache.db of the test folder>
"""
import json, sqlite3, sys, time
from common import *

NAME, NEW_NAME = "AT cal", "AT cal renamed"
END = "\uf72b"
# Basil: colorId 8, which the API sends as its classic colour.
BASIL, BASIL_CLASSIC = "Basil, set calendar colour", "#16a765"


def rows(sql, *args):
    c = sqlite3.connect(f"file:{dbpath}?mode=ro", uri=True)
    found = c.execute(sql, args).fetchall()
    c.close()
    return found


def named(name):
    """The test account's calendars called `name`, as cached."""
    found = [json.loads(j) for (j,) in rows("select json from calendars")]
    return [c for c in found if (c.get("summaryOverride") or c.get("summary")) == name]


def by_label(role, text):
    return [h for h in find(role) if label(h) == text]


def click(role, text):
    call("click_element", elementHandle=by_label(role, text)[0]); time.sleep(0.4)


(email,), = rows("select email from accounts")
if named(NAME) or named(NEW_NAME):
    sys.exit(f"the test account already has a calendar called {NAME!r} or {NEW_NAME!r}; "
             "nothing was done. Delete it by hand if an earlier run left it.")

ok = True
made = None  # The id Google gave the calendar this run created: only that one is deleted.
try:
    click("Button", f"Add a calendar to {email}")
    click("TextInput", "Name of the new calendar")
    for ch in NAME: key(ch)
    key(ENTER)
    ok &= wait("created: the calendar is in the cache", lambda: len(named(NAME)) == 1, 60)
    ok &= wait("and in the sidebar", lambda: len(by_label("Checkbox", NAME)) == 1)
    created = named(NAME)
    if len(created) != 1:
        sys.exit(f"not exactly one calendar called {NAME!r} after creating it; nothing deleted")
    made = created[0]["id"]
    ok &= created[0].get("accessRole") == "owner"
    shot("calendar-created")

    click("Button", f"Options for {NAME}")
    shot("calendar-options")
    click("Button", BASIL)
    ok &= wait("coloured: Google has Basil",
               lambda: named(NAME)[0].get("backgroundColor") == BASIL_CLASSIC, 60)

    click("Button", f"Options for {NAME}")
    click("TextInput", "Name")
    key(END)
    for ch in NEW_NAME[len(NAME):]: key(ch)
    key(ENTER)
    ok &= wait("renamed at Google", lambda: len(named(NEW_NAME)) == 1, 60)
    ok &= wait("and in the sidebar", lambda: len(by_label("Checkbox", NEW_NAME)) == 1)
    shot("calendar-renamed")
finally:
    # Whatever happened above, the calendar this run created goes again, and nothing
    # else: it is deleted only if it is the one calendar of its name in the list.
    for name in (NEW_NAME, NAME):
        found = named(name)
        if made and len(found) == 1 and found[0]["id"] == made:
            click("Button", f"Options for {name}")
            click("Button", "Delete calendar")
            shot("calendar-delete-asked")
            click("Button", "Delete")
            ok &= wait(f"deleted: {name} is gone from the cache", lambda: not named(name), 60)
            ok &= wait("and from the sidebar", lambda: len(by_label("Checkbox", name)) == 0)
sys.exit(0 if ok else 1)
