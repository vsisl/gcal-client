//! Local SQLite cache of accounts, calendars, events and settings.
//!
//! Every calendar and event row carries its account, so the merged view is one query across
//! accounts. Rows keep the complete JSON Google sent next to the few columns used for
//! filtering, so fields the app starts reading later need no new sync.

use std::path::Path;

use gcal_core::{CalendarListEntry, Event, EventStatus};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("stored data is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
}

type Result<T> = std::result::Result<T, StoreError>;

/// Local identifier of a signed-in account.
pub type AccountId = i64;

#[derive(Debug, Clone, PartialEq)]
pub struct Account {
    pub id: AccountId,
    pub email: String,
    /// What the account lets the app do, in Google's names (scopes), as Google last
    /// said. `None` until Google has said: an account signed in by an older version.
    pub scopes: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StoredCalendar {
    pub account_id: AccountId,
    pub entry: CalendarListEntry,
    /// Token for fetching only this calendar's event changes; `None` before its first sync.
    pub events_sync_token: Option<String>,
    /// Whether the calendar's events are drawn: the user's choice in this app if they made
    /// one, otherwise whether it is ticked in Google's web interface.
    pub shown: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StoredEvent {
    pub account_id: AccountId,
    pub calendar_id: String,
    pub event: Event,
}

/// Schema versions, applied in order; the database's `user_version` counts how many ran.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE accounts (
        id INTEGER PRIMARY KEY,
        email TEXT NOT NULL UNIQUE,
        calendar_list_sync_token TEXT
    );
    CREATE TABLE calendars (
        account_id INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        id TEXT NOT NULL,
        json TEXT NOT NULL,
        events_sync_token TEXT,
        PRIMARY KEY (account_id, id)
    );
    CREATE TABLE events (
        account_id INTEGER NOT NULL,
        calendar_id TEXT NOT NULL,
        id TEXT NOT NULL,
        -- Seconds since the Unix epoch; NULL on cancelled occurrences, which have no times.
        start_ts INTEGER,
        end_ts INTEGER,
        -- 1 for the master event of a series, which can occur in any date range.
        is_master INTEGER NOT NULL,
        recurring_event_id TEXT,
        json TEXT NOT NULL,
        PRIMARY KEY (account_id, calendar_id, id),
        FOREIGN KEY (account_id, calendar_id)
            REFERENCES calendars(account_id, id) ON DELETE CASCADE
    );
    CREATE INDEX events_by_time ON events (start_ts, end_ts);
",
    "
    -- The user's own tick in this app's sidebar; NULL until they touch it. Kept apart from
    -- the JSON so that syncing the calendar list does not overwrite it.
    ALTER TABLE calendars ADD COLUMN shown_override INTEGER;
",
    "
    -- What this app remembers for the user on this computer.
    CREATE TABLE settings (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
",
    "
    -- What the account lets the app do: Google's scopes, separated by spaces. NULL
    -- until Google has said.
    ALTER TABLE accounts ADD COLUMN scopes TEXT;
",
];

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::prepare(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", true)?;
        // The window and the background sync each hold a connection; wait for the other
        // to finish writing instead of failing at once.
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        // Write-ahead logging lets the UI read while a sync is writing.
        let _: String = conn.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
        let done: u32 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        for (index, migration) in MIGRATIONS.iter().enumerate().skip(done as usize) {
            let tx = conn.transaction()?;
            tx.execute_batch(migration)?;
            tx.pragma_update(None, "user_version", index as u32 + 1)?;
            tx.commit()?;
        }
        Ok(Self { conn })
    }

    /// Adds the account if it is new and returns its ID either way.
    pub fn add_account(&self, email: &str) -> Result<AccountId> {
        self.conn.execute(
            "INSERT OR IGNORE INTO accounts (email) VALUES (?1)",
            [email],
        )?;
        Ok(self
            .conn
            .query_row("SELECT id FROM accounts WHERE email = ?1", [email], |row| {
                row.get(0)
            })?)
    }

    /// Removes the account together with its calendars and events.
    pub fn remove_account(&self, id: AccountId) -> Result<()> {
        self.conn
            .execute("DELETE FROM accounts WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Gives the space of deleted rows back to the disk. SQLite otherwise keeps the file
    /// at its largest size, and removing an account can free most of it.
    pub fn compact(&self) -> Result<()> {
        self.conn.execute_batch("VACUUM")?;
        // In write-ahead mode the vacuumed database first lands in the log, and the file
        // only shrinks when the log is folded back in; the window's connection keeps the
        // log from being folded in on close. If that connection is reading right now this
        // reports "busy" and does nothing, and the space comes back with a later write
        // or when the app exits.
        self.conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }

    pub fn accounts(&self) -> Result<Vec<Account>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, email, scopes FROM accounts ORDER BY id")?;
        let rows = stmt.query_map([], |row| {
            let scopes: Option<String> = row.get(2)?;
            Ok(Account {
                id: row.get(0)?,
                email: row.get(1)?,
                scopes: scopes.map(|all| all.split_whitespace().map(str::to_owned).collect()),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Remembers what the account lets the app do. Returns whether that is news.
    pub fn set_account_scopes(&self, account: AccountId, scopes: &[String]) -> Result<bool> {
        let changed = self.conn.execute(
            "UPDATE accounts SET scopes = ?2 WHERE id = ?1 AND scopes IS NOT ?2",
            rusqlite::params![account, scopes.join(" ")],
        )?;
        Ok(changed > 0)
    }

    pub fn calendar_list_sync_token(&self, account: AccountId) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT calendar_list_sync_token FROM accounts WHERE id = ?1",
                [account],
                |row| row.get(0),
            )
            .optional()?
            .flatten())
    }

    /// Saves calendar list entries from a sync and the token for the next one.
    ///
    /// With `full` set, `items` is the complete list and calendars missing from it are
    /// removed; otherwise `items` holds only changes, with removals flagged `deleted`.
    pub fn apply_calendar_list(
        &mut self,
        account: AccountId,
        items: &[Value],
        sync_token: Option<&str>,
        full: bool,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        let mut kept = Vec::new();
        for item in items {
            let entry: CalendarListEntry = serde_json::from_value(item.clone())?;
            if entry.deleted {
                tx.execute(
                    "DELETE FROM calendars WHERE account_id = ?1 AND id = ?2",
                    params![account, entry.id],
                )?;
                continue;
            }
            tx.execute(
                "INSERT INTO calendars (account_id, id, json) VALUES (?1, ?2, ?3)
                 ON CONFLICT (account_id, id) DO UPDATE SET json = excluded.json",
                params![account, entry.id, item.to_string()],
            )?;
            kept.push(entry.id);
        }
        if full {
            let mut stmt = tx.prepare("SELECT id FROM calendars WHERE account_id = ?1")?;
            let existing: Vec<String> = stmt
                .query_map([account], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            drop(stmt);
            for id in existing.iter().filter(|id| !kept.contains(id)) {
                tx.execute(
                    "DELETE FROM calendars WHERE account_id = ?1 AND id = ?2",
                    params![account, id],
                )?;
            }
        }
        tx.execute(
            "UPDATE accounts SET calendar_list_sync_token = ?2 WHERE id = ?1",
            params![account, sync_token],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Makes the next sync fetch the account's whole calendar list. Google's list of
    /// changes leaves out a calendar's new name (tried, December 2026).
    pub fn forget_calendar_list_sync_token(&self, account: AccountId) -> Result<()> {
        self.conn.execute(
            "UPDATE accounts SET calendar_list_sync_token = NULL WHERE id = ?1",
            [account],
        )?;
        Ok(())
    }

    /// All calendars of all accounts, ordered by account, then primary first, then by name.
    pub fn calendars(&self) -> Result<Vec<StoredCalendar>> {
        let mut stmt = self.conn.prepare(
            "SELECT account_id, json, events_sync_token, shown_override
             FROM calendars ORDER BY account_id",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, AccountId>(0)?,
                row.get::<_, String>(1)?,
                row.get(2)?,
                row.get::<_, Option<bool>>(3)?,
            ))
        })?;
        let mut calendars = Vec::new();
        for row in rows {
            let (account_id, json, events_sync_token, shown_override) = row?;
            let entry: CalendarListEntry = serde_json::from_str(&json)?;
            calendars.push(StoredCalendar {
                account_id,
                shown: shown_override.unwrap_or(entry.selected),
                entry,
                events_sync_token,
            });
        }
        calendars.sort_by(|a, b| {
            (
                a.account_id,
                !a.entry.primary,
                a.entry.display_name().to_lowercase(),
            )
                .cmp(&(
                    b.account_id,
                    !b.entry.primary,
                    b.entry.display_name().to_lowercase(),
                ))
        });
        Ok(calendars)
    }

    /// A value this app remembers on this computer, if it was ever set.
    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    /// Sets `key` unless it has a value already, in one step: a value written at the
    /// same time from elsewhere (the window) is kept.
    pub fn set_setting_if_absent(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO NOTHING",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Remembers the user's choice to show or hide a calendar in this app.
    pub fn set_calendar_shown(
        &self,
        account: AccountId,
        calendar_id: &str,
        shown: bool,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE calendars SET shown_override = ?3 WHERE account_id = ?1 AND id = ?2",
            params![account, calendar_id, shown],
        )?;
        Ok(())
    }

    /// Saves events from a sync of one calendar and the token for the next one.
    ///
    /// With `full` set, `items` is everything in the calendar and replaces what was stored;
    /// otherwise `items` holds only changes. A cancelled event is a deletion, except for a
    /// cancelled occurrence of a series, which is kept: expanding the series needs to know
    /// which occurrences to leave out.
    pub fn apply_events(
        &mut self,
        account: AccountId,
        calendar_id: &str,
        items: &[Value],
        sync_token: Option<&str>,
        full: bool,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        if full {
            tx.execute(
                "DELETE FROM events WHERE account_id = ?1 AND calendar_id = ?2",
                params![account, calendar_id],
            )?;
        }
        for item in items {
            save_event(&tx, account, calendar_id, item)?;
        }
        // Google goes on listing the deleted occurrences of a series that is itself
        // gone. They are kept only to be left out of their series; without one they
        // would pile up for nothing.
        tx.execute(
            "DELETE FROM events WHERE account_id = ?1 AND calendar_id = ?2
             AND recurring_event_id IS NOT NULL
             AND json_extract(json, '$.status') = 'cancelled'
             AND recurring_event_id NOT IN (
                 SELECT id FROM events
                 WHERE account_id = ?1 AND calendar_id = ?2 AND is_master = 1)",
            params![account, calendar_id],
        )?;
        tx.execute(
            "UPDATE calendars SET events_sync_token = ?3 WHERE account_id = ?1 AND id = ?2",
            params![account, calendar_id, sync_token],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Saves one event as Google returned it after this app created or changed it, without
    /// waiting for the next sync (which will bring the same event again, harmlessly).
    pub fn apply_event(
        &mut self,
        account: AccountId,
        calendar_id: &str,
        item: &Value,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        save_event(&tx, account, calendar_id, item)?;
        tx.commit()?;
        Ok(())
    }

    /// Forgets an event this app has just deleted at Google, and with a series its changed
    /// occurrences.
    pub fn remove_event(&self, account: AccountId, calendar_id: &str, id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM events WHERE account_id = ?1 AND calendar_id = ?2
             AND (id = ?3 OR recurring_event_id = ?3)",
            params![account, calendar_id, id],
        )?;
        Ok(())
    }

    /// Takes an event that was moved at Google to another calendar of the account
    /// along in the cache: with a series, its changed and deleted occurrences too (they
    /// move with it). `item` is the event as Google answered the move. Whatever the
    /// other calendar held under those identifiers is replaced.
    pub fn move_event(
        &mut self,
        account: AccountId,
        from: &str,
        to: &str,
        item: &Value,
    ) -> Result<()> {
        let id = item["id"].as_str().unwrap_or_default();
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM events WHERE account_id = ?1 AND calendar_id = ?2
             AND (id = ?3 OR recurring_event_id = ?3)",
            params![account, to, id],
        )?;
        tx.execute(
            "UPDATE events SET calendar_id = ?3 WHERE account_id = ?1 AND calendar_id = ?2
             AND (id = ?4 OR recurring_event_id = ?4)",
            params![account, from, to, id],
        )?;
        save_event(&tx, account, to, item)?;
        tx.commit()?;
        Ok(())
    }

    /// Whether the cache holds changed or deleted occurrences of a series.
    pub fn has_occurrences(
        &self,
        account: AccountId,
        calendar_id: &str,
        series_id: &str,
    ) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM events WHERE account_id = ?1
             AND calendar_id = ?2 AND recurring_event_id = ?3)",
            params![account, calendar_id, series_id],
            |row| row.get(0),
        )?)
    }

    /// The complete resource of an event as Google sent it, including the fields this app
    /// does not read.
    pub fn event_json(
        &self,
        account: AccountId,
        calendar_id: &str,
        id: &str,
    ) -> Result<Option<Value>> {
        let json: Option<String> = self
            .conn
            .query_row(
                "SELECT json FROM events WHERE account_id = ?1 AND calendar_id = ?2 AND id = ?3",
                params![account, calendar_id, id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(json.map(|json| serde_json::from_str(&json)).transpose()?)
    }

    /// Events that can appear between two instants (seconds since the Unix epoch): single
    /// events overlapping the range, plus every series master and changed occurrence, since
    /// only expanding a series tells whether it occurs in the range.
    pub fn events_for_range(&self, from_ts: i64, to_ts: i64) -> Result<Vec<StoredEvent>> {
        let mut events = self.recurring_events()?;
        events.extend(self.single_events_for_range(from_ts, to_ts)?);
        Ok(events)
    }

    /// Every series master and changed or deleted occurrence. These are needed whatever the
    /// date range, so callers showing many ranges can load them once per sync.
    pub fn recurring_events(&self) -> Result<Vec<StoredEvent>> {
        self.query_events(
            "SELECT account_id, calendar_id, json FROM events
             WHERE is_master = 1 OR recurring_event_id IS NOT NULL",
            params![],
        )
    }

    /// Non-repeating events overlapping the range between two instants.
    pub fn single_events_for_range(&self, from_ts: i64, to_ts: i64) -> Result<Vec<StoredEvent>> {
        self.query_events(
            "SELECT account_id, calendar_id, json FROM events
             WHERE is_master = 0 AND recurring_event_id IS NULL
               AND start_ts < ?2 AND end_ts > ?1",
            params![from_ts, to_ts],
        )
    }

    /// Every event of one calendar, series and their occurrences included.
    pub fn calendar_events(
        &self,
        account: AccountId,
        calendar_id: &str,
    ) -> Result<Vec<StoredEvent>> {
        self.query_events(
            "SELECT account_id, calendar_id, json FROM events
             WHERE account_id = ?1 AND calendar_id = ?2",
            params![account, calendar_id],
        )
    }

    fn query_events(&self, sql: &str, params: impl rusqlite::Params) -> Result<Vec<StoredEvent>> {
        let mut stmt = self.conn.prepare_cached(sql)?;
        let rows = stmt.query_map(params, |row| {
            Ok((
                row.get::<_, AccountId>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let mut events = Vec::new();
        for row in rows {
            let (account_id, calendar_id, json) = row?;
            events.push(StoredEvent {
                account_id,
                calendar_id,
                event: serde_json::from_str(&json)?,
            });
        }
        Ok(events)
    }

    pub fn event_count(&self, account: AccountId) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM events WHERE account_id = ?1",
            [account],
            |row| row.get(0),
        )?)
    }
}

/// Applies one event resource: a cancelled event is a deletion, except for a cancelled
/// occurrence of a series, which is kept (see [`Store::apply_events`]).
fn save_event(
    tx: &rusqlite::Transaction<'_>,
    account: AccountId,
    calendar_id: &str,
    item: &Value,
) -> Result<()> {
    let event: Event = serde_json::from_value(item.clone())?;
    if event.status == EventStatus::Cancelled && event.recurring_event_id.is_none() {
        // If it was a series, its changed occurrences go with it; left behind, they
        // would keep showing as events of their own.
        tx.execute(
            "DELETE FROM events WHERE account_id = ?1 AND calendar_id = ?2
             AND (id = ?3 OR recurring_event_id = ?3)",
            params![account, calendar_id, event.id],
        )?;
        return Ok(());
    }
    tx.execute(
        "INSERT OR REPLACE INTO events
         (account_id, calendar_id, id, start_ts, end_ts, is_master, recurring_event_id, json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            account,
            calendar_id,
            event.id,
            event.start_time().map(|t| t.timestamp()),
            event.end_time().map(|t| t.timestamp()),
            event.is_recurring_master(),
            event.recurring_event_id,
            item.to_string(),
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn deleted_occurrences_are_kept_only_while_their_series_exists() {
        let mut store = Store::open_in_memory().unwrap();
        let account = store.add_account("me@example.com").unwrap();
        store
            .apply_calendar_list(account, &[json!({"id": "c", "summary": "C"})], None, true)
            .unwrap();
        let series = json!({
            "id": "m", "start": {"dateTime": "2026-11-16T10:00:00Z"},
            "end": {"dateTime": "2026-11-16T11:00:00Z"}, "recurrence": ["RRULE:FREQ=DAILY"]
        });
        let deleted = |series: &str| {
            json!({
                "id": format!("{series}_20261117T100000Z"), "status": "cancelled",
                "recurringEventId": series,
                "originalStartTime": {"dateTime": "2026-11-17T10:00:00Z"}
            })
        };
        // The occurrence arrives before its series, as it may; one of a series that is
        // not there is dropped.
        store
            .apply_events(
                account,
                "c",
                &[deleted("m"), deleted("gone"), series],
                None,
                true,
            )
            .unwrap();
        let ids = |store: &Store| {
            let mut ids: Vec<_> = store
                .recurring_events()
                .unwrap()
                .into_iter()
                .map(|e| e.event.id)
                .collect();
            ids.sort();
            ids
        };
        assert_eq!(ids(&store), ["m", "m_20261117T100000Z"]);
        assert!(store.has_occurrences(account, "c", "m").unwrap());
        assert!(!store.has_occurrences(account, "c", "other").unwrap());
        // The series is deleted; Google lists its deleted occurrence once more.
        store
            .apply_events(
                account,
                "c",
                &[json!({"id": "m", "status": "cancelled"}), deleted("m")],
                None,
                false,
            )
            .unwrap();
        assert!(ids(&store).is_empty());
    }

    const HOUR: i64 = 3600;
    /// 2026-11-16T00:00:00Z
    const DAY: i64 = 1_794_787_200;

    fn timed(id: &str, start: &str, end: &str) -> Value {
        json!({"id": id, "summary": id, "start": {"dateTime": start}, "end": {"dateTime": end}})
    }

    fn store_with_calendar() -> (Store, AccountId) {
        let mut store = Store::open_in_memory().unwrap();
        let account = store.add_account("me@example.com").unwrap();
        let list = [json!({"id": "cal", "summary": "Cal"})];
        store
            .apply_calendar_list(account, &list, Some("list-1"), true)
            .unwrap();
        (store, account)
    }

    fn ids(store: &Store, from: i64, to: i64) -> Vec<String> {
        let mut ids: Vec<_> = store
            .events_for_range(from, to)
            .unwrap()
            .into_iter()
            .map(|e| e.event.id)
            .collect();
        ids.sort();
        ids
    }

    #[test]
    fn adding_the_same_account_twice_returns_the_same_id() {
        let store = Store::open_in_memory().unwrap();
        let first = store.add_account("me@example.com").unwrap();
        assert_eq!(store.add_account("me@example.com").unwrap(), first);
        assert_eq!(store.accounts().unwrap().len(), 1);
    }

    #[test]
    fn a_calendars_events_are_listed_without_other_calendars() {
        let (mut store, account) = store_with_calendar();
        let list = [
            json!({"id": "cal", "summary": "Cal"}),
            json!({"id": "other"}),
        ];
        store
            .apply_calendar_list(account, &list, Some("list-2"), true)
            .unwrap();
        let one = |id: &str| {
            json!({"id": id, "status": "confirmed",
                   "start": {"dateTime": "2026-11-16T09:00:00Z"},
                   "end": {"dateTime": "2026-11-16T10:00:00Z"}})
        };
        store
            .apply_events(account, "cal", &[one("a"), one("b")], None, true)
            .unwrap();
        store
            .apply_events(account, "other", &[one("c")], None, true)
            .unwrap();
        let mut ids: Vec<String> = store
            .calendar_events(account, "cal")
            .unwrap()
            .into_iter()
            .map(|e| e.event.id)
            .collect();
        ids.sort();
        assert_eq!(ids, ["a", "b"]);
    }

    #[test]
    fn a_moved_series_takes_its_occurrences_along() {
        let (mut store, account) = store_with_calendar();
        let list = [
            json!({"id": "cal", "summary": "Cal"}),
            json!({"id": "other"}),
        ];
        store
            .apply_calendar_list(account, &list, Some("list-2"), true)
            .unwrap();
        let series = json!({"id": "s", "status": "confirmed",
            "start": {"dateTime": "2026-11-16T09:00:00Z"}, "end": {"dateTime": "2026-11-16T10:00:00Z"},
            "recurrence": ["RRULE:FREQ=DAILY"]});
        let changed = json!({"id": "s_1", "status": "confirmed", "recurringEventId": "s",
            "originalStartTime": {"dateTime": "2026-11-17T09:00:00Z"},
            "start": {"dateTime": "2026-11-17T10:00:00Z"}, "end": {"dateTime": "2026-11-17T11:00:00Z"}});
        let other = json!({"id": "x", "status": "confirmed",
            "start": {"dateTime": "2026-11-16T09:00:00Z"}, "end": {"dateTime": "2026-11-16T10:00:00Z"}});
        store
            .apply_events(
                account,
                "cal",
                &[series.clone(), changed, other],
                None,
                true,
            )
            .unwrap();
        let mut moved = series;
        moved["etag"] = json!("\"2\"");
        store.move_event(account, "cal", "other", &moved).unwrap();
        let ids = |calendar: &str| {
            let mut ids: Vec<String> = store
                .calendar_events(account, calendar)
                .unwrap()
                .into_iter()
                .map(|e| e.event.id)
                .collect();
            ids.sort();
            ids
        };
        assert_eq!(ids("cal"), ["x"]);
        assert_eq!(ids("other"), ["s", "s_1"]);
        let json = store.event_json(account, "other", "s").unwrap().unwrap();
        assert_eq!(json["etag"], "\"2\"");
    }

    #[test]
    fn a_setting_given_already_is_kept() {
        let store = Store::open_in_memory().unwrap();
        store.set_setting("week_start", "0").unwrap();
        store.set_setting_if_absent("week_start", "6").unwrap();
        store.set_setting_if_absent("twelve_hour", "1").unwrap();
        assert_eq!(store.setting("week_start").unwrap().as_deref(), Some("0"));
        assert_eq!(store.setting("twelve_hour").unwrap().as_deref(), Some("1"));
    }

    #[test]
    fn a_forgotten_list_token_makes_the_next_sync_a_full_one() {
        let (store, account) = store_with_calendar();
        store.forget_calendar_list_sync_token(account).unwrap();
        assert_eq!(store.calendar_list_sync_token(account).unwrap(), None);
        // The calendars stay until the full list replaces them.
        assert_eq!(store.calendars().unwrap().len(), 1);
    }

    #[test]
    fn full_calendar_list_replaces_and_incremental_one_patches() {
        let (mut store, account) = store_with_calendar();
        assert_eq!(
            store.calendar_list_sync_token(account).unwrap().as_deref(),
            Some("list-1")
        );

        let changes = [
            json!({"id": "cal", "deleted": true}),
            json!({"id": "new", "summary": "New"}),
        ];
        store
            .apply_calendar_list(account, &changes, Some("list-2"), false)
            .unwrap();
        let names: Vec<_> = store
            .calendars()
            .unwrap()
            .into_iter()
            .map(|c| c.entry.id)
            .collect();
        assert_eq!(names, ["new"]);

        let full = [json!({"id": "other", "summary": "Other"})];
        store
            .apply_calendar_list(account, &full, Some("list-3"), true)
            .unwrap();
        let names: Vec<_> = store
            .calendars()
            .unwrap()
            .into_iter()
            .map(|c| c.entry.id)
            .collect();
        assert_eq!(names, ["other"]);
    }

    #[test]
    fn calendars_are_ordered_primary_first_then_by_name() {
        let (mut store, account) = store_with_calendar();
        let list = [
            json!({"id": "b", "summary": "beta"}),
            json!({"id": "a", "summary": "Alpha"}),
            json!({"id": "me", "summary": "zed", "primary": true}),
        ];
        store
            .apply_calendar_list(account, &list, None, true)
            .unwrap();
        let order: Vec<_> = store
            .calendars()
            .unwrap()
            .into_iter()
            .map(|c| c.entry.id)
            .collect();
        assert_eq!(order, ["me", "a", "b"]);
    }

    #[test]
    fn range_query_returns_overlapping_events_and_every_series() {
        let (mut store, account) = store_with_calendar();
        let items = [
            timed("inside", "2026-11-16T10:00:00Z", "2026-11-16T11:00:00Z"),
            timed("before", "2026-11-15T10:00:00Z", "2026-11-15T11:00:00Z"),
            timed(
                "spans-start",
                "2026-11-15T23:00:00Z",
                "2026-11-16T01:00:00Z",
            ),
            json!({"id": "all-day", "start": {"date": "2026-11-16"}, "end": {"date": "2026-11-17"}}),
            json!({"id": "series", "recurrence": ["RRULE:FREQ=WEEKLY"],
                   "start": {"dateTime": "2020-01-06T09:00:00Z"},
                   "end": {"dateTime": "2020-01-06T09:30:00Z"}}),
            json!({"id": "series_x", "status": "cancelled", "recurringEventId": "series",
                   "originalStartTime": {"dateTime": "2026-11-16T09:00:00Z"}}),
        ];
        store
            .apply_events(account, "cal", &items, Some("ev-1"), true)
            .unwrap();

        assert_eq!(
            ids(&store, DAY, DAY + 24 * HOUR),
            ["all-day", "inside", "series", "series_x", "spans-start"]
        );
        assert_eq!(
            store.calendars().unwrap()[0].events_sync_token.as_deref(),
            Some("ev-1")
        );
    }

    #[test]
    fn incremental_changes_update_and_delete_events() {
        let (mut store, account) = store_with_calendar();
        let first = [
            timed("keep", "2026-11-16T10:00:00Z", "2026-11-16T11:00:00Z"),
            timed("gone", "2026-11-16T12:00:00Z", "2026-11-16T13:00:00Z"),
        ];
        store
            .apply_events(account, "cal", &first, Some("ev-1"), true)
            .unwrap();

        let changes = [
            json!({"id": "gone", "status": "cancelled"}),
            timed("keep", "2026-11-17T10:00:00Z", "2026-11-17T11:00:00Z"),
        ];
        store
            .apply_events(account, "cal", &changes, Some("ev-2"), false)
            .unwrap();

        assert!(ids(&store, DAY, DAY + 24 * HOUR).is_empty());
        assert_eq!(ids(&store, DAY + 24 * HOUR, DAY + 48 * HOUR), ["keep"]);
        assert_eq!(store.event_count(account).unwrap(), 1);
    }

    #[test]
    fn deleting_a_series_removes_its_changed_occurrences_too() {
        let (mut store, account) = store_with_calendar();
        let mut master = timed("m", "2026-11-02T10:00:00Z", "2026-11-02T11:00:00Z");
        master["recurrence"] = json!(["RRULE:FREQ=DAILY"]);
        let mut moved = timed("m_1", "2026-11-16T15:00:00Z", "2026-11-16T16:00:00Z");
        moved["recurringEventId"] = json!("m");
        moved["originalStartTime"] = json!({"dateTime": "2026-11-16T10:00:00Z"});
        let other = timed("other", "2026-11-16T12:00:00Z", "2026-11-16T13:00:00Z");
        store
            .apply_events(account, "cal", &[master, moved, other], Some("t1"), true)
            .unwrap();

        // Google reports the deleted series as its master alone, cancelled.
        let cancelled = json!({"id": "m", "status": "cancelled"});
        store
            .apply_events(account, "cal", &[cancelled], Some("t2"), false)
            .unwrap();
        assert_eq!(ids(&store, DAY, DAY + 24 * HOUR), ["other"]);
    }

    #[test]
    fn full_event_sync_discards_what_was_stored() {
        let (mut store, account) = store_with_calendar();
        let old = [timed("old", "2026-11-16T10:00:00Z", "2026-11-16T11:00:00Z")];
        store
            .apply_events(account, "cal", &old, Some("ev-1"), true)
            .unwrap();
        let new = [timed("new", "2026-11-16T10:00:00Z", "2026-11-16T11:00:00Z")];
        store
            .apply_events(account, "cal", &new, Some("ev-2"), true)
            .unwrap();
        assert_eq!(ids(&store, DAY, DAY + 24 * HOUR), ["new"]);
    }

    #[test]
    fn a_single_event_can_be_saved_read_back_and_removed() {
        let (mut store, account) = store_with_calendar();
        let mut item = timed("e", "2026-11-16T10:00:00Z", "2026-11-16T11:00:00Z");
        item["extendedProperties"] = json!({"private": {"k": "v"}});
        store.apply_event(account, "cal", &item).unwrap();
        // Fields the app does not read survive.
        assert_eq!(store.event_json(account, "cal", "e").unwrap(), Some(item));
        assert_eq!(store.event_json(account, "cal", "other").unwrap(), None);
        // The calendar's sync token is left alone.
        assert_eq!(store.calendars().unwrap()[0].events_sync_token, None);

        store.remove_event(account, "cal", "e").unwrap();
        assert_eq!(store.event_json(account, "cal", "e").unwrap(), None);
    }

    #[test]
    fn settings_are_remembered_and_can_be_changed() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.setting("k").unwrap(), None);
        store.set_setting("k", "one").unwrap();
        store.set_setting("k", "two").unwrap();
        assert_eq!(store.setting("k").unwrap().as_deref(), Some("two"));
    }

    #[test]
    fn compacting_keeps_what_is_stored() {
        let (mut store, account) = store_with_calendar();
        let items = [timed("e", "2026-11-16T10:00:00Z", "2026-11-16T11:00:00Z")];
        store
            .apply_events(account, "cal", &items, None, true)
            .unwrap();
        store.compact().unwrap();
        assert_eq!(store.calendars().unwrap().len(), 1);
        assert_eq!(store.single_events_for_range(0, i64::MAX).unwrap().len(), 1);
    }

    #[test]
    fn removing_a_calendar_or_account_removes_its_events() {
        let (mut store, account) = store_with_calendar();
        let items = [timed("e", "2026-11-16T10:00:00Z", "2026-11-16T11:00:00Z")];
        store
            .apply_events(account, "cal", &items, None, true)
            .unwrap();

        store
            .apply_calendar_list(
                account,
                &[json!({"id": "cal", "deleted": true})],
                None,
                false,
            )
            .unwrap();
        assert_eq!(store.event_count(account).unwrap(), 0);

        store.remove_account(account).unwrap();
        assert!(store.accounts().unwrap().is_empty());
    }

    #[test]
    fn showing_a_calendar_follows_google_until_the_user_chooses_and_survives_sync() {
        let mut store = Store::open_in_memory().unwrap();
        let account = store.add_account("me@example.com").unwrap();
        let list = [
            json!({"id": "ticked", "summary": "A", "selected": true}),
            json!({"id": "unticked", "summary": "B"}),
        ];
        store
            .apply_calendar_list(account, &list, None, true)
            .unwrap();
        let shown = |store: &Store| -> Vec<bool> {
            store.calendars().unwrap().iter().map(|c| c.shown).collect()
        };
        assert_eq!(shown(&store), [true, false]);

        store.set_calendar_shown(account, "ticked", false).unwrap();
        store.set_calendar_shown(account, "unticked", true).unwrap();
        // A later sync of the list must not undo the user's choice.
        store
            .apply_calendar_list(account, &list, None, true)
            .unwrap();
        assert_eq!(shown(&store), [false, true]);
    }

    #[test]
    fn reopening_a_database_file_keeps_data_and_schema_version() {
        let dir = std::env::temp_dir().join(format!("gcal-store-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.db");
        Store::open(&path)
            .unwrap()
            .add_account("me@example.com")
            .unwrap();
        let reopened = Store::open(&path).unwrap();
        assert_eq!(reopened.accounts().unwrap()[0].email, "me@example.com");
        drop(reopened);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_an_account_allows_is_unknown_until_it_is_said() {
        let store = Store::open_in_memory().unwrap();
        let account = store.add_account("me@example.com").unwrap();
        assert_eq!(store.accounts().unwrap()[0].scopes, None);

        let scopes = ["calendar".to_owned(), "contacts".to_owned()];
        assert!(store.set_account_scopes(account, &scopes).unwrap());
        assert_eq!(store.accounts().unwrap()[0].scopes, Some(scopes.to_vec()));
        // Said again, it is no news; signing in again keeps it.
        assert!(!store.set_account_scopes(account, &scopes).unwrap());
        store.add_account("me@example.com").unwrap();
        assert_eq!(store.accounts().unwrap()[0].scopes, Some(scopes.to_vec()));
        // Nothing at all is something known too.
        assert!(store.set_account_scopes(account, &[]).unwrap());
        assert_eq!(store.accounts().unwrap()[0].scopes, Some(vec![]));
    }
}
