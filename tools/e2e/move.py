"""Moving events to another calendar of the test account from the editor, checked
against what the app then has from Google: a plain event there and back (undo), a
series with "All events", and the refusal for one occurrence. The second calendar is
created by the script ("AT move cal") and deleted at the end, also when a step failed,
with the events in it.

Needs the "plain" and the "series" fixtures (both in the account's own calendar).

  move.py <screenshot folder> <cache.db of the test folder>
"""
import json, sqlite3, sys, time
from common import *

CAL = "AT move cal"


def rows(sql, *args):
    c = sqlite3.connect(f"file:{dbpath}?mode=ro", uri=True)
    found = c.execute(sql, args).fetchall()
    c.close()
    return found


def calendars_named(name):
    found = [(cid, json.loads(j)) for cid, j in rows("select id, json from calendars")]
    return [cid for cid, c in found if (c.get("summaryOverride") or c.get("summary")) == name]


def calendar_of(summary, master=False):
    """The calendars the event called `summary` is cached in (its series, with `master`)."""
    sql = "select calendar_id from events where json_extract(json, '$.summary') = ?"
    if master:
        sql += " and is_master = 1"
    return sorted({cid for (cid,) in rows(sql, summary)})


def by_label(role, text):
    return [h for h in find(role) if label(h) == text]


def click(role, text):
    call("click_element", elementHandle=by_label(role, text)[0]); time.sleep(0.4)


def choose(current, option):
    click("Combobox", current); click("ListItem", option)


(email,), = rows("select email from accounts")
if calendars_named(CAL):
    sys.exit(f"the test account already has a calendar called {CAL!r}; nothing was done")
time.sleep(4)
key("w")
ok = True
made = None
try:
    click("Button", f"Add a calendar to {email}")
    click("TextInput", "Name of the new calendar")
    for ch in CAL: key(ch)
    key(ENTER)
    ok &= wait("a second calendar", lambda: len(calendars_named(CAL)) == 1, 60)
    found = calendars_named(CAL)
    if len(found) != 1:
        sys.exit("not exactly one second calendar; stopped")
    made = found[0]

    # 1. A plain event there, and back by undo.
    wait("the plain event is shown", lambda: len(items("AT drag")) == 1)
    call("click_element", elementHandle=items("AT drag")[0]); time.sleep(0.4)
    key("e"); time.sleep(0.6)
    own = [label(h) for h in find("Combobox") if label(h) in (email,)]
    ok &= wait("the editor offers the calendars", lambda: bool(own), 2)
    choose(email, CAL)
    shot("move-chosen")
    click("Button", "Save")
    ok &= wait("plain: in the second calendar at Google", lambda: calendar_of("AT drag") == [made], 60)
    # The cache follows the move before the worker answers (it syncs first): the
    # undo is offered only then.
    ok &= wait("undo offered", lambda: bool(by_label("Button", "Undo")), 30)
    key("z")
    ok &= wait("undo: back in the account's own calendar", lambda: calendar_of("AT drag") == [email], 60)
    time.sleep(11)

    # 2. One occurrence of a series cannot move alone; the whole series can.
    wait("the series is shown", lambda: len(items("AT series")) >= 3)
    call("click_element", elementHandle=items("AT series")[1]); time.sleep(0.4)
    key("e"); time.sleep(0.6)
    choose(email, CAL)
    click("Button", "Save"); time.sleep(0.6)
    key(ENTER)  # "This event", the first answer
    ok &= wait("this event: refused in a sentence", notice, 5)
    shot("move-refused")
    click("Button", "OK")
    ok &= wait("and nothing moved", lambda: calendar_of("AT series", True) == [email], 3)

    call("click_element", elementHandle=items("AT series")[1]); time.sleep(0.4)
    key("e"); time.sleep(0.6)
    choose(email, CAL)
    click("Button", "Save"); time.sleep(0.6)
    key(DOWN); key(DOWN); key(ENTER)  # "All events"
    ok &= wait("all events: the series is in the second calendar", lambda: calendar_of("AT series", True) == [made], 60)
    ok &= wait("and still shown, six times", lambda: len(items("AT series")) == 6)
    shot("move-series")
finally:
    # The second calendar goes, with whatever is in it; only the one made here.
    if made and calendars_named(CAL) == [made]:
        click("Button", f"Options for {CAL}")
        click("Button", "Delete calendar")
        click("Button", "Delete")
        ok &= wait("cleanup: the second calendar is gone", lambda: not calendars_named(CAL), 60)
sys.exit(0 if ok else 1)
